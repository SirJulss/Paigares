//! Plain values in root maps: the one shape every mutable field of a Paigares document has.
//!
//! Every field that can change is a key of a root map whose value is a plain Loro value (text,
//! number, bytes, or a small map written as a whole). No field lives in a nested container: two
//! replicas that create the same key offline would otherwise create two containers, and Loro
//! would keep only one of them with its content. A plain value is last-writer-wins by Lamport
//! clock, which is what the plan asks for.

use loro::{ContainerType, LoroDoc, LoroValue, ValueOrContainer};
use paigares_model::Id;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::DocError;

/// The value under `key` of the root map `map`, if it is a plain value.
pub fn map_get(doc: &LoroDoc, map: &str, key: &str) -> Option<LoroValue> {
    match doc.get_map(map).get(key) {
        Some(ValueOrContainer::Value(v)) => Some(v),
        _ => None,
    }
}

/// Sets or removes `key` of the root map `map`. Setting the value the key already holds, or
/// removing a key that is not there, records no operation.
pub fn map_set(
    doc: &LoroDoc,
    map: &str,
    key: &str,
    value: Option<&LoroValue>,
) -> Result<(), DocError> {
    let m = doc.get_map(map);
    match value {
        Some(v) => m.insert(key, v.clone())?,
        None => {
            if m.get(key).is_some() {
                m.delete(key)?;
            }
        }
    }
    Ok(())
}

/// The peer that last wrote or removed `key` of the root map `map`.
pub fn last_editor(doc: &LoroDoc, map: &str, key: &str) -> Option<u64> {
    doc.get_map(map).get_last_editor(key)
}

/// Every key of the root map `map` with its plain value.
pub fn map_entries(doc: &LoroDoc, map: &str) -> Vec<(String, LoroValue)> {
    let mut out = Vec::new();
    doc.get_map(map).for_each(|k, v| {
        if let ValueOrContainer::Value(v) = v {
            out.push((k.to_owned(), v));
        }
    });
    out
}

/// The names of the root maps a document has, sorted, also those this build does not know.
pub fn root_maps(doc: &LoroDoc) -> Vec<String> {
    let LoroValue::Map(roots) = doc.get_value() else {
        return Vec::new();
    };
    let mut names: Vec<String> = roots
        .iter()
        .filter(|(_, v)| {
            matches!(v, LoroValue::Container(id) if id.container_type() == ContainerType::Map)
        })
        .map(|(name, _)| name.to_string())
        .collect();
    names.sort_unstable();
    names
}

/// The number of keys of the root map `map`.
pub fn map_len(doc: &LoroDoc, map: &str) -> usize {
    doc.get_map(map).len()
}

/// A serde value as a Loro value (objects become maps, written as a whole).
pub fn to_value<T: Serialize>(value: &T) -> Result<LoroValue, DocError> {
    serde_json::to_value(value)
        .map(LoroValue::from)
        .map_err(|e| DocError::Encode(e.to_string()))
}

/// Reads a Loro value into a serde type; `None` when it does not fit. Unknown fields are
/// ignored, so additive changes of newer versions stay readable.
pub fn from_value<T: DeserializeOwned>(value: &LoroValue) -> Option<T> {
    serde_json::from_value(serde_json::Value::from(value.clone())).ok()
}

/// The bytes of a binary value.
pub fn as_bytes(value: &LoroValue) -> Option<&[u8]> {
    match value {
        LoroValue::Binary(b) => Some(b.as_slice()),
        _ => None,
    }
}

/// The text of a string value.
pub fn as_str(value: &LoroValue) -> Option<&str> {
    match value {
        LoroValue::String(s) => Some(s.as_str()),
        _ => None,
    }
}

/// An id as a map key: its 26 characters.
pub fn id_key(id: Id) -> String {
    id.to_string()
}

/// A map key as an id; only the canonical upper-case form counts.
pub fn parse_id_key(key: &str) -> Option<Id> {
    Id::parse(key).ok()
}
