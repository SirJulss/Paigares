//! Prints the licence-relevant name-table entries of font files as JSON.
//!
//! Usage: fontinfo <font files...>
//! For each face: name IDs 0 (copyright), 1/2 (family/subfamily), 4 (full name), 5 (version),
//! 6 (PostScript name), 13 (licence description), 14 (licence URL), 16 (typographic family),
//! the OS/2 usWeightClass and fsType (embedding permissions), and the SHA-256 is left to the caller.

use std::collections::BTreeMap;

use serde_json::{Value, json};

fn name_string(face: &ttf_parser::Face, id: u16) -> Option<String> {
    // Prefer Windows/Unicode English, then any Unicode-decodable record.
    let names = face.names();
    let mut fallback = None;
    for i in 0..names.len() {
        let Some(n) = names.get(i) else { continue };
        if n.name_id != id {
            continue;
        }
        if let Some(s) = n.to_string() {
            if n.language_id == 0x0409 {
                return Some(s);
            }
            fallback.get_or_insert(s);
        } else if fallback.is_none() && n.platform_id == ttf_parser::PlatformId::Macintosh {
            // Mac Roman: ASCII subset is enough for licence strings.
            fallback = Some(n.name.iter().map(|&b| b as char).collect());
        }
    }
    fallback
}

fn main() {
    let mut out = Vec::new();
    for path in std::env::args().skip(1) {
        let data = std::fs::read(&path).expect("read font");
        let count = ttf_parser::fonts_in_collection(&data).unwrap_or(1);
        for index in 0..count {
            let face = match ttf_parser::Face::parse(&data, index) {
                Ok(f) => f,
                Err(e) => {
                    out.push(json!({"file": path, "index": index, "error": e.to_string()}));
                    continue;
                }
            };
            let mut names = BTreeMap::new();
            for (id, key) in [
                (0, "copyright"),
                (1, "family"),
                (2, "subfamily"),
                (4, "full_name"),
                (5, "version"),
                (6, "postscript_name"),
                (13, "license_description"),
                (14, "license_url"),
                (16, "typographic_family"),
            ] {
                names.insert(key, name_string(&face, id).map(Value::String).unwrap_or(Value::Null));
            }
            let fs_type = face.tables().os2.map(|os2| {
                let raw = os2.permissions();
                format!("{raw:?}")
            });
            out.push(json!({
                "file": path,
                "index": index,
                "bytes": data.len(),
                "names": names,
                "weight_class": face.weight().to_number(),
                "is_variable": face.is_variable(),
                "has_math_table": face.tables().math.is_some(),
                "os2_embedding_permissions": fs_type,
                "glyphs": face.number_of_glyphs(),
            }));
        }
    }
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
}
