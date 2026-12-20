//! Exporting a lecture (plan "Export"; architecture §9; `docs/screens/export.md`).
//!
//! The contract is in `paigares_model::export`. The handlers are not built yet and answer
//! `not_implemented`.
//!
//! What comes here:
//! - `export.info`: the pages of the section as `page.list` answers them, and how many of its
//!   blocks carry an unchecked reading.
//! - `export.choose`: the system save dialog through the app's native side, which grants the
//!   chosen file as a single-use token (ADR-0017: the UI never names a path).
//! - `export.run`, `export.cancel`, `export.read`: the job off the core's queue (as
//!   `pdf.import` copies off it), with `export_progress`, `export_done` and `export_failed`
//!   events; the writers are in `paigares_export`.

use paigares_model::ApiError;
use paigares_model::export::{
    ExportCancel, ExportChoose, ExportChosen, ExportInfo, ExportOverview, ExportRead, ExportRun,
    ExportStarted,
};
use paigares_model::wire::Binary;

use super::{Engine, not_built};

impl Engine {
    pub(crate) fn export_info(&mut self, _: ExportInfo) -> Result<ExportOverview, ApiError> {
        Err(not_built("export.info"))
    }

    pub(crate) fn export_choose(&mut self, _: ExportChoose) -> Result<ExportChosen, ApiError> {
        Err(not_built("export.choose"))
    }

    pub(crate) fn export_run(&mut self, _: ExportRun) -> Result<ExportStarted, ApiError> {
        Err(not_built("export.run"))
    }

    pub(crate) fn export_cancel(&mut self, _: ExportCancel) -> Result<(), ApiError> {
        Err(not_built("export.cancel"))
    }

    pub(crate) fn export_read(&mut self, _: ExportRead) -> Result<Binary, ApiError> {
        Err(not_built("export.read"))
    }
}
