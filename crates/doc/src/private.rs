//! The private document: what belongs to one person and is never shared.
//!
//! ```text
//! meta       kind, schema, created, user
//! prefs      appearance, theme_light, theme_dark, handedness, pen {kind, ink, width},
//!            highlighter {colour, width}, eraser {mode, size},
//!            gestures {two_finger_undo, barrel_erase}
//! positions  NotebookId → {page, y, at}
//! ```
//!
//! Each preference is its own key, so two devices that change different settings offline both
//! keep theirs: a write stores only the keys whose value differs from what the document reads
//! as, never a value the person did not change. Language, finger mode, pen helper and "pen
//! seen" belong to the device and live in the store's `device_kv`, not here.
//!
//! Test 1 stored four saved pens under `presets` [{tool, colour, width}]. Since the Stift and
//! the Textmarker replaced them (19 December 2026), a document without `pen` or `highlighter`
//! takes them from `presets` ([`pens_from_presets`]). `presets` itself stays as it is, so an
//! older build that reads the same document keeps its four pens.

use loro::LoroDoc;
use paigares_model::ops::{
    Appearance, EraserPrefs, Gestures, Handedness, Highlighter, Pen, PenPreset, Prefs,
    pens_from_presets,
};
use paigares_model::{DocId, UserId};
use serde::{Deserialize, Serialize};

use crate::value::{from_value, id_key, map_entries, map_get, map_set, parse_id_key, to_value};
use crate::{DocError, DocKind, key, new_doc};

/// Root map: the person's preferences.
pub const PREFS: &str = "prefs";
/// Root map: the reading position per course.
pub const POSITIONS: &str = "positions";
/// `meta.user`: the person.
pub const USER: &str = "user";
/// `prefs.presets`: Test 1's four saved pens, read only to migrate them.
const PRESETS: &str = "presets";

/// Where a person was reading in a course.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PositionEntry {
    /// The page at the top of the view.
    pub page: DocId,
    /// The top of the view on that page, in page units.
    pub y: f32,
    /// Recorded, in ms since the Unix epoch.
    pub at: u64,
}

/// A new private document of `user`.
pub fn new_private(user: UserId, created: u64) -> Result<LoroDoc, DocError> {
    let doc = new_doc(DocKind::Private)?;
    let meta = doc.get_map(key::META);
    meta.insert(key::CREATED, created as i64)?;
    meta.insert(USER, user.to_string())?;
    doc.commit();
    Ok(doc)
}

/// Overlays the person's stored preferences on `prefs`; keys that are missing or do not parse
/// keep the value `prefs` came with.
pub fn read_prefs(doc: &LoroDoc, prefs: &mut Prefs) {
    fn get<T: serde::de::DeserializeOwned>(doc: &LoroDoc, k: &str) -> Option<T> {
        map_get(doc, PREFS, k).and_then(|v| from_value(&v))
    }
    if let Some(v) = get::<Appearance>(doc, "appearance") {
        prefs.appearance = v;
    }
    if let Some(v) = get::<String>(doc, "theme_light") {
        prefs.theme_light = v;
    }
    if let Some(v) = get::<String>(doc, "theme_dark") {
        prefs.theme_dark = v;
    }
    if let Some(v) = get::<Handedness>(doc, "handedness") {
        prefs.handedness = v;
    }
    let pen = get::<Pen>(doc, "pen");
    let highlighter = get::<Highlighter>(doc, "highlighter");
    let (old_pen, old_highlighter) = if pen.is_none() || highlighter.is_none() {
        get::<Vec<PenPreset>>(doc, PRESETS)
            .map(|presets| pens_from_presets(&presets))
            .unwrap_or_default()
    } else {
        (None, None)
    };
    if let Some(v) = pen.or(old_pen) {
        prefs.pen = v;
    }
    if let Some(v) = highlighter.or(old_highlighter) {
        prefs.highlighter = v;
    }
    if let Some(v) = get::<EraserPrefs>(doc, "eraser") {
        prefs.eraser = v;
    }
    if let Some(v) = get::<Gestures>(doc, "gestures") {
        prefs.gestures = v;
    }
}

/// Stores the person's part of `prefs`: only the keys whose value differs from what the
/// document reads as (a missing key reads as its default, a missing Stift or Textmarker as the
/// one taken from `presets`). A value the person did not change is never written, so it cannot
/// win over a change another device made to the same key meanwhile (sync keeps the last writer
/// per key). The caller commits.
pub fn write_prefs(doc: &LoroDoc, prefs: &Prefs) -> Result<(), DocError> {
    let mut stored = Prefs::default();
    read_prefs(doc, &mut stored);
    let set = |k: &str, v: loro::LoroValue| map_set(doc, PREFS, k, Some(&v));
    macro_rules! changed {
        ($($field:ident => $key:literal),* $(,)?) => {
            $( if prefs.$field != stored.$field { set($key, to_value(&prefs.$field)?)?; } )*
        };
    }
    changed!(
        appearance => "appearance",
        theme_light => "theme_light",
        theme_dark => "theme_dark",
        handedness => "handedness",
        pen => "pen",
        highlighter => "highlighter",
        eraser => "eraser",
        gestures => "gestures",
    );
    Ok(())
}

/// The reading position in one course.
pub fn position(doc: &LoroDoc, course: DocId) -> Option<PositionEntry> {
    map_get(doc, POSITIONS, &id_key(course.0)).and_then(|v| from_value(&v))
}

/// Every stored reading position.
pub fn positions(doc: &LoroDoc) -> Vec<(DocId, PositionEntry)> {
    map_entries(doc, POSITIONS)
        .into_iter()
        .filter_map(|(k, v)| Some((DocId(parse_id_key(&k)?), from_value(&v)?)))
        .collect()
}

/// Stores or removes the reading position of a course. The caller commits.
pub fn set_position(
    doc: &LoroDoc,
    course: DocId,
    position: Option<PositionEntry>,
) -> Result<(), DocError> {
    let value = position.as_ref().map(to_value).transpose()?;
    map_set(doc, POSITIONS, &id_key(course.0), value.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use paigares_model::Id;
    use paigares_model::ops::{EraserMode, EraserSize};

    #[test]
    fn preferences_round_trip_and_keep_defaults() {
        let doc = new_private(UserId(Id::from_u128(1)), 1).unwrap();
        let mut read = Prefs::default();
        read_prefs(&doc, &mut read);
        assert_eq!(read, Prefs::default(), "an empty document changes nothing");

        let mut prefs = Prefs {
            appearance: Appearance::Dark,
            handedness: Handedness::Left,
            eraser: EraserPrefs {
                mode: EraserMode::Precise,
                size: EraserSize::Large,
            },
            ..Prefs::default()
        };
        prefs.pen.width = 90;
        prefs.highlighter.colour = paigares_model::enums::HighlighterId::Pink;
        prefs.gestures.two_finger_undo = false;
        write_prefs(&doc, &prefs).unwrap();
        doc.commit();
        let mut read = Prefs::default();
        read_prefs(&doc, &mut read);
        assert_eq!(read, prefs);
    }

    /// The private document as Test 1 left it: the four saved pens under `presets`.
    fn test1_doc(presets: &[PenPreset; 4]) -> LoroDoc {
        let doc = new_private(UserId(Id::from_u128(1)), 1).unwrap();
        map_set(&doc, PREFS, PRESETS, Some(&to_value(presets).unwrap())).unwrap();
        doc.commit();
        doc
    }

    #[test]
    fn test1_pens_become_the_stift_and_the_textmarker() {
        use paigares_model::enums::{HighlighterId, InkId, Tool};
        use paigares_model::ops::{PenColour, PenKind};
        let presets = [
            PenPreset {
                tool: Tool::Ballpoint,
                colour: PenColour::Ink(InkId::Red),
                width: 180,
            },
            PenPreset {
                tool: Tool::Fountain,
                colour: PenColour::Ink(InkId::Blue),
                width: 240,
            },
            PenPreset {
                tool: Tool::Highlighter,
                colour: PenColour::Highlighter(HighlighterId::Green),
                width: 3000,
            },
            PenPreset {
                tool: Tool::Highlighter,
                colour: PenColour::Highlighter(HighlighterId::Pink),
                width: 1200,
            },
        ];
        let doc = test1_doc(&presets);
        let mut read = Prefs::default();
        read_prefs(&doc, &mut read);
        let stift = Pen {
            kind: PenKind::Ballpoint,
            ink: InkId::Red,
            width: 180,
        };
        let marker = Highlighter {
            colour: HighlighterId::Green,
            width: 3000,
        };
        assert_eq!((read.pen, read.highlighter), (stift, marker));

        // Saving another setting writes neither the Stift nor the Textmarker, and the four
        // presets stay for an older build that reads the same document.
        let mut other = read.clone();
        other.handedness = Handedness::Left;
        write_prefs(&doc, &other).unwrap();
        doc.commit();
        assert!(map_get(&doc, PREFS, "pen").is_none());
        assert!(map_get(&doc, PREFS, "highlighter").is_none());
        assert!(map_get(&doc, PREFS, PRESETS).is_some());
        let mut again = Prefs::default();
        read_prefs(&doc, &mut again);
        assert_eq!(again, other);

        // A changed Textmarker is written and wins over the presets from then on.
        let mut changed = again.clone();
        changed.highlighter.colour = HighlighterId::Orange;
        write_prefs(&doc, &changed).unwrap();
        doc.commit();
        assert!(
            map_get(&doc, PREFS, "pen").is_none(),
            "the Stift did not change"
        );
        let mut last = Prefs::default();
        read_prefs(&doc, &mut last);
        assert_eq!(last, changed);
    }

    /// Two devices with the same private document, both still on Test 1's presets: one changes
    /// the Stift, the other only a gesture. After they sync, the changed Stift is everyone's,
    /// whichever write came last (review finding of 20 December 2026).
    #[test]
    fn a_setting_saved_elsewhere_never_takes_back_a_changed_stift() {
        use loro::ExportMode;
        use paigares_model::enums::{HighlighterId, InkId, Tool};
        use paigares_model::ops::PenColour;
        let ink = PenPreset {
            tool: Tool::Fountain,
            colour: PenColour::Ink(InkId::Ink),
            width: 240,
        };
        let marker = PenPreset {
            tool: Tool::Highlighter,
            colour: PenColour::Highlighter(HighlighterId::Yellow),
            width: 2400,
        };
        let a = test1_doc(&[ink, marker, ink, ink]);
        let b = a.fork();
        b.set_peer_id(a.peer_id() + 1).unwrap();

        let mut on_a = Prefs::default();
        read_prefs(&a, &mut on_a);
        on_a.pen.ink = InkId::Red;
        write_prefs(&a, &on_a).unwrap();
        a.commit();
        // B saves later: under last-writer-wins its write would come out on top.
        let mut on_b = Prefs::default();
        read_prefs(&b, &mut on_b);
        on_b.gestures.two_finger_undo = false;
        write_prefs(&b, &on_b).unwrap();
        b.commit();

        a.import(&b.export(ExportMode::updates(&a.oplog_vv())).unwrap())
            .unwrap();
        b.import(&a.export(ExportMode::updates(&b.oplog_vv())).unwrap())
            .unwrap();
        for doc in [&a, &b] {
            let mut read = Prefs::default();
            read_prefs(doc, &mut read);
            assert_eq!(read.pen.ink, InkId::Red);
            assert!(!read.gestures.two_finger_undo);
        }
    }

    #[test]
    fn a_stift_another_device_set_wins_over_the_old_presets() {
        use paigares_model::enums::{InkId, Tool};
        use paigares_model::ops::{PenColour, PenKind};
        // Only fountain pens among the presets: the Textmarker keeps its default.
        let fountain = PenPreset {
            tool: Tool::Fountain,
            colour: PenColour::Ink(InkId::Green),
            width: 300,
        };
        let doc = test1_doc(&[fountain; 4]);
        let pencil = Pen {
            kind: PenKind::Pencil,
            ink: InkId::Grey,
            width: 200,
        };
        map_set(&doc, PREFS, "pen", Some(&to_value(&pencil).unwrap())).unwrap();
        doc.commit();
        let mut read = Prefs::default();
        read_prefs(&doc, &mut read);
        assert_eq!(read.pen, pencil);
        assert_eq!(read.highlighter, Highlighter::default());
    }

    #[test]
    fn positions_round_trip() {
        let doc = new_private(UserId(Id::from_u128(1)), 1).unwrap();
        let course = DocId(Id::from_u128(2));
        let entry = PositionEntry {
            page: DocId(Id::from_u128(3)),
            y: 412.5,
            at: 99,
        };
        set_position(&doc, course, Some(entry)).unwrap();
        doc.commit();
        assert_eq!(position(&doc, course), Some(entry));
        assert_eq!(positions(&doc), vec![(course, entry)]);
        set_position(&doc, course, None).unwrap();
        assert_eq!(position(&doc, course), None);
    }
}
