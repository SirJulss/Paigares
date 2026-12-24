//! A window asks its page before it closes (issue 19), and a page that does not answer cannot keep
//! it open. The waiting for the saves itself is the page's (`closing.svelte.test.ts`).

use std::time::{Duration, Instant};

use paigares_app_lib::closing::{Closing, ONE_PRESS, SILENT, Step};

#[test]
fn a_page_that_answers_is_asked_every_time() {
    let (closing, now) = (Closing::default(), Instant::now());
    for minute in 0..3 {
        let now = now + Duration::from_secs(60 * minute);
        assert_eq!(closing.request("main", now), Step::Ask);
        // It answered, and keeps the window: the question is over, and the limit finds nothing.
        assert!(closing.over("main", now));
        assert!(!closing.over("main", now));
    }
}

#[test]
fn a_second_request_closes_the_window_of_a_page_that_does_not_answer() {
    let (closing, now) = (Closing::default(), Instant::now());
    assert_eq!(closing.request("main", now), Step::Ask);
    // A double click is one press, and another window has its own question.
    assert_eq!(closing.request("main", now + ONE_PRESS / 2), Step::Wait);
    assert_eq!(closing.request("other", now + ONE_PRESS), Step::Ask);
    assert_eq!(closing.request("main", now + ONE_PRESS), Step::Close);
}

#[test]
fn without_a_second_request_the_limit_closes_it() {
    let (closing, now) = (Closing::default(), Instant::now());
    assert_eq!(closing.request("main", now), Step::Ask);
    assert!(closing.over("main", now), "the question is still open");
    // The limit of an earlier question does not end the one asked since.
    let later = now + SILENT / 2;
    assert_eq!(closing.request("main", later), Step::Ask);
    assert!(!closing.over("main", now));
    assert!(closing.over("main", later));
}
