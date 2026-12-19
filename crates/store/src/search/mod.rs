//! The search index (architecture §5.3): SQLite FTS5 with trigrams as the candidate filter, and
//! 0.3's rules ([`text`]) for which words match, how a hit scores and what its snippet shows.
//!
//! - `search_doc` says what each document contributes: a course its title, a page the PDF page
//!   behind it. The core writes it in the same transaction as the document change
//!   ([`crate::Op::Index`]), or marks the document as waiting ([`crate::Op::IndexDirty`]) when
//!   it cannot derive it then; `search_dirty` holds those, and the core works through them at
//!   quiet moments. After a crash the index and the waiting documents still match the
//!   documents.
//! - `pdf_text` holds the text of each PDF page line by line with each line's rectangle, as
//!   whoever extracted it handed it over ([`crate::Op::PdfText`]). No document holds it, so it
//!   stays while a page shows the PDF and goes with the last one ([`crate::Op::PdfGc`]).
//! - `search_src` holds one entry per title and per PDF line, as 0.3 did: the tidied text and
//!   its `norm`, every form of every word once between spaces. `search_fts` indexes `norm` by
//!   trigrams; triggers keep it in step. `search_vocab` counts the words, for typo matching.
//! - When the rules change, [`INDEX_VERSION`] rises and the next open marks every indexed
//!   document as waiting for new entries; the old ones answer until then.
//!
//! Note content never leaves this module in an error or a log line.

pub(crate) mod text;

use std::collections::HashMap;
use std::sync::Arc;

use paigares_model::{DocId, Hash, Id};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

use crate::{Db, StoreError};
use text::{Found, Query, Vocab};

/// The version of the indexing rules. Raise it whenever [`text`] changes what an entry holds;
/// the next open indexes every document again in the background.
pub const INDEX_VERSION: u32 = 1;
/// `meta` key: the [`INDEX_VERSION`] of the entries (migration 3 sets 1).
const VERSION_KEY: &str = "search.version";
/// Most characters of one PDF page's text that are indexed; lines past it are left out.
pub const PDF_PAGE_CHARS: usize = 100_000;
/// Most explicit words for one query word in the full-text filter; above it the word filters
/// nothing and only the scoring decides.
const MAX_TERMS: usize = 256;

/// A line of text on a PDF page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdfLine {
    /// The text.
    pub text: String,
    /// Where it is: x0, y0, x1, y1 in points of the PDF page as shown, from its top left.
    pub rect: [i32; 4],
}

/// What a document contributes to the index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IndexSource {
    /// A course's title.
    Title(String),
    /// A page's PDF background: page `page` (from 1) of the PDF stored as `blob`.
    Pdf {
        /// The PDF's hash.
        blob: Hash,
        /// The PDF page, from 1.
        page: u32,
    },
}

/// One document's place in the index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexDoc {
    /// The document: a course, or a page.
    pub owner: DocId,
    /// The course.
    pub course: DocId,
    /// The page.
    pub page: Option<DocId>,
    /// What it contributes.
    pub source: IndexSource,
}

/// What the index holds: every document's place, and the documents it has not caught up with
/// (`true`: the document changed; `false`: only the PDF text it shows).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchState {
    /// Every indexed document.
    pub docs: Vec<IndexDoc>,
    /// The documents waiting.
    pub dirty: Vec<(DocId, bool)>,
}

/// What a hit matched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceKind {
    /// A course title.
    Title,
    /// A line of PDF text.
    Pdf,
    /// One of the caller's labels ([`Label::key`]).
    Label(u32),
}

/// Where a hit is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// The document the hit belongs to (the course, for a label).
    pub owner: DocId,
    /// The course.
    pub course: DocId,
    /// The page.
    pub page: Option<DocId>,
    /// What matched.
    pub kind: PlaceKind,
}

/// A name the caller derives at query time and wants searched with the same rules as titles
/// (a lecture's "Vorlesung 3"). Labels with the same key are one hit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    /// The hit this label belongs to.
    pub key: u32,
    /// Its course.
    pub course: DocId,
    /// The text.
    pub text: String,
}

/// A search.
#[derive(Clone, Copy, Debug)]
pub struct SearchQuery<'a> {
    /// What the person typed.
    pub text: &'a str,
    /// Only this course.
    pub course: Option<DocId>,
    /// Hits to skip.
    pub offset: usize,
    /// Most hits to answer.
    pub limit: usize,
    /// Names searched beside the index.
    pub labels: &'a [Label],
}

/// The order of hits with the same score, from the caller: smaller first. `None` drops the hit
/// (its page is in the trash, for example).
pub type RankKey = [u32; 3];

/// A search hit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    /// Where it is.
    pub place: Place,
    /// 0.3's score with the title bonus; higher is better.
    pub score: i64,
    /// About 120 characters around the first match.
    pub snippet: String,
    /// The matching words in the snippet, `[start, end)` in UTF-16 code units.
    pub marks: Vec<(u32, u32)>,
    /// The PDF line's rectangle.
    pub rect: Option<[i32; 4]>,
}

/// One page of hits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchPage {
    /// The hits from the offset on.
    pub hits: Vec<SearchHit>,
    /// All hits of the query.
    pub total: usize,
}

const KIND_TITLE: i64 = 1;
const KIND_PDF: i64 = 2;

fn id_of(bytes: Vec<u8>) -> rusqlite::Result<Id> {
    <[u8; 16]>::try_from(bytes)
        .map(Id::from_bytes)
        .map_err(|_| rusqlite::Error::InvalidQuery)
}

fn hash_of(bytes: Vec<u8>) -> rusqlite::Result<Hash> {
    <[u8; 32]>::try_from(bytes)
        .map(Hash::from_bytes)
        .map_err(|_| rusqlite::Error::InvalidQuery)
}

/// The lines a document contributes, as stored now.
/// `count` source lines of a document from line `from` on: a title is one line.
fn source_lines(
    tx: &Connection,
    doc: &IndexDoc,
    from: u32,
    count: u32,
) -> rusqlite::Result<Vec<PdfLine>> {
    match &doc.source {
        IndexSource::Title(t) if from == 0 && count > 0 => Ok(vec![PdfLine {
            text: t.clone(),
            rect: [0; 4],
        }]),
        IndexSource::Title(_) => Ok(Vec::new()),
        IndexSource::Pdf { blob, page } => page_lines(tx, *blob, *page, from, count),
    }
}

fn page_lines(
    conn: &Connection,
    pdf: Hash,
    page: u32,
    from: u32,
    count: u32,
) -> rusqlite::Result<Vec<PdfLine>> {
    conn.prepare_cached(
        "SELECT text, x0, y0, x1, y1 FROM pdf_text WHERE pdf = ?1 AND page = ?2
         ORDER BY line LIMIT ?4 OFFSET ?3",
    )?
    .query_map(params![pdf.as_bytes(), page, from, i64::from(count)], |r| {
        Ok(PdfLine {
            text: r.get(0)?,
            rect: [r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?],
        })
    })?
    .collect()
}

/// Removes the entries of `owner` and their words from the vocabulary.
fn drop_entries(tx: &Connection, owner: &[u8]) -> rusqlite::Result<()> {
    let norms: Vec<String> = tx
        .prepare_cached("SELECT norm FROM search_src WHERE owner = ?1")?
        .query_map([owner], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    if norms.is_empty() {
        return Ok(());
    }
    let mut dec = tx.prepare_cached("UPDATE search_vocab SET n = n - 1 WHERE word = ?1")?;
    for norm in &norms {
        for w in text::norm_words(norm) {
            dec.execute([w])?;
        }
    }
    tx.prepare_cached("DELETE FROM search_vocab WHERE n <= 0")?
        .execute([])?;
    tx.prepare_cached("DELETE FROM search_src WHERE owner = ?1")?
        .execute([owner])?;
    Ok(())
}

/// Adds an entry of `owner` for `line`, if it has words.
fn add_entry(tx: &Connection, owner: &[u8], line: &PdfLine, pdf: bool) -> rusqlite::Result<()> {
    let tidy = text::tidy(&line.text);
    let Some(norm) = text::norm(&tidy) else {
        return Ok(());
    };
    let rect = pdf.then_some(line.rect);
    tx.prepare_cached(
        "INSERT INTO search_src(owner, text, norm, x0, y0, x1, y1)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?
    .execute(params![
        owner,
        tidy,
        norm,
        rect.map(|r| r[0]),
        rect.map(|r| r[1]),
        rect.map(|r| r[2]),
        rect.map(|r| r[3])
    ])?;
    let mut inc = tx.prepare_cached(
        "INSERT INTO search_vocab(word, n) VALUES (?1, 1)
         ON CONFLICT(word) DO UPDATE SET n = n + 1",
    )?;
    for w in text::norm_words(&norm) {
        inc.execute([w])?;
    }
    Ok(())
}

fn undirty(tx: &Connection, owner: &[u8]) -> rusqlite::Result<()> {
    tx.prepare_cached("DELETE FROM search_dirty WHERE owner = ?1")?
        .execute([owner])?;
    Ok(())
}

/// The PDF a document showed, as the index has it.
fn shown_pdf(tx: &Connection, owner: &[u8]) -> rusqlite::Result<Option<Hash>> {
    let pdf: Option<Option<Vec<u8>>> = tx
        .prepare_cached("SELECT pdf FROM search_doc WHERE owner = ?1")?
        .query_row([owner], |r| r.get(0))
        .optional()?;
    pdf.flatten().map(hash_of).transpose()
}

/// Writes a document's place in the index and its entries; answers the PDF it showed before,
/// when that was another.
pub(crate) fn index(tx: &Connection, doc: &IndexDoc) -> rusqlite::Result<Option<Hash>> {
    index_lines(tx, doc, 0, u32::MAX, true)
}

/// Writes part of a document's entries (see [`crate::Op::IndexLines`]); answers the PDF it
/// showed before, when that was another.
pub(crate) fn index_lines(
    tx: &Connection,
    doc: &IndexDoc,
    from: u32,
    count: u32,
    last: bool,
) -> rusqlite::Result<Option<Hash>> {
    let owner = doc.owner.0.as_bytes();
    let (kind, title, pdf, pdf_page) = match &doc.source {
        IndexSource::Title(t) => (KIND_TITLE, Some(t.as_str()), None, None),
        IndexSource::Pdf { blob, page } => (KIND_PDF, None, Some(*blob), Some(*page)),
    };
    let mut before = None;
    if from == 0 {
        before = shown_pdf(tx, owner)?;
        tx.prepare_cached(
            "INSERT INTO search_doc(owner, kind, course, page, title, pdf, pdf_page)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(owner) DO UPDATE SET kind = excluded.kind, course = excluded.course,
               page = excluded.page, title = excluded.title, pdf = excluded.pdf,
               pdf_page = excluded.pdf_page",
        )?
        .execute(params![
            owner,
            kind,
            doc.course.0.as_bytes(),
            doc.page.as_ref().map(|p| p.0.as_bytes().as_slice()),
            title,
            pdf.as_ref().map(|p| p.as_bytes().as_slice()),
            pdf_page
        ])?;
        drop_entries(tx, owner)?;
    }
    for line in source_lines(tx, doc, from, count)? {
        add_entry(tx, owner, &line, pdf.is_some())?;
    }
    if last {
        undirty(tx, owner)?;
    }
    Ok(before.filter(|b| Some(*b) != pdf))
}

/// Removes a document from the index; answers the PDF it showed.
pub(crate) fn unindex(tx: &Connection, owner: DocId) -> rusqlite::Result<Option<Hash>> {
    let owner = owner.0.as_bytes();
    let before = shown_pdf(tx, owner)?;
    drop_entries(tx, owner)?;
    tx.prepare_cached("DELETE FROM search_doc WHERE owner = ?1")?
        .execute([owner])?;
    undirty(tx, owner)?;
    Ok(before)
}

/// Marks a document as waiting; a document that changed stays marked so.
pub(crate) fn dirty(tx: &Connection, owner: DocId, reload: bool) -> rusqlite::Result<()> {
    tx.prepare_cached(
        "INSERT INTO search_dirty(owner, reload) VALUES (?1, ?2)
         ON CONFLICT(owner) DO UPDATE SET reload = max(reload, excluded.reload)",
    )?
    .execute(params![owner.0.as_bytes(), reload])?;
    Ok(())
}

/// Stores the lines of PDF pages in place of what those pages had; with `whole`, the text of
/// every other page of the PDF goes. A page keeps lines up to [`PDF_PAGE_CHARS`] characters.
pub(crate) fn pdf_text(
    tx: &Connection,
    pdf: Hash,
    pages: &[(u32, Vec<PdfLine>)],
    whole: bool,
) -> rusqlite::Result<()> {
    let blob = pdf.as_bytes();
    // New text: whatever page showed this PDF before, its text is wanted again.
    tx.prepare_cached("DELETE FROM pdf_gone WHERE pdf = ?1")?
        .execute([blob])?;
    if whole {
        tx.prepare_cached("DELETE FROM pdf_text WHERE pdf = ?1")?
            .execute([blob])?;
    }
    let mut clear = tx.prepare_cached("DELETE FROM pdf_text WHERE pdf = ?1 AND page = ?2")?;
    let mut put = tx.prepare_cached(
        "INSERT INTO pdf_text(pdf, page, line, text, x0, y0, x1, y1)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )?;
    for (page, lines) in pages {
        if !whole {
            clear.execute(params![blob, page])?;
        }
        let mut chars = 0;
        for (n, line) in (0u32..).zip(lines) {
            if line.text.trim().is_empty() {
                continue;
            }
            let left = PDF_PAGE_CHARS - chars;
            if left == 0 {
                break;
            }
            let text: String = line.text.chars().take(left).collect();
            chars += text.chars().count();
            let [x0, y0, x1, y1] = line.rect;
            put.execute(params![blob, page, n, text, x0, y0, x1, y1])?;
        }
    }
    Ok(())
}

/// Deletes the text of the PDFs (`only` these, or all) that no indexed document shows, unless a
/// changed document waits to be indexed: it may show one of them. Then the PDFs of `only` are
/// remembered in `pdf_gone` for the next full sweep. A full sweep keeps the text of the PDFs in
/// `keep` (their blob is stored, so pages may show them later) unless a page showed them and
/// went.
pub(crate) fn pdf_gc(
    tx: &Connection,
    only: Option<&[Hash]>,
    keep: &[Hash],
) -> rusqlite::Result<()> {
    let waiting: bool = tx
        .prepare_cached("SELECT EXISTS(SELECT 1 FROM search_dirty WHERE reload = 1)")?
        .query_row([], |r| r.get(0))?;
    if waiting {
        if let Some(pdfs) = only {
            let mut gone =
                tx.prepare_cached("INSERT INTO pdf_gone(pdf) VALUES (?1) ON CONFLICT DO NOTHING")?;
            for pdf in pdfs {
                gone.execute([pdf.as_bytes()])?;
            }
        }
        return Ok(());
    }
    let mut del = tx.prepare_cached(
        "DELETE FROM pdf_text WHERE pdf = ?1
         AND NOT EXISTS (SELECT 1 FROM search_doc WHERE pdf = ?1)",
    )?;
    match only {
        Some(pdfs) => {
            for pdf in pdfs {
                del.execute([pdf.as_bytes()])?;
            }
        }
        None => {
            let gone: Vec<Hash> = tx
                .prepare_cached("SELECT pdf FROM pdf_gone")?
                .query_map([], |r| hash_of(r.get(0)?))?
                .collect::<Result<_, _>>()?;
            for pdf in orphans(tx)? {
                if gone.contains(&pdf) || !keep.contains(&pdf) {
                    del.execute([pdf.as_bytes()])?;
                }
            }
            tx.prepare_cached("DELETE FROM pdf_gone")?.execute([])?;
        }
    }
    Ok(())
}

/// PDFs with stored text that no indexed document shows.
fn orphans(conn: &Connection) -> rusqlite::Result<Vec<Hash>> {
    conn.prepare_cached(
        "SELECT DISTINCT pdf FROM pdf_text
         WHERE pdf NOT IN (SELECT pdf FROM search_doc WHERE pdf IS NOT NULL) ORDER BY pdf",
    )?
    .query_map([], |r| hash_of(r.get(0)?))?
    .collect()
}

/// Every `search_doc` row.
fn index_docs(conn: &Connection) -> rusqlite::Result<Vec<IndexDoc>> {
    let mut stmt = conn.prepare_cached(
        "SELECT owner, kind, course, page, title, pdf, pdf_page FROM search_doc ORDER BY owner",
    )?;
    let rows = stmt.query_map([], |r| {
        let kind: i64 = r.get(1)?;
        let page: Option<Vec<u8>> = r.get(3)?;
        let source = if kind == KIND_TITLE {
            IndexSource::Title(r.get(4)?)
        } else {
            IndexSource::Pdf {
                blob: hash_of(r.get(5)?)?,
                page: r.get(6)?,
            }
        };
        Ok(IndexDoc {
            owner: DocId(id_of(r.get(0)?)?),
            course: DocId(id_of(r.get(2)?)?),
            page: page.map(id_of).transpose()?.map(DocId),
            source,
        })
    })?;
    rows.collect()
}

/// On open: when the rules changed since the entries were written, every indexed document
/// waits for new entries (the core writes them in the background; the old ones answer until
/// then).
pub(crate) fn upgrade(conn: &Connection) -> Result<(), StoreError> {
    let found: Option<i64> = conn
        .query_row("SELECT v FROM meta WHERE k = ?1", [VERSION_KEY], |r| {
            r.get(0)
        })
        .optional()?;
    if found == Some(i64::from(INDEX_VERSION)) {
        return Ok(());
    }
    let tx = Transaction::new_unchecked(conn, TransactionBehavior::Immediate)?;
    tx.execute(
        "INSERT INTO search_dirty(owner, reload) SELECT owner, 0 FROM search_doc WHERE true
         ON CONFLICT(owner) DO NOTHING",
        [],
    )?;
    tx.execute(
        "INSERT INTO meta(k, v) VALUES (?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.v",
        params![VERSION_KEY, INDEX_VERSION],
    )?;
    tx.commit()?;
    Ok(())
}

/// The best entry of a hit so far: score, rank, place, entry row (none for a label) and the
/// label's text.
struct Best {
    score: i64,
    key: RankKey,
    place: Place,
    row: Option<i64>,
    label: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum HitId {
    Doc(DocId),
    Label(u32),
}

impl Db {
    /// What the index holds and which documents wait.
    pub fn search_state(&self) -> Result<SearchState, StoreError> {
        let conn = self.conn();
        let docs = index_docs(&conn)?;
        let dirty = conn
            .prepare_cached("SELECT owner, reload FROM search_dirty ORDER BY owner")?
            .query_map([], |r| Ok((DocId(id_of(r.get(0)?)?), r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(SearchState { docs, dirty })
    }

    /// The lines stored for page `page` (from 1) of the PDF `pdf`.
    pub fn pdf_page_text(&self, pdf: Hash, page: u32) -> Result<Vec<PdfLine>, StoreError> {
        Ok(page_lines(&self.conn(), pdf, page, 0, u32::MAX)?)
    }

    /// PDFs with stored text that no indexed document shows.
    pub fn pdf_orphans(&self) -> Result<Vec<Hash>, StoreError> {
        Ok(orphans(&self.conn())?)
    }

    /// How many lines of a PDF page are stored.
    pub fn pdf_line_count(&self, pdf: Hash, page: u32) -> Result<u32, StoreError> {
        let n: u32 = self
            .conn()
            .prepare_cached("SELECT count(*) FROM pdf_text WHERE pdf = ?1 AND page = ?2")?
            .query_row(params![pdf.as_bytes(), page], |r| r.get(0))?;
        Ok(n)
    }

    /// PDFs with stored text.
    pub fn pdfs_with_text(&self) -> Result<Vec<Hash>, StoreError> {
        let conn = self.conn();
        let rows = conn
            .prepare("SELECT DISTINCT pdf FROM pdf_text ORDER BY pdf")?
            .query_map([], |r| hash_of(r.get(0)?))?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    /// Runs FTS5's own consistency check of the full-text index against `search_src`, and
    /// checks the word counts.
    pub fn search_integrity_ok(&self) -> Result<bool, StoreError> {
        let conn = self.conn();
        let fts = conn.execute(
            "INSERT INTO search_fts(search_fts, rank) VALUES ('integrity-check', 1)",
            [],
        );
        if fts.is_err() {
            return Ok(false);
        }
        let mut counts: HashMap<String, i64> = HashMap::new();
        let mut stmt = conn.prepare("SELECT norm FROM search_src")?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let norm: String = r.get(0)?;
            for w in text::norm_words(&norm) {
                *counts.entry(w.to_owned()).or_default() += 1;
            }
        }
        let stored: HashMap<String, i64> = conn
            .prepare("SELECT word, n FROM search_vocab")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(stored == counts)
    }

    pub(crate) fn forget_vocab(&self) {
        *self
            .vocab
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }

    fn vocab(&self, conn: &Connection) -> Result<Arc<Vocab>, StoreError> {
        let mut cached = self
            .vocab
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(v) = cached.as_ref() {
            return Ok(v.clone());
        }
        let mut vocab = Vocab::new();
        let mut stmt = conn.prepare_cached("SELECT word FROM search_vocab")?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let w: String = r.get(0)?;
            let mask = text::char_mask(&w);
            vocab.insert(w.into_boxed_str(), mask);
        }
        let vocab = Arc::new(vocab);
        *cached = Some(vocab.clone());
        Ok(vocab)
    }

    /// Searches the index and the query's labels. `rank` orders hits of the same score and
    /// drops those it answers `None` for; then hits come by score, rank and document. A
    /// document is one hit, with its best entry.
    pub fn search(
        &self,
        query: &SearchQuery<'_>,
        rank: &mut dyn FnMut(&Place) -> Option<RankKey>,
    ) -> Result<SearchPage, StoreError> {
        let q = Query::new(query.text);
        if q.words.is_empty() {
            return Ok(SearchPage::default());
        }
        let conn = self.conn();
        let vocab = self.vocab(&conn)?;
        let labels: Vec<(usize, String, String)> = query
            .labels
            .iter()
            .enumerate()
            .filter(|(_, l)| query.course.is_none_or(|c| c == l.course))
            .filter_map(|(i, l)| {
                let tidy = text::tidy(&l.text);
                text::norm(&tidy).map(|norm| (i, tidy, norm))
            })
            .collect();
        let label_vocab: Vocab = labels
            .iter()
            .flat_map(|(_, _, norm)| text::norm_words(norm))
            .map(|w| (Box::from(w), text::char_mask(w)))
            .collect();
        let mut found = q.match_words(&vocab);
        let in_labels = q.match_words(&label_vocab);
        for (f, more) in found.iter_mut().zip(in_labels) {
            for (w, how) in more {
                if f.get(w).is_none_or(|had| how < *had) {
                    f.insert(w, how);
                }
            }
        }
        if found.iter().any(HashMap::is_empty) {
            return Ok(SearchPage::default()); // a word found nowhere
        }
        let mut best: HashMap<HitId, Best> = HashMap::new();
        let mut offer = |id: HitId, b: Best| {
            if best.get(&id).is_none_or(|had| b.score > had.score) {
                best.insert(id, b);
            }
        };
        for (i, tidy, norm) in &labels {
            let l = &query.labels[*i];
            let Some(score) = q.score(norm, tidy, true, &found) else {
                continue;
            };
            let place = Place {
                owner: l.course,
                course: l.course,
                page: None,
                kind: PlaceKind::Label(l.key),
            };
            let Some(key) = rank(&place) else {
                continue;
            };
            offer(
                HitId::Label(l.key),
                Best {
                    score,
                    key,
                    place,
                    row: None,
                    label: Some(*i),
                },
            );
        }
        let filter = fts_filter(&q, &found);
        // Every document's place once (a few thousand rows); the entries then need no join,
        // which a query without a filter would pay on every line. Only documents with a
        // matching line are ranked by the caller.
        let course = query.course;
        let mut places: HashMap<Vec<u8>, Place> = HashMap::new();
        {
            let mut docs =
                conn.prepare_cached("SELECT owner, kind, course, page FROM search_doc")?;
            let mut rows = docs.query([])?;
            while let Some(r) = rows.next()? {
                let owner: Vec<u8> = r.get(0)?;
                let page: Option<Vec<u8>> = r.get(3)?;
                let place = Place {
                    owner: DocId(id_of(owner.clone())?),
                    course: DocId(id_of(r.get(2)?)?),
                    page: page.map(id_of).transpose()?.map(DocId),
                    kind: if r.get::<_, i64>(1)? == KIND_TITLE {
                        PlaceKind::Title
                    } else {
                        PlaceKind::Pdf
                    },
                };
                if course.is_none_or(|c| c == place.course) {
                    places.insert(owner, place);
                }
            }
        }
        let mut ranked: HashMap<DocId, Option<RankKey>> = HashMap::new();
        let sql = format!(
            "SELECT s.id, s.owner, s.norm, CASE WHEN ?2 THEN s.text ELSE '' END FROM {}",
            if filter.is_some() {
                "search_fts f JOIN search_src s ON s.id = f.rowid WHERE search_fts MATCH ?1"
            } else {
                "search_src s WHERE ?1 IS NULL"
            },
        );
        let mut stmt = conn.prepare_cached(&sql)?;
        let mut rows = stmt.query(params![filter, q.words.len() > 1])?;
        while let Some(r) = rows.next()? {
            let owner = r.get_ref(1)?.as_blob().map_err(rusqlite::Error::from)?;
            let Some(&place) = places.get(owner) else {
                continue;
            };
            // A page has its best line already: no other line can beat it.
            if best
                .get(&HitId::Doc(place.owner))
                .is_some_and(|b| b.score >= text::SCORE_MAX)
            {
                continue;
            }
            let norm = r.get_ref(2)?.as_str().map_err(rusqlite::Error::from)?;
            let full = r.get_ref(3)?.as_str().map_err(rusqlite::Error::from)?;
            let title = place.kind == PlaceKind::Title;
            let Some(score) = q.score(norm, full, title, &found) else {
                continue;
            };
            let key = *ranked.entry(place.owner).or_insert_with(|| rank(&place));
            let Some(key) = key else {
                continue;
            };
            let id = HitId::Doc(place.owner);
            if best.get(&id).is_none_or(|had| score > had.score) {
                best.insert(
                    id,
                    Best {
                        score,
                        key,
                        place,
                        row: Some(r.get(0)?),
                        label: None,
                    },
                );
            }
        }
        drop(rows);
        let mut hits: Vec<(HitId, Best)> = best.into_iter().collect();
        let order = |(ia, a): &(HitId, Best), (ib, b): &(HitId, Best)| {
            b.score
                .cmp(&a.score)
                .then_with(|| a.key.cmp(&b.key))
                .then_with(|| a.place.owner.cmp(&b.place.owner))
                .then_with(|| match (ia, ib) {
                    (HitId::Label(x), HitId::Label(y)) => x.cmp(y),
                    (HitId::Label(_), HitId::Doc(_)) => std::cmp::Ordering::Less,
                    (HitId::Doc(_), HitId::Label(_)) => std::cmp::Ordering::Greater,
                    (HitId::Doc(_), HitId::Doc(_)) => std::cmp::Ordering::Equal,
                })
        };
        let total = hits.len();
        // Only the hits up to the end of the asked page need their order.
        let end = query.offset.saturating_add(query.limit).min(total);
        if end > 0 && end < total {
            hits.select_nth_unstable_by(end - 1, order);
            hits.truncate(end);
        }
        hits.sort_by(order);
        let mut entry =
            conn.prepare_cached("SELECT text, x0, y0, x1, y1 FROM search_src WHERE id = ?1")?;
        let mut out = Vec::new();
        for (_, b) in hits.into_iter().skip(query.offset).take(query.limit) {
            let (full, rect) = match (b.row, b.label) {
                (Some(row), _) => entry.query_row([row], |r| {
                    let x0: Option<i32> = r.get(1)?;
                    let rect = match x0 {
                        Some(x0) => Some([x0, r.get(2)?, r.get(3)?, r.get(4)?]),
                        None => None,
                    };
                    Ok((r.get::<_, String>(0)?, rect))
                })?,
                (None, Some(i)) => (text::tidy(&query.labels[i].text), None),
                (None, None) => continue,
            };
            let (snippet, marks) = Query::snippet(&full, &found);
            out.push(SearchHit {
                place: b.place,
                score: b.score,
                snippet,
                marks,
                rect,
            });
        }
        Ok(SearchPage { hits: out, total })
    }
}

/// The FTS5 expression that finds every entry a query can match: per query word, its spellings
/// as substrings (four letters or more: the word, its start or inside a longer word) or word
/// starts (shorter), and the typo matches as whole words; the words joined by AND. `None` when
/// no word can filter (each matches too many short words).
fn fts_filter(q: &Query, found: &[Found]) -> Option<String> {
    let mut parts = Vec::new();
    for (variants, f) in q.words.iter().zip(found) {
        let covers = |w: &str| {
            variants.iter().any(|v| {
                let n = v.chars().count();
                (n >= 4 && w.contains(v.as_str()))
                    || ((2..4).contains(&n) && w.starts_with(v.as_str()))
            })
        };
        let mut terms: Vec<String> = Vec::new();
        for v in variants {
            match v.chars().count() {
                n if n >= 4 => terms.push(format!("\"{v}\"")),
                2..=3 => terms.push(format!("\" {v}\"")),
                _ => {}
            }
        }
        // The rest: whole short words, and for a typo the start of the word it matched, which
        // many compounds share ("wahrscheinlichkiet" matches every "wahrscheinlichkeit…").
        let mut rest: Vec<String> = Vec::new();
        for (w, how) in f.iter().filter(|(w, _)| !covers(w)) {
            let start = (how.0 == 3)
                .then(|| {
                    variants
                        .iter()
                        .filter_map(|v| {
                            let k = if v.chars().count() <= 7 { 1 } else { 2 };
                            text::fuzzy_prefix_end(v, w, k)
                        })
                        .min()
                        .map(|(_, end)| w.chars().take(end).collect::<String>())
                })
                .flatten();
            rest.push(match start {
                Some(start) if start.chars().count() >= 2 => format!(" {start}"),
                _ => format!(" {w} "),
            });
        }
        rest.sort_unstable();
        // A start makes every longer term that begins with it redundant.
        let mut kept: Vec<String> = Vec::new();
        for t in rest {
            let covered = kept
                .last()
                .is_some_and(|k| !k.ends_with(' ') && t.starts_with(k.as_str()));
            if !covered {
                kept.push(t);
            }
        }
        if kept.len() > MAX_TERMS {
            continue;
        }
        terms.extend(kept.into_iter().map(|t| format!("\"{t}\"")));
        if !terms.is_empty() {
            parts.push(format!("({})", terms.join(" OR ")));
        }
    }
    (!parts.is_empty()).then(|| parts.join(" AND "))
}

#[cfg(test)]
mod tests;
