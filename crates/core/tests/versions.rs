//! The versions of documents the database notes for the sync connection (issue 55), on
//! SQLite: a database of the schema before keeps working, and what is noted is what is stored.

mod support;

use std::collections::BTreeMap;
use std::path::Path;

use paigares_core::{Backing, DATABASE_FILE, SqliteBacking};
use paigares_doc::loro::{LoroDoc, VersionVector};
use paigares_model::DocId;
use paigares_model::ops::*;
use paigares_sync::link::decode_vv;
use paigares_sync::{Replicas, Source};
use support::World;

/// Pages in the course: more than the versions that wait to be noted at once (64).
const PAGES: usize = 70;

/// The noted versions in the database of `dir`, each checked against the document as stored.
fn noted(dir: &Path) -> BTreeMap<DocId, VersionVector> {
    let mut backing = SqliteBacking::open(&dir.join(DATABASE_FILE)).unwrap();
    let mut out = BTreeMap::new();
    for (doc, vv) in backing.versions().unwrap() {
        let stored = backing.load(doc).unwrap().unwrap();
        let d = LoroDoc::new();
        for bytes in stored.snapshot.iter().chain(&stored.updates) {
            d.import(bytes).unwrap();
        }
        let vv = decode_vv(&vv).expect("a noted version decodes");
        assert_eq!(vv, d.oplog_vv(), "the version noted for {doc}");
        out.insert(doc, vv);
    }
    out
}

/// What the core answers the sync connection for every document it holds.
fn answered(w: &World) -> BTreeMap<DocId, VersionVector> {
    let mut replicas = w.core.replicas();
    replicas
        .held()
        .into_iter()
        .map(|doc| (doc, replicas.version(doc).expect("a held document")))
        .collect()
}

#[test]
fn a_database_of_schema_3_keeps_its_pages_and_notes_their_versions_from_then_on() {
    let dir = tempfile::tempdir().unwrap();
    let w = World::on_disk(dir.path(), 1);
    let session = w.session();
    let c = w.course(session, "Analysis");
    let mut pages = vec![c.page];
    w.add(session, c.page, vec![w.stroke(5.0, 5.0)]).unwrap();
    for _ in 1..PAGES {
        let page = DocId(w.id());
        let new_page = Some(NewPage {
            course: c.course,
            section: c.section,
        });
        w.add_to(session, page, new_page, vec![w.stroke(5.0, 5.0)])
            .unwrap();
        pages.push(page);
    }
    let versions = answered(&w);
    assert_eq!(versions.len(), PAGES + 3, "pages, course, library, private");
    drop(w);
    // This build noted the version of every document it saved.
    let all = noted(dir.path());
    for page in &pages {
        assert_eq!(all.get(page), versions.get(page), "page {page}");
    }

    // The same data as the build before left it: schema 3, no table of versions.
    {
        let conn = rusqlite::Connection::open(dir.path().join(DATABASE_FILE)).unwrap();
        conn.execute_batch("DROP TABLE doc_vv; PRAGMA user_version = 3;")
            .unwrap();
    }
    let w = World::on_disk(dir.path(), 2);
    let session = w.session();
    for page in &pages {
        assert_eq!(w.ink(*page).records.len(), 1, "page {page} kept its ink");
    }
    // A connection asks for every version: each is worked out from the document, the same as
    // before, and they are noted in groups, without waiting for a save.
    assert_eq!(answered(&w), versions);
    w.add(session, pages[3], vec![w.stroke(9.0, 9.0)]).unwrap();
    let now = answered(&w);
    assert_ne!(now.get(&pages[3]), versions.get(&pages[3]));
    drop(w);
    let all = noted(dir.path());
    assert_eq!(all.len(), now.len(), "every version is noted now");
    assert_eq!(all, now);

    // The next start reads them and answers the same.
    let w = World::on_disk(dir.path(), 3);
    assert_eq!(answered(&w), now);
}
