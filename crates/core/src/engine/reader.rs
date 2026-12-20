//! Who reads this device's handwriting (plan "Erkennen und Korrigieren" and "Erkennung, Satz
//! und Export"; architecture §8).
//!
//! The contract is in `paigares_model::reading` ([`ReaderStatus`]); the setting is
//! `Prefs::reader`. The handlers are not built yet and answer `not_implemented`.
//!
//! What comes here:
//! - `reader.status`: the setting, whether the model of `models/manifest.toml` is installed,
//!   whether `llama-server` is up, and whether the home server reads and can be reached.
//! - `reader.download`: the resumable, hash-checked download of the model, with
//!   `reader_changed` events for its progress.
//! - The scheduler that reads ready regions through `paigares_recognize::Recognizer` and writes
//!   `ReadingV1` into the page (never while the pen is down).

use paigares_model::ApiError;
use paigares_model::reading::ReaderStatus;

use super::{Engine, not_built};

impl Engine {
    pub(crate) fn reader_status(&mut self) -> Result<ReaderStatus, ApiError> {
        Err(not_built("reader.status"))
    }

    pub(crate) fn reader_download(&mut self) -> Result<(), ApiError> {
        Err(not_built("reader.download"))
    }
}
