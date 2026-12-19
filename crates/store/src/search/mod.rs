//! The search index (architecture §5.3): SQLite FTS5 with trigrams as the candidate filter, and
//! 0.3's rules ([`text`]) for which words match, how a hit scores and what its snippet shows.
//!
//! - `search_doc` says what each document contributes: a course its title, a page the text of
//!   its PDF page. The core writes it in the same transaction as the document change
//!   ([`crate::Op::Index`]), so after a crash the index matches the documents. It is derived
//!   data: [`Db::rebuild_search`] replaces it from the documents.
//! - `pdf_text` holds the text of each PDF page as whoever extracted it handed it over
//!   ([`crate::Op::PdfText`]). It is source data: no document holds it, so a rebuild keeps it.
//! - `search_src` holds one entry per document: the tidied text and its `norm`, every form of
//!   every word once between spaces. `search_fts` indexes `norm` by trigrams; triggers keep it in
//!   step. `search_vocab` counts the words, for typo matching.
//! - When the rules change, [`INDEX_VERSION`] rises and the next open derives the entries again
//!   from `search_doc` and `pdf_text`, without the documents.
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
/// the next open derives every entry again.
pub const INDEX_VERSION: u32 = 1;
/// `meta` key: the [`INDEX_VERSION`] of the entries. Absent until the first build from the
/// documents.
const VERSION_KEY: &str = "search.version";
/// Most characters of one PDF page's text that are indexed.
pub const PDF_PAGE_CHARS: usize = 100_000;
/// Most explicit words for one query word in the full-text filter; above it the word filters
/// nothing and only the scoring decides.
const MAX_TERMS: usize = 256;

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

/// Where a hit is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// The document the hit belongs to.
    pub owner: DocId,
    /// The course.
    pub course: DocId,
    /// The page.
    pub page: Option<DocId>,
    /// The hit is a course title; otherwise PDF text.
    pub title: bool,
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

/// The text a document contributes, as stored now.
fn source_text(tx: &Connection, doc: &IndexDoc) -> rusqlite::Result<Option<String>> {
    match &doc.source {
        IndexSource::Title(t) => Ok(Some(t.clone())),
        IndexSource::Pdf { blob, page } => tx
            .prepare_cached("SELECT text FROM pdf_text WHERE pdf = ?1 AND page = ?2")?
            .query_row(params![blob.as_bytes(), page], |r| r.get(0))
            .optional(),
    }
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

/// Adds the entry of `owner` for `raw`, if it has words.
fn add_entry(tx: &Connection, owner: &[u8], raw: &str) -> rusqlite::Result<()> {
    let tidy = text::tidy(raw);
    let Some(norm) = text::norm(&tidy) else {
        return Ok(());
    };
    tx.prepare_cached("INSERT INTO search_src(owner, text, norm) VALUES (?1, ?2, ?3)")?
        .execute(params![owner, tidy, norm])?;
    let mut inc = tx.prepare_cached(
        "INSERT INTO search_vocab(word, n) VALUES (?1, 1)
         ON CONFLICT(word) DO UPDATE SET n = n + 1",
    )?;
    for w in text::norm_words(&norm) {
        inc.execute([w])?;
    }
    Ok(())
}

/// Writes a document's place in the index and its entry.
pub(crate) fn index(tx: &Connection, doc: &IndexDoc) -> rusqlite::Result<()> {
    let owner = doc.owner.0.as_bytes();
    let (kind, title, pdf, pdf_page) = match &doc.source {
        IndexSource::Title(t) => (KIND_TITLE, Some(t.as_str()), None, None),
        IndexSource::Pdf { blob, page } => (KIND_PDF, None, Some(blob.as_bytes()), Some(*page)),
    };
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
        pdf.map(|p| p.as_slice()),
        pdf_page
    ])?;
    drop_entries(tx, owner)?;
    if let Some(raw) = source_text(tx, doc)? {
        add_entry(tx, owner, &raw)?;
    }
    Ok(())
}

/// Removes a document from the index.
pub(crate) fn unindex(tx: &Connection, owner: DocId) -> rusqlite::Result<()> {
    let owner = owner.0.as_bytes();
    drop_entries(tx, owner)?;
    tx.prepare_cached("DELETE FROM search_doc WHERE owner = ?1")?
        .execute([owner])?;
    Ok(())
}

/// Stores the text of every page of a PDF (page 1 first) in place of what was there, and
/// indexes it again for every page that shows the PDF.
pub(crate) fn pdf_text(tx: &Connection, pdf: Hash, pages: &[String]) -> rusqlite::Result<()> {
    let blob = pdf.as_bytes();
    tx.prepare_cached("DELETE FROM pdf_text WHERE pdf = ?1")?
        .execute([blob])?;
    let mut put = tx.prepare_cached("INSERT INTO pdf_text(pdf, page, text) VALUES (?1, ?2, ?3)")?;
    for (n, page) in (1u32..).zip(pages) {
        let cut: String = page.chars().take(PDF_PAGE_CHARS).collect();
        if !cut.trim().is_empty() {
            put.execute(params![blob, n, cut])?;
        }
    }
    let docs = index_docs(tx, Some(pdf))?;
    for doc in &docs {
        index(tx, doc)?;
    }
    Ok(())
}

/// Replaces the whole index by `docs` and marks it built with the current rules.
pub(crate) fn rebuild(tx: &Connection, docs: &[IndexDoc]) -> rusqlite::Result<()> {
    tx.execute("DELETE FROM search_doc", [])?;
    clear(tx)?;
    for doc in docs {
        index(tx, doc)?;
    }
    set_version(tx)
}

/// Every `search_doc` row, or those showing the PDF `pdf`.
fn index_docs(conn: &Connection, pdf: Option<Hash>) -> rusqlite::Result<Vec<IndexDoc>> {
    let mut stmt = conn.prepare_cached(
        "SELECT owner, kind, course, page, title, pdf, pdf_page FROM search_doc
         WHERE ?1 IS NULL OR pdf = ?1 ORDER BY owner",
    )?;
    let rows = stmt.query_map([pdf.as_ref().map(|h| h.as_bytes().as_slice())], |r| {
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

fn clear(tx: &Connection) -> rusqlite::Result<()> {
    tx.execute_batch(
        "DELETE FROM search_src; DELETE FROM search_vocab;
         INSERT INTO search_fts(search_fts) VALUES ('rebuild');",
    )
}

fn set_version(tx: &Connection) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO meta(k, v) VALUES (?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.v",
        params![VERSION_KEY, INDEX_VERSION],
    )?;
    Ok(())
}

/// On open: derives every entry again when the rules changed since they were written.
pub(crate) fn upgrade(conn: &Connection) -> Result<(), StoreError> {
    let found: Option<i64> = conn
        .query_row("SELECT v FROM meta WHERE k = ?1", [VERSION_KEY], |r| {
            r.get(0)
        })
        .optional()?;
    match found {
        None => Ok(()),
        Some(v) if v == i64::from(INDEX_VERSION) => Ok(()),
        Some(_) => {
            let tx = Transaction::new_unchecked(conn, TransactionBehavior::Immediate)?;
            let docs = index_docs(&tx, None)?;
            rebuild(&tx, &docs)?;
            tx.commit()?;
            Ok(())
        }
    }
}

impl Db {
    /// What the index holds: every document's place, or `None` when it was never built from the
    /// documents (a database from before the index); then the caller builds it with
    /// [`Db::rebuild_search`].
    pub fn search_index(&self) -> Result<Option<Vec<IndexDoc>>, StoreError> {
        let conn = self.conn();
        let built: Option<i64> = conn
            .query_row("SELECT v FROM meta WHERE k = ?1", [VERSION_KEY], |r| {
                r.get(0)
            })
            .optional()?;
        if built.is_none() {
            return Ok(None);
        }
        Ok(Some(index_docs(&conn, None)?))
    }

    /// Replaces the whole index by `docs`, in one transaction (also [`crate::Op::RebuildSearch`]
    /// in a group). The PDF texts stay.
    pub fn rebuild_search(&self, docs: &[IndexDoc]) -> Result<(), StoreError> {
        self.apply(&[crate::Op::RebuildSearch(docs.to_vec())])
    }

    /// The text stored for page `page` (from 1) of the PDF `pdf`.
    pub fn pdf_page_text(&self, pdf: Hash, page: u32) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn()
            .query_row(
                "SELECT text FROM pdf_text WHERE pdf = ?1 AND page = ?2",
                params![pdf.as_bytes(), page],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Runs FTS5's own consistency check of the full-text index against `search_src`.
    pub fn search_integrity_ok(&self) -> Result<bool, StoreError> {
        let conn = self.conn();
        let fts = conn.execute(
            "INSERT INTO search_fts(search_fts, rank) VALUES ('integrity-check', 1)",
            [],
        );
        if fts.is_err() {
            return Ok(false);
        }
        // Every word count matches the entries.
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

    /// Searches the index. `rank` orders hits of the same score and drops those it answers
    /// `None` for; then hits come by score, rank and document.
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
        let found = q.match_words(&vocab);
        if found.iter().any(HashMap::is_empty) {
            return Ok(SearchPage::default()); // a word found nowhere
        }
        let filter = fts_filter(&q, &found);
        let sql = format!(
            "SELECT s.id, s.owner, s.norm, CASE WHEN ?3 THEN s.text ELSE '' END,
                    d.kind, d.course, d.page
             FROM {} JOIN search_doc d ON d.owner = s.owner
             WHERE (?2 IS NULL OR d.course = ?2) {}",
            if filter.is_some() {
                "search_fts f JOIN search_src s ON s.id = f.rowid"
            } else {
                "search_src s"
            },
            if filter.is_some() {
                "AND search_fts MATCH ?1"
            } else {
                "AND ?1 IS NULL"
            },
        );
        let mut stmt = conn.prepare(&sql)?;
        let course = query.course.map(|c| *c.0.as_bytes());
        let mut rows = stmt.query(params![
            filter,
            course.as_ref().map(|c| c.as_slice()),
            q.words.len() > 1
        ])?;
        // (score, rank, owner) and the entry's row id, best per owner.
        let mut best: HashMap<DocId, (i64, RankKey, Place, i64)> = HashMap::new();
        while let Some(r) = rows.next()? {
            let id: i64 = r.get(0)?;
            let norm: String = r.get(2)?;
            let full: String = r.get(3)?;
            let kind: i64 = r.get(4)?;
            let page: Option<Vec<u8>> = r.get(6)?;
            let place = Place {
                owner: DocId(id_of(r.get(1)?)?),
                course: DocId(id_of(r.get(5)?)?),
                page: page.map(id_of).transpose()?.map(DocId),
                title: kind == KIND_TITLE,
            };
            let Some(score) = q.score(&norm, &full, place.title, &found) else {
                continue;
            };
            let Some(key) = rank(&place) else {
                continue;
            };
            let better = best.get(&place.owner).is_none_or(|b| score > b.0);
            if better {
                best.insert(place.owner, (score, key, place, id));
            }
        }
        drop(rows);
        let mut hits: Vec<(i64, RankKey, Place, i64)> = best.into_values().collect();
        hits.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.owner.cmp(&b.2.owner))
        });
        let total = hits.len();
        let mut text_of = conn.prepare_cached("SELECT text FROM search_src WHERE id = ?1")?;
        let mut out = Vec::new();
        for (score, _, place, id) in hits.into_iter().skip(query.offset).take(query.limit) {
            let full: String = text_of.query_row([id], |r| r.get(0))?;
            let (snippet, marks) = Query::snippet(&full, &found);
            out.push(SearchHit {
                place,
                score,
                snippet,
                marks,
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
