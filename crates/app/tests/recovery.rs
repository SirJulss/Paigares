//! A page whose process has ended is loaded again, but not for ever. That it comes back in the
//! real app is shown by `e2e/app` ("the page's process ends").
#![cfg(any(target_os = "linux", target_os = "macos"))]

use std::time::{Duration, Instant};

use paigares_app_lib::recovery::{MOST, Reloads, WITHIN};

#[test]
fn a_page_that_keeps_ending_is_left_alone_for_a_while() {
    let (reloads, start) = (Reloads::default(), Instant::now());
    for n in 0..MOST {
        let now = start + Duration::from_secs(n as u64);
        assert!(reloads.allow("main", now), "reload {n}");
    }
    let last = start + Duration::from_secs(MOST as u64);
    assert!(!reloads.allow("main", last));
    // Another window has its own count, and the first one is allowed again after the time.
    assert!(reloads.allow("other", last));
    assert!(reloads.allow("main", start + WITHIN));
    assert!(!reloads.allow("main", start + WITHIN));
}
