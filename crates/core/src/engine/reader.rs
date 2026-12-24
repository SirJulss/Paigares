//! The engine's side of reading handwriting (plan "Erkennen und Korrigieren" and "Erkennung,
//! Satz und Export"; architecture §8; `docs/api/test3.md`).
//!
//! The read loop itself runs on a thread of its own (`crate::reader`, native builds): it cuts
//! pages into blocks, draws crops and asks the recognizer, all without the engine. The engine
//! only does what needs the documents, each of it short:
//!
//! - it tells the loop what happened ([`Note`]): ink or corrections of a page changed, another
//!   device's reading arrived, a page came into view, the setting changed. A note is queued
//!   and nothing else: no command ever waits for the reader.
//! - [`Engine::reader_snapshot`] copies what the loop needs of a page (stored strokes,
//!   readings, corrections), without decoding anything.
//! - [`Engine::reader_apply`] writes the readings of finished jobs into their pages
//!   (`ReadingV1`, as synced data under the device's peer, outside every undo journal), keeps
//!   which regions are being read or were given up on for `typeset.get`, and sends
//!   `readings_changed` and `reader_changed`.
//!
//! What is never written: a reading for a region that has one already (another device was
//! faster), and anything into a page that holds a reading cut by a newer segmentation kernel
//! than this build's. Corrections live in a map of their own; no reading replaces one.
//!
//! `reader.status` answers the setting `Prefs::reader` and what the loop last reported;
//! `reading.retry` hands the block back to the loop; `reader.download` asks it for the model
//! (`crate::model_download`), or answers `not_implemented` where nothing can download.

#[cfg(feature = "native")]
use paigares_doc::loro::LoroValue;
#[cfg(feature = "native")]
use paigares_doc::page;
#[cfg(feature = "native")]
use paigares_doc::value::{as_bytes, map_entries, map_get, parse_id_key};
use paigares_export::assemble::ReaderView;
use paigares_model::ast::BlockStatus;
use paigares_model::ops::Event;
#[cfg(feature = "native")]
use paigares_model::reading::{Correction, ReadingV1};
use paigares_model::reading::{ReaderStatus, ReadingRetry, RegionHash};
use paigares_model::{ApiError, DocId, ErrorCode, ReadingRoute, StrokeId};

use super::{Engine, fail};

/// What the read loop hears from the engine. The hook that takes it runs while the engine is
/// busy: it queues the note and returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Note {
    /// Ink, transforms or corrections of a page changed. `local`: by a command of this device
    /// (the pen), not by sync. `strokes`: the strokes written, moved or removed.
    Ink {
        page: DocId,
        local: bool,
        strokes: Vec<StrokeId>,
    },
    /// Readings of a page arrived from another device.
    Readings { page: DocId },
    /// `reading.retry`: read these regions of the page again.
    Retry {
        page: DocId,
        regions: Vec<RegionHash>,
    },
    /// A window shows this page now.
    Visible { page: DocId },
    /// The setting `reader` changed, or somebody asked for the reader's state: look again
    /// whether the model and its program are there.
    Refresh,
    /// `reader.download`: load the model, if it is not there and nothing loads it yet.
    Download,
    /// `reader.retry`: start over with the program that is missing or keeps failing.
    TryAgain,
}

/// A stroke as its page stores it; nothing is decoded.
#[cfg(feature = "native")]
#[derive(Clone, Debug)]
pub(crate) struct RawStroke {
    pub id: StrokeId,
    /// The `ink` value: the stroke in format v1.
    pub stroke: LoroValue,
    /// The `ink_xf` value, if any.
    pub xf: Option<LoroValue>,
    /// The width of its style override, in 0.01 page units.
    pub width: Option<u16>,
}

#[cfg(feature = "native")]
impl RawStroke {
    /// The stroke's bytes.
    pub fn bytes(&self) -> &[u8] {
        as_bytes(&self.stroke).unwrap_or_default()
    }
}

/// What the read loop needs of one page.
#[cfg(feature = "native")]
#[derive(Clone, Debug)]
pub(crate) struct Snapshot {
    pub number: u32,
    pub strokes: Vec<RawStroke>,
    pub readings: Vec<(RegionHash, ReadingV1)>,
    pub corrections: Vec<(paigares_model::CorrectionId, Correction)>,
    /// The newest kernel any reading of the page was cut with.
    pub newest_kernel: u16,
    /// Regions read by a newer client in a format this build cannot show: not ours to read.
    pub taken: Vec<RegionHash>,
    /// A window shows the page.
    pub visible: bool,
}

/// A reading a job produced, to be written into its page.
#[cfg(feature = "native")]
#[derive(Clone, Debug)]
pub(crate) struct Put {
    pub page: DocId,
    pub region: RegionHash,
    pub reading: ReadingV1,
    /// `reading.retry` asked for it: it replaces the reading the region has.
    pub replace: bool,
}

/// What the read loop hands back in one go.
#[cfg(feature = "native")]
#[derive(Debug, Default)]
pub(crate) struct Apply {
    pub puts: Vec<Put>,
    /// Which regions are being read or were given up on, when that changed.
    pub view: Option<ReaderView>,
    /// Pages whose blocks changed their standing with the reader.
    pub pages: Vec<DocId>,
    /// The reader's state, when it changed.
    pub status: Option<ReaderStatus>,
}

/// What the engine keeps about the reader.
#[derive(Default)]
pub(crate) struct ReaderState {
    /// Regions being read and regions given up on, for the block statuses of `typeset.get`.
    pub view: ReaderView,
    /// What the read loop last reported; `None` while no loop runs.
    status: Option<ReaderStatus>,
    hook: Option<Box<dyn Fn(Note) + Send>>,
    /// Whether the loop can load the model: it runs, on a device with a data directory and a
    /// `curl`. Like the hook it is called while the engine is busy.
    downloads: Option<Box<dyn Fn() -> bool + Send>>,
}

impl ReaderState {
    /// Hands `note` to the read loop, if one listens.
    pub fn note(&self, note: Note) {
        if let Some(hook) = &self.hook {
            hook(note);
        }
    }
}

fn block_not_found() -> ApiError {
    fail(ErrorCode::NotFound, "error.block_not_found")
}

/// What the read loop needs of the engine (`crate::reader`).
#[cfg(feature = "native")]
impl Engine {
    /// Sends every [`Note`] to `hook` from now on. It is called while the engine is busy: it
    /// must only queue the note.
    pub(crate) fn on_reader_note(&mut self, hook: Option<Box<dyn Fn(Note) + Send>>) {
        self.reader.hook = hook;
    }

    /// `downloads` says from now on whether `reader.download` can load the model here.
    pub(crate) fn on_reader_download(&mut self, downloads: Option<Box<dyn Fn() -> bool + Send>>) {
        self.reader.downloads = downloads;
    }

    /// The setting "Handschrift lesen" of this device.
    pub(crate) fn reader_route(&self) -> ReadingRoute {
        self.device_prefs.reader
    }

    /// Who wrote this device's readings: `device:<id>`.
    pub(crate) fn reader_device(&self) -> paigares_model::DeviceId {
        paigares_model::DeviceId(self.device)
    }

    /// Now, by the core's clock, for the `at` of a reading.
    pub(crate) fn reader_now(&self) -> u64 {
        self.env.now_ms()
    }

    /// The pages windows show right now.
    pub(crate) fn reader_visible(&self) -> Vec<DocId> {
        let mut pages: Vec<DocId> = self.reading.values().copied().collect();
        pages.sort_unstable();
        pages.dedup();
        pages
    }

    /// What the read loop needs of a page; `None` for a page that is gone or in the trash,
    /// which nobody reads.
    pub(crate) fn reader_snapshot(&mut self, page_id: DocId) -> Option<Snapshot> {
        let ctx = self.live_page(page_id).ok()?;
        let number = Self::page_number(&ctx.nb, ctx.entry.section, page_id);
        let doc = self.doc(page_id).ok()?;
        let strokes = map_entries(&doc, page::INK)
            .into_iter()
            .filter_map(|(key, stroke)| {
                let id = parse_id_key(&key).map(StrokeId)?;
                let width = map_get(&doc, page::INK_STYLE, &key)
                    .and_then(|v| page::decode_style(&v))
                    .and_then(|s| s.width);
                Some(RawStroke {
                    id,
                    stroke,
                    xf: map_get(&doc, page::INK_XF, &key),
                    width,
                })
            })
            .collect();
        Some(Snapshot {
            number,
            strokes,
            readings: page::readings(&doc),
            corrections: page::winning_corrections(&doc)
                .into_iter()
                .map(|c| (c.id, c.correction))
                .collect(),
            newest_kernel: page::newest_kernel(&doc),
            taken: page::foreign_regions(&doc),
            visible: self.reading.values().any(|p| *p == page_id),
        })
    }

    /// Writes one reading into its page. Answers whether anything was written.
    fn reader_put(&mut self, put: &Put) -> Result<bool, ApiError> {
        // A page that went to the trash or away meanwhile takes nothing.
        if self.live_page(put.page).is_err() {
            return Ok(false);
        }
        let doc = self.doc(put.page)?;
        // A newer client cut this page: its blocks are not ours to read.
        if page::newest_kernel(&doc) > put.reading.kernel {
            return Ok(false);
        }
        // A newer client read this region in a format this build cannot show. Its reading
        // stays untouched, whoever asks.
        if page::foreign_regions(&doc).contains(&put.region) {
            return Ok(false);
        }
        // Another device was faster. Its reading stands; two devices never write the same
        // region twice.
        if !put.replace && page::has_reading(&doc, put.region) {
            return Ok(false);
        }
        self.direct(put.page, |d| page::put_reading(d, put.region, &put.reading))
    }

    /// Takes what the read loop finished: readings into their pages, the regions being read,
    /// the reader's state, and the events for all of it. One group of the engine; the caller
    /// begins and ends it. A reading that cannot be written fails the group, so it is never
    /// shown without being saved.
    pub(crate) fn reader_apply(&mut self, apply: Apply) -> Result<(), ApiError> {
        let mut pages = apply.pages;
        for put in &apply.puts {
            self.reader_put(put)?;
            pages.push(put.page);
        }
        if let Some(view) = apply.view {
            self.reader.view = view;
        }
        pages.sort_unstable();
        pages.dedup();
        for page_id in pages {
            self.readings_changed(page_id, None);
        }
        if let Some(status) = apply.status
            && self.reader.status.as_ref() != Some(&status)
        {
            let before = self.reader_status_now();
            self.reader.status = Some(status);
            let after = self.reader_status_now();
            if before != after {
                self.emit(Event::ReaderChanged { status: after });
            }
        }
        Ok(())
    }
}

impl Engine {
    /// What the engine shows of the reader: the regions being read and the reported state.
    #[cfg(feature = "native")]
    pub(crate) fn reader_shown(&self) -> (ReaderView, Option<ReaderStatus>) {
        (self.reader.view.clone(), self.reader.status.clone())
    }

    /// Puts back what [`Engine::reader_shown`] answered, after a group with
    /// [`Engine::reader_apply`] could not be saved: its events never went out, so what the
    /// engine shows must not have moved either.
    #[cfg(feature = "native")]
    pub(crate) fn reader_show(&mut self, shown: (ReaderView, Option<ReaderStatus>)) {
        (self.reader.view, self.reader.status) = shown;
    }

    /// The reader's state after the setting and what the loop reported.
    fn reader_status_now(&self) -> ReaderStatus {
        match self.device_prefs.reader {
            // The home server does not read yet (Test 3 reads on the device), so with
            // "Heimserver" nobody reads.
            ReadingRoute::Off | ReadingRoute::Server => ReaderStatus::Off,
            ReadingRoute::Auto | ReadingRoute::Device => {
                self.reader.status.clone().unwrap_or(ReaderStatus::Off)
            }
        }
    }

    /// The setting `reader` changed from `before`: tells the loop, and the windows when the
    /// answer of `reader.status` changed with it.
    pub(crate) fn reader_route_changed(&mut self, before: ReadingRoute) {
        let after = self.reader_status_now();
        let was = match before {
            ReadingRoute::Off | ReadingRoute::Server => ReaderStatus::Off,
            ReadingRoute::Auto | ReadingRoute::Device => {
                self.reader.status.clone().unwrap_or(ReaderStatus::Off)
            }
        };
        if was != after {
            self.emit(Event::ReaderChanged { status: after });
        }
        self.reader.note(Note::Refresh);
    }

    pub(crate) fn reader_status(&mut self) -> Result<ReaderStatus, ApiError> {
        // The model (`paigares models fetch`) or its program may have been installed since the
        // loop last looked: it looks again and sends `reader_changed` if so. Nothing waits for it.
        self.reader.note(Note::Refresh);
        Ok(self.reader_status_now())
    }

    pub(crate) fn reader_download(&mut self) -> Result<(), ApiError> {
        // Where nothing can download (no curl, a phone, the web) the answer names the command
        // that works on the computer the files are for (ADR-0047).
        if !self.reader.downloads.as_ref().is_some_and(|can| can()) {
            return Err(
                super::not_built("reader.download").with_param("instead", "paigares models fetch")
            );
        }
        // Decided now, by the state the caller sees: the loop may come to the note only after
        // the setting changed, and must not load then what nobody could ask for before.
        if matches!(self.reader_status_now(), ReaderStatus::NoModel { .. }) {
            self.reader.note(Note::Download);
        }
        Ok(())
    }

    pub(crate) fn reader_retry(&mut self) -> Result<(), ApiError> {
        // Decided by the state the caller sees, as for the download.
        if matches!(
            self.reader_status_now(),
            ReaderStatus::NoRuntime | ReaderStatus::Failing { .. }
        ) {
            self.reader.note(Note::TryAgain);
        }
        Ok(())
    }

    pub(crate) fn reading_retry(&mut self, a: ReadingRetry) -> Result<(), ApiError> {
        let ctx = self.page_ctx(a.page)?;
        let number = Self::page_number(&ctx.nb, ctx.entry.section, a.page);
        let blocks = self.blocks_of(a.page, number)?;
        // Only blocks nobody could read are read again: a block that shows a reading keeps it.
        let waits =
            |status: BlockStatus| matches!(status, BlockStatus::Unreadable | BlockStatus::Unread);
        let regions: Vec<RegionHash> = match a.anchor {
            Some(anchor) => {
                let block = blocks
                    .iter()
                    .find(|b| b.block.strokes.binary_search(&anchor).is_ok())
                    .ok_or_else(block_not_found)?;
                block
                    .block
                    .region
                    .filter(|_| waits(block.block.status))
                    .into_iter()
                    .collect()
            }
            None => blocks
                .iter()
                .filter(|b| b.block.status == BlockStatus::Unreadable)
                .filter_map(|b| b.block.region)
                .collect(),
        };
        if !regions.is_empty() {
            self.reader.note(Note::Retry {
                page: a.page,
                regions,
            });
        }
        Ok(())
    }
}
