//! The crates and npm packages that end up in what we ship, and which licence and texts each
//! brings along.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;
use serde_json::Value;

use super::extra;
use super::spdx;
use super::texts::{self, LicenceFile};

/// The hand-written list of the npm packages in the built UI.
pub const NPM_FILE: &str = "licenses/npm.json";

/// The standard texts, one file per SPDX id.
const STANDARD: &str = "licenses/standard";

/// Every program we ship: package, features and targets. The app's WebAssembly module is a build
/// of its own, because the crates of the app do not contain it.
const BUILDS: [(&str, &[&str], &[&str]); 3] = [
    (
        "paigares-app",
        &["tauri/custom-protocol"],
        &[
            "x86_64-unknown-linux-gnu",
            "x86_64-pc-windows-msvc",
            "x86_64-apple-darwin",
            "aarch64-apple-darwin",
            "aarch64-linux-android",
            "armv7-linux-androideabi",
            "x86_64-linux-android",
        ],
    ),
    (
        "paigares-server",
        &[],
        &["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"],
    ),
    ("paigares-ink-wasm", &[], &["wasm32-unknown-unknown"]),
];

/// Where a package comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// crates.io.
    Crate,
    /// npm.
    Npm,
}

impl Kind {
    /// The word `licenses/extra.toml` uses.
    pub fn word(self) -> &'static str {
        match self {
            Kind::Crate => "crate",
            Kind::Npm => "npm",
        }
    }
}

/// One version of a crate or npm package that ships.
#[derive(Debug, Clone)]
pub struct Package {
    /// Where it comes from.
    pub kind: Kind,
    /// Its name.
    pub name: String,
    /// Its version.
    pub version: String,
    /// The licence field of its manifest; empty when there is none.
    pub licence: String,
    /// The repository its manifest names.
    pub repository: String,
    /// The authors its manifest names, without their mail addresses.
    pub authors: Vec<String>,
    /// The features that are on (crates only).
    pub features: BTreeSet<String>,
    /// What the UI uses it for, from [`NPM_FILE`] (npm only).
    pub purpose: String,
    /// The folder with its source.
    pub dir: PathBuf,
}

impl Package {
    /// "crate serde" or "npm katex".
    pub fn key(&self) -> String {
        format!("{} {}", self.kind.word(), self.name)
    }

    /// Name and version, as the output writes it.
    pub fn label(&self) -> String {
        format!("{} {}", self.name, self.version)
    }
}

/// The part of deny.toml that says which licences we accept.
#[derive(Debug, Default)]
pub struct Policy {
    allow: Vec<String>,
    exceptions: BTreeMap<String, Vec<String>>,
    clarified: BTreeMap<String, String>,
}

impl Policy {
    /// Reads deny.toml.
    pub fn parse(text: &str) -> Result<Policy, String> {
        #[derive(Deserialize)]
        struct Deny {
            licenses: Licenses,
        }
        #[derive(Deserialize)]
        struct Licenses {
            allow: Vec<String>,
            #[serde(default)]
            exceptions: Vec<Exception>,
            #[serde(default)]
            clarify: Vec<Clarify>,
        }
        #[derive(Deserialize)]
        struct Exception {
            allow: Vec<String>,
            #[serde(rename = "crate")]
            name: String,
        }
        #[derive(Deserialize)]
        struct Clarify {
            #[serde(rename = "crate")]
            name: String,
            expression: String,
        }
        let deny: Deny = toml::from_str(text).map_err(|e| format!("deny.toml: {e}"))?;
        let mut policy = Policy {
            allow: deny.licenses.allow,
            ..Policy::default()
        };
        for exception in deny.licenses.exceptions {
            let list = policy.exceptions.entry(exception.name).or_default();
            list.extend(exception.allow);
        }
        for clarify in deny.licenses.clarify {
            policy.clarified.insert(clarify.name, clarify.expression);
        }
        Ok(policy)
    }

    /// The licences a crate or npm package may have: the list, then its named exceptions. The
    /// exceptions are for crates only.
    pub fn allowed(&self, package: &Package) -> Vec<String> {
        let mut allowed = self.allow.clone();
        if package.kind == Kind::Crate {
            allowed.extend(
                self.exceptions
                    .get(&package.name)
                    .into_iter()
                    .flatten()
                    .cloned(),
            );
        }
        allowed
    }

    /// Whether a licence is on the list for everything.
    pub fn allows(&self, licence: &str) -> bool {
        spdx::options(licence)
            .is_ok_and(|options| spdx::choose(&options, &self.allow, |_| true).is_some())
    }

    fn expression<'a>(&'a self, package: &'a Package) -> &'a str {
        match self.clarified.get(&package.name) {
            Some(expression) if package.kind == Kind::Crate => expression,
            _ => &package.licence,
        }
    }
}

/// What a package brings along.
#[derive(Debug, PartialEq, Eq)]
pub struct Notice {
    /// The licence expression.
    pub licence: String,
    /// The licences we take from it.
    pub taken: Vec<String>,
    /// The texts from the package, or named for it in `licenses/extra.toml`.
    pub texts: Vec<String>,
    /// Taken licences for which the package has no text: the standard text stands in.
    pub standard: Vec<String>,
}

/// Chooses the licence and collects the texts of one package. `files` are the licence files of
/// its source, `added` those of its entry in `licenses/extra.toml`.
pub fn notice(
    package: &Package,
    policy: &Policy,
    files: &[LicenceFile],
    added: Vec<String>,
) -> Result<Notice, String> {
    let expression = policy.expression(package);
    if expression.is_empty() {
        return Err(format!("{} names no licence", package.label()));
    }
    let options = spdx::options(expression).map_err(|e| format!("{}: {e}", package.label()))?;
    let ids: Vec<BTreeSet<&str>> = files.iter().map(|f| texts::identify(&f.text)).collect();
    let mut shipped: BTreeSet<&str> = added.iter().flat_map(|t| texts::identify(t)).collect();
    shipped.extend(
        files
            .iter()
            .zip(&ids)
            .filter(|(file, _)| file.is_top())
            .flat_map(|(_, ids)| ids),
    );
    let has = |licence: &str| shipped.contains(licence.strip_suffix('+').unwrap_or(licence));
    let taken = spdx::choose(&options, &policy.allowed(package), has).ok_or_else(|| {
        format!(
            "{} is under {expression}, which is not allowed. Only the owner decides about \
             licences (deny.toml, CLAUDE.md section 6)",
            package.label()
        )
    })?;
    // An alternative we do not take: a file at the top that holds nothing but such licences.
    let offered: BTreeSet<&str> = options.iter().flatten().map(String::as_str).collect();
    let declined = |id: &&str| offered.contains(id) && !spdx::listed(&taken, id);
    let mut texts: Vec<String> = files
        .iter()
        .zip(&ids)
        .filter(|(file, ids)| {
            !file.text.is_empty()
                && !(file.is_top() && !ids.is_empty() && ids.iter().all(&declined))
        })
        .map(|(file, _)| file.text.clone())
        .collect();
    texts.extend(added);
    let standard = taken.iter().filter(|l| !has(l)).cloned().collect();
    Ok(Notice {
        licence: expression.to_owned(),
        taken,
        texts,
        standard,
    })
}

/// The standard text of a licence. The exception of `X WITH E` is part of the file of that name.
pub fn standard_text(root: &Path, licence: &str) -> Result<String, String> {
    let id = licence.strip_suffix('+').unwrap_or(licence);
    let path = root.join(STANDARD).join(format!("{id}.txt"));
    if !path.is_file() {
        return Err(format!(
            "{STANDARD}/{id}.txt is missing: a package without a licence text needs it"
        ));
    }
    texts::read(&path)
}

/// A feature that must stay off (`without-features` in `licenses/extra.toml`), but is on.
pub fn forbidden_features(entries: &[extra::Package], packages: &[Package]) -> Vec<String> {
    let mut out = Vec::new();
    for entry in entries {
        for package in packages.iter().filter(|p| p.key() == entry.name) {
            let on = |f: &&String| package.features.contains(*f);
            if let Some(feature) = entry.without_features.iter().find(on) {
                out.push(format!(
                    "{} has its feature {feature:?} on: {}",
                    package.label(),
                    entry.why
                ));
            }
        }
    }
    out
}

/// Every external crate in one of our programs, sorted by name and version.
pub fn crates(root: &Path) -> Result<Vec<Package>, String> {
    let mut features: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for (package, on, targets) in BUILDS {
        for target in targets {
            let mut args = vec![
                "tree",
                "--locked",
                "--package",
                package,
                "--target",
                target,
                // Without build and development dependencies, and without procedural macros:
                // their code runs in the compiler and is not in the program.
                "--edges",
                "normal,no-proc-macro",
                "--prefix",
                "none",
                "--format",
                "{p}\t{f}",
            ];
            let on = on.join(",");
            if !on.is_empty() {
                args.extend(["--features", &on]);
            }
            for (name, version, on) in tree(&cargo(root, &args)?)? {
                features.entry((name, version)).or_default().extend(on);
            }
        }
    }
    let metadata = cargo(root, &["metadata", "--locked", "--format-version", "1"])?;
    metadata_packages(&metadata, &features)
}

fn cargo(root: &Path, args: &[&str]) -> Result<String, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let out = Command::new(cargo)
        .current_dir(root)
        .args(args)
        .output()
        .map_err(|e| format!("cannot run cargo: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "cargo {} failed:\n{}",
            args[0],
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    String::from_utf8(out.stdout).map_err(|e| format!("cargo {}: {e}", args[0]))
}

/// Name, version and features of every line of `cargo tree --prefix none --format "{p}\t{f}"`.
fn tree(output: &str) -> Result<Vec<(String, String, Vec<String>)>, String> {
    output
        .lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            let (package, features) = line.split_once('\t').unwrap_or((line, ""));
            let mut words = package.split(' ');
            let (Some(name), Some(version)) = (words.next(), words.next()) else {
                return Err(format!("cargo tree: cannot read the line {line:?}"));
            };
            let version = version
                .strip_prefix('v')
                .ok_or_else(|| format!("cargo tree: no version in the line {line:?}"))?;
            // A crate that was already printed ends in " (*)".
            let features = features.strip_suffix("(*)").unwrap_or(features).trim();
            let features = features.split(',').filter(|f| !f.is_empty());
            Ok((
                name.to_owned(),
                version.to_owned(),
                features.map(str::to_owned).collect(),
            ))
        })
        .collect()
}

/// The packages of `cargo metadata` that are in `used` and not our own. A copy of a published
/// crate in this repository (`[patch.crates-io]`) is no member of the workspace, so it counts.
fn metadata_packages(
    json: &str,
    used: &BTreeMap<(String, String), BTreeSet<String>>,
) -> Result<Vec<Package>, String> {
    #[derive(Deserialize)]
    struct Metadata {
        packages: Vec<Listed>,
        /// The ids of our own crates.
        workspace_members: BTreeSet<String>,
    }
    #[derive(Deserialize)]
    struct Listed {
        id: String,
        name: String,
        version: String,
        license: Option<String>,
        #[serde(default)]
        authors: Vec<String>,
        repository: Option<String>,
        manifest_path: PathBuf,
    }
    let metadata: Metadata =
        serde_json::from_str(json).map_err(|e| format!("cargo metadata: {e}"))?;
    let mut packages: Vec<Package> = metadata
        .packages
        .into_iter()
        .filter(|p| !metadata.workspace_members.contains(&p.id))
        .filter_map(|p| {
            let features = used.get(&(p.name.clone(), p.version.clone()))?;
            Some(Package {
                kind: Kind::Crate,
                licence: p.license.unwrap_or_default(),
                repository: p.repository.unwrap_or_default(),
                authors: p.authors.iter().map(|a| author(a)).collect(),
                features: features.clone(),
                purpose: String::new(),
                dir: p
                    .manifest_path
                    .parent()
                    .map(Path::to_owned)
                    .unwrap_or_default(),
                name: p.name,
                version: p.version,
            })
        })
        .collect();
    packages.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    Ok(packages)
}

/// An author without the mail address in angle brackets.
fn author(text: &str) -> String {
    text.split('<').next().unwrap_or(text).trim().to_owned()
}

/// The npm packages of [`NPM_FILE`], sorted by name and version; and what is on the list although nothing in the workspace needs it any more.
pub fn npm(root: &Path) -> Result<(Vec<Package>, Vec<String>), String> {
    let read = |path: &Path| -> Result<String, String> {
        fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
    };
    let bundled = bundled(&read(&root.join(NPM_FILE))?)?;
    if !root.join("node_modules").is_dir() {
        return Err("node_modules is missing: run `pnpm install` first".into());
    }
    let mut workspace: Vec<PathBuf> = fs::read_dir(root.join("packages"))
        .map_err(|e| format!("cannot read packages/: {e}"))?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.join("package.json").is_file())
        .collect();
    workspace.sort();

    // The packages a workspace package names, then what the listed ones need themselves.
    let mut found: BTreeMap<(String, String), Package> = BTreeMap::new();
    let mut open: Vec<(PathBuf, bool)> = workspace.into_iter().map(|p| (p, true)).collect();
    while let Some((dir, own)) = open.pop() {
        let manifest = read(&dir.join("package.json"))?;
        let manifest: Value = serde_json::from_str(&manifest)
            .map_err(|e| format!("{}/package.json: {e}", dir.display()))?;
        for name in needs(&manifest, own) {
            if !bundled.contains_key(&name) {
                continue;
            }
            let Some(target) = installed(&dir, &name) else {
                return Err(format!("{name} is not installed: run `pnpm install` first"));
            };
            let package = npm_package(&target)?;
            let key = (package.name.clone(), package.version.clone());
            found.entry(key).or_insert_with(|| {
                open.push((target, false));
                package
            });
        }
    }

    let lock = read(&root.join("pnpm-lock.yaml"))?;
    for (name, version) in found.keys() {
        if !locked(&lock, name, version) {
            return Err(format!(
                "{name} {version} is installed, but not in pnpm-lock.yaml: run `pnpm install`"
            ));
        }
    }
    let unused = bundled
        .keys()
        .filter(|name| !found.keys().any(|(n, _)| n == *name))
        .map(|name| format!("no package of the workspace uses {name}: remove it from {NPM_FILE}"))
        .collect();
    let mut packages: Vec<Package> = found.into_values().collect();
    for package in &mut packages {
        package.purpose.clone_from(&bundled[&package.name]);
    }
    Ok((packages, unused))
}

/// The names and purposes in [`NPM_FILE`].
fn bundled(json: &str) -> Result<BTreeMap<String, String>, String> {
    #[derive(Deserialize)]
    struct File {
        bundled: BTreeMap<String, String>,
    }
    let file: File = serde_json::from_str(json).map_err(|e| format!("{NPM_FILE}: {e}"))?;
    Ok(file.bundled)
}

/// The version of a development dependency in the package.json of the workspace.
pub fn dev_dependency(json: &str, name: &str) -> Result<String, String> {
    let manifest: Value = serde_json::from_str(json).map_err(|e| format!("package.json: {e}"))?;
    let version = manifest.get("devDependencies").and_then(|d| d.get(name));
    let version = version.and_then(Value::as_str);
    Ok(version
        .ok_or_else(|| format!("package.json has no development dependency {name}"))?
        .to_owned())
}

/// The names in `dependencies`, and for a package of this repository in `devDependencies` too:
/// the build inlines some of those (Lucide).
fn needs(manifest: &Value, own: bool) -> BTreeSet<String> {
    let mut fields = vec!["dependencies"];
    if own {
        fields.push("devDependencies");
    }
    fields
        .iter()
        .filter_map(|field| manifest.get(field)?.as_object())
        .flat_map(|list| list.keys().cloned())
        .collect()
}

/// The folder Node would load `name` from, for a package in `dir`.
fn installed(dir: &Path, name: &str) -> Option<PathBuf> {
    dir.ancestors()
        .filter(|a| a.file_name().is_none_or(|n| n != "node_modules"))
        .map(|a| a.join("node_modules").join(name))
        .find(|p| p.join("package.json").is_file())?
        .canonicalize()
        .ok()
}

fn npm_package(dir: &Path) -> Result<Package, String> {
    let path = dir.join("package.json");
    let text =
        fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let json: Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = |value: Option<&Value>| value.and_then(Value::as_str).unwrap_or("").to_owned();
    let person = |value: &Value| {
        let name = value.as_str().or_else(|| value.get("name")?.as_str())?;
        Some(author(name))
    };
    let repository = json.get("repository").map_or(String::new(), |r| {
        let url = text(if r.is_string() { Some(r) } else { r.get("url") });
        repository_page(&url)
    });
    Ok(Package {
        kind: Kind::Npm,
        name: text(json.get("name")),
        version: text(json.get("version")),
        licence: text(json.get("license")),
        repository,
        authors: json.get("author").and_then(person).into_iter().collect(),
        features: BTreeSet::new(),
        purpose: String::new(),
        dir: dir.to_owned(),
    })
}

/// The web page of a `repository` field: `git+https://github.com/a/b.git`, `github:a/b`, `a/b`.
fn repository_page(field: &str) -> String {
    let url = field.strip_prefix("git+").unwrap_or(field);
    let url = url.strip_suffix(".git").unwrap_or(url);
    if let Some(rest) = url
        .strip_prefix("git://")
        .or_else(|| url.strip_prefix("ssh://git@"))
    {
        return format!("https://{rest}");
    }
    let short = url.strip_prefix("github:").unwrap_or(url);
    if !short.contains(':') && short.split('/').count() == 2 {
        return format!("https://github.com/{short}");
    }
    url.to_owned()
}

/// Whether pnpm-lock.yaml has this version among its packages.
fn locked(lock: &str, name: &str, version: &str) -> bool {
    let plain = format!("  {name}@{version}:");
    let quoted = format!("  '{name}@{version}':");
    lock.lines().any(|line| line == plain || line == quoted)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIT: &str = "MIT License\n\nCopyright (c) A\n\nPermission is hereby granted, free of \
        charge, to any person obtaining a copy of this software ... The above copyright notice \
        and this permission notice shall be included";
    const APACHE: &str = "Apache License\nVersion 2.0, January 2004\n\n4. Redistribution. You may";
    const ZLIB: &str = "Altered source versions must be plainly marked as such";

    fn package(licence: &str) -> Package {
        Package {
            kind: Kind::Crate,
            name: "demo".into(),
            version: "1.2.3".into(),
            licence: licence.into(),
            repository: String::new(),
            authors: vec![],
            features: BTreeSet::new(),
            purpose: String::new(),
            dir: PathBuf::new(),
        }
    }

    fn file(path: &str, text: &str) -> LicenceFile {
        LicenceFile {
            path: path.into(),
            text: text.into(),
        }
    }

    fn policy() -> Policy {
        Policy::parse(
            "[licenses]\nallow = [\"MIT\", \"Apache-2.0\"]\n\
             exceptions = [{ allow = [\"MPL-2.0\"], crate = \"option-ext\" }]\n\
             [[licenses.clarify]]\ncrate = \"sqlite\"\nexpression = \"MIT AND blessing\"\n",
        )
        .unwrap()
    }

    #[test]
    fn only_the_text_of_the_licence_we_take_stays() {
        let files = [file("LICENSE-APACHE", APACHE), file("LICENSE-MIT", MIT)];
        let notice = notice(&package("MIT OR Apache-2.0"), &policy(), &files, vec![]).unwrap();
        assert_eq!(notice.taken, ["MIT"]);
        assert_eq!(notice.texts, [MIT]);
        assert!(notice.standard.is_empty());
    }

    #[test]
    fn a_notice_and_the_texts_of_embedded_parts_always_stay() {
        let files = [
            file("LICENSE-APACHE", APACHE),
            file("LICENSE-MIT", MIT),
            file("LICENSE-ZLIB", ZLIB),
            file("NOTICE", "This product includes software of B"),
            file("vendor/c/LICENSE", APACHE),
        ];
        let notice = notice(&package("MIT OR Apache-2.0"), &policy(), &files, vec![]).unwrap();
        assert_eq!(
            notice.texts,
            [MIT, ZLIB, "This product includes software of B", APACHE]
        );
    }

    #[test]
    fn a_package_without_a_text_gets_the_standard_one() {
        let bare = notice(&package("MIT OR Apache-2.0"), &policy(), &[], vec![]).unwrap();
        assert_eq!((bare.texts.len(), bare.standard), (0, vec!["MIT".into()]));
        // Only the Apache text is there: take that licence, instead of MIT without a text.
        let files = [file("LICENSE", APACHE)];
        let apache = notice(&package("MIT OR Apache-2.0"), &policy(), &files, vec![]).unwrap();
        assert_eq!(apache.taken, ["Apache-2.0"]);
        assert!(apache.standard.is_empty());
        // The licence of an embedded part says nothing about the whole.
        let files = [file("icc/LICENSE", MIT)];
        let part = notice(&package("MIT"), &policy(), &files, vec![]).unwrap();
        assert_eq!((part.texts.len(), part.standard), (1, vec!["MIT".into()]));
        // Nor does it need the standard text when extra.toml names one.
        let added = notice(&package("MIT"), &policy(), &[], vec![MIT.into()]).unwrap();
        assert!(added.standard.is_empty());
    }

    #[test]
    fn a_licence_outside_the_list_is_an_error() {
        for bad in [
            "GPL-3.0-only",
            "MIT AND GPL-3.0-only",
            "",
            "SEE LICENSE IN X",
        ] {
            let error = notice(&package(bad), &policy(), &[], vec![]).unwrap_err();
            assert!(error.contains("demo 1.2.3"), "{error}");
        }
    }

    #[test]
    fn exceptions_and_clarifications_of_deny_toml_are_for_one_crate() {
        let policy = policy();
        let mut mpl = package("MPL-2.0");
        assert!(notice(&mpl, &policy, &[], vec![]).is_err());
        mpl.name = "option-ext".into();
        assert!(notice(&mpl, &policy, &[], vec![]).is_ok());
        mpl.kind = Kind::Npm;
        assert!(notice(&mpl, &policy, &[], vec![]).is_err(), "crates only");
        let mut sqlite = package("MIT");
        sqlite.name = "sqlite".into();
        assert_eq!(policy.expression(&sqlite), "MIT AND blessing");
        assert!(policy.allows("Apache-2.0 OR GPL-2.0-only"));
        assert!(!policy.allows("GUST Font License"));
    }

    #[test]
    fn the_policy_of_the_repository_is_readable() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let policy = Policy::parse(&fs::read_to_string(root.join("deny.toml")).unwrap()).unwrap();
        assert!(policy.allows("MIT"));
        assert!(!policy.allows("GPL-3.0-only"));
        assert!(!policy.exceptions.is_empty());
    }

    #[test]
    fn cargo_tree_lines_give_name_version_and_features() {
        let out = "paigares-app v1.0.0 (/somewhere/crates/app)\tdefault\n\
                   serde v1.0.228\tdefault,derive (*)\nitoa v1.0.15\t\nitoa v1.0.15\t (*)\n";
        let lines = tree(out).unwrap();
        assert_eq!(lines[0].0, "paigares-app");
        assert_eq!(lines[1].1, "1.0.228");
        assert_eq!(lines[1].2, ["default", "derive"]);
        assert!(lines[2].2.is_empty() && lines[3].2.is_empty());
        assert!(tree("nonsense\n").is_err());
    }

    #[test]
    fn metadata_leaves_out_our_own_and_unused_crates() {
        let json = r#"{"packages": [
            {"id": "b 2", "name": "b", "version": "2.0.0", "license": "MIT",
             "authors": ["A Person <a@example.org>"], "repository": "https://example.org/b",
             "manifest_path": "/r/b-2.0.0/Cargo.toml"},
            {"id": "a 1", "name": "a", "version": "1.0.0", "license": null,
             "repository": null, "manifest_path": "/r/a-1.0.0/Cargo.toml"},
            {"id": "own 1", "name": "own", "version": "1.0.0", "license": "MIT",
             "repository": null, "manifest_path": "/repo/own/Cargo.toml"},
            {"id": "unused 1", "name": "unused", "version": "1.0.0", "license": "MIT",
             "repository": null, "manifest_path": "/r/unused/Cargo.toml"}],
            "workspace_members": ["own 1"]}"#;
        let used = ["a 1.0.0", "b 2.0.0", "own 1.0.0"].map(|k| {
            let (name, version) = k.split_once(' ').unwrap();
            ((name.to_owned(), version.to_owned()), BTreeSet::new())
        });
        let packages = metadata_packages(json, &used.into()).unwrap();
        let labels: Vec<String> = packages.iter().map(Package::label).collect();
        assert_eq!(labels, ["a 1.0.0", "b 2.0.0"]);
        assert_eq!(packages[1].authors, ["A Person"]);
        assert_eq!(packages[1].dir, Path::new("/r/b-2.0.0"));
    }

    #[test]
    fn a_feature_that_must_stay_off_is_an_error() {
        let entry = |name: &str, off: &[&str]| extra::Package {
            name: name.into(),
            why: "the fonts are not covered".into(),
            without_features: off.iter().map(ToString::to_string).collect(),
            ..extra::Package::default()
        };
        let mut demo = package("MIT");
        demo.features.insert("fonts".into());
        let packages = [demo];
        let problems = |e| forbidden_features(&[e], &packages);
        assert!(problems(entry("crate demo", &["themes"])).is_empty());
        assert!(problems(entry("npm demo", &["fonts"])).is_empty());
        let fonts = problems(entry("crate demo", &["fonts"]));
        assert_eq!(
            fonts,
            ["demo 1.2.3 has its feature \"fonts\" on: the fonts are not covered"]
        );
    }

    #[test]
    fn npm_fields_are_read_in_every_form() {
        assert_eq!(
            repository_page("git+https://github.com/a/b.git"),
            "https://github.com/a/b"
        );
        assert_eq!(repository_page("a/b"), "https://github.com/a/b");
        assert_eq!(repository_page("github:a/b"), "https://github.com/a/b");
        assert_eq!(
            repository_page("git://github.com/a/b.git"),
            "https://github.com/a/b"
        );
        assert_eq!(
            repository_page("https://gitlab.com/a/b"),
            "https://gitlab.com/a/b"
        );
        let lock = "packages:\n\n  '@noble/hashes@2.5.0':\n    x: y\n  clsx@2.1.1:\n";
        assert!(locked(lock, "@noble/hashes", "2.5.0"));
        assert!(locked(lock, "clsx", "2.1.1"));
        assert!(!locked(lock, "clsx", "2.1"));
        let manifest = serde_json::json!({
            "dependencies": {"a": "1"}, "devDependencies": {"b": "1"},
            "optionalDependencies": {"c": "1"}
        });
        assert_eq!(
            needs(&manifest, false).into_iter().collect::<Vec<_>>(),
            ["a"]
        );
        assert_eq!(dev_dependency(&manifest.to_string(), "b").unwrap(), "1");
        assert!(dev_dependency(&manifest.to_string(), "a").is_err());
        assert_eq!(
            needs(&manifest, true).into_iter().collect::<Vec<_>>(),
            ["a", "b"]
        );
    }

    #[test]
    fn the_list_of_npm_packages_says_what_each_is_for() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let list = bundled(&fs::read_to_string(root.join(NPM_FILE)).unwrap()).unwrap();
        assert!(list.len() > 5);
        for (name, purpose) in list {
            assert!(!purpose.is_empty(), "{name}");
        }
    }
}
