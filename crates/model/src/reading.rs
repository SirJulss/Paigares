//! Readings and corrections: what a model read from the handwriting, and what the person said
//! about it (plan "Erkennen und Korrigieren"; architecture §4.5; ADR-0011).
//!
//! Both are synced data of the page document:
//!
//! ```text
//! readings     "<region hash, 32 hex>/<model id>"                     → ReadingV1
//! corrections  "<op>:<smallest anchor stroke id>:<correction id>"     → {anchor, payload, by, at}
//! ```
//!
//! - A **reading** belongs to a region: the strokes of one line, formula, label or code block,
//!   named by their [`RegionHash`]. Equal regions on any machine give equal keys, so two devices
//!   never read the same line twice. A reading counts only while a block has that hash.
//! - A **correction** belongs to an [`Anchor`]: the member strokes, their bounding box and the
//!   region hash at the time. It survives a change of the ink (the block then carries a hint),
//!   and no machine overwrites it. Of several corrections of the same op on the same anchor
//!   stroke the newest wins ([`Correction::at`], then the greater correction id); the others
//!   stay in the document. A new correction is always written with a later `at` than the ones
//!   it supersedes, whatever the device's clock says.
//! - Which text a block shows: a `reading` correction beats the reading of the highest-ranked
//!   model (rank from `models/manifest.toml`), which beats the newest.
//!
//! The operations of the Reinschrift panel (`docs/screens/latex-panel.md`) are here too:
//! `reading.accept`, `reading.correct`, `reading.correct_same`, `reading.set_type`,
//! `reading.retry`, and the state of the reader (`reader.status`, `reader.download`,
//! `reader.retry`).

use core::fmt;
use core::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::api::ApiError;
use crate::enums::{BlockType, Lang, RegionKind};
use crate::id::{DeviceId, DocId, Id, SessionId, StrokeId, UserId};
use crate::ops::{PageRect, UndoState};

// ---------------------------------------------------------------------------------------------
// Limits
// ---------------------------------------------------------------------------------------------

/// The format version [`ReadingV1`] writes.
pub const READING_VERSION: u8 = 1;

/// Longest text of a reading, an alternative or a correction, in bytes of UTF-8. A code block
/// of 256 tokens stays far below; a hand-typed `align*` fits.
pub const READING_TEXT_MAX: usize = 16 * 1024;

/// Most alternatives a reading carries (plan: "bis zu 3 Alternativen").
pub const ALTS_MAX: usize = 3;

/// Most token confidences a reading carries: four times the largest token cap of a job (256).
pub const TOKENS_MAX: usize = 1024;

/// Longest model id (`models/manifest.toml`): lower-case letters, digits, `.`, `_` and `-`.
pub const MODEL_ID_MAX: usize = 64;

/// Most member strokes an anchor stores; a larger block keeps its smallest ones.
pub const ANCHOR_STROKES_MAX: usize = 4096;

/// The latest time a reading or a correction can carry, in ms since the Unix epoch: 2^53 − 1,
/// the largest whole number a document value and JavaScript both keep exactly.
pub const TIME_MAX: u64 = (1 << 53) - 1;

/// A token below this confidence (0 to 100) is uncertain, calibrated on the golden set. The plan
/// started with 75 on the bare token probabilities. The readers now count how likely the text
/// goes on as it was read, which is higher for a right reading, and 80 finds more wrong formulas
/// than before with fewer false alarms.
pub const UNCERTAIN_BELOW: u8 = 80;

/// What a check that doubts a reading lowers its confidence to. It stays below 75, so an app
/// from before [`UNCERTAIN_BELOW`] was raised sees the reading as uncertain too.
pub const DOUBTED: u8 = 74;

// ---------------------------------------------------------------------------------------------
// Region hash
// ---------------------------------------------------------------------------------------------

/// A region input hash: BLAKE3 truncated to 128 bits (`paigares_geom::region_hash` computes
/// it). The text form is 32 lower-case hex digits.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(type = "string"))]
pub struct RegionHash(pub [u8; 16]);

impl RegionHash {
    /// Parses 32 lower-case hex digits; nothing else is a region hash, so a key has one form.
    pub fn parse(text: &str) -> Option<RegionHash> {
        let text = text.as_bytes();
        if text.len() != 32 {
            return None;
        }
        let digit = |c: u8| match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            _ => None,
        };
        let mut out = [0u8; 16];
        for (byte, pair) in out.iter_mut().zip(text.chunks_exact(2)) {
            *byte = (digit(pair[0])? << 4) | digit(pair[1])?;
        }
        Some(RegionHash(out))
    }
}

impl fmt::Display for RegionHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for b in self.0 {
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for RegionHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RegionHash({self})")
    }
}

impl Serialize for RegionHash {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for RegionHash {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<RegionHash, D::Error> {
        let text = String::deserialize(d)?;
        RegionHash::parse(&text)
            .ok_or_else(|| serde::de::Error::custom("a region hash is 32 lower-case hex digits"))
    }
}

// ---------------------------------------------------------------------------------------------
// ReadingV1
// ---------------------------------------------------------------------------------------------

/// Who wrote a reading: the home server or a device. The text form is `server` or
/// `device:<device id>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReadBy {
    /// The home server (mode a).
    Server,
    /// A device with a model.
    Device(DeviceId),
}

impl fmt::Display for ReadBy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadBy::Server => f.write_str("server"),
            ReadBy::Device(id) => write!(f, "device:{id}"),
        }
    }
}

impl FromStr for ReadBy {
    type Err = ();

    fn from_str(s: &str) -> Result<ReadBy, ()> {
        if s == "server" {
            return Ok(ReadBy::Server);
        }
        s.strip_prefix("device:")
            .and_then(|id| Id::parse(id).ok())
            .map(|id| ReadBy::Device(DeviceId(id)))
            .ok_or(())
    }
}

impl Serialize for ReadBy {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for ReadBy {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<ReadBy, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(|()| serde::de::Error::custom("neither `server` nor `device:<id>`"))
    }
}

/// One alternative of a reading or a block.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Alt {
    /// The text (LaTeX for formulas).
    pub text: String,
    /// Confidence 0 to 100.
    pub conf: u8,
}

/// What a model read from one region, as it is stored in the page's `readings` map under
/// `"<region hash>/<model>"` (architecture §4.5).
///
/// It is stored as a plain map value through `paigares_doc::value::to_value`, like every other
/// field of a document, not as CBOR bytes (plan, "Entscheidungen beim Bau", 20.12.2026).
/// Unknown fields are ignored when reading, so later versions may add fields. A new
/// [`RegionKind`] or [`Lang`], or any change an older build would misread, raises `v`; a build
/// keeps a reading with a greater `v` untouched and does not show it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReadingV1 {
    /// The format version: [`READING_VERSION`].
    pub v: u8,
    /// The text after cleanup: LaTeX in KaTeX's dialect for formulas, plain text for lines and
    /// labels, source code for code. At most [`READING_TEXT_MAX`] bytes.
    pub text: String,
    /// Mean of `tok`.
    pub conf: u8,
    /// Per token of the model's output how likely the text goes on as it was read, 0 to 100, in
    /// reading order; at most [`TOKENS_MAX`]. The source of the dotted underline.
    #[serde(default)]
    pub tok: Vec<u8>,
    /// Up to [`ALTS_MAX`] alternatives, best first.
    #[serde(default)]
    pub alts: Vec<Alt>,
    /// The model id from `models/manifest.toml`; the same as in the key.
    pub model: String,
    /// The version of the prompt set.
    pub prompt: u16,
    /// The segmentation kernel that cut the region (`paigares_geom::KERNEL`).
    pub kernel: u16,
    /// What the region was read as.
    pub kind: RegionKind,
    /// The language it was read in.
    pub lang: Lang,
    /// Who read it.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub by: ReadBy,
    /// When, in ms since the Unix epoch.
    pub at: u64,
    /// How long the model took, in ms.
    pub ms: u32,
}

/// Whether `id` can be a model id: 1 to [`MODEL_ID_MAX`] of `a-z`, `0-9`, `.`, `_`, `-`. A model
/// id is part of a map key, so it never holds `/` or upper-case letters.
pub fn model_id_valid(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MODEL_ID_MAX
        && id.bytes().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-')
        })
}

impl ReadingV1 {
    /// What is wrong with the reading, if anything: the limits every stored reading keeps.
    pub fn check(&self) -> Result<(), &'static str> {
        if self.v != READING_VERSION {
            return Err("not reading version 1");
        }
        if self.text.len() > READING_TEXT_MAX {
            return Err("the text is too long");
        }
        if self.conf > 100 || self.tok.iter().any(|c| *c > 100) {
            return Err("a confidence is above 100");
        }
        if self.tok.len() > TOKENS_MAX {
            return Err("too many token confidences");
        }
        if self.alts.len() > ALTS_MAX {
            return Err("too many alternatives");
        }
        if self
            .alts
            .iter()
            .any(|a| a.text.len() > READING_TEXT_MAX || a.conf > 100)
        {
            return Err("an alternative is too long or its confidence is above 100");
        }
        if !model_id_valid(&self.model) {
            return Err("the model id is not valid");
        }
        if self.at > TIME_MAX {
            return Err("the time is out of range");
        }
        Ok(())
    }

    /// Whether a token is below [`UNCERTAIN_BELOW`]: the reading is then shown with a dotted
    /// underline and exports as ink until the person confirms it. Without token confidences
    /// the mean decides.
    pub fn is_uncertain(&self) -> bool {
        if self.tok.is_empty() {
            self.conf < UNCERTAIN_BELOW
        } else {
            self.tok.iter().any(|c| *c < UNCERTAIN_BELOW)
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Corrections
// ---------------------------------------------------------------------------------------------

/// What a correction or a mark hangs on: the strokes of a block when it was made.
///
/// After the ink is segmented again, a correction belongs to the block that holds at least half
/// of the anchor's strokes that still exist, or else to the block whose bounding box covers at
/// least half of `bbox`. While that block's region hash differs from `hash`, the ink changed
/// since the correction: it stays and the block carries the hint.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Anchor {
    /// The member strokes, sorted, without repeats: 1 to [`ANCHOR_STROKES_MAX`]. Of a block
    /// with more strokes the anchor keeps the smallest ones ([`Anchor::new`]); the box and the
    /// hash still cover the whole block.
    pub strokes: Vec<StrokeId>,
    /// Their bounding box in page units, after transforms.
    pub bbox: PageRect,
    /// The region input hash of the block at the time.
    pub hash: RegionHash,
}

impl Anchor {
    /// The anchor of a block with these member strokes: sorted, without repeats, and cut to
    /// the [`ANCHOR_STROKES_MAX`] smallest, so a block of any size can be corrected.
    pub fn new(mut strokes: Vec<StrokeId>, bbox: PageRect, hash: RegionHash) -> Anchor {
        strokes.sort_unstable();
        strokes.dedup();
        strokes.truncate(ANCHOR_STROKES_MAX);
        Anchor {
            strokes,
            bbox,
            hash,
        }
    }

    /// The stroke in the correction's key: the smallest member id.
    pub fn key_stroke(&self) -> Option<StrokeId> {
        self.strokes.first().copied()
    }

    /// What is wrong with the anchor, if anything.
    pub fn check(&self) -> Result<(), &'static str> {
        if self.strokes.is_empty() || self.strokes.len() > ANCHOR_STROKES_MAX {
            return Err("an anchor has 1 to 4096 strokes");
        }
        if !self.strokes.windows(2).all(|w| w[0] < w[1]) {
            return Err("the anchor's strokes are not sorted or repeat");
        }
        let r = self.bbox;
        let finite = [r.x, r.y, r.w, r.h]
            .iter()
            .all(|v| v.is_finite() && v.abs() <= 1e6);
        if !finite || r.w < 0.0 || r.h < 0.0 {
            return Err("the anchor's box is not a finite rectangle");
        }
        Ok(())
    }
}

/// What a correction says. The wire and stored name of each op is its `snake_case` name
/// ([`CorrectionOp::name`]); it starts the correction's key.
///
/// Architecture §4.5 names more ops (`split`, `merge`, `lang`, `edge`, `node`, `lock`); they
/// join with their features. A build keeps corrections with an op it does not know and ignores
/// them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum CorrectionOp {
    /// The block reads `text`: a corrected reading, or a confirmed one (Übernehmen stores the
    /// shown text). The block counts as confirmed and exports as typeset text.
    Reading {
        /// The text, at most [`READING_TEXT_MAX`] bytes.
        text: String,
    },
    /// The block is of this type ("Lesen als…").
    Type {
        /// The type.
        block_type: BlockType,
    },
    /// The block stays ink: it is not read and exports as vector ink.
    InkOnly,
}

impl CorrectionOp {
    /// The op's name: `reading`, `type` or `ink_only`.
    pub const fn name(&self) -> &'static str {
        match self {
            CorrectionOp::Reading { .. } => "reading",
            CorrectionOp::Type { .. } => "type",
            CorrectionOp::InkOnly => "ink_only",
        }
    }
}

/// A correction: an op on an anchor, by a person, at a time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Correction {
    /// What it says.
    #[serde(flatten)]
    pub op: CorrectionOp,
    /// The block it was made on.
    pub anchor: Anchor,
    /// Who made it.
    pub by: UserId,
    /// When, in ms since the Unix epoch, and never before a correction it supersedes: the
    /// writer takes the later of its clock and one more than the newest `at` of the same op on
    /// the same anchor stroke (`paigares_doc::page::correction_time`), so a device whose clock
    /// runs behind still wins with its newer correction.
    pub at: u64,
}

impl Correction {
    /// What is wrong with the correction, if anything.
    pub fn check(&self) -> Result<(), &'static str> {
        self.anchor.check()?;
        if self.at > TIME_MAX {
            return Err("the time is out of range");
        }
        match &self.op {
            CorrectionOp::Reading { text } if text.len() > READING_TEXT_MAX => {
                Err("the text is too long")
            }
            _ => Ok(()),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Operations: readings
// ---------------------------------------------------------------------------------------------

/// One block, as a command names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BlockAt {
    /// The page.
    pub page: DocId,
    /// The block: its smallest member stroke, as in [`ReadingAccept`].
    pub anchor: StrokeId,
}

/// Confirms the reading a block shows (Übernehmen): stores it as a `reading` correction with the
/// shown text, so the block counts as confirmed and exports as typeset text. One undo step.
///
/// The person confirms what they saw, so the command names it: a reading that arrived between
/// the last `typeset.get` and the tap (another model, another device) is never confirmed unseen.
///
/// Errors: `not_found` `error.block_not_found` when the stroke is not on the page or belongs
/// to no block; `conflict` `error.reading_no_text` when the block is of a type that has no
/// reading (a drawing, a rule); `conflict` `error.reading_missing` when it shows no reading to
/// confirm; `conflict` `error.reading_changed` when it shows another text than `text` (the UI
/// reloads `typeset.get`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReadingAccept {
    /// The session.
    pub session: SessionId,
    /// The page.
    pub page: DocId,
    /// The block: its smallest member stroke, the first of [`crate::ast::Block::strokes`]. The
    /// core finds the block that holds the stroke now and builds the anchor (strokes, box and
    /// region hash) itself.
    pub anchor: StrokeId,
    /// The source text the block showed ([`crate::ast::Content::source`]).
    pub text: String,
    /// More blocks the same decision is for, with it in one undo step: an entry of "Zu prüfen"
    /// stands for every block that shows the same reading. All of them or none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BlockAt>>", optional))]
    pub others: Vec<BlockAt>,
}

/// Corrects the reading of a block: by picking an alternative or after "LaTeX bearbeiten". The
/// UI saves only a source KaTeX parses. One undo step; the block counts as confirmed.
///
/// Errors: `not_found` `error.block_not_found` as for [`ReadingAccept`]; `bad_request`
/// `error.reading_too_long` above [`READING_TEXT_MAX`] bytes, `error.reading_empty` for a text
/// that shows nothing; `conflict` `error.reading_no_text` as for [`ReadingAccept`], and
/// `error.reading_changed` when one of `others` is of another kind than the block by now, so
/// that a text never lands in a formula.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReadingCorrect {
    /// The session.
    pub session: SessionId,
    /// The page.
    pub page: DocId,
    /// The block: its smallest member stroke, as in [`ReadingAccept`].
    pub anchor: StrokeId,
    /// The corrected text.
    pub text: String,
    /// More blocks the same decision is for, with it in one undo step: an entry of "Zu prüfen"
    /// stands for every block that shows the same reading. All of them or none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BlockAt>>", optional))]
    pub others: Vec<BlockAt>,
}

/// What `reading.correct` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReadingCorrected {
    /// Blocks of the course beside the corrected ones that show the reading this correction
    /// replaced: the UI offers
    /// "Auch die {count} gleichen Lesarten im Kurs korrigieren" when it is above 0.
    pub same_count: u32,
    /// The session's undo state.
    pub undo: UndoState,
}

/// Applies the correction of a block to every other block of the course that shows the reading
/// it replaced ("Gleiche Fehllesungen im Kurs korrigiert ein Tipp auf einmal"). One undo step
/// over all pages it touches. Without a correction on the block, or with no such blocks, it
/// changes nothing and answers 0.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReadingCorrectSame {
    /// The session.
    pub session: SessionId,
    /// The page of the corrected block.
    pub page: DocId,
    /// The corrected block: its smallest member stroke.
    pub anchor: StrokeId,
}

/// What `reading.correct_same` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReadingCorrectedSame {
    /// Blocks corrected.
    pub count: u32,
    /// The session's undo state.
    pub undo: UndoState,
}

/// Sets the type of a block ("Lesen als…": Text, Formel, Code and so on): a `type` correction.
/// The block is read again as that type. One undo step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReadingSetType {
    /// The session.
    pub session: SessionId,
    /// The page.
    pub page: DocId,
    /// The block: its smallest member stroke.
    pub anchor: StrokeId,
    /// The type to read it as.
    pub block_type: BlockType,
}

/// Reads a block again that the reader gave up on ("Nicht lesbar" after two retries), or every
/// such block of the page without `anchor`. Changes no data, so it is not part of the undo
/// journal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReadingRetry {
    /// The page.
    pub page: DocId,
    /// The block: its smallest member stroke; absent for every unreadable block of the page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<StrokeId>,
}

// ---------------------------------------------------------------------------------------------
// Operations: the reader
// ---------------------------------------------------------------------------------------------

/// Asks who reads the handwriting of this device right now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReaderStatusGet {}

/// Who reads the handwriting of this device, after the setting "Handschrift lesen"
/// (`Prefs::reader`). The Reinschrift panel shows one row for every state but `ready` and
/// `starting`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ReaderStatus {
    /// Nobody reads: the setting is "Aus", or this core has no reader at all (the web, and
    /// "Heimserver" until the home server reads). The blocks wait ("Kein Gerät liest deine
    /// Handschrift gerade.").
    Off,
    /// This device would read, but its model is not installed ("Zum Lesen braucht dieses Gerät
    /// ein Modell ({size}).").
    NoModel {
        /// The model id from `models/manifest.toml`.
        model: String,
        /// The size of the download in bytes.
        size: u64,
        /// Why the last download ended without the model, until the next one starts:
        /// `error.model_network`, `error.model_space` (params `needed` and `free`, in bytes),
        /// `error.model_hash`, `error.model_busy` (another program is loading the same file)
        /// or `error.model_write`. What was loaded so far stays, except
        /// after `error.model_hash`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<ApiError>,
    },
    /// The model is being downloaded (`reader.download`).
    Downloading {
        /// The model id.
        model: String,
        /// Bytes loaded so far, of all files of the model.
        done: u64,
        /// Bytes in total, of all files of the model.
        size: u64,
    },
    /// The model is there, but the program that runs it (`llama-server`) is not. It is looked
    /// for again whenever somebody asks for this state.
    NoRuntime,
    /// The program that runs the model failed at least twice in a row, and nothing was read
    /// since. Blocks that wait are tried again by themselves, with pauses; `reader.retry` tries
    /// now, and also the blocks that were given up on meanwhile.
    Failing {
        /// How it failed the last time.
        reason: ReaderFailure,
    },
    /// The reader on this device is starting; blocks are read as soon as it is up.
    Starting,
    /// A reader is there: this device, or the home server.
    Ready {
        /// The model that reads.
        model: String,
        /// The home server reads, not this device.
        server: bool,
    },
    /// The home server reads and cannot be reached; reading resumes on its own.
    Offline,
}

/// How the program that runs the model failed. Nothing of the notes and no path is in it: what
/// the program itself says stays in its log.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ReaderFailure {
    /// It could not be started at all.
    Start,
    /// It ended by itself, while it started or while it read.
    Exit {
        /// Its exit code; for a program a signal ended, 128 and the number of the signal, as a
        /// shell shows it (127: a part of it is missing, 132: not built for this processor,
        /// 137: the system ended it, mostly for its memory).
        code: i32,
    },
    /// It runs and does not answer.
    Answer,
}

/// Tries the reader of this device again (Erneut versuchen) while its state is `no_runtime` or
/// `failing`: looks for the program, starts it with the next block, and reads what was given up
/// on. Answers at once; what comes of it arrives as `reader_changed`. In any other state it
/// changes nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReaderRetry {}

/// Downloads the model this device reads with (Modell laden), only ever because the person
/// asked. Answers at once; the start, the progress (at most twice a second) and the end arrive
/// as `reader_changed` events, and the reader starts by itself when the model is there. While it
/// runs, or while the state is any other than `no_model`, calling it changes nothing. A download
/// that ended early goes on where it stopped the next time it is asked for.
///
/// Errors: `not_implemented` `error.not_implemented` with the param `instead` (the command to
/// type) where nothing here can download: a device without `curl`, a phone, the web.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReaderDownload {}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn stroke(n: u128) -> StrokeId {
        StrokeId(Id::from_u128(n))
    }

    pub(crate) fn reading() -> ReadingV1 {
        ReadingV1 {
            v: READING_VERSION,
            text: r"\sum_{i=1}^{n} i = \frac{n(n+1)}{2}".to_owned(),
            conf: 91,
            tok: vec![99, 97, 62, 95],
            alts: vec![Alt {
                text: r"\sum_{i=1}^{m} i".to_owned(),
                conf: 31,
            }],
            model: "qwen3.5-2b-q8_0".to_owned(),
            prompt: 3,
            kernel: 1,
            kind: RegionKind::Math,
            lang: Lang::De,
            by: ReadBy::Device(DeviceId(Id::from_u128(9))),
            at: 1_797_400_000_000,
            ms: 1840,
        }
    }

    #[test]
    fn a_reading_has_the_fields_of_the_architecture() {
        let r = reading();
        let v = serde_json::to_value(&r).unwrap();
        let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "alts", "at", "by", "conf", "kernel", "kind", "lang", "model", "ms", "prompt",
                "text", "tok", "v"
            ]
        );
        assert_eq!(v["v"], 1);
        assert_eq!(v["kind"], "math");
        assert_eq!(v["lang"], "de");
        assert_eq!(v["by"], format!("device:{}", Id::from_u128(9)));
        assert_eq!(v["tok"], json!([99, 97, 62, 95]));
        assert_eq!(serde_json::from_value::<ReadingV1>(v).unwrap(), r);
        assert!(r.check().is_ok());
        assert!(r.is_uncertain(), "one token is below the threshold");
    }

    #[test]
    fn readings_tolerate_new_fields_and_refuse_bad_ones() {
        let mut v = serde_json::to_value(reading()).unwrap();
        v["later"] = json!({"anything": true});
        v.as_object_mut().unwrap().remove("tok");
        v.as_object_mut().unwrap().remove("alts");
        let r: ReadingV1 = serde_json::from_value(v.clone()).unwrap();
        assert!(r.tok.is_empty() && r.alts.is_empty());
        assert!(!r.is_uncertain(), "the mean of 91 decides without tokens");

        v["by"] = json!("laptop");
        assert!(serde_json::from_value::<ReadingV1>(v.clone()).is_err());
        v["by"] = json!("server");
        v["kind"] = json!("chart");
        assert!(serde_json::from_value::<ReadingV1>(v).is_err());

        let bad = |f: fn(&mut ReadingV1)| {
            let mut r = reading();
            f(&mut r);
            r.check().is_err()
        };
        assert!(bad(|r| r.v = 2));
        assert!(bad(|r| r.conf = 101));
        assert!(bad(|r| r.tok = vec![101]));
        assert!(bad(|r| r.tok = vec![50; TOKENS_MAX + 1]));
        assert!(bad(|r| r.text = "x".repeat(READING_TEXT_MAX + 1)));
        assert!(bad(|r| r.alts = vec![r.alts[0].clone(); ALTS_MAX + 1]));
        assert!(bad(|r| r.alts[0].conf = 200));
        assert!(bad(|r| r.model = "Qwen/2B".to_owned()));
        assert!(bad(|r| r.model = String::new()));
        assert!(bad(|r| r.at = TIME_MAX + 1));
    }

    #[test]
    fn read_by_has_two_forms() {
        assert_eq!("server".parse(), Ok(ReadBy::Server));
        let device = ReadBy::Device(DeviceId(Id::from_u128(77)));
        assert_eq!(device.to_string().parse(), Ok(device));
        for bad in ["", "Server", "device:", "device:nobody", "user:1"] {
            assert_eq!(bad.parse::<ReadBy>(), Err(()), "{bad}");
        }
    }

    #[test]
    fn region_hashes_are_32_lower_case_hex_digits() {
        let h = RegionHash([0xab; 16]);
        assert_eq!(h.to_string(), "ab".repeat(16));
        assert_eq!(RegionHash::parse(&h.to_string()), Some(h));
        assert_eq!(RegionHash::parse(&"AB".repeat(16)), None);
        assert_eq!(RegionHash::parse("abab"), None);
        assert_eq!(
            serde_json::to_value(h).unwrap(),
            json!("abababababababababababababababab")
        );
        assert!(serde_json::from_value::<RegionHash>(json!("zz")).is_err());
    }

    #[test]
    fn corrections_carry_the_op_next_to_the_anchor() {
        let c = Correction {
            op: CorrectionOp::Reading {
                text: "x^2".to_owned(),
            },
            anchor: Anchor {
                strokes: vec![stroke(1), stroke(2)],
                bbox: PageRect {
                    x: 10.0,
                    y: 20.0,
                    w: 300.0,
                    h: 40.0,
                },
                hash: RegionHash([7; 16]),
            },
            by: UserId(Id::from_u128(5)),
            at: 1_797_400_000_000,
        };
        let v = serde_json::to_value(&c).unwrap();
        assert_eq!(v["op"], "reading");
        assert_eq!(v["text"], "x^2");
        assert_eq!(v["anchor"]["hash"], "07".repeat(16));
        assert_eq!(serde_json::from_value::<Correction>(v).unwrap(), c);
        assert!(c.check().is_ok());
        assert_eq!(c.anchor.key_stroke(), Some(stroke(1)));
        let late = Correction {
            at: TIME_MAX + 1,
            ..c.clone()
        };
        assert_eq!(late.check(), Err("the time is out of range"));

        assert_eq!(c.op.name(), "reading");
        let ty = CorrectionOp::Type {
            block_type: BlockType::Code,
        };
        assert_eq!(
            serde_json::to_value(&ty).unwrap(),
            json!({"op": "type", "block_type": "code"})
        );
        assert_eq!(ty.name(), "type");
        assert_eq!(
            serde_json::to_value(CorrectionOp::InkOnly).unwrap(),
            json!({"op": "ink_only"})
        );
        assert_eq!(CorrectionOp::InkOnly.name(), "ink_only");
    }

    #[test]
    fn anchors_are_checked() {
        let good = Anchor {
            strokes: vec![stroke(1), stroke(2)],
            bbox: PageRect {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            },
            hash: RegionHash([0; 16]),
        };
        assert!(good.check().is_ok(), "a dot has an empty box");
        let bad = |f: fn(&mut Anchor)| {
            let mut a = good.clone();
            f(&mut a);
            a.check().is_err()
        };
        assert!(bad(|a| a.strokes.clear()));
        assert!(bad(|a| a.strokes.reverse()));
        assert!(bad(|a| a.strokes.push(stroke(2))));
        assert!(bad(|a| a.bbox.w = f32::NAN));
        assert!(bad(|a| a.bbox.h = -1.0));
        assert!(bad(|a| a.bbox.x = 2e6));
        assert!(bad(|a| {
            a.strokes = (0..=ANCHOR_STROKES_MAX as u128).map(stroke).collect();
        }));
    }

    #[test]
    fn reader_states_are_tagged() {
        assert_eq!(
            serde_json::to_value(ReaderStatus::Off).unwrap(),
            json!({"state": "off"})
        );
        assert_eq!(
            serde_json::to_value(ReaderStatus::NoModel {
                model: "qwen3.5-2b-q8_0".to_owned(),
                size: 2_680_000_000,
                error: None,
            })
            .unwrap(),
            json!({"state": "no_model", "model": "qwen3.5-2b-q8_0", "size": 2_680_000_000u64})
        );
        assert_eq!(
            serde_json::to_value(ReaderStatus::NoRuntime).unwrap(),
            json!({"state": "no_runtime"})
        );
        for (reason, form) in [
            (ReaderFailure::Start, json!({"kind": "start"})),
            (
                ReaderFailure::Exit { code: 127 },
                json!({"kind": "exit", "code": 127}),
            ),
            (ReaderFailure::Answer, json!({"kind": "answer"})),
        ] {
            assert_eq!(
                serde_json::to_value(ReaderStatus::Failing { reason }).unwrap(),
                json!({"state": "failing", "reason": form})
            );
        }
        // Why the last download ended, in the form of any other error.
        let failed = json!({"state": "no_model", "model": "m", "size": 9, "error": {
            "code": "unavailable", "msg_key": "error.model_network", "retryable": true
        }});
        let status: ReaderStatus = serde_json::from_value(failed.clone()).unwrap();
        assert!(
            matches!(&status, ReaderStatus::NoModel { error: Some(e), .. }
            if e.msg_key == "error.model_network")
        );
        assert_eq!(serde_json::to_value(&status).unwrap(), failed);
        let retry: ReadingRetry =
            serde_json::from_value(json!({"page": DocId(Id::from_u128(3))})).unwrap();
        assert_eq!(retry.anchor, None);
        assert!(serde_json::to_value(retry).unwrap().get("anchor").is_none());
    }

    /// Review of PR 49: a block with more strokes than an anchor stores could not be named
    /// by a command or stored at all. A command names the block by one stroke, and the stored
    /// anchor keeps the smallest strokes.
    #[test]
    fn a_block_of_any_size_has_an_anchor() {
        let many: Vec<StrokeId> = (1..=ANCHOR_STROKES_MAX as u128 + 500)
            .rev()
            .map(stroke)
            .collect();
        let bbox = PageRect {
            x: 0.0,
            y: 0.0,
            w: 900.0,
            h: 400.0,
        };
        let anchor = Anchor::new(many, bbox, RegionHash([9; 16]));
        assert_eq!(anchor.check(), Ok(()));
        assert_eq!(anchor.strokes.len(), ANCHOR_STROKES_MAX);
        assert_eq!(anchor.key_stroke(), Some(stroke(1)));
        assert_eq!(
            anchor.strokes.last(),
            Some(&stroke(ANCHOR_STROKES_MAX as u128))
        );
        let small = Anchor::new(
            vec![stroke(3), stroke(1), stroke(3)],
            bbox,
            RegionHash([9; 16]),
        );
        assert_eq!(small.strokes, [stroke(1), stroke(3)]);

        // The commands carry one stroke, whatever the size of the block.
        let accept = ReadingAccept {
            session: SessionId(Id::from_u128(7)),
            page: DocId(Id::from_u128(3)),
            anchor: stroke(1),
            text: "x^2".to_owned(),
            others: vec![],
        };
        assert_eq!(
            serde_json::to_value(&accept).unwrap(),
            json!({
                "session": SessionId(Id::from_u128(7)),
                "page": DocId(Id::from_u128(3)),
                "anchor": stroke(1),
                "text": "x^2"
            })
        );
    }
}
