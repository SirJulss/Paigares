//! `cargo xtask licenses`: writes `THIRD_PARTY_NOTICES.md`, the notices every package carries.
//!
//! 1. Rust: every crate in one of our programs ([`packages::crates`]), without procedural macros,
//!    build scripts and development dependencies, with the licence files of its source.
//! 2. npm: the packages in the built UI, by the hand-written list `licenses/npm.json`. The build
//!    of `packages/ui` fails when it bundles one that is not on it.
//! 3. What no manifest names (ported code, fonts, embedded data): `licenses/extra.toml`; and the
//!    themes, from their `palette.toml`.
//! 4. What the app only downloads: the models of `models/manifest.toml` and the runtime.
//!
//! The licence rules are those of deny.toml. The output has no dates and no paths of this
//! machine, so it is the same everywhere.

mod extra;
mod packages;
mod spdx;
mod texts;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use extra::{Component, Extra};
use packages::{Kind, Notice, Package, Policy};
use texts::Texts;

/// The generated file, relative to the repository root.
const OUTPUT: &str = "THIRD_PARTY_NOTICES.md";

/// Builds the packages and adds a file of its own to them, so `belongs-to` may name it.
const TAURI_CLI: &str = "@tauri-apps/cli";

/// Options of the task.
pub struct Options {
    /// Compare instead of writing.
    pub check: bool,
    /// Also fail while the owner still has to decide about a component.
    pub strict: bool,
}

/// Why the task failed. CI tells the two apart by the exit code.
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// A licence is missing, not allowed or not decided, or something cannot be read.
    Problem(String),
    /// Every licence is fine, but the file or a hand-written entry is out of date.
    Stale(String),
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Failure::Problem(message)
    }
}

/// A theme that names its source.
struct Theme {
    name: String,
    licence: String,
    repository: String,
    commit: String,
    text: String,
}

#[derive(Debug, Deserialize)]
struct Manifest {
    runtime: Runtime,
    #[serde(default)]
    model: Vec<Model>,
}

#[derive(Debug, Deserialize)]
struct Runtime {
    llama_cpp_commit: String,
}

#[derive(Debug, Deserialize)]
struct Model {
    id: String,
    role: String,
    file: String,
    url: String,
    licence: String,
    nc_trained: bool,
}

/// A crate or npm package with everything the output says about it.
struct Entry {
    package: Package,
    notice: Notice,
    /// The standard texts for `notice.standard`.
    standard: Vec<String>,
}

/// All that goes into the output.
struct Input {
    extra: Extra,
    /// The texts of `extra.component`, in its order.
    component_texts: Vec<Vec<String>>,
    themes: Vec<Theme>,
    entries: Vec<Entry>,
    manifest: Manifest,
}

/// Runs the task.
pub fn run(root: &Path, opts: &Options) -> Result<(), Failure> {
    let (input, outdated) = load(root)?;
    let (content, texts) = render(&input);
    let count = |kind| {
        input
            .entries
            .iter()
            .filter(|e| e.package.kind == kind)
            .count()
    };
    let bare = input.entries.iter().filter(|e| !e.standard.is_empty());
    println!(
        "licences: {} crates, {} npm packages, {} other components, {} themes, {} models; \
         {texts} texts, {} KB; {} packages without a licence text of their own",
        count(Kind::Crate),
        count(Kind::Npm),
        input.extra.component.len(),
        input.themes.len(),
        input.manifest.model.len(),
        content.len() / 1000,
        bare.count(),
    );

    let pending: Vec<&Component> = input
        .extra
        .component
        .iter()
        .filter(|c| !c.pending.is_empty())
        .collect();
    for component in &pending {
        eprintln!(
            "waits for the owner: {} ({}): {}",
            component.name, component.licence, component.pending
        );
    }
    for line in &outdated {
        eprintln!("out of date: {line}");
    }

    let path = root.join(OUTPUT);
    let present = fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    if !opts.check {
        if present != content {
            fs::write(&path, &content).map_err(|e| format!("{}: {e}", path.display()))?;
            println!("wrote {OUTPUT}");
        }
        return Ok(());
    }
    if opts.strict && !pending.is_empty() {
        return Err(Failure::Problem(format!(
            "{} components wait for the owner's decision (`pending` in {})",
            pending.len(),
            extra::FILE
        )));
    }
    if let Some(place) = first_difference(&present, &content) {
        return Err(Failure::Stale(format!(
            "{OUTPUT} is out of date; run `cargo xtask licenses`. {place}"
        )));
    }
    if !outdated.is_empty() {
        return Err(Failure::Stale(format!(
            "{} is out of date, see above",
            extra::FILE
        )));
    }
    println!("{OUTPUT} is up to date");
    Ok(())
}

/// Where two texts part, for the message; `None` when they are the same.
fn first_difference(present: &str, wanted: &str) -> Option<String> {
    if present == wanted {
        return None;
    }
    let short = |line: Option<&str>| match line {
        Some(line) => format!("{:?}", line.chars().take(100).collect::<String>()),
        None => "the end".to_owned(),
    };
    let (mut have, mut want) = (present.lines(), wanted.lines());
    let mut number = 1;
    loop {
        let (a, b) = (have.next(), want.next());
        if a != b || a.is_none() {
            return Some(format!(
                "First difference in line {number}: there is {}, it should be {}",
                short(a),
                short(b)
            ));
        }
        number += 1;
    }
}

/// Reads everything and checks every licence. The second value lists the hand-written entries
/// that were made for another version.
fn load(root: &Path) -> Result<(Input, Vec<String>), Failure> {
    let read = |path: &str| {
        fs::read_to_string(root.join(path)).map_err(|e| format!("cannot read {path}: {e}"))
    };
    let policy = Policy::parse(&read("deny.toml")?)?;
    let extra = extra::load(root)?;
    let themes = themes(root)?;
    let manifest: Manifest = toml::from_str(&read("models/manifest.toml")?)
        .map_err(|e| format!("models/manifest.toml: {e}"))?;

    let mut shipped = packages::crates(root)?;
    let (npm, unused) = packages::npm(root)?;
    shipped.extend(npm);

    let mut problems = check_components(&extra, &themes, &manifest, &policy);
    problems.extend(packages::forbidden_features(&extra.package, &shipped));
    problems.extend(extra::unlisted_fonts(root, &extra)?);

    let mut entries = Vec::new();
    for package in shipped {
        let own = extra.package.iter().find(|e| e.name == package.key());
        let skip = own.map(|e| e.skip.as_slice()).unwrap_or_default();
        let files = texts::collect(&package.dir, skip)?;
        let added = match own {
            Some(entry) => extra::read_texts(root, &entry.name, &entry.texts)?,
            None => Vec::new(),
        };
        let resolved = packages::notice(&package, &policy, &files, added).and_then(|notice| {
            let standard = notice
                .standard
                .iter()
                .map(|l| packages::standard_text(root, l))
                .collect::<Result<_, _>>()?;
            Ok((notice, standard))
        });
        match resolved {
            Ok((notice, standard)) => entries.push(Entry {
                package,
                notice,
                standard,
            }),
            Err(problem) => problems.push(problem),
        }
    }
    if !problems.is_empty() {
        return Err(Failure::Problem(problems.join("\n  ")));
    }

    let mut in_use: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for entry in &entries {
        let versions = in_use.entry(entry.package.key()).or_default();
        versions.push(entry.package.version.clone());
    }
    let tauri = packages::dev_dependency(&read("package.json")?, TAURI_CLI)?;
    in_use.insert(format!("npm {TAURI_CLI}"), vec![tauri]);
    in_use.insert(
        "rust".into(),
        vec![toolchain(&read("rust-toolchain.toml")?)?],
    );
    in_use.insert(
        "llama.cpp".into(),
        vec![manifest.runtime.llama_cpp_commit.clone()],
    );
    let mut outdated = extra::outdated(&extra, &in_use);
    outdated.extend(unused);
    let component_texts = extra
        .component
        .iter()
        .map(|c| extra::read_texts(root, &c.name, &c.texts))
        .collect::<Result<_, _>>()?;
    Ok((
        Input {
            extra,
            component_texts,
            themes,
            entries,
            manifest,
        },
        outdated,
    ))
}

/// The hand-written components, themes and models whose licence nobody allowed: not on the list
/// of deny.toml, not `approved` and not `pending`.
fn check_components(
    extra: &Extra,
    themes: &[Theme],
    manifest: &Manifest,
    policy: &Policy,
) -> Vec<String> {
    let components = extra.component.iter().chain(&extra.download);
    components
        .filter(|c| c.approved.is_empty() && c.pending.is_empty())
        .map(|c| (&c.name, &c.licence))
        .chain(themes.iter().map(|t| (&t.name, &t.licence)))
        .chain(manifest.model.iter().map(|m| (&m.id, &m.licence)))
        .filter(|(_, licence)| !policy.allows(licence))
        .map(|(name, licence)| {
            format!(
                "{name} is under {licence:?}, which is not allowed. Only the owner decides about \
                 licences (CLAUDE.md section 6)"
            )
        })
        .collect()
}

/// The themes with a source other than this repository, by folder name.
fn themes(root: &Path) -> Result<Vec<Theme>, String> {
    #[derive(Deserialize)]
    struct Palette {
        source: Source,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "kebab-case")]
    struct Source {
        name: String,
        licence: String,
        licence_file: String,
        repository: String,
        #[serde(default)]
        commit: String,
    }
    let folder = root.join("themes");
    let mut dirs: Vec<_> = fs::read_dir(&folder)
        .map_err(|e| format!("cannot read {}: {e}", folder.display()))?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.join("palette.toml").is_file())
        .collect();
    dirs.sort();
    let mut themes = Vec::new();
    for dir in dirs {
        let path = dir.join("palette.toml");
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let palette: Palette =
            toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let source = palette.source;
        // Our own theme points at the LICENSE of the repository.
        if source.licence_file.contains('/') {
            continue;
        }
        themes.push(Theme {
            text: texts::read(&dir.join(&source.licence_file))?,
            name: source.name,
            licence: source.licence,
            repository: source.repository,
            commit: source.commit,
        });
    }
    Ok(themes)
}

/// The channel of rust-toolchain.toml.
fn toolchain(text: &str) -> Result<String, String> {
    #[derive(Deserialize)]
    struct File {
        toolchain: Toolchain,
    }
    #[derive(Deserialize)]
    struct Toolchain {
        channel: String,
    }
    let file: File = toml::from_str(text).map_err(|e| format!("rust-toolchain.toml: {e}"))?;
    Ok(file.toolchain.channel)
}

/// The Markdown, and how many texts are in it.
fn render(input: &Input) -> (String, usize) {
    let mut texts = Texts::default();
    let mut out = String::from(
        "# Third-party notices\n\n\
         Paigares is released under the MIT licence (see `LICENSE`). This file names the work of \
         others in the apps, the web UI and the server image, with every licence text and \
         copyright line. Each text appears once, at the end, with the components it is for.\n\n\
         `cargo xtask licenses` generates it from the Rust dependency graph, `licenses/npm.json`, \
         `licenses/extra.toml`, `themes/` and `models/manifest.toml`. Do not edit it by hand.\n",
    );

    out.push_str("\n## Ported code, fonts and embedded data\n");
    for (component, own) in input.extra.component.iter().zip(&input.component_texts) {
        let numbers: Vec<usize> = own.iter().map(|t| texts.add(t, &component.name)).collect();
        push_component(&mut out, component, &numbers);
    }

    out.push_str(
        "\n## Colour themes\n\n\
         The palettes in `themes/` are copied unchanged from these projects.\n\n\
         | Theme | Licence | Source | Texts |\n| --- | --- | --- | --- |\n",
    );
    for theme in &input.themes {
        let number = texts.add(&theme.text, &format!("the theme {}", theme.name));
        let _ = writeln!(
            out,
            "| {} | {} | {}, commit {} | {} |",
            cell(&theme.name),
            cell(&theme.licence),
            theme.repository,
            theme.commit,
            links(&[number])
        );
    }

    let mut entries: Vec<&Entry> = input.entries.iter().collect();
    entries.sort_by_key(|e| (e.package.kind, &e.package.name, &e.package.version));
    let (crates, npm): (Vec<&Entry>, Vec<&Entry>) = entries
        .into_iter()
        .partition(|e| e.package.kind == Kind::Crate);

    out.push_str(
        "\n## Rust crates\n\n\
         Every crate in the app (Linux, Windows, macOS, Android), its WebAssembly module or the \
         server, on at least one platform. All are used unmodified, except where a remark below the \
         table says otherwise; the link leads to the source of exactly this version, also for the \
         crates under MPL-2.0. Where a licence gives a \
         choice, \"Used under\" names the one we take. \"Standard text\" means that the crate \
         comes without a licence text: the standard text of its licence stands in, and the \
         authors are those its manifest names.\n\n\
         | Crate | Licence | Used under | Repository | Texts |\n\
         | --- | --- | --- | --- | --- |\n",
    );
    for entry in &crates {
        push_entry(&mut out, entry, &mut texts);
    }
    push_notes(&mut out, &input.extra, &crates);

    out.push_str(
        "\n## npm packages\n\n\
         Every npm package with code, fonts or icons in the built UI, unmodified apart from the \
         bundling.\n\n\
         | Package | Licence | Used under | Repository | Texts | What for |\n\
         | --- | --- | --- | --- | --- | --- |\n",
    );
    for entry in &npm {
        push_entry(&mut out, entry, &mut texts);
    }
    push_notes(&mut out, &input.extra, &npm);

    push_downloads(&mut out, input);

    out.push_str("\n## Used only in tests, never shipped\n");
    for component in &input.extra.test_only {
        push_component(&mut out, component, &[]);
    }
    for section in &input.extra.section {
        let _ = write!(out, "\n## {}\n\n{}\n", section.title, section.text.trim());
    }

    out.push_str("\n## Licence texts\n");
    for (number, entry) in texts.iter() {
        let fence = "`".repeat(longest_backticks(&entry.text).max(2) + 1);
        let _ = write!(
            out,
            "\n### Text {number}\n\nFor {}\n\n{fence}text\n{}\n{fence}\n",
            entry.used_by.join(", "),
            entry.text
        );
    }
    let count = texts.len();
    (out, count)
}

fn push_component(out: &mut String, component: &Component, numbers: &[usize]) {
    let _ = write!(out, "\n### {}\n\n", component.name);
    let about = component.about.trim();
    if !about.is_empty() {
        let _ = write!(out, "{about}\n\n");
    }
    let mut line = |what: &str, value: &str| {
        if !value.is_empty() {
            let _ = writeln!(out, "- {what}: {value}");
        }
    };
    line("Licence", &component.licence);
    line("Approved by the owner", &component.approved);
    line("Ported from", &component.ported_from);
    line("Goes to", &component.goes_to);
    line("Source", &component.source);
    line("Texts", &links(numbers));
}

fn push_entry(out: &mut String, entry: &Entry, texts: &mut Texts) {
    let Entry {
        package, notice, ..
    } = entry;
    let label = format!("`{}` {}", package.name, package.version);
    let mut numbers: Vec<usize> = Vec::new();
    for text in &notice.texts {
        let number = texts.add(text, &label);
        if !numbers.contains(&number) {
            numbers.push(number);
        }
    }
    let mut cells = vec![links(&numbers)];
    for text in &entry.standard {
        let authors = if package.authors.is_empty() {
            "its manifest names no authors".to_owned()
        } else {
            format!("authors: {}", package.authors.join(", "))
        };
        let number = texts.add(text, &format!("{label} (standard text; {authors})"));
        cells.push(format!("{} (standard text)", links(&[number])));
    }
    cells.retain(|c| !c.is_empty());
    let page = match package.kind {
        Kind::Crate => format!(
            "https://crates.io/crates/{}/{}",
            package.name, package.version
        ),
        Kind::Npm => format!(
            "https://www.npmjs.com/package/{}/v/{}",
            package.name, package.version
        ),
    };
    let _ = write!(
        out,
        "| [`{}` {}]({page}) | {} | {} | {} | {} |",
        package.name,
        package.version,
        cell(&notice.licence),
        cell(&notice.taken.join(" AND ")),
        cell(&package.repository),
        cells.join(", ")
    );
    if package.kind == Kind::Npm {
        let _ = write!(out, " {} |", cell(&package.purpose));
    }
    out.push('\n');
}

/// The remarks of `licenses/extra.toml` on single packages, below their table.
fn push_notes(out: &mut String, extra: &Extra, entries: &[&Entry]) {
    let mut first = true;
    for entry in entries {
        let key = entry.package.key();
        let note = extra.package.iter().find(|e| e.name == key);
        if let Some(note) = note.map(|e| e.note.trim()).filter(|n| !n.is_empty()) {
            if first {
                out.push('\n');
                first = false;
            }
            let package = &entry.package;
            let _ = writeln!(out, "- `{}` {}: {note}", package.name, package.version);
        }
    }
}

fn push_downloads(out: &mut String, input: &Input) {
    out.push_str(
        "\n## Downloaded, not shipped\n\n\
         No package contains these. The app or the server downloads them when you turn on \
         handwriting recognition.\n",
    );
    for component in &input.extra.download {
        push_component(out, component, &[]);
    }
    out.push_str(
        "\n### Models\n\n\
         The files of `models/manifest.toml`, each from the revision its address names. A model \
         whose training data includes non-commercial material is marked; it is never bundled and \
         never mirrored, only downloaded after a licence notice.\n\n\
         | Model | Role | Licence | Source | Non-commercial training data |\n\
         | --- | --- | --- | --- | --- |\n",
    );
    for model in &input.manifest.model {
        let _ = writeln!(
            out,
            "| `{}` | {} | {} | [{}]({}) | {} |",
            cell(&model.id),
            cell(&model.role),
            cell(&model.licence),
            cell(&model.file),
            model.url,
            if model.nc_trained { "yes" } else { "no" }
        );
    }
}

/// Links to the headings "Text 1", "Text 2" and so on.
fn links(numbers: &[usize]) -> String {
    numbers
        .iter()
        .map(|n| format!("[{n}](#text-{n})"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A value for a table cell.
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

/// The longest run of backticks, so a fence can be longer.
fn longest_backticks(text: &str) -> usize {
    text.split(|c| c != '`').map(str::len).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::BTreeSet;
    use std::path::PathBuf;

    fn entry(kind: Kind, name: &str, texts: &[&str], standard: &[&str]) -> Entry {
        let owned = |list: &[&str]| list.iter().map(ToString::to_string).collect::<Vec<_>>();
        Entry {
            package: Package {
                kind,
                name: name.into(),
                version: "1.0.0".into(),
                licence: "MIT OR Apache-2.0".into(),
                repository: format!("https://example.org/{name}"),
                authors: owned(&["A | B"]),
                features: BTreeSet::new(),
                purpose: "a purpose".into(),
                dir: PathBuf::from("/home/somebody/registry").join(name),
            },
            notice: Notice {
                licence: "MIT OR Apache-2.0".into(),
                taken: owned(&["MIT"]),
                texts: owned(texts),
                standard: owned(standard),
            },
            standard: owned(standard),
        }
    }

    fn input(entries: Vec<Entry>) -> Input {
        let extra = extra::parse(
            "[[component]]\nname = \"Ported\"\nlicence = \"MIT\"\nabout = \"What it is.\"\n\
             texts = [\"x\"]\npending = \"why\"\n\
             [[test-only]]\nname = \"A test font\"\nlicence = \"MIT\"\n\
             [[download]]\nname = \"runtime\"\nlicence = \"MIT\"\n\
             [[package]]\nname = \"crate beta\"\nwhy = \"y\"\nnote = \"a remark.\"\n\
             [[section]]\ntitle = \"The rest\"\ntext = \"- a line\"\n",
        )
        .unwrap();
        Input {
            extra,
            component_texts: vec![vec!["Shared text".into()]],
            themes: vec![Theme {
                name: "Nord".into(),
                licence: "MIT".into(),
                repository: "https://example.org/nord".into(),
                commit: "abc".into(),
                text: "Theme text".into(),
            }],
            entries,
            manifest: toml::from_str(
                "[runtime]\nllama_cpp_commit = \"c\"\n[[model]]\nid = \"m\"\nrole = \"reader\"\n\
                 file = \"m.gguf\"\nurl = \"https://example.org/m\"\nlicence = \"Apache-2.0\"\n\
                 nc_trained = true\n",
            )
            .unwrap(),
        }
    }

    fn entries() -> Vec<Entry> {
        vec![
            entry(
                Kind::Crate,
                "alpha",
                &["Shared text", "```\ncode\n```"],
                &[],
            ),
            entry(Kind::Crate, "beta", &["Shared\ntext"], &["Standard"]),
            entry(Kind::Npm, "@scope/gamma", &["Shared text"], &[]),
        ]
    }

    #[test]
    fn the_output_does_not_depend_on_the_order_or_the_run() {
        let (first, _) = render(&input(entries()));
        let (again, _) = render(&input(entries()));
        assert_eq!(first, again);
        let mut turned = entries();
        turned.reverse();
        assert_eq!(render(&input(turned)).0, first);
        assert!(!first.contains("somebody"), "no path of this machine");
    }

    #[test]
    fn a_shared_text_appears_once_with_everything_it_is_for() {
        let (out, count) = render(&input(entries()));
        assert_eq!(count, 4, "shared, theme, code, standard");
        assert_eq!(out.matches("Shared text").count(), 1);
        assert!(out.contains("For Ported, `alpha` 1.0.0, `beta` 1.0.0, `@scope/gamma` 1.0.0\n"));
        for number in 1..=count {
            assert!(out.contains(&format!("\n### Text {number}\n")));
        }
    }

    #[test]
    fn every_kind_of_component_is_in_the_output() {
        let (out, _) = render(&input(entries()));
        for part in [
            "### Ported\n\nWhat it is.\n\n- Licence: MIT\n",
            "| Nord | MIT | https://example.org/nord, commit abc |",
            "| [`alpha` 1.0.0](https://crates.io/crates/alpha/1.0.0) | MIT OR Apache-2.0 | MIT |",
            "[4](#text-4) (standard text) |",
            "(standard text; authors: A | B)",
            "- `beta` 1.0.0: a remark.\n",
            "(https://www.npmjs.com/package/@scope/gamma/v/1.0.0)",
            "| a purpose |",
            "### runtime\n",
            "| `m` | reader | Apache-2.0 | [m.gguf](https://example.org/m) | yes |",
            "### A test font\n",
            "## The rest\n\n- a line\n",
        ] {
            assert!(out.contains(part), "{part:?} is missing in\n{out}");
        }
        assert!(
            !out.contains("why"),
            "open decisions are for the tool, not for the reader"
        );
    }

    #[test]
    fn a_text_with_a_code_fence_stays_inside_its_own() {
        let (out, _) = render(&input(entries()));
        assert!(out.contains("````text\n```\ncode\n```\n````\n"), "{out}");
    }

    #[test]
    fn a_component_without_a_permitted_licence_needs_a_decision() {
        let policy = Policy::parse("[licenses]\nallow = [\"MIT\", \"Apache-2.0\"]\n").unwrap();
        let mut input = input(vec![]);
        let check = |i: &Input| check_components(&i.extra, &i.themes, &i.manifest, &policy);
        assert!(check(&input).is_empty());

        input.extra.component[0].licence = "GPL-3.0-only".into();
        assert!(check(&input).is_empty(), "it is pending");
        input.extra.component[0].pending.clear();
        assert_eq!(check(&input).len(), 1);
        input.extra.component[0].approved = "on 13.12.2026".into();
        assert!(check(&input).is_empty());

        input.manifest.model[0].licence = "Research only".into();
        input.themes[0].licence = "CC-BY-NC-4.0".into();
        let problems = check(&input);
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems[0].contains("Nord"), "{problems:?}");
    }

    #[test]
    fn the_first_difference_is_named() {
        assert_eq!(first_difference("a\nb\n", "a\nb\n"), None);
        let changed = first_difference("a\nb\n", "a\nc\n").unwrap();
        assert!(
            changed.contains("line 2") && changed.contains("\"c\""),
            "{changed}"
        );
        assert!(first_difference("", "a\n").unwrap().contains("the end"));
        assert!(first_difference("a", "a\n").is_some());
    }
}
