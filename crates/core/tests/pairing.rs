//! Pairing a device that already holds notes (issue 47): the account adopts its courses and
//! pages, and nothing the lists show or the 0.3 import relies on gets lost on the way.

mod support;

use std::collections::BTreeMap;

use paigares_core::Account;
use paigares_import_v03::synth;
use paigares_model::import::{ImportReport, ImportV03};
use paigares_model::ops::*;
use paigares_model::{DocId, Id, UserId};
use support::World;

fn import(w: &World, root: &std::path::Path) -> ImportReport {
    let session = w.session();
    w.core
        .run(
            &ImportV03 {
                session,
                root: root.to_string_lossy().into_owned(),
            },
            None,
        )
        .unwrap()
}

/// What `page.list` says of every page of every course: strokes, the bottom of the ink, and
/// the revision.
fn summaries(w: &World) -> BTreeMap<DocId, (u32, f32, u64)> {
    let mut out = BTreeMap::new();
    for course in w.library().courses {
        let got = w.core.run(&CourseGet { course: course.id }, None).unwrap();
        for section in got.sections {
            for p in w.pages(course.id, section.id).pages {
                out.insert(p.id, (p.strokes, p.ink_bottom, p.rev));
            }
        }
    }
    out
}

#[test]
fn pairing_keeps_page_summaries_and_what_the_import_remembers() {
    let v03 = tempfile::tempdir().unwrap();
    synth::write(v03.path(), true).unwrap();
    let mut w = World::new();
    let session = w.session();
    let c = w.course(session, "Analysis");
    w.add(
        session,
        c.page,
        vec![
            w.stroke(40.0, 60.0),
            w.stroke(40.0, 300.0),
            w.stroke(40.0, 700.0),
        ],
    )
    .unwrap();
    let first = import(&w, v03.path());
    assert!(first.ok, "{}", first.text());
    let imported = first.counts.notebooks;
    assert!(imported > 0);

    let before = summaries(&w);
    assert_eq!(before.get(&c.page).map(|s| s.0), Some(3));
    assert!(before[&c.page].1 > 0.0, "the written page has a bottom");
    assert!(
        before.values().filter(|s| s.0 > 0).count() > 3,
        "imported pages with ink"
    );

    let account = Account {
        user: UserId(Id::from_u128(77)),
        library: DocId(Id::from_u128(78)),
        private: DocId(Id::from_u128(79)),
    };
    assert!(w.core.adopt_account(account).unwrap());
    assert_eq!(
        summaries(&w),
        before,
        "page.list after pairing: written pages must not look empty"
    );
    for (page, (strokes, _, rev)) in &before {
        let ink = w.ink(*page);
        assert_eq!(ink.records.len(), *strokes as usize, "the ink of {page}");
        assert_eq!(ink.rev, *rev, "the revision of {page}");
    }
    // The same after a start of the app: the summaries are in the storage.
    w.restart();
    assert_eq!(summaries(&w), before);

    // The 0.3 import again: every notebook is known and skipped, nothing comes a second time.
    let again = import(&w, v03.path());
    assert!(again.ok, "{}", again.text());
    let a = &again.counts;
    assert_eq!(a.notebooks_skipped, imported);
    assert_eq!(
        (
            a.notebooks,
            a.created_courses,
            a.created_pages,
            a.created_strokes
        ),
        (0, 0, 0, 0)
    );
    assert_eq!(summaries(&w), before);
}
