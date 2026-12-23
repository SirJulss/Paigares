//! Documents in SQLite: a catalogue row per document, an append-only tail of updates, and a
//! snapshot that replaces the tail from time to time.
//!
//! Crash safety rests on two rules. Everything a group of commands changes goes into one
//! transaction ([`Db::apply`]), so after `kill -9` a stroke is either there with its page
//! summary or not there at all, and a step over two pages is on both or on neither. And updates
//! are never rewritten: a snapshot is written and the updates it covers are deleted in one
//! transaction ([`Db::compact`]).

use paigares_model::{DocId, Hash, Id};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};

use crate::search::{self, IndexDoc, PdfLine};
use crate::{Db, Seq, StoreError, Stored, UpdateMeta};

/// A document in the catalogue: everything about it except its content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DocRow {
    /// The document.
    pub id: DocId,
    /// Its kind, as the caller numbers kinds.
    pub kind: u8,
    /// The document it belongs to: a page's course.
    pub parent: Option<DocId>,
    /// The last sequence number an update of this document got.
    pub seq: Seq,
    /// The last update the snapshot contains.
    pub snap_seq: Seq,
    /// Updates stored after the snapshot.
    pub tail_n: u32,
    /// Their size in bytes.
    pub tail_bytes: u64,
    /// The change counter of a page.
    pub rev: u64,
    /// Strokes on a page.
    pub strokes: u32,
    /// The lowest ink point of a page in page units.
    pub ink_bottom: f32,
    /// Last change, in ms since the Unix epoch.
    pub updated: u64,
    /// The server's change counter after the document's last change (0 on devices).
    pub hub_seq: u64,
}

/// One write of a group; [`Db::apply`] runs a list of them in one transaction.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// Adds a document to the catalogue. Creating one that exists changes nothing.
    Create {
        /// The document.
        doc: DocId,
        /// Its kind.
        kind: u8,
        /// The document it belongs to.
        parent: Option<DocId>,
        /// Now, in ms since the Unix epoch.
        at: u64,
    },
    /// Appends an update to a document's tail.
    Append {
        /// The document.
        doc: DocId,
        /// The update bytes.
        data: Vec<u8>,
        /// Who produced it and when.
        meta: UpdateMeta,
    },
    /// Sets the summary of a document.
    Summary {
        /// The document.
        doc: DocId,
        /// The change counter.
        rev: u64,
        /// Strokes on the page.
        strokes: u32,
        /// The lowest ink point.
        ink_bottom: f32,
        /// Last change, in ms since the Unix epoch.
        updated: u64,
    },
    /// Sets the server's change counter of a document.
    HubSeq {
        /// The document.
        doc: DocId,
        /// The counter after its last change.
        seq: u64,
    },
    /// Notes the version vector of a document as it is after every update appended so far
    /// (this group's included, so it comes after them). The bytes are the caller's.
    Version {
        /// The document.
        doc: DocId,
        /// Its encoded version vector.
        vv: Vec<u8>,
    },
    /// Deletes a document with its snapshot and updates, for good.
    Delete {
        /// The document.
        doc: DocId,
    },
    /// Sets a device setting.
    KvPut {
        /// The key.
        key: String,
        /// The value.
        value: Vec<u8>,
    },
    /// Sets what a document contributes to the search index; it is no longer waiting.
    Index(IndexDoc),
    /// Writes part of a document's entries: its place and the first lines when `from` is 0
    /// (the old entries go), then `count` lines of the page from line `from` on. With `last` the
    /// document no longer waits; otherwise it still does, and the next part follows. A large
    /// page so is indexed in short transactions.
    IndexLines {
        /// The document's place and source.
        doc: IndexDoc,
        /// The first line (0 starts over).
        from: u32,
        /// How many lines.
        count: u32,
        /// The document is complete with this part.
        last: bool,
    },
    /// Removes a document from the search index; it is no longer waiting.
    Unindex {
        /// The document.
        doc: DocId,
    },
    /// Marks a document as one the search index has not caught up with.
    IndexDirty {
        /// The document.
        doc: DocId,
        /// The document changed (otherwise only the text it shows).
        reload: bool,
    },
    /// Stores the text of PDF pages line by line, in place of what those pages had. The
    /// caller marks the documents that show them ([`Op::IndexDirty`]).
    PdfText {
        /// The PDF's hash.
        pdf: Hash,
        /// Pages (from 1) and their lines.
        pages: Vec<(u32, Vec<PdfLine>)>,
        /// The pages are all of the PDF: text of other pages goes.
        whole: bool,
    },
    /// Deletes the text of every PDF that no indexed page shows, unless documents wait to be
    /// indexed again (one of them may show it). The text of a PDF in `keep` stays (its blob is
    /// stored: pages may show it later), unless a page showed it and went.
    PdfGc {
        /// PDFs whose text stays though no page shows them.
        keep: Vec<Hash>,
    },
}

fn id_of(bytes: Vec<u8>) -> rusqlite::Result<Id> {
    <[u8; 16]>::try_from(bytes)
        .map(Id::from_bytes)
        .map_err(|_| rusqlite::Error::InvalidQuery)
}

impl Db {
    /// The catalogue: every document without its content.
    pub fn docs(&self) -> Result<Vec<DocRow>, StoreError> {
        let conn = self.conn();
        let mut stmt = conn.prepare_cached(
            "SELECT id, kind, parent, seq, snap_seq, tail_n, tail_bytes, rev, strokes, ink_bottom,
                    updated, hub_seq FROM docs",
        )?;
        let rows = stmt.query_map([], |r| {
            let parent: Option<Vec<u8>> = r.get(2)?;
            Ok(DocRow {
                id: DocId(id_of(r.get(0)?)?),
                kind: r.get(1)?,
                parent: parent.map(id_of).transpose()?.map(DocId),
                seq: Seq(r.get::<_, i64>(3)? as u64),
                snap_seq: Seq(r.get::<_, i64>(4)? as u64),
                tail_n: r.get(5)?,
                tail_bytes: r.get::<_, i64>(6)? as u64,
                rev: r.get::<_, i64>(7)? as u64,
                strokes: r.get(8)?,
                ink_bottom: r.get::<_, f64>(9)? as f32,
                updated: r.get::<_, i64>(10)? as u64,
                hub_seq: r.get::<_, i64>(11)? as u64,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The noted version vector of every document that got no update since it was noted
    /// ([`Op::Version`]). A document missing here has to be loaded to learn its version.
    pub fn versions(&self) -> Result<Vec<(DocId, Vec<u8>)>, StoreError> {
        let conn = self.conn();
        let mut stmt = conn.prepare_cached(
            "SELECT v.doc, v.vv FROM doc_vv v JOIN docs d ON d.id = v.doc WHERE v.seq = d.seq",
        )?;
        let rows = stmt.query_map([], |r| Ok((DocId(id_of(r.get(0)?)?), r.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The snapshot and update tail of a document, or `None` when it is not in the catalogue.
    pub fn load_doc(&self, doc: DocId) -> Result<Option<Stored>, StoreError> {
        let conn = self.conn();
        let head: Option<(Option<Vec<u8>>, i64)> = conn
            .prepare_cached("SELECT snapshot, snap_seq FROM docs WHERE id = ?1")?
            .query_row([doc.0.as_bytes()], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let Some((snapshot, snap_seq)) = head else {
            return Ok(None);
        };
        let mut stmt =
            conn.prepare_cached("SELECT seq, data FROM updates WHERE doc = ?1 ORDER BY seq")?;
        let updates = stmt
            .query_map([doc.0.as_bytes()], |r| {
                Ok((Seq(r.get::<_, i64>(0)? as u64), r.get(1)?))
            })?
            .collect::<Result<_, _>>()?;
        Ok(Some(Stored {
            snapshot,
            snap_seq: Seq(snap_seq as u64),
            updates,
        }))
    }

    /// Runs a group of writes in one transaction. When this returns `Ok`, all of them are on
    /// disk (WAL, `synchronous=FULL`: one fsync for the group); on an error none of them is.
    pub fn apply(&self, ops: &[Op]) -> Result<(), StoreError> {
        if ops.is_empty() {
            return Ok(());
        }
        let mut conn = self.conn();
        let tx = Transaction::new(&mut conn, TransactionBehavior::Immediate)?;
        // PDFs that lost a page showing them: their text goes at the end unless another
        // page shows them by then (a document written again in the same group).
        let mut gone = Vec::new();
        for op in ops {
            apply_one(&tx, op, &mut gone)?;
        }
        if !gone.is_empty() {
            search::pdf_gc(&tx, Some(&gone), &[])?;
        }
        tx.commit()?;
        drop(conn);
        let searched = |op: &Op| {
            matches!(
                op,
                Op::Index(_)
                    | Op::IndexLines { .. }
                    | Op::Unindex { .. }
                    | Op::PdfGc { .. }
                    | Op::Delete { .. }
            )
        };
        if ops.iter().any(searched) {
            self.forget_vocab();
        }
        Ok(())
    }

    /// Replaces the updates of `doc` up to `through` by `snapshot`, in one transaction. The
    /// snapshot must contain exactly those updates (and any earlier snapshot).
    pub fn compact(
        &self,
        doc: DocId,
        snapshot: &[u8],
        shallow: bool,
        through: Seq,
    ) -> Result<(), StoreError> {
        let mut conn = self.conn();
        let tx = Transaction::new(&mut conn, TransactionBehavior::Immediate)?;
        let id = doc.0.as_bytes();
        let through = through.0 as i64;
        tx.execute(
            "DELETE FROM updates WHERE doc = ?1 AND seq <= ?2",
            params![id, through],
        )?;
        let (tail_n, tail_bytes): (i64, i64) = tx.query_row(
            "SELECT count(*), coalesce(sum(length(data)), 0) FROM updates WHERE doc = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let changed = tx.execute(
            "UPDATE docs SET snapshot = ?2, snap_seq = ?3, shallow = ?4, tail_n = ?5,
                    tail_bytes = ?6, bytes = ?7 WHERE id = ?1",
            params![
                id,
                snapshot,
                through,
                shallow,
                tail_n,
                tail_bytes,
                snapshot.len() as i64 + tail_bytes
            ],
        )?;
        if changed == 0 {
            return Err(StoreError::UnknownDoc(doc));
        }
        tx.commit()?;
        Ok(())
    }

    /// Replaces every stored update of `doc` by `snapshot`, which must contain all of them.
    /// The caller is the only writer, so "all" is what it has applied so far.
    pub fn compact_head(&self, doc: DocId, snapshot: &[u8]) -> Result<(), StoreError> {
        let seq: Option<i64> = self
            .conn()
            .prepare_cached("SELECT seq FROM docs WHERE id = ?1")?
            .query_row([doc.0.as_bytes()], |r| r.get(0))
            .optional()?;
        match seq {
            Some(seq) => self.compact(doc, snapshot, false, Seq(seq as u64)),
            None => Err(StoreError::UnknownDoc(doc)),
        }
    }

    /// Runs SQLite's `integrity_check`; `Ok(false)` means the file is damaged.
    pub fn integrity_ok(&self) -> Result<bool, StoreError> {
        let answer: String = self
            .conn()
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        Ok(answer == "ok")
    }
}

fn apply_one(tx: &Transaction<'_>, op: &Op, gone: &mut Vec<Hash>) -> Result<(), StoreError> {
    match op {
        Op::Create {
            doc,
            kind,
            parent,
            at,
        } => {
            tx.prepare_cached(
                "INSERT INTO docs(id, kind, parent, updated) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO NOTHING",
            )?
            .execute(params![
                doc.0.as_bytes(),
                kind,
                parent.as_ref().map(|p| p.0.as_bytes().as_slice()),
                *at as i64
            ])?;
        }
        Op::Append { doc, data, meta } => {
            let id = doc.0.as_bytes();
            let seq: Option<i64> = tx
                .prepare_cached(
                    "UPDATE docs SET seq = seq + 1, tail_n = tail_n + 1,
                            tail_bytes = tail_bytes + ?2, bytes = bytes + ?2
                     WHERE id = ?1 RETURNING seq",
                )?
                .query_row(params![id, data.len() as i64], |r| r.get(0))
                .optional()?;
            let Some(seq) = seq else {
                return Err(StoreError::UnknownDoc(*doc));
            };
            tx.prepare_cached(
                "INSERT INTO updates(doc, seq, data, peer, at) VALUES (?1, ?2, ?3, ?4, ?5)",
            )?
            .execute(params![id, seq, data, meta.peer as i64, meta.at_ms as i64])?;
        }
        Op::Summary {
            doc,
            rev,
            strokes,
            ink_bottom,
            updated,
        } => {
            let changed = tx
                .prepare_cached(
                    "UPDATE docs SET rev = ?2, strokes = ?3, ink_bottom = ?4, updated = ?5
                     WHERE id = ?1",
                )?
                .execute(params![
                    doc.0.as_bytes(),
                    *rev as i64,
                    strokes,
                    f64::from(*ink_bottom),
                    *updated as i64
                ])?;
            if changed == 0 {
                return Err(StoreError::UnknownDoc(*doc));
            }
        }
        Op::HubSeq { doc, seq } => {
            let changed = tx
                .prepare_cached("UPDATE docs SET hub_seq = ?2 WHERE id = ?1")?
                .execute(params![doc.0.as_bytes(), *seq as i64])?;
            if changed == 0 {
                return Err(StoreError::UnknownDoc(*doc));
            }
        }
        Op::Version { doc, vv } => {
            let changed = tx
                .prepare_cached(
                    "INSERT INTO doc_vv(doc, seq, vv) SELECT id, seq, ?2 FROM docs WHERE id = ?1
                     ON CONFLICT(doc) DO UPDATE SET seq = excluded.seq, vv = excluded.vv",
                )?
                .execute(params![doc.0.as_bytes(), vv])?;
            if changed == 0 {
                return Err(StoreError::UnknownDoc(*doc));
            }
        }
        Op::Delete { doc } => {
            let id = doc.0.as_bytes();
            tx.prepare_cached("DELETE FROM updates WHERE doc = ?1")?
                .execute([id])?;
            // A document created again under the same id counts its updates from 1 again.
            tx.prepare_cached("DELETE FROM doc_vv WHERE doc = ?1")?
                .execute([id])?;
            tx.prepare_cached("DELETE FROM docs WHERE id = ?1")?
                .execute([id])?;
            gone.extend(search::unindex(tx, *doc)?);
        }
        Op::Index(doc) => gone.extend(search::index(tx, doc)?),
        Op::IndexLines {
            doc,
            from,
            count,
            last,
        } => gone.extend(search::index_lines(tx, doc, *from, *count, *last)?),
        Op::Unindex { doc } => gone.extend(search::unindex(tx, *doc)?),
        Op::IndexDirty { doc, reload } => search::dirty(tx, *doc, *reload)?,
        Op::PdfText { pdf, pages, whole } => search::pdf_text(tx, *pdf, pages, *whole)?,
        Op::PdfGc { keep } => search::pdf_gc(tx, None, keep)?,
        Op::KvPut { key, value } => {
            tx.prepare_cached(
                "INSERT INTO device_kv(k, v) VALUES (?1, ?2)
                 ON CONFLICT(k) DO UPDATE SET v = excluded.v",
            )?
            .execute(params![key, value])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DeviceKv;

    fn doc(n: u128) -> DocId {
        DocId(Id::from_u128(n))
    }

    fn append(d: DocId, data: &[u8]) -> Op {
        Op::Append {
            doc: d,
            data: data.to_vec(),
            meta: UpdateMeta { peer: 7, at_ms: 9 },
        }
    }

    fn create(d: DocId, parent: Option<DocId>) -> Op {
        Op::Create {
            doc: d,
            kind: 2,
            parent,
            at: 5,
        }
    }

    #[test]
    fn updates_append_in_order_and_survive_a_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let db = Db::open(&path).unwrap();
        assert_eq!(db.load_doc(doc(1)).unwrap(), None);
        db.apply(&[
            create(doc(1), Some(doc(9))),
            append(doc(1), b"a"),
            append(doc(1), b"bc"),
            Op::Summary {
                doc: doc(1),
                rev: 2,
                strokes: 2,
                ink_bottom: 412.5,
                updated: 11,
            },
            Op::HubSeq {
                doc: doc(1),
                seq: 40,
            },
        ])
        .unwrap();
        drop(db);
        let db = Db::open(&path).unwrap();
        let stored = db.load_doc(doc(1)).unwrap().unwrap();
        assert_eq!(stored.snapshot, None);
        assert_eq!(
            stored.updates,
            vec![(Seq(1), b"a".to_vec()), (Seq(2), b"bc".to_vec())]
        );
        let rows = db.docs().unwrap();
        assert_eq!(
            rows,
            vec![DocRow {
                id: doc(1),
                kind: 2,
                parent: Some(doc(9)),
                seq: Seq(2),
                snap_seq: Seq(0),
                tail_n: 2,
                tail_bytes: 3,
                rev: 2,
                strokes: 2,
                ink_bottom: 412.5,
                updated: 11,
                hub_seq: 40,
            }]
        );
        assert!(db.integrity_ok().unwrap());
    }

    #[test]
    fn a_failing_group_changes_nothing() {
        let db = Db::open_in_memory().unwrap();
        db.apply(&[create(doc(1), None), append(doc(1), b"a")])
            .unwrap();
        // The third write names a document that does not exist: the whole group is undone.
        let err = db
            .apply(&[
                append(doc(1), b"b"),
                Op::KvPut {
                    key: "k".into(),
                    value: b"v".to_vec(),
                },
                append(doc(2), b"x"),
            ])
            .unwrap_err();
        assert!(matches!(err, StoreError::UnknownDoc(d) if d == doc(2)));
        assert!(!err.is_full());
        assert_eq!(db.load_doc(doc(1)).unwrap().unwrap().updates.len(), 1);
        assert_eq!(db.get("k").unwrap(), None);
        assert_eq!(db.docs().unwrap()[0].seq, Seq(1));
    }

    #[test]
    fn a_snapshot_replaces_the_tail_it_covers() {
        let db = Db::open_in_memory().unwrap();
        db.apply(&[
            create(doc(1), None),
            append(doc(1), b"a"),
            append(doc(1), b"b"),
            append(doc(1), b"c"),
        ])
        .unwrap();
        db.compact(doc(1), b"SNAP", false, Seq(2)).unwrap();
        let stored = db.load_doc(doc(1)).unwrap().unwrap();
        assert_eq!(stored.snapshot.as_deref(), Some(&b"SNAP"[..]));
        assert_eq!(stored.snap_seq, Seq(2));
        assert_eq!(stored.updates, vec![(Seq(3), b"c".to_vec())]);
        let row = db.docs().unwrap()[0];
        assert_eq!((row.tail_n, row.tail_bytes, row.seq), (1, 1, Seq(3)));
        // Sequence numbers go on after a snapshot.
        db.apply(&[append(doc(1), b"d")]).unwrap();
        assert_eq!(
            db.load_doc(doc(1))
                .unwrap()
                .unwrap()
                .updates
                .last()
                .unwrap()
                .0,
            Seq(4)
        );
        assert!(matches!(
            db.compact(doc(5), b"S", false, Seq(1)),
            Err(StoreError::UnknownDoc(_))
        ));
        db.compact_head(doc(1), b"ALL").unwrap();
        let stored = db.load_doc(doc(1)).unwrap().unwrap();
        assert_eq!((stored.snap_seq, stored.updates.len()), (Seq(4), 0));
        assert!(matches!(
            db.compact_head(doc(5), b"S"),
            Err(StoreError::UnknownDoc(_))
        ));
    }

    #[test]
    fn a_noted_version_counts_until_the_next_update() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let db = Db::open(&path).unwrap();
        let version = |d: DocId, vv: &[u8]| Op::Version {
            doc: d,
            vv: vv.to_vec(),
        };
        db.apply(&[
            create(doc(1), None),
            append(doc(1), b"a"),
            version(doc(1), b"v1"),
            create(doc(2), None),
            append(doc(2), b"b"),
        ])
        .unwrap();
        assert_eq!(db.versions().unwrap(), vec![(doc(1), b"v1".to_vec())]);
        // Folding the tail keeps the version: the content is the same.
        db.compact_head(doc(1), b"ALL").unwrap();
        drop(db);
        let db = Db::open(&path).unwrap();
        assert_eq!(db.versions().unwrap(), vec![(doc(1), b"v1".to_vec())]);
        // An update without a new version: the noted one no longer counts.
        db.apply(&[append(doc(1), b"c")]).unwrap();
        assert_eq!(db.versions().unwrap(), Vec::new());
        db.apply(&[append(doc(1), b"d"), version(doc(1), b"v2")])
            .unwrap();
        assert_eq!(db.versions().unwrap(), vec![(doc(1), b"v2".to_vec())]);
        // Deleted and created again, the document's updates count from 1 again: the old
        // version must not come back with them.
        db.apply(&[
            Op::Delete { doc: doc(1) },
            create(doc(1), None),
            append(doc(1), b"x"),
            append(doc(1), b"y"),
        ])
        .unwrap();
        assert_eq!(db.versions().unwrap(), Vec::new());
        assert!(matches!(
            db.apply(&[version(doc(7), b"v")]),
            Err(StoreError::UnknownDoc(d)) if d == doc(7)
        ));
    }

    #[test]
    fn deleting_a_document_takes_its_updates() {
        let db = Db::open_in_memory().unwrap();
        db.apply(&[
            create(doc(1), None),
            append(doc(1), b"a"),
            create(doc(1), None),
        ])
        .unwrap();
        assert_eq!(db.docs().unwrap().len(), 1, "creating twice is harmless");
        db.apply(&[Op::Delete { doc: doc(1) }]).unwrap();
        assert_eq!(db.load_doc(doc(1)).unwrap(), None);
        let left: i64 = db
            .with_conn(|c| c.query_row("SELECT count(*) FROM updates", [], |r| r.get(0)))
            .unwrap();
        assert_eq!(left, 0);
    }
}
