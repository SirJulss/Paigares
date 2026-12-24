//! Licence texts: which files of a component carry one, what they are, and the numbered list of
//! texts in which each appears once.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;

/// A licence or notice file of a component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LicenceFile {
    /// Path below the component's folder, with `/`.
    pub path: String,
    /// The text, see [`clean`].
    pub text: String,
}

impl LicenceFile {
    /// Whether the file lies at the top of the component, so it speaks for the whole of it.
    pub fn is_top(&self) -> bool {
        !self.path.contains('/')
    }
}

/// Folders of a component that never become part of a program.
const UNSHIPPED: [&str; 7] = [
    "tests",
    "test",
    "examples",
    "benches",
    "docs",
    "node_modules",
    ".github",
];

/// Endings of files that are code or pictures, even when their name says licence (`copying.rs`,
/// the icon `copyright.svg`).
const NO_TEXT: [&str; 16] = [
    "rs", "c", "h", "cc", "cpp", "s", "py", "js", "mjs", "cjs", "ts", "toml", "json", "bin", "svg",
    "png",
];

/// Every licence and notice file below `dir`, sorted by path. `skip` names further files or
/// folders (below `dir`, a folder with a trailing `/`) that are not part of what we ship.
pub fn collect(dir: &Path, skip: &[String]) -> Result<Vec<LicenceFile>, String> {
    let mut found = Vec::new();
    walk(dir, "", skip, &mut found)?;
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(found)
}

fn walk(
    dir: &Path,
    below: &str,
    skip: &[String],
    found: &mut Vec<LicenceFile>,
) -> Result<(), String> {
    let entries =
        fs::read_dir(dir).map_err(|e| format!("cannot read the folder {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{below}{name}");
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_dir() {
            let folder = format!("{path}/");
            if !UNSHIPPED.contains(&name.as_str()) && !skip.contains(&folder) {
                walk(&entry.path(), &folder, skip, found)?;
            }
        } else if kind.is_file() && is_licence_name(&path) && !skip.contains(&path) {
            found.push(LicenceFile {
                text: read(&entry.path())?,
                path,
            });
        }
    }
    Ok(())
}

/// Whether a file with this path holds a licence, a copyright notice or a NOTICE.
fn is_licence_name(path: &str) -> bool {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    if name.starts_with('.') {
        return false;
    }
    let name = name.to_ascii_lowercase();
    if name
        .rsplit_once('.')
        .is_some_and(|(_, end)| NO_TEXT.contains(&end))
    {
        return false;
    }
    let folder = folder.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
    matches!(folder.as_str(), "licenses" | "licences")
        || name.split(['-', '_', '.', ' ']).any(|word| {
            matches!(
                word,
                "license"
                    | "licence"
                    | "licenses"
                    | "licences"
                    | "copying"
                    | "copyright"
                    | "notice"
                    | "notices"
                    | "unlicense"
                    | "unlicence"
                    | "patents"
            )
        })
}

/// Reads a text file and cleans it. A file that is not UTF-8 is read as Latin-1, which old
/// licence files use.
pub fn read(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let text = String::from_utf8(bytes)
        .unwrap_or_else(|e| e.into_bytes().iter().map(|&b| char::from(b)).collect());
    Ok(clean(&text))
}

/// The same words with LF line ends, no spaces at line ends and no empty lines around them.
pub fn clean(text: &str) -> String {
    let text = text
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let first = lines.iter().position(|l| !l.is_empty()).unwrap_or(0);
    let last = lines
        .iter()
        .rposition(|l| !l.is_empty())
        .map_or(0, |i| i + 1);
    lines[first.min(last)..last].join("\n")
}

/// The words alone: two texts with the same words are the same text, however their lines break.
fn words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The SPDX ids of the licences whose full text `text` holds. Empty for a mere notice or a
/// licence this list does not know; such a file is always kept.
pub fn identify(text: &str) -> BTreeSet<&'static str> {
    // Some files keep the comment signs of the source they were cut from.
    let words = text
        .split_whitespace()
        .filter(|w| !matches!(*w, "//" | "#" | "*" | "%" | ">" | "/*" | "*/"));
    let text = words.collect::<Vec<_>>().join(" ").to_lowercase();
    let has = |part: &str| text.contains(part);
    let mut ids = BTreeSet::new();
    if has(
        "permission is hereby granted, free of charge, to any person obtaining a copy of this software",
    ) || has(
        "permission is hereby granted, free of charge, to any person obtaining a copy of the software",
    ) {
        ids.insert(
            if has("the above copyright notice and this permission notice") {
                "MIT"
            } else {
                "MIT-0"
            },
        );
    }
    if has("apache license version 2.0, january 2004") && has("4. redistribution.") {
        ids.insert("Apache-2.0");
        if has("llvm exceptions to the apache 2.0 license") {
            ids.insert("Apache-2.0 WITH LLVM-exception");
        }
    }
    if has("redistribution and use in source and binary forms") {
        ids.insert(if has("endorse or promote products") {
            "BSD-3-Clause"
        } else {
            "BSD-2-Clause"
        });
    }
    if has(
        "permission to use, copy, modify, and/or distribute this software for any purpose with or without fee is hereby granted",
    ) || has(
        "permission to use, copy, modify, and distribute this software for any purpose with or without fee is hereby granted",
    ) {
        ids.insert(if has("provided that the above copyright notice") {
            "ISC"
        } else {
            "0BSD"
        });
    }
    for (part, id) in [
        ("altered source versions must be plainly marked", "Zlib"),
        ("this is free and unencumbered software", "Unlicense"),
        ("boost software license - version 1.0", "BSL-1.0"),
        ("covered software", "MPL-2.0"),
        ("affirmer", "CC0-1.0"),
        ("unicode license v3", "Unicode-3.0"),
        ("sil open font license version 1.1", "OFL-1.1"),
        (
            "may you share freely, never taking more than you give",
            "blessing",
        ),
    ] {
        if has(part) {
            ids.insert(id);
        }
    }
    ids
}

/// The texts of the output, numbered from 1 in the order they were first added.
#[derive(Default)]
pub struct Texts {
    entries: Vec<Entry>,
    numbers: HashMap<String, usize>,
}

/// One text and the components it is for.
pub struct Entry {
    /// The text as the first component has it.
    pub text: String,
    /// The components, in the order they were added.
    pub used_by: Vec<String>,
}

impl Texts {
    /// Adds a text for a component and returns its number.
    pub fn add(&mut self, text: &str, component: &str) -> usize {
        let number = *self.numbers.entry(words(text)).or_insert_with(|| {
            self.entries.push(Entry {
                text: text.to_owned(),
                used_by: Vec::new(),
            });
            self.entries.len()
        });
        let used_by = &mut self.entries[number - 1].used_by;
        if !used_by.iter().any(|c| c == component) {
            used_by.push(component.to_owned());
        }
        number
    }

    /// The texts with their numbers.
    pub fn iter(&self) -> impl Iterator<Item = (usize, &Entry)> {
        self.entries.iter().enumerate().map(|(i, e)| (i + 1, e))
    }

    /// How many texts there are.
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_words_are_one_text_with_every_component() {
        let mut texts = Texts::default();
        let one = texts.add("MIT License\n\nCopyright A", "a 1.0.0");
        let two = texts.add("MIT License\nCopyright B", "b 1.0.0");
        let again = texts.add("MIT   License Copyright A", "c 2.0.0");
        assert_eq!((one, two, again), (1, 2, 1));
        assert_eq!(texts.add("MIT License\n\nCopyright A", "a 1.0.0"), 1);
        assert_eq!(texts.len(), 2);
        let (_, first) = texts.iter().next().unwrap();
        assert_eq!(first.used_by, ["a 1.0.0", "c 2.0.0"]);
        assert_eq!(first.text, "MIT License\n\nCopyright A", "as first added");
    }

    #[test]
    fn licence_files_are_known_by_name() {
        for yes in [
            "LICENSE",
            "LICENCE.md",
            "license-mit",
            "LICENSE_APACHE-2.0",
            "LICENSE.BSD-3-Clause",
            "UNLICENSE",
            "COPYING",
            "NOTICE",
            "icc/LICENSE",
            "assets/CGATS_LICENSE.txt",
            "third_party/fiat/LICENSE",
            "LICENSES/MIT.txt",
        ] {
            assert!(is_licence_name(yes), "{yes}");
        }
        for no in [
            "src/copying.rs",
            "icons/copyright.svg",
            ".license_template",
            "README.md",
            "generated/acknowledgements_full.bin",
            "src/lib.rs",
            "deny.toml",
        ] {
            assert!(!is_licence_name(no), "{no}");
        }
    }

    #[test]
    fn cleaning_keeps_every_word() {
        assert_eq!(clean("\u{feff}\r\n\r\n  A b \r\nc\r\n\r\n"), "  A b\nc");
        assert_eq!(clean(""), "");
        assert_eq!(clean("\n\n"), "");
    }

    #[test]
    fn the_standard_texts_are_what_their_name_says() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../licenses/standard");
        let mut seen = 0;
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let id = path.file_stem().unwrap().to_string_lossy().into_owned();
            let text = read(&path).unwrap();
            assert_eq!(
                identify(&text).into_iter().collect::<Vec<_>>(),
                [&id],
                "{id}"
            );
            seen += 1;
        }
        assert!(seen > 0);
    }

    #[test]
    fn comment_signs_do_not_hide_a_licence() {
        let isc = "// Permission to use, copy, modify, and/or distribute this software for any\n\
                   // purpose with or without fee is hereby granted, provided that the above\n\
                   // copyright notice and this permission notice appear in all copies.";
        assert_eq!(identify(isc).into_iter().collect::<Vec<_>>(), ["ISC"]);
    }

    #[test]
    fn a_notice_without_a_licence_text_is_not_identified() {
        for text in [
            "This project is dual-licensed under the Unlicense and MIT licenses.",
            "Licensed under the Apache License, Version 2.0 (the \"License\")",
        ] {
            assert!(identify(text).is_empty(), "{text}");
        }
    }
}
