//! Slide pictures for an export (`docs/api/test3.md` §3, "Slides in exports").
//!
//! The core reads no PDF (plan, 19.12.2026), so it cannot draw a slide. A job that needs slides
//! names them in the event `export_slides`; the window that started it renders each page with
//! pdf.js at 200 dpi and hands the PNG or JPEG over with `export.slide`. The job waits on its
//! [`SlideInbox`] off the core's lock: until every slide came, until nothing came for
//! [`SLIDE_WAIT_MS`] (a window that cannot render, a webview that hangs), until the window no
//! longer listens to `exports`, or until the job is cancelled (also by its window closing).
//! Whatever is missing then is drawn as a labelled frame; an export never fails for want of a
//! slide.
//!
//! The browser core runs no job, so there the inbox only answers that no job runs.
#![cfg_attr(not(feature = "native"), allow(dead_code))]

use std::collections::BTreeMap;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use paigares_export::picture;
use paigares_model::export::{ExportSlide, SLIDE_WAIT_MS, SLIDE_WIDTH_MAX, SlideWanted};
use paigares_model::{ApiError, CancelToken, ErrorCode, Hash};

use super::{Engine, fail};

/// A slide by PDF and page.
pub(crate) type SlideKey = (Hash, u32);

/// The tallest slide picture: the PDF import allows a height of 8 widths (plan, 19.12.2026),
/// with room for rounding.
const SLIDE_HEIGHT_MAX: u32 = SLIDE_WIDTH_MAX * 8 + 16;

/// The slides a job asked for and the pictures that came.
#[derive(Default)]
struct Inbox {
    wanted: BTreeMap<SlideKey, SlideWanted>,
    /// An answer per slide: the picture, or `None` for one that cannot be drawn.
    got: BTreeMap<SlideKey, Option<Vec<u8>>>,
    /// When the last answer came (or the wait began).
    last: Option<Instant>,
    /// No more pictures are taken: the wait ended, or nobody is left to answer.
    closed: bool,
}

/// Where the pictures of one job arrive; shared by the job's thread and the core.
#[derive(Default)]
pub(crate) struct SlideInbox {
    state: Mutex<Inbox>,
    arrived: Condvar,
}

/// Why a picture is refused.
fn refused(reason: &str) -> ApiError {
    fail(ErrorCode::BadRequest, "error.export_slide").with_param("reason", reason)
}

/// Whether a picture of `w` × `h` pixels fits the slide asked for: not wider, not empty, its
/// shape within 2 % (and a pixel of rounding) of the slide's.
fn fits(want: &SlideWanted, w: u32, h: u32) -> bool {
    if w == 0 || h == 0 || w > want.width || h > SLIDE_HEIGHT_MAX {
        return false;
    }
    let shape = f64::from(want.height.max(1)) / f64::from(want.width.max(1));
    let expected = f64::from(w) * shape;
    (f64::from(h) - expected).abs() <= expected * 0.02 + 1.5
}

impl SlideInbox {
    /// An inbox for these slides.
    pub(crate) fn new(wanted: &[SlideWanted]) -> Self {
        SlideInbox {
            state: Mutex::new(Inbox {
                wanted: wanted.iter().map(|w| ((w.blob, w.page), *w)).collect(),
                ..Inbox::default()
            }),
            arrived: Condvar::new(),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inbox> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Takes the answer for one slide: a PNG or JPEG, or nothing for one that cannot be drawn. A slide
    /// is answered once; a picture that does not fit counts as nothing, so the job does not
    /// wait for it, and is refused. Once the wait is over every answer is `not_found`, so the
    /// window stops rendering pictures nobody takes.
    pub(crate) fn put(&self, key: SlideKey, payload: &[u8]) -> Result<(), ApiError> {
        let mut inbox = self.lock();
        if inbox.closed {
            return Err(fail(ErrorCode::NotFound, "error.export_not_found"));
        }
        let Some(want) = inbox.wanted.get(&key).copied() else {
            return Err(refused("not_wanted"));
        };
        if inbox.got.contains_key(&key) {
            return Err(refused("not_wanted"));
        }
        let result = if payload.is_empty() {
            Ok(None)
        } else {
            // Only the header: the job decodes the picture, off the core's lock.
            match picture::size(payload) {
                None => Err(refused("format")),
                Some((w, h)) if !fits(&want, w, h) => Err(refused("size")
                    .with_param("width", w)
                    .with_param("height", h)),
                Some(_) => Ok(Some(payload.to_vec())),
            }
        };
        inbox.got.insert(key, result.clone().ok().flatten());
        inbox.last = Some(Instant::now());
        drop(inbox);
        self.arrived.notify_all();
        result.map(|_| ())
    }

    /// Ends the wait: nobody is left to answer. What came until now counts.
    pub(crate) fn close(&self) {
        self.lock().closed = true;
        self.arrived.notify_all();
    }

    /// Waits for the pictures: until every slide is answered, until none came for `idle`, until
    /// [`SlideInbox::close`] or until `cancel`. Answers the pictures that came.
    pub(crate) fn wait(&self, cancel: &CancelToken, idle: Duration) -> BTreeMap<SlideKey, Vec<u8>> {
        // The cancel token has no way to wake a waiter, so look at it a few times a second.
        const TICK: Duration = Duration::from_millis(100);
        let mut inbox = self.lock();
        inbox.last = Some(Instant::now());
        loop {
            if cancel.is_cancelled() || inbox.closed || inbox.got.len() >= inbox.wanted.len() {
                break;
            }
            let since = inbox.last.map_or(Duration::ZERO, |t| t.elapsed());
            let Some(left) = idle.checked_sub(since).filter(|d| !d.is_zero()) else {
                break;
            };
            inbox = self
                .arrived
                .wait_timeout(inbox, left.min(TICK))
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
        // Later answers are refused: the job draws what it has.
        inbox.closed = true;
        std::mem::take(&mut inbox.got)
            .into_iter()
            .filter_map(|(k, v)| v.map(|picture| (k, picture)))
            .collect()
    }
}

/// The default wait for the next slide picture.
pub(crate) const SLIDE_WAIT: Duration = Duration::from_millis(SLIDE_WAIT_MS);

impl Engine {
    /// `export.slide`: a picture for the running job of the window `owner`.
    pub(crate) fn export_slide(
        &mut self,
        a: ExportSlide,
        payload: &[u8],
        owner: Option<&str>,
    ) -> Result<(), ApiError> {
        let Some(inbox) = self.export_inbox(a.job, owner) else {
            return Err(fail(ErrorCode::NotFound, "error.export_not_found"));
        };
        inbox.put((a.blob, a.page), payload)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn want(page: u32) -> SlideWanted {
        SlideWanted {
            blob: Hash::from_bytes([7; 32]),
            page,
            width: 1654,
            height: 930,
        }
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        b.extend_from_slice(&w.to_be_bytes());
        b.extend_from_slice(&h.to_be_bytes());
        b.extend_from_slice(&[8, 2, 0, 0, 0, 0, 0, 0, 0]);
        b
    }

    #[test]
    fn pictures_are_checked_and_taken_once() {
        let inbox = SlideInbox::new(&[want(1), want(2), want(3)]);
        let key = |p| (Hash::from_bytes([7; 32]), p);
        assert!(inbox.put(key(1), &png(1654, 930)).is_ok());
        assert_eq!(
            inbox.put(key(1), &png(1654, 930)).unwrap_err().msg_key,
            "error.export_slide",
            "once"
        );
        assert!(inbox.put(key(9), &png(1654, 930)).is_err(), "not asked for");
        // Narrower is fine when the shape holds (a picture over the payload's limit).
        assert!(inbox.put(key(2), &png(1158, 651)).is_ok());
        // Another shape, or wider, is refused and counts as answered.
        assert!(inbox.put(key(3), &png(1654, 1200)).is_err());
        let got = inbox.wait(&CancelToken::new(), Duration::from_secs(5));
        assert_eq!(got.len(), 2);
        assert!(!got.contains_key(&key(3)));
        let inbox = SlideInbox::new(&[want(1)]);
        let e = inbox.put(key(1), b"GIF89a").unwrap_err();
        assert_eq!(e.params["reason"], "format".into());
        assert!(
            inbox.put(key(1), &png(2000, 1125)).is_err(),
            "answered already"
        );
        let inbox = SlideInbox::new(&[want(1)]);
        assert!(inbox.put(key(1), &png(2000, 1125)).is_err(), "too wide");
        // A JPEG, 96 × 54, is measured by the same rules.
        let jpeg = include_bytes!("../../../export/tests/fixtures/slides/canvas.jpg");
        let square = SlideWanted {
            height: 1654,
            ..want(2)
        };
        let inbox = SlideInbox::new(&[want(1), square]);
        assert!(inbox.put(key(1), jpeg).is_ok());
        let e = inbox.put(key(2), jpeg).unwrap_err();
        assert_eq!(e.params["reason"], "size".into());
    }

    #[test]
    fn the_wait_ends_when_nothing_comes_or_on_cancel() {
        let inbox = SlideInbox::new(&[want(1), want(2)]);
        let t0 = Instant::now();
        let got = inbox.wait(&CancelToken::new(), Duration::from_millis(200));
        assert!(got.is_empty());
        assert!(t0.elapsed() >= Duration::from_millis(200));
        assert!(t0.elapsed() < Duration::from_secs(2));
        // After the wait, answers are refused as for a job that is gone, so the window stops.
        assert_eq!(
            inbox
                .put((Hash::from_bytes([7; 32]), 1), &png(1654, 930))
                .unwrap_err()
                .code,
            ErrorCode::NotFound
        );

        let inbox = std::sync::Arc::new(SlideInbox::new(&[want(1), want(2)]));
        let cancel = CancelToken::new();
        let (c, i) = (cancel.clone(), inbox.clone());
        let t0 = Instant::now();
        let waiter = std::thread::spawn(move || i.wait(&c, Duration::from_secs(30)));
        std::thread::sleep(Duration::from_millis(50));
        inbox
            .put((Hash::from_bytes([7; 32]), 1), &png(1654, 930))
            .unwrap();
        cancel.cancel();
        let got = waiter.join().unwrap();
        assert_eq!(got.len(), 1);
        assert!(t0.elapsed() < Duration::from_secs(5));

        // Closed: the wait ends at once with what came.
        let inbox = std::sync::Arc::new(SlideInbox::new(&[want(1), want(2)]));
        let i = inbox.clone();
        let t0 = Instant::now();
        let waiter =
            std::thread::spawn(move || i.wait(&CancelToken::new(), Duration::from_secs(30)));
        inbox
            .put((Hash::from_bytes([7; 32]), 1), &png(1654, 930))
            .unwrap();
        inbox.close();
        assert_eq!(waiter.join().unwrap().len(), 1);
        assert!(t0.elapsed() < Duration::from_secs(5));

        // Every answer in: no wait at all; an empty answer is a slide that cannot be drawn.
        let inbox = SlideInbox::new(&[want(1)]);
        inbox.put((Hash::from_bytes([7; 32]), 1), &[]).unwrap();
        let t0 = Instant::now();
        assert!(
            inbox
                .wait(&CancelToken::new(), Duration::from_secs(30))
                .is_empty()
        );
        assert!(t0.elapsed() < Duration::from_secs(1));
    }
}
