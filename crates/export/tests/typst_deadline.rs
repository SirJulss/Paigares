//! The deadline of the study PDF (plan: a worker thread, 30 s): a document past it ends with
//! `Timeout`, a cancel ends it at once, and while the abandoned compile still runs the next one
//! waits for it within its own deadline instead of running beside it. A file of its own: the
//! abandoned compile runs on until the test process ends.
#![cfg(feature = "pdf")]

use std::time::{Duration, Instant};

use paigares_export::typst_engine::TypstEngine;
use paigares_export::{PdfOptions, TypesetDoc, TypesetError, Typesetter};
use paigares_model::CancelToken;

#[test]
fn the_deadline_and_a_cancel_end_typesetting() {
    // A document that loops for minutes.
    let endless = TypesetDoc {
        source: "#for i in range(100000) { for j in range(100000) { } }".into(),
        files: Vec::new(),
    };
    let short = TypstEngine {
        deadline: Duration::from_millis(300),
    };
    let started = Instant::now();
    assert_eq!(
        short.render(&endless, &PdfOptions::default(), CancelToken::new()),
        Err(TypesetError::Timeout)
    );
    assert!(started.elapsed() < Duration::from_secs(5));

    // The abandoned compile still runs: the next one waits for it, then gives up.
    let small = TypesetDoc {
        source: "Hallo".into(),
        files: Vec::new(),
    };
    assert_eq!(
        short.render(&small, &PdfOptions::default(), CancelToken::new()),
        Err(TypesetError::Busy)
    );
    let cancel = CancelToken::new();
    cancel.cancel();
    assert_eq!(
        TypstEngine::default().render(&small, &PdfOptions::default(), cancel),
        Err(TypesetError::Cancelled)
    );
}
