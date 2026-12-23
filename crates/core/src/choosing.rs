//! "Datei wählen" (ADR-0049): `pdf.choose` opens the app's system file dialog for a PDF and
//! grants the chosen file to the calling window, as a drop does. The page never names a path
//! (ADR-0017): the app's native side answers the path to the core, the core opens the file once
//! ([`crate::open_dropped`]) and hands the page a single-use token.
//!
//! The dialog may stay open a long while, so the call runs beside the core's queue
//! ([`crate::CoreHandle`]) and never holds the engine while it waits; one dialog is open at a
//! time.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use paigares_model::pdf::{PdfChoose, PdfChosen};
use paigares_model::{ApiError, ErrorCode};

use crate::engine::{internal, open_dropped};
use crate::{Core, Reply, Request};

/// The app's system dialog for opening a PDF.
pub trait OpenDialog: Send + Sync {
    /// Asks for one PDF, over the window `window` (its label). Answers the chosen file, or
    /// `None` when the person cancelled. It may block until the dialog closes; the core calls it
    /// off its queue.
    fn choose_pdf(&self, window: &str) -> Option<PathBuf>;
}

/// Clears the flag of an open dialog when it closes, also by a panic.
struct Open<'a>(&'a AtomicBool);

impl Drop for Open<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

fn no_dialog() -> ApiError {
    ApiError::new(ErrorCode::NotImplemented).with_key("error.not_implemented")
}

impl Core {
    /// Sets the app's system file dialog: from now on `pdf.choose` opens it.
    pub fn set_open_dialog(&self, dialog: Arc<dyn OpenDialog>) {
        *self.open_dialog.lock().unwrap_or_else(|e| e.into_inner()) = Some(dialog);
    }

    /// `pdf.choose`: the dialog, then a grant of the chosen file to the calling window.
    pub(crate) fn pdf_choose(&self, request: &Request) -> Result<Reply, ApiError> {
        let _: PdfChoose = serde_json::from_value(request.args.clone()).map_err(|e| {
            paigares_model::ops::CallError::Args(e.to_string())
                .into_api_error(<PdfChoose as paigares_model::ops::Operation>::NAME)
        })?;
        // Only a window can hold a grant: a call from elsewhere has no dialog to open.
        let window = request.owner.as_deref().ok_or_else(no_dialog)?;
        let dialog = self
            .open_dialog
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or_else(no_dialog)?;
        if self
            .opening
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(ApiError::new(ErrorCode::Conflict).with_key("error.dialog_open"));
        }
        let _open = Open(&self.opening);
        let waits = self.engine().dialog_opened(window);
        // Opened here, on this call's own thread, never under the engine: a file on a hung
        // mount holds this call alone.
        let file = dialog.choose_pdf(window).map(|path| open_dropped(&path));
        let mut engine = self.engine();
        // A window that closed or reloaded while the dialog was open gets no grant.
        let there = engine.dialog_closed(waits);
        let chosen = match file.filter(|_| there) {
            None => PdfChosen::Cancelled,
            Some(file) => {
                engine.begin();
                let (token, name) = engine.grant_chosen(file, window);
                // Nothing to save and no event: the answer carries the grant.
                let _ = engine.end();
                PdfChosen::File { token, name }
            }
        };
        drop(engine);
        serde_json::to_value(chosen)
            .map(Reply::Json)
            .map_err(internal)
    }
}
