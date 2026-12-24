//! `licenses/extra.toml`, the hand-written part: what no manifest names (ported code, fonts,
//! embedded data) and what the generator has to know about single packages. The comment at the
//! top of that file says how to add a component.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use super::texts;

/// Where the hand-written part lives, relative to the repository root.
pub const FILE: &str = "licenses/extra.toml";

/// The whole file.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Extra {
    /// What ships with an app, a package or the server image.
    #[serde(default)]
    pub component: Vec<Component>,
    /// What only the tests use.
    #[serde(default)]
    pub test_only: Vec<Component>,
    /// What the app downloads at runtime, apart from the models of `models/manifest.toml`.
    #[serde(default)]
    pub download: Vec<Component>,
    /// Remarks on single crates and npm packages.
    #[serde(default)]
    pub package: Vec<Package>,
    /// Free sections at the end, before the texts.
    #[serde(default)]
    pub section: Vec<Section>,
}

/// One component that no manifest names.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Component {
    /// The name, with its version if it has one; the heading of its entry.
    pub name: String,
    /// The licence: an SPDX expression, or its name when SPDX has none.
    pub licence: String,
    /// What it is and what we changed, as Markdown.
    #[serde(default)]
    pub about: String,
    /// The files it was ported from.
    #[serde(default)]
    pub ported_from: String,
    /// Where it lives in this repository.
    #[serde(default)]
    pub goes_to: String,
    /// The address of the original.
    #[serde(default)]
    pub source: String,
    /// Licence and notice files, relative to the repository root.
    #[serde(default)]
    pub texts: Vec<String>,
    /// The font files of this repository it stands for.
    #[serde(default)]
    pub fonts: Vec<String>,
    /// What these texts were copied for: "crate two-face 0.4.5", "npm katex 0.19.1" or
    /// "rust 1.97.0". When the version in use differs, someone has to look at them again.
    #[serde(default)]
    pub belongs_to: Vec<String>,
    /// The owner's approval of a licence outside the list of deny.toml: when, and what for.
    #[serde(default)]
    pub approved: String,
    /// What the owner still has to decide. No release until this is gone.
    #[serde(default)]
    pub pending: String,
}

/// Remarks on one crate or npm package.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Package {
    /// "crate libdbus-sys" or "npm pdfjs-dist", for every version.
    pub name: String,
    /// Why this entry exists.
    pub why: String,
    /// Files and folders (with a trailing `/`) whose licences are not for what we ship.
    #[serde(default)]
    pub skip: Vec<String>,
    /// Licence files from this repository that it needs besides its own.
    #[serde(default)]
    pub texts: Vec<String>,
    /// A sentence for the reader of the notices.
    #[serde(default)]
    pub note: String,
    /// The version the entry was written for, if it depends on one.
    #[serde(default)]
    pub version: String,
    /// Features that must stay off, because they add parts this entry does not cover.
    #[serde(default)]
    pub without_features: Vec<String>,
}

/// A section of plain Markdown.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Section {
    /// The heading.
    pub title: String,
    /// The Markdown below it.
    pub text: String,
}

/// Reads and checks the file.
pub fn load(root: &Path) -> Result<Extra, String> {
    let path = root.join(FILE);
    let text =
        fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    parse(&text)
}

/// Parses the file. A repeated name, or a component without a licence text or a reason for its
/// licence, is an error.
pub fn parse(text: &str) -> Result<Extra, String> {
    let extra: Extra = toml::from_str(text).map_err(|e| format!("{FILE}: {e}"))?;
    let mut names = std::collections::BTreeSet::new();
    let components = extra.component.iter().chain(&extra.test_only);
    for component in components.chain(&extra.download) {
        if !names.insert(&component.name) {
            return Err(format!("{FILE}: {:?} is in it twice", component.name));
        }
    }
    let mut packages = std::collections::BTreeSet::new();
    for package in &extra.package {
        if !(package.name.starts_with("crate ") || package.name.starts_with("npm ")) {
            return Err(format!(
                "{FILE}: the package {:?} must start with \"crate \" or \"npm \"",
                package.name
            ));
        }
        if !packages.insert(&package.name) {
            return Err(format!("{FILE}: {:?} is in it twice", package.name));
        }
    }
    for component in &extra.component {
        if component.texts.is_empty() {
            return Err(format!(
                "{FILE}: {:?} ships and needs `texts`, the files with its licence",
                component.name
            ));
        }
    }
    Ok(extra)
}

/// The texts of a component or package, read from the repository. A file that is not there is an
/// error that names both.
pub fn read_texts(root: &Path, owner: &str, paths: &[String]) -> Result<Vec<String>, String> {
    paths
        .iter()
        .map(|path| {
            let full = root.join(path);
            if !full.is_file() {
                return Err(format!(
                    "{FILE}: {owner:?} names the licence file {path}, which does not exist"
                ));
            }
            let text = texts::read(&full)?;
            if text.is_empty() {
                return Err(format!(
                    "{FILE}: the licence file {path} of {owner:?} is empty"
                ));
            }
            Ok(text)
        })
        .collect()
}

/// Every entry that was written for another version than the one in use, or for something that
/// does not ship any more. `in_use` maps "crate two-face" to its versions.
pub fn outdated(extra: &Extra, in_use: &BTreeMap<String, Vec<String>>) -> Vec<String> {
    let components = extra.component.iter().chain(&extra.test_only);
    let pins = components.chain(&extra.download).flat_map(|c| {
        let split = |pin: &'_ String| {
            let (name, version) = pin.rsplit_once(' ').unwrap_or((pin, "?"));
            (c.name.clone(), name.to_owned(), version.to_owned())
        };
        c.belongs_to.iter().map(split).collect::<Vec<_>>()
    });
    let packages = extra
        .package
        .iter()
        .map(|p| (p.name.clone(), p.name.clone(), p.version.clone()));
    pins.chain(packages)
        .filter_map(|(entry, name, version)| match in_use.get(&name) {
            Some(used) if version.is_empty() || used.contains(&version) => None,
            Some(used) => Some(format!(
                "{entry:?} was written for {name} {version}, and {} is in use: compare its \
                 licence files, then change the version in {FILE}",
                used.join(" and ")
            )),
            None => Some(format!(
                "{entry:?} belongs to {name}, which does not ship any more: remove it from {FILE}"
            )),
        })
        .collect()
}

/// The font files in `crates/` and `packages/` that no component names in `fonts`, and the named
/// ones that do not exist.
pub fn unlisted_fonts(root: &Path, extra: &Extra) -> Result<Vec<String>, String> {
    let mut there = std::collections::BTreeSet::new();
    for top in ["crates", "packages"] {
        find_fonts(&root.join(top), top, &mut there)?;
    }
    let listed = extra
        .component
        .iter()
        .flat_map(|c| c.fonts.iter().cloned())
        .collect();
    Ok(there
        .difference(&listed)
        .map(|f| format!("the font {f} has no component in {FILE} (`fonts`)"))
        .chain(
            listed
                .difference(&there)
                .map(|f| format!("{FILE} names the font {f}, which does not exist")),
        )
        .collect())
}

fn find_fonts(
    dir: &Path,
    below: &str,
    found: &mut std::collections::BTreeSet<String>,
) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("cannot read {below}: {e}"))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{below}/{name}");
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        // What is installed or built here is not part of the repository.
        let ours = !matches!(name.as_str(), "node_modules" | "target" | "dist" | "gen");
        if kind.is_dir() && ours {
            find_fonts(&entry.path(), &path, found)?;
        } else if kind.is_file()
            && [".otf", ".ttf", ".ttc", ".woff", ".woff2", ".pfb"]
                .iter()
                .any(|end| name.to_ascii_lowercase().ends_with(end))
        {
            found.insert(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = r#"
[[component]]
name = "Ported code 1.0"
licence = "MIT"
texts = ["licenses/texts/none.txt"]
belongs-to = ["crate carrier 1.0.0"]
"#;

    #[test]
    fn a_missing_licence_file_is_an_error_with_both_names() {
        let extra = parse(ONE).unwrap();
        let component = &extra.component[0];
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let error = read_texts(&root, &component.name, &component.texts).unwrap_err();
        assert!(error.contains("Ported code 1.0"), "{error}");
        assert!(error.contains("licenses/texts/none.txt"), "{error}");
    }

    #[test]
    fn every_licence_file_of_the_repository_exists() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let extra = load(&root).unwrap();
        assert!(!extra.component.is_empty());
        let components = extra.component.iter().chain(&extra.test_only);
        for c in components.chain(&extra.download) {
            read_texts(&root, &c.name, &c.texts).unwrap();
        }
        for p in &extra.package {
            read_texts(&root, &p.name, &p.texts).unwrap();
        }
    }

    #[test]
    fn a_shipped_component_needs_a_text_and_a_name_of_its_own() {
        let bare = "[[component]]\nname = \"a\"\nlicence = \"MIT\"\n";
        assert!(parse(bare).unwrap_err().contains("texts"));
        assert!(parse(&format!("{ONE}{ONE}")).unwrap_err().contains("twice"));
        assert!(parse("[[package]]\nname = \"serde\"\nwhy = \"x\"\n").is_err());
        assert!(parse("[[component]]\nname = \"a\"\nlicense = \"MIT\"\n").is_err());
    }

    #[test]
    fn a_new_version_of_the_carrier_is_reported() {
        let extra = parse(ONE).unwrap();
        let with = |v: &[&str]| {
            BTreeMap::from([(
                "crate carrier".to_owned(),
                v.iter().map(ToString::to_string).collect::<Vec<_>>(),
            )])
        };
        assert!(outdated(&extra, &with(&["1.0.0"])).is_empty());
        assert!(outdated(&extra, &with(&["0.9.0", "1.0.0"])).is_empty());
        assert_eq!(outdated(&extra, &with(&["1.0.1"])).len(), 1);
        assert_eq!(outdated(&extra, &BTreeMap::new()).len(), 1);

        let noted = "[[package]]\nname = \"npm katex\"\nwhy = \"x\"\nversion = \"0.1.0\"\n";
        let katex = |v: &str| BTreeMap::from([("npm katex".to_owned(), vec![v.to_owned()])]);
        let extra = parse(noted).unwrap();
        assert!(outdated(&extra, &katex("0.1.0")).is_empty());
        assert_eq!(outdated(&extra, &katex("0.2.0")).len(), 1);
        let extra = parse("[[package]]\nname = \"npm katex\"\nwhy = \"x\"\n").unwrap();
        assert!(
            outdated(&extra, &katex("0.2.0")).is_empty(),
            "for every version"
        );
        assert_eq!(outdated(&extra, &BTreeMap::new()).len(), 1);
    }

    #[test]
    fn every_font_of_the_repository_has_a_component() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut extra = load(&root).unwrap();
        assert_eq!(unlisted_fonts(&root, &extra).unwrap(), Vec::<String>::new());
        let font = extra
            .component
            .iter_mut()
            .find_map(|c| c.fonts.pop())
            .expect("the study PDF has fonts");
        let problems = unlisted_fonts(&root, &extra).unwrap();
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains(&font), "{problems:?}");
    }
}
