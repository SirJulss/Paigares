//! The typeset document of a section and the corrections behind it (plan "Erkennen und
//! Korrigieren"; architecture §4.5 and §9; `docs/screens/latex-panel.md`).
//!
//! The contract is in `paigares_model::ast` and `paigares_model::reading`; the page maps
//! `readings` and `corrections` are in `paigares_doc::page`. The handlers are not built yet:
//! each answers `not_implemented` with its name, so the UI can be built against the contract
//! (`MockBackend` answers with demo data).
//!
//! What comes here:
//! - `typeset.get`: segment the pages of the section (`paigares_geom`), join the blocks with the
//!   readings whose region hash matches and with the winning corrections, and answer the
//!   document (`paigares_export::assemble`).
//! - `reading.accept`, `reading.correct`, `reading.correct_same`, `reading.set_type`: write
//!   corrections under the session's peer, one undo step each, and send `readings_changed`.
//! - `reading.retry`: hand unreadable blocks back to the reader's queue.

use paigares_model::ApiError;
use paigares_model::ast::{Doc, TypesetGet};
use paigares_model::ops::Applied;
use paigares_model::reading::{
    ReadingAccept, ReadingCorrect, ReadingCorrectSame, ReadingCorrected, ReadingCorrectedSame,
    ReadingRetry, ReadingSetType,
};

use super::{Engine, not_built};

impl Engine {
    pub(crate) fn typeset_get(&mut self, _: TypesetGet) -> Result<Doc, ApiError> {
        Err(not_built("typeset.get"))
    }

    pub(crate) fn reading_accept(&mut self, _: ReadingAccept) -> Result<Applied, ApiError> {
        Err(not_built("reading.accept"))
    }

    pub(crate) fn reading_correct(
        &mut self,
        _: ReadingCorrect,
    ) -> Result<ReadingCorrected, ApiError> {
        Err(not_built("reading.correct"))
    }

    pub(crate) fn reading_correct_same(
        &mut self,
        _: ReadingCorrectSame,
    ) -> Result<ReadingCorrectedSame, ApiError> {
        Err(not_built("reading.correct_same"))
    }

    pub(crate) fn reading_set_type(&mut self, _: ReadingSetType) -> Result<Applied, ApiError> {
        Err(not_built("reading.set_type"))
    }

    pub(crate) fn reading_retry(&mut self, _: ReadingRetry) -> Result<(), ApiError> {
        Err(not_built("reading.retry"))
    }
}
