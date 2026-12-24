//! Typst hyphenates with our copy of hypher (`crates/hypher`): German and English, and none of
//! the patterns under the GPL and other licences that the published crate brings.

use hypher::{Lang, hyphenate};

#[test]
fn only_german_and_english_are_there() {
    let there: Vec<String> = (b'a'..=b'z')
        .flat_map(|a| (b'a'..=b'z').map(move |b| [a, b]))
        .filter(|code| Lang::from_iso(*code).is_some())
        .map(|code| String::from_utf8(code.to_vec()).unwrap())
        .collect();
    assert_eq!(there, ["de", "en"], "crates/hypher/README.md");
}

#[test]
fn both_hyphenate() {
    let split = |word, lang| hyphenate(word, lang).collect::<Vec<_>>().join("-");
    assert_eq!(split("Vorlesung", Lang::German), "Vor-le-sung");
    assert_eq!(split("extensive", Lang::English), "ex-ten-sive");
}
