//! Regression tests for the findings of the Test 1 review (13 December 2026). Each test failed
//! before its fix.

mod support;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use paigares_core::{Request, SESSIONS_MAX, SUBSCRIPTIONS_MAX, TOPICS_MAX};
use paigares_ink::{Channels, Colour, InkId, Point, Stroke, Tool};
use paigares_model::ops::*;
use paigares_model::wire::{ARGS_MAX, CallFrame, FRAME_MAX, InkRecord};
use paigares_model::{DocId, ErrorCode, SectionId, SessionId, StrokeId};
use support::{World, key};

/// A course with two more pages in its first lecture, each made by a stroke of `session` that
/// stays there.
fn three_pages(w: &World, session: SessionId) -> (CourseCreated, DocId, DocId) {
    let c = w.course(session, "Analysis");
    let new_page = Some(NewPage {
        course: c.course,
        section: c.section,
    });
    let (p2, p3) = (DocId(w.id()), DocId(w.id()));
    for p in [p2, p3] {
        w.add_to(session, p, new_page, vec![w.stroke(5.0, 5.0)])
            .unwrap();
    }
    (c, p2, p3)
}

fn mv(w: &World, session: SessionId, from: DocId, to: DocId, id: StrokeId) {
    let _: Applied = w
        .core
        .run(
            &InkMoveToPage {
                session,
                from,
                to,
                ids: vec![id],
                matrix: Matrix::IDENTITY,
            },
            None,
        )
        .unwrap();
}

fn purge_page(w: &World, session: SessionId, page: DocId) {
    let _: Applied = w.core.run(&PageTrash { session, page }, None).unwrap();
    let _: Purged = w
        .core
        .run(
            &TrashPurge {
                session,
                targets: vec![TrashRef::Page { page }],
            },
            None,
        )
        .unwrap();
}

/// Whether the stroke is on the page; a page that is gone holds nothing.
fn on(w: &World, page: DocId, id: StrokeId) -> bool {
    w.core
        .ink(&InkPage { page })
        .is_ok_and(|b| b.records.iter().any(|r| r.id == id))
}

/// How many of `pages` hold the stroke.
fn places(w: &World, pages: &[DocId], id: StrokeId) -> usize {
    pages.iter().filter(|p| on(w, **p, id)).count()
}

// ---------------------------------------------------------------------------------------------
// Purge and steps that carry a stroke from one page to another
// ---------------------------------------------------------------------------------------------

#[test]
fn purging_the_source_page_of_a_move_keeps_the_stroke_on_its_target() {
    let w = World::new();
    let a = w.session();
    let (c, p2, _) = three_pages(&w, a);
    let s = w.write(a, c.page);
    mv(&w, a, c.page, p2, s);
    purge_page(&w, a, c.page);
    // Whatever undo takes back now, it is never half of the move.
    for _ in 0..4 {
        w.undo(a);
        assert!(w.ids_on(p2).contains(&s), "the moved stroke is gone");
    }
}

#[test]
fn purging_the_source_page_of_a_move_drops_that_step() {
    let w = World::new();
    let a = w.session();
    let (c, p2, _) = three_pages(&w, a);
    let s = w.write(a, c.page);
    mv(&w, a, c.page, p2, s);
    purge_page(&w, a, c.page);
    w.undo(a);
    assert!(w.ids_on(p2).contains(&s));
}

#[test]
fn purging_the_target_page_of_a_move_never_brings_the_stroke_back() {
    let w = World::new();
    let a = w.session();
    let (c, p2, _) = three_pages(&w, a);
    let s = w.write(a, c.page);
    mv(&w, a, c.page, p2, s);
    purge_page(&w, a, p2);
    for _ in 0..4 {
        w.undo(a);
        assert!(
            !on(&w, c.page, s),
            "a stroke that was deleted for good is back"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Undo across two windows: a transfer applies as a whole or not at all
// ---------------------------------------------------------------------------------------------

#[test]
fn undoing_a_move_leaves_a_stroke_another_window_erased_on_the_target() {
    let w = World::new();
    let (a, b) = (w.session(), w.session());
    let (c, p2, p3) = three_pages(&w, a);
    let s = w.write(a, c.page);
    mv(&w, a, c.page, p2, s);
    w.erase(b, p2, vec![s], vec![]).unwrap();
    w.undo(a);
    assert_eq!(
        places(&w, &[c.page, p2, p3], s),
        0,
        "erased elsewhere stays erased"
    );
    // B's own undo still brings it back where B erased it.
    w.undo(b);
    assert_eq!(w.ids_on(p2).iter().filter(|i| **i == s).count(), 1);
    assert_eq!(places(&w, &[c.page, p2, p3], s), 1);
}

#[test]
fn undoing_a_move_leaves_a_stroke_another_window_moved_on() {
    let w = World::new();
    let (a, b) = (w.session(), w.session());
    let (c, p2, p3) = three_pages(&w, a);
    let s = w.write(a, c.page);
    mv(&w, a, c.page, p2, s);
    mv(&w, b, p2, p3, s);
    w.undo(a);
    assert_eq!(places(&w, &[c.page, p2, p3], s), 1, "one id, one page");
    assert!(w.ids_on(p3).contains(&s));
}

#[test]
fn undoing_a_move_leaves_a_stroke_another_window_changed_on_the_target() {
    let w = World::new();
    let (a, b) = (w.session(), w.session());
    let (c, p2, p3) = three_pages(&w, a);
    let s = w.write(a, c.page);
    mv(&w, a, c.page, p2, s);
    let _: Applied = w
        .core
        .run(
            &InkTransform {
                session: b,
                page: p2,
                ids: vec![s],
                matrix: support::SHIFT,
            },
            None,
        )
        .unwrap();
    w.undo(a);
    // B moved the stroke on page 2 last: it stays there with B's transform.
    assert_eq!(places(&w, &[c.page, p2, p3], s), 1);
    let on_p2 = w.ink(p2).records.into_iter().find(|r| r.id == s).unwrap();
    assert_eq!(on_p2.xf, Some(support::SHIFT));
}

#[test]
fn undoing_a_cut_leaves_the_pieces_when_another_window_erased_one() {
    let w = World::new();
    let (a, b) = (w.session(), w.session());
    let c = w.course(a, "Analysis");
    let s = w.write(a, c.page);
    let untouched = w.write(a, c.page);
    let (p1, p2) = (w.stroke(100.0, 200.0), w.stroke(140.0, 200.0));
    let (p1_id, p2_id) = (p1.id, p2.id);
    // One step: `untouched` is erased whole, `s` is cut into two pieces.
    w.erase(a, c.page, vec![s, untouched], vec![(s, p1), (s, p2)])
        .unwrap();
    w.erase(b, c.page, vec![p1_id], vec![]).unwrap();
    w.undo(a);
    let ids = w.ids_on(c.page);
    assert!(!ids.contains(&s), "the whole stroke is back: {ids:?}");
    assert!(ids.contains(&p2_id), "the other piece went: {ids:?}");
    assert!(!ids.contains(&p1_id));
    // The stroke that was erased whole in the same step is no part of the cut: it comes back.
    assert!(ids.contains(&untouched));
    // Redo takes it away again and leaves the cut alone.
    w.redo(a);
    let ids = w.ids_on(c.page);
    assert!(!ids.contains(&untouched) && ids.contains(&p2_id) && !ids.contains(&s));
}

#[test]
fn undoing_an_erase_leaves_a_stroke_another_window_sent_again() {
    let w = World::new();
    let (a, b) = (w.session(), w.session());
    let c = w.course(a, "Analysis");
    let record = w.stroke(60.0, 90.0);
    let s = record.id;
    w.add(a, c.page, vec![record.clone()]).unwrap();
    let _: Applied = w
        .core
        .run(
            &InkTransform {
                session: a,
                page: c.page,
                ids: vec![s],
                matrix: support::SHIFT,
            },
            None,
        )
        .unwrap();
    w.erase(b, c.page, vec![s], vec![]).unwrap();
    // A sends its add again (a retry): the stroke is back as A wrote it, without the shift.
    w.add(a, c.page, vec![record]).unwrap();
    w.undo(b);
    // B's erase is taken back as a whole or not at all: its old transform stays off A's stroke.
    let on_page = w
        .ink(c.page)
        .records
        .into_iter()
        .find(|r| r.id == s)
        .unwrap();
    assert_eq!(on_page.xf, None);
}

#[test]
fn a_move_and_a_cut_still_undo_and_redo_as_a_whole() {
    let w = World::new();
    let a = w.session();
    let (c, p2, _) = three_pages(&w, a);
    let s = w.write(a, c.page);
    mv(&w, a, c.page, p2, s);
    let (q1, q2) = (w.stroke(100.0, 200.0), w.stroke(140.0, 200.0));
    let (q1_id, q2_id) = (q1.id, q2.id);
    w.erase(a, p2, vec![s], vec![(s, q1), (s, q2)]).unwrap();
    for _ in 0..3 {
        w.undo(a);
        assert!(w.ids_on(p2).contains(&s) && !w.ids_on(p2).contains(&q1_id));
        w.undo(a);
        assert_eq!(w.ids_on(c.page), vec![s]);
        assert!(!w.ids_on(p2).contains(&s));
        w.redo(a);
        assert!(w.ids_on(c.page).is_empty() && w.ids_on(p2).contains(&s));
        w.redo(a);
        let ids = w.ids_on(p2);
        assert!(ids.contains(&q1_id) && ids.contains(&q2_id) && !ids.contains(&s));
    }
}

// ---------------------------------------------------------------------------------------------
// Sizes and ids at the boundary
// ---------------------------------------------------------------------------------------------

/// The largest stroke the format allows: every point far from the last one, with pressure and
/// tilt.
fn huge_stroke(w: &World) -> InkRecord {
    let mut stroke = Stroke::new(Tool::Fountain, Colour::Ink(InkId::Ink), 230);
    stroke.channels = Channels {
        pressure: true,
        tilt: true,
        time: false,
    };
    stroke.points = (0..65_535)
        .map(|i| {
            let sign = if i % 2 == 0 { 1 } else { -1 };
            Point {
                x: sign * (1 << 24),
                y: -sign * (1 << 24),
                pressure: if i % 2 == 0 { 1023 } else { 0 },
                tilt_x: (sign * 90) as i8,
                tilt_y: (-sign * 90) as i8,
                t: 0,
            }
        })
        .collect();
    InkRecord::new(StrokeId(w.id()), paigares_ink::encode(&stroke).unwrap())
}

#[test]
fn a_stroke_the_page_check_refuses_is_refused_when_it_arrives() {
    let mut w = World::new();
    let a = w.session();
    let c = w.course(a, "Analysis");
    let kept = w.write(a, c.page);
    let huge = huge_stroke(&w);
    assert!(huge.stroke.len() > paigares_doc::validate::MAX_STROKE_BYTES);
    let e = w.add(a, c.page, vec![huge.clone()]).unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::BadRequest, "error.stroke_invalid")
    );
    assert_eq!(serde_json::to_value(&e.params["reason"]).unwrap(), "size");
    // As a piece of an erase it is refused the same way.
    let e = w
        .erase(a, c.page, vec![kept], vec![(kept, huge)])
        .unwrap_err();
    assert_eq!(key(&e), "error.stroke_invalid");
    // The page stays readable after a restart.
    w.restart();
    assert_eq!(w.ids_on(c.page), vec![kept]);
}

#[test]
fn a_new_page_cannot_take_the_id_of_a_section() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let section = SectionId(w.id());
    let made: SectionCreated = w
        .core
        .run(
            &SectionCreate {
                session: s,
                course: c.course,
                id: section,
            },
            None,
        )
        .unwrap();
    w.write(s, made.page);
    let new_page = Some(NewPage {
        course: c.course,
        section,
    });
    let e = w
        .add_to(s, DocId(section.0), new_page, vec![w.stroke(10.0, 10.0)])
        .unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::Conflict, "error.page_elsewhere")
    );
    // Nor the id of another lecture of the course, while it writes into the first one.
    let e = w
        .add_to(
            s,
            DocId(section.0),
            Some(NewPage {
                course: c.course,
                section: c.section,
            }),
            vec![w.stroke(10.0, 10.0)],
        )
        .unwrap_err();
    assert_eq!(key(&e), "error.page_elsewhere");
    let course: Course = w.core.run(&CourseGet { course: c.course }, None).unwrap();
    assert_eq!(course.sections.len(), 2);
}

#[test]
fn a_new_page_needs_a_uuid_v7() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let new_page = Some(NewPage {
        course: c.course,
        section: c.section,
    });
    let mut bytes = w.id().to_bytes();
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    let v4 = DocId(paigares_model::Id::from_bytes(bytes));
    let e = w
        .add_to(s, v4, new_page, vec![w.stroke(10.0, 10.0)])
        .unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::BadRequest, "error.bad_arguments")
    );
    assert_eq!(w.pages(c.course, c.section).pages.len(), 1);
}

#[test]
fn a_window_holds_a_bounded_number_of_sessions_and_subscriptions() {
    let w = World::new();
    let open = |owner: &str| {
        let reply = w
            .core
            .request(&Request {
                owner: Some(owner.into()),
                ..Request::json("session.open", serde_json::json!({}))
            })
            .unwrap();
        serde_json::from_value::<SessionOpened>(reply.into_json())
            .unwrap()
            .session
    };
    // Nothing is on any journal yet, so an undo only tells whether the session is known.
    let known = |session: SessionId| w.core.run(&Undo { session }, None).is_ok();
    let other = open("second");
    let first = open("main");
    let mine: Vec<SessionId> = (1..SESSIONS_MAX).map(|_| open("main")).collect();
    assert!(known(first) && mine.iter().all(|s| known(*s)));
    // One more than a window may hold: its oldest session goes, nobody else's.
    let extra = open("main");
    assert!(!known(first), "the oldest session of the window stays");
    assert!(known(extra) && known(other) && mine.iter().all(|s| known(*s)));
    // Rust callers without an owner (tests, tools, later the hub's rooms) are not counted.
    let free: Vec<SessionId> = (0..SESSIONS_MAX + 4).map(|_| w.session()).collect();
    assert!(free.iter().all(|s| known(*s)));

    // Subscriptions: the oldest of the window goes as well.
    let hits: Arc<Mutex<Vec<usize>>> = Arc::default();
    let sink = |n: usize| -> paigares_core::EventSink {
        let hits = hits.clone();
        Box::new(move |_| hits.lock().unwrap().push(n))
    };
    let foreign = Arc::new(AtomicUsize::new(0));
    let counted = foreign.clone();
    w.core
        .subscribe(
            vec![Topic::Library],
            Some("second".into()),
            Box::new(move |_| {
                counted.fetch_add(1, Ordering::SeqCst);
            }),
        )
        .unwrap();
    for n in 0..SUBSCRIPTIONS_MAX + 3 {
        w.core
            .subscribe(vec![Topic::Library], Some("main".into()), sink(n))
            .unwrap();
    }
    w.course(other, "Analysis");
    let mut seen = std::mem::take(&mut *hits.lock().unwrap());
    seen.sort_unstable();
    let expected: Vec<usize> = (3..SUBSCRIPTIONS_MAX + 3).collect();
    assert_eq!(seen, expected);
    assert_eq!(foreign.load(Ordering::SeqCst), 1);

    // A subscription names a bounded number of topics.
    let many = |n: usize| -> Vec<Topic> {
        (0..n)
            .map(|i| Topic::Page {
                page: DocId(paigares_model::Id::from_u128(i as u128)),
            })
            .collect()
    };
    assert!(
        w.core
            .subscribe(many(TOPICS_MAX), Some("main".into()), sink(0))
            .is_ok()
    );
    let e = w
        .core
        .subscribe(many(TOPICS_MAX + 1), Some("main".into()), sink(0))
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::PayloadTooLarge);
}

#[test]
fn oversized_frames_and_lists_are_refused_before_they_are_read() {
    let w = World::new();
    let s = w.session();
    // Arguments longer than any operation needs.
    let args = vec![b' '; ARGS_MAX + 1];
    let frame = CallFrame {
        name: "library.list",
        args: &args,
        payload: &[],
    }
    .encode();
    let e = Request::from_frame(None, &frame).unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::PayloadTooLarge, "error.frame_invalid")
    );
    // A frame longer than its three parts may be together.
    let payload = vec![0u8; FRAME_MAX];
    let frame = CallFrame {
        name: "ink.add",
        args: b"{}",
        payload: &payload,
    }
    .encode();
    let e = Request::from_frame(None, &frame).unwrap_err();
    assert_eq!(e.code, ErrorCode::PayloadTooLarge);
    // The largest frame the limits allow still decodes.
    let args = vec![b' '; ARGS_MAX];
    let frame = CallFrame {
        name: "library.list",
        args: &args,
        payload: &[],
    }
    .encode();
    assert_eq!(
        key(&Request::from_frame(None, &frame).unwrap_err()),
        "error.bad_arguments",
        "blank arguments are not JSON, but the frame is fine"
    );

    // More items than a purge may name.
    let targets: Vec<TrashRef> = (0..=IDS_MAX)
        .map(|i| TrashRef::Page {
            page: DocId(paigares_model::Id::from_u128(i as u128)),
        })
        .collect();
    let e = w
        .core
        .run(
            &TrashPurge {
                session: s,
                targets,
            },
            None,
        )
        .unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::PayloadTooLarge, "error.too_many_ids")
    );
}

// ---------------------------------------------------------------------------------------------
// The data directory
// ---------------------------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn the_data_directory_is_private() {
    use std::os::unix::fs::PermissionsExt;

    use paigares_core::{Core, DATABASE_FILE};
    use paigares_model::CoreRole;

    let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    // A directory an earlier version (or a copy for support) left open to others, with a
    // database in it that is just as open.
    std::fs::create_dir(&data).unwrap();
    std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o755)).unwrap();
    {
        let core = Core::open(CoreRole::Device, &data).unwrap();
        let s = core.run(&SessionOpen {}, None).unwrap().session;
        let _: CourseCreated = core
            .run(
                &CourseCreate {
                    session: s,
                    id: DocId(paigares_model::Id::from_u128(
                        0x0190_0000_0000_7000_8000_0000_0000_0001,
                    )),
                    section: SectionId(paigares_model::Id::from_u128(
                        0x0190_0000_0000_7000_8000_0000_0000_0002,
                    )),
                    title: "A".into(),
                },
                None,
            )
            .unwrap();
        let files: Vec<std::path::PathBuf> = std::fs::read_dir(&data)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert!(files.iter().any(|f| f.ends_with(DATABASE_FILE)));
        assert!(
            files
                .iter()
                .any(|f| f.ends_with(format!("{DATABASE_FILE}.lock")))
        );
        assert_eq!(mode(&data), 0o700);
        for f in &files {
            assert_eq!(mode(f) & 0o077, 0, "{}: {:o}", f.display(), mode(f));
        }
    }
    // Files that were wider are narrowed at the next start.
    for name in [DATABASE_FILE.to_owned(), format!("{DATABASE_FILE}.lock")] {
        std::fs::set_permissions(data.join(name), std::fs::Permissions::from_mode(0o644)).unwrap();
    }
    std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o755)).unwrap();
    drop(Core::open(CoreRole::Device, &data).unwrap());
    assert_eq!(mode(&data), 0o700);
    for entry in std::fs::read_dir(&data).unwrap() {
        let f = entry.unwrap().path();
        assert_eq!(mode(&f) & 0o077, 0, "{}: {:o}", f.display(), mode(&f));
    }

    // A fresh directory, with its parents, is made for the owner alone.
    let deep = dir.path().join("a").join("b");
    drop(Core::open(CoreRole::Device, &deep).unwrap());
    assert_eq!(mode(&deep), 0o700);

    // A shared place that holds other things keeps its mode; the files are private anyway.
    let shared = dir.path().join("shared");
    std::fs::create_dir(&shared).unwrap();
    std::fs::set_permissions(&shared, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(shared.join("someone-elses.txt"), b"x").unwrap();
    drop(Core::open(CoreRole::Device, &shared).unwrap());
    assert_eq!(mode(&shared), 0o755);
    assert_eq!(mode(&shared.join(DATABASE_FILE)) & 0o077, 0);
    assert_eq!(
        mode(&shared.join(format!("{DATABASE_FILE}.lock"))) & 0o077,
        0
    );
}

/// Review finding 9: `course_changed` names the session whose command caused it. A window
/// that wrote a stroke skips the reload its own answer already covered; every other window
/// still reloads.
#[test]
fn a_course_change_names_the_session_that_caused_it() {
    let w = World::new();
    let (a, b) = (w.session(), w.session());
    let c = w.course(a, "Analysis");
    let seen: Arc<Mutex<Vec<Event>>> = Arc::default();
    let sink: paigares_core::EventSink = {
        let seen = seen.clone();
        Box::new(move |e| seen.lock().unwrap().push(e.clone()))
    };
    w.core
        .subscribe(vec![Topic::Course { course: c.course }], None, sink)
        .unwrap();
    let take = || std::mem::take(&mut *seen.lock().unwrap());
    let by = |session: SessionId| Event::CourseChanged {
        course: c.course,
        session: Some(session),
    };

    // A stroke, and another window's stroke that makes a page.
    w.write(a, c.page);
    assert_eq!(take(), vec![by(a)]);
    let page2 = DocId(w.id());
    w.add_to(
        b,
        page2,
        Some(NewPage {
            course: c.course,
            section: c.section,
        }),
        vec![w.stroke(1.0, 1.0)],
    )
    .unwrap();
    assert_eq!(take(), vec![by(b)]);

    // Undo and redo are the session's own changes too.
    assert!(w.undo(a).applied);
    assert_eq!(take(), vec![by(a)]);
    assert!(w.redo(a).applied);
    assert_eq!(take(), vec![by(a)]);

    // So are the trash and the purge.
    let _: Applied = w
        .core
        .run(
            &PageTrash {
                session: b,
                page: page2,
            },
            None,
        )
        .unwrap();
    assert_eq!(take(), vec![by(b)]);
    let _: Purged = w
        .core
        .run(
            &TrashPurge {
                session: a,
                targets: vec![TrashRef::Page { page: page2 }],
            },
            None,
        )
        .unwrap();
    assert_eq!(take(), vec![by(a)]);
}

/// Review finding core-2: nothing limits the strokes of a page (endless paper puts a whole
/// lecture on one), but the answer of `ink.page` was read with the limit of a request, 10,000
/// records. A page above it was saved and could no longer be read.
#[test]
fn a_page_with_more_than_ten_thousand_strokes_can_be_read() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let total = IDS_MAX + 1;
    let mut sent = Vec::with_capacity(total);
    while sent.len() < total {
        let records: Vec<InkRecord> = (0..(total - sent.len()).min(2_500))
            .map(|i| w.stroke(10.0 + (i % 50) as f64, 20.0 + (i / 50) as f64))
            .collect();
        sent.extend(records.iter().map(|r| r.id));
        w.add(s, c.page, records).unwrap();
    }
    assert_eq!(
        w.pages(c.course, c.section).pages[0].strokes as usize,
        total
    );

    let read = w.core.ink(&InkPage { page: c.page });
    let read = read.unwrap_or_else(|e| panic!("ink.page of {total} strokes: {}", key(&e)));
    let mut ids: Vec<StrokeId> = read.records.iter().map(|r| r.id).collect();
    ids.sort();
    sent.sort();
    assert_eq!(ids, sent);

    // A request keeps its limit: one stroke more than a batch may carry is refused whole.
    let page2 = DocId(w.id());
    let new_page = Some(NewPage {
        course: c.course,
        section: c.section,
    });
    let too_many: Vec<InkRecord> = (0..total).map(|_| w.stroke(10.0, 20.0)).collect();
    let e = w.add_to(s, page2, new_page, too_many).unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::PayloadTooLarge, "error.batch_invalid")
    );
    assert_eq!(w.pages(c.course, c.section).pages.len(), 1);
}
