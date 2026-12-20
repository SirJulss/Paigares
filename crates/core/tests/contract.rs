//! The Test 1 contract (`docs/api/test1.md`) against the core, operation by operation.

mod support;

use std::sync::{Arc, Mutex};

use paigares_core::{BackingError, Core, Options, Request};
use paigares_ink::{Colour, HighlighterId, InkId};
use paigares_model::ops::*;
use paigares_model::wire::InkBatch;
use paigares_model::{CoreRole, DocId, ErrorCode, SectionId, StrokeId};
use support::{DAY_MS, SHIFT, World, key};

#[test]
fn a_new_course_has_lecture_one_and_its_first_page() {
    let w = World::new();
    assert!(w.library().courses.is_empty());
    let s = w.session();
    let c = w.course(s, "  Theoretische Informatik ");
    assert_eq!(c.page, first_page_id(c.section));
    assert!(c.undo.can_undo);

    let lib = w.library();
    assert_eq!(lib.courses.len(), 1);
    let row = &lib.courses[0];
    assert_eq!(row.title, "Theoretische Informatik");
    assert_eq!(row.paper, Paper::default());
    assert_eq!((row.lectures, row.last_lecture.unwrap().number), (1, 1));

    let course: Course = w.core.run(&CourseGet { course: c.course }, None).unwrap();
    assert_eq!(course.sections.len(), 1);
    assert_eq!(course.sections[0].first_page, Some(c.page));
    let pages = w.pages(c.course, c.section);
    assert_eq!(pages.pages.len(), 1);
    assert_eq!(
        (
            pages.pages[0].number,
            pages.pages[0].rev,
            pages.pages[0].strokes
        ),
        (1, 0, 0)
    );
    assert!(w.ink(c.page).records.is_empty());
}

#[test]
fn creating_is_idempotent_and_ids_never_change_hands() {
    let w = World::new();
    let s = w.session();
    let first = CourseCreate {
        session: s,
        id: DocId(w.id()),
        section: SectionId(w.id()),
        title: "Analysis".into(),
    };
    let a: CourseCreated = w.core.run(&first, None).unwrap();
    // The same call again: the same answer, no second course, no second undo step.
    let b: CourseCreated = w.core.run(&first, None).unwrap();
    assert_eq!(a, b);
    assert_eq!(w.library().courses.len(), 1);
    assert!(w.undo(s).applied);
    assert!(!w.undo(s).applied, "one step only");
    w.redo(s);

    let other_title = CourseCreate {
        title: "Algebra".into(),
        ..first.clone()
    };
    let e = w.core.run(&other_title, None).unwrap_err();
    assert_eq!((e.code, key(&e)), (ErrorCode::Conflict, "error.id_exists"));
    // A section id that is already a section elsewhere.
    let stolen = CourseCreate {
        id: DocId(w.id()),
        ..first.clone()
    };
    assert_eq!(
        key(&w.core.run(&stolen, None).unwrap_err()),
        "error.id_exists"
    );

    let lecture = SectionCreate {
        session: s,
        id: SectionId(w.id()),
        course: a.course,
    };
    let l1: SectionCreated = w.core.run(&lecture, None).unwrap();
    let l2: SectionCreated = w.core.run(&lecture, None).unwrap();
    assert_eq!(l1, l2);
    assert_eq!(l1.section.number, 2);
    assert_eq!(l1.page, first_page_id(lecture.id));

    for (title, expected) in [
        ("   ", "error.title_empty"),
        ("a\u{7}b", "error.title_invalid"),
    ] {
        let e = w
            .core
            .run(
                &CourseRename {
                    session: s,
                    course: a.course,
                    title: title.into(),
                },
                None,
            )
            .unwrap_err();
        assert_eq!((e.code, key(&e)), (ErrorCode::BadRequest, expected));
    }
    let long = w
        .core
        .run(
            &CourseRename {
                session: s,
                course: a.course,
                title: "x".repeat(121),
            },
            None,
        )
        .unwrap_err();
    assert_eq!(key(&long), "error.title_too_long");
    assert_eq!(serde_json::to_value(&long.params["max"]).unwrap(), 120);
}

#[test]
fn lecture_numbers_never_repeat() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Logik");
    let create = |w: &World| -> SectionCreated {
        w.core
            .run(
                &SectionCreate {
                    session: s,
                    id: SectionId(w.id()),
                    course: c.course,
                },
                None,
            )
            .unwrap()
    };
    let two = create(&w);
    let _: Applied = w
        .core
        .run(
            &SectionTrash {
                session: s,
                course: c.course,
                section: two.section.id,
            },
            None,
        )
        .unwrap();
    // Lectures in the trash count too.
    assert_eq!(create(&w).section.number, 3);
    let course: Course = w.core.run(&CourseGet { course: c.course }, None).unwrap();
    let numbers: Vec<u16> = course.sections.iter().map(|x| x.number).collect();
    assert_eq!(numbers, vec![1, 3]);
    assert_eq!(w.library().courses[0].lectures, 2);
}

#[test]
fn ink_is_stored_as_sent_with_the_session_user_as_author() {
    let w = World::new();
    let opened: SessionOpened = w.core.run(&SessionOpen {}, None).unwrap();
    assert_eq!(opened.undo_limit, 200);
    let s = opened.session;
    let c = w.course(s, "Analysis");
    let plain = w.stroke(100.0, 300.0);
    let mut styled = w.stroke(100.0, 500.0);
    styled.xf = Some(SHIFT);
    // The batch order does not matter: a page answers its strokes by id, oldest first.
    let applied = w
        .add(s, c.page, vec![styled.clone(), plain.clone()])
        .unwrap();
    assert_eq!(
        applied.pages,
        vec![PageRev {
            page: c.page,
            rev: 1
        }]
    );
    assert!(!applied.in_trash);

    let batch = w.ink(c.page);
    assert_eq!(batch.rev, 1);
    assert_eq!(batch.records.len(), 2);
    for (got, sent) in batch.records.iter().zip([&plain, &styled]) {
        assert_eq!(
            (got.id, &got.stroke, got.xf),
            (sent.id, &sent.stroke, sent.xf)
        );
        assert_eq!(got.author, Some(opened.user));
    }
    let summary = &w.pages(c.course, c.section).pages[0];
    assert_eq!((summary.rev, summary.strokes), (1, 2));
    assert!(summary.ink_bottom > 500.0, "{}", summary.ink_bottom);

    // Some strokes of the page; unknown ids are left out.
    let some = w
        .core
        .ink(&InkStrokes {
            page: c.page,
            ids: vec![styled.id, StrokeId(w.id()), styled.id],
        })
        .unwrap();
    assert_eq!(some.records.len(), 1);
    assert_eq!(some.records[0].id, styled.id);
}

#[test]
fn a_retried_add_changes_nothing_and_other_bytes_are_a_conflict() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let r = w.stroke(100.0, 200.0);
    w.add(s, c.page, vec![r.clone()]).unwrap();
    w.undo(s);
    w.redo(s);
    w.undo(s);
    w.add(s, c.page, vec![r.clone()]).unwrap();
    assert!(
        !w.core.run(&Redo { session: s }, None).unwrap().applied,
        "a new step clears redo"
    );
    // Now the retry: nothing changes, no step is added, the answer names no page.
    let again = w.add(s, c.page, vec![r.clone()]).unwrap();
    assert!(again.pages.is_empty());
    assert_eq!(w.ink(c.page).rev, 5);
    let mut other = w.stroke(300.0, 300.0);
    other.id = r.id;
    let e = w.add(s, c.page, vec![other]).unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::Conflict, "error.stroke_exists")
    );
}

#[test]
fn bad_ink_is_rejected_with_the_contract_errors() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let call = |payload: Vec<u8>| {
        w.core
            .request(&Request {
                owner: None,
                name: "ink.add".into(),
                args: serde_json::json!({"session": s, "page": c.page}),
                payload,
            })
            .unwrap_err()
    };
    let e = call(Vec::new());
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::BadRequest, "error.batch_invalid")
    );
    let good = w.stroke(1.0, 1.0);
    // The batch names another page.
    let elsewhere = InkBatch {
        page: DocId(w.id()),
        rev: 0,
        records: vec![good.clone()],
    };
    assert_eq!(key(&call(elsewhere.encode())), "error.batch_invalid");
    // Bytes that are no stroke.
    let mut broken = good.clone();
    broken.stroke = vec![1, 2, 3];
    let e = call(
        InkBatch {
            page: c.page,
            rev: 0,
            records: vec![broken],
        }
        .encode(),
    );
    assert_eq!(key(&e), "error.stroke_invalid");
    // An id that is no UUIDv7.
    let mut v8 = good.clone();
    v8.id = StrokeId(first_page_id(c.section).0);
    let e = call(
        InkBatch {
            page: c.page,
            rev: 0,
            records: vec![v8],
        }
        .encode(),
    );
    assert_eq!(key(&e), "error.stroke_invalid");
    // More bytes than an update batch may have.
    let e = call(vec![0u8; 4 * 1024 * 1024 + 1]);
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::PayloadTooLarge, "error.batch_invalid")
    );
    // An unknown page, session and command.
    let e = w.add(s, DocId(w.id()), vec![]).unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::NotFound, "error.page_not_found")
    );
    let e = w
        .add(paigares_model::SessionId(w.id()), c.page, vec![])
        .unwrap_err();
    assert_eq!(key(&e), "error.session_unknown");
    let e = w
        .core
        .call("ink.frobnicate", &serde_json::json!({}))
        .unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::NotImplemented, "error.unknown_command")
    );
    let e = w
        .core
        .call("course.get", &serde_json::json!({"course": 5}))
        .unwrap_err();
    assert_eq!(key(&e), "error.bad_arguments");
    assert!(w.ink(c.page).records.is_empty());
}

#[test]
fn a_page_comes_into_being_with_its_first_stroke() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let page2 = DocId(w.id());
    let new_page = Some(NewPage {
        course: c.course,
        section: c.section,
    });
    let r = w.stroke(100.0, 100.0);
    w.add_to(s, page2, new_page, vec![r.clone()]).unwrap();
    let pages = w.pages(c.course, c.section).pages;
    assert_eq!(
        pages.iter().map(|p| (p.id, p.number)).collect::<Vec<_>>(),
        vec![(c.page, 1), (page2, 2)]
    );
    // The same call again is harmless, also with `new_page`.
    assert!(
        w.add_to(s, page2, new_page, vec![r])
            .unwrap()
            .pages
            .is_empty()
    );

    // One step: undo takes the stroke and the page, redo brings both back.
    let undone = w.undo(s);
    assert!(undone.applied);
    assert_eq!(w.pages(c.course, c.section).pages.len(), 1);
    assert!(matches!(undone.location, Some(Location::Page { page, .. }) if page == c.page));
    let e = w.core.ink(&InkPage { page: page2 }).unwrap_err();
    assert_eq!(key(&e), "error.page_not_found");
    w.redo(s);
    assert_eq!(w.pages(c.course, c.section).pages.len(), 2);
    assert_eq!(w.ink(page2).records.len(), 1);

    // The page belongs to its section for good.
    let other = w.course(s, "Algebra");
    let wrong = Some(NewPage {
        course: other.course,
        section: other.section,
    });
    let e = w.add_to(s, page2, wrong, vec![]).unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::Conflict, "error.page_elsewhere")
    );
    let unknown = Some(NewPage {
        course: c.course,
        section: SectionId(w.id()),
    });
    let e = w.add_to(s, DocId(w.id()), unknown, vec![]).unwrap_err();
    assert_eq!(key(&e), "error.section_not_found");
}

/// What the editor relies on since review finding core-1 of 13 December 2026: it names
/// `new_page` with every `ink.add`, so a stroke sent behind the undo that removed its page makes
/// the page again instead of being refused. (This test passed before that fix: the fix is in the
/// editor, and `e2e/tests/save-undo.spec.ts` is the test that failed.)
#[test]
fn a_stroke_behind_the_undo_that_removed_its_page_makes_the_page_again() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let page2 = DocId(w.id());
    let new_page = Some(NewPage {
        course: c.course,
        section: c.section,
    });
    let first = w.stroke(100.0, 100.0);
    w.add_to(s, page2, new_page, vec![first.clone()]).unwrap();
    // A stroke on a page that is there: `new_page` changes nothing about the page.
    let second = w.stroke(100.0, 150.0);
    w.add_to(s, page2, new_page, vec![second.clone()]).unwrap();
    assert_eq!(w.pages(c.course, c.section).pages.len(), 2);
    assert_eq!(w.ids_on(page2).len(), 2);
    w.undo(s);
    assert_eq!(w.ids_on(page2), vec![first.id]);

    // The undo of the page's first stroke takes the page along.
    w.undo(s);
    assert_eq!(w.pages(c.course, c.section).pages.len(), 1);
    // Without `new_page` the core cannot tell where the page belongs: the stroke is refused.
    let next = w.stroke(100.0, 200.0);
    let e = w.add(s, page2, vec![next.clone()]).unwrap_err();
    assert_eq!(
        (e.code, key(&e), e.retryable),
        (ErrorCode::NotFound, "error.page_not_found", false)
    );
    // With it the page is back under its id, at its place, with this stroke only.
    let applied = w.add_to(s, page2, new_page, vec![next.clone()]).unwrap();
    assert!(!applied.in_trash);
    let pages = w.pages(c.course, c.section).pages;
    assert_eq!(
        pages
            .iter()
            .map(|p| (p.id, p.number, p.strokes))
            .collect::<Vec<_>>(),
        vec![(c.page, 1, 0), (page2, 2, 1)]
    );
    assert_eq!(w.ids_on(page2), vec![next.id]);
    // The undone strokes stay undone, and the new stroke is one step with its page.
    assert!(!w.redo(s).applied);
    w.undo(s);
    assert_eq!(w.pages(c.course, c.section).pages.len(), 1);
    w.redo(s);
    assert_eq!(w.ids_on(page2), vec![next.id]);
}

#[test]
fn the_pen_never_loses_ink_on_a_trashed_page() {
    let w = World::new();
    let (a, b) = (w.session(), w.session());
    let c = w.course(a, "Analysis");
    let first = w.write(a, c.page);
    // Another window trashes the page while this one is writing.
    let _: Applied = w
        .core
        .run(
            &PageTrash {
                session: b,
                page: c.page,
            },
            None,
        )
        .unwrap();
    let applied = w.add(a, c.page, vec![w.stroke(10.0, 10.0)]).unwrap();
    assert!(applied.in_trash);
    assert_eq!(w.ink(c.page).records.len(), 2);
    assert!(w.erase(a, c.page, vec![first], vec![]).unwrap().in_trash);
    // The page stays in the trash; the lasso answers `in_trash`.
    assert_eq!(w.trash().items.len(), 1);
    let e = w
        .core
        .run(
            &InkTransform {
                session: a,
                page: c.page,
                ids: vec![],
                matrix: SHIFT,
            },
            None,
        )
        .unwrap_err();
    assert_eq!((e.code, key(&e)), (ErrorCode::Conflict, "error.in_trash"));
    // A new page in a trashed section takes ink too.
    let _: Applied = w
        .core
        .run(
            &SectionTrash {
                session: b,
                course: c.course,
                section: c.section,
            },
            None,
        )
        .unwrap();
    let new_page = Some(NewPage {
        course: c.course,
        section: c.section,
    });
    assert!(
        w.add_to(a, DocId(w.id()), new_page, vec![w.stroke(1.0, 1.0)])
            .unwrap()
            .in_trash
    );
}

#[test]
fn erasing_removes_strokes_and_keeps_pieces_with_their_parents_look() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let other = w.write(s, c.page);
    let mut parent = w.stroke(100.0, 100.0);
    parent.xf = Some(SHIFT);
    w.add(s, c.page, vec![parent.clone()]).unwrap();
    let (left, right) = (w.stroke(100.0, 100.0), w.stroke(140.0, 100.0));
    let gone = StrokeId(w.id());
    let applied = w
        .erase(
            s,
            c.page,
            vec![parent.id, gone],
            vec![
                (parent.id, left.clone()),
                (parent.id, right.clone()),
                (gone, w.stroke(1.0, 1.0)),
            ],
        )
        .unwrap();
    assert_eq!(applied.pages.len(), 1);
    let batch = w.ink(c.page);
    let ids: Vec<StrokeId> = batch.records.iter().map(|r| r.id).collect();
    assert_eq!(
        ids,
        vec![other, left.id, right.id],
        "the piece of a missing parent is skipped"
    );
    for piece in &batch.records[1..] {
        assert_eq!(piece.xf, Some(SHIFT));
        assert!(piece.author.is_some());
    }
    // One step.
    w.undo(s);
    assert_eq!(w.ids_on(c.page), vec![other, parent.id]);
    assert_eq!(w.ink(c.page).records[1].xf, Some(SHIFT));

    let e = w
        .erase(
            s,
            c.page,
            vec![other],
            vec![(parent.id, w.stroke(1.0, 1.0))],
        )
        .unwrap_err();
    assert_eq!(key(&e), "error.stroke_invalid");
    let mut moved = w.stroke(1.0, 1.0);
    moved.xf = Some(SHIFT);
    let e = w
        .erase(s, c.page, vec![other], vec![(other, moved)])
        .unwrap_err();
    assert_eq!(key(&e), "error.stroke_invalid");
    let mut taken = w.stroke(1.0, 1.0);
    taken.id = parent.id;
    let e = w
        .erase(s, c.page, vec![other], vec![(other, taken)])
        .unwrap_err();
    assert_eq!(key(&e), "error.stroke_exists");
}

#[test]
fn the_lasso_moves_recolours_and_sends_strokes_to_another_page() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let id = w.write(s, c.page);
    let twice = Matrix([2.0, 0.0, 0.0, 2.0, 0.0, 0.0]);
    for m in [SHIFT, twice] {
        let _: Applied = w
            .core
            .run(
                &InkTransform {
                    session: s,
                    page: c.page,
                    ids: vec![id, StrokeId(w.id())],
                    matrix: m,
                },
                None,
            )
            .unwrap();
    }
    assert_eq!(w.ink(c.page).records[0].xf, Some(twice.after(SHIFT)));
    let _: Applied = w
        .core
        .run(
            &InkRestyle {
                session: s,
                page: c.page,
                ids: vec![id],
                colour: PenColour::Ink(InkId::Red),
            },
            None,
        )
        .unwrap();
    assert_eq!(
        w.ink(c.page).records[0].style.unwrap().colour,
        Some(Colour::Ink(InkId::Red))
    );
    let bad = Matrix([0.0; 6]);
    let e = w
        .core
        .run(
            &InkTransform {
                session: s,
                page: c.page,
                ids: vec![id],
                matrix: bad,
            },
            None,
        )
        .unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::BadRequest, "error.matrix_invalid")
    );

    // To page 2 of the same lecture: ids, style and author travel along.
    let page2 = DocId(w.id());
    let new_page = Some(NewPage {
        course: c.course,
        section: c.section,
    });
    w.add_to(s, page2, new_page, vec![w.stroke(5.0, 5.0)])
        .unwrap();
    let author = w.ink(c.page).records[0].author;
    let mv = InkMoveToPage {
        session: s,
        from: c.page,
        to: page2,
        ids: vec![id],
        matrix: SHIFT,
    };
    let applied: Applied = w.core.run(&mv, None).unwrap();
    assert_eq!(applied.pages.len(), 2);
    assert!(w.ink(c.page).records.is_empty());
    let moved = w
        .ink(page2)
        .records
        .into_iter()
        .find(|r| r.id == id)
        .unwrap();
    assert_eq!(moved.xf, Some(SHIFT.after(twice.after(SHIFT))));
    assert_eq!(moved.style.unwrap().colour, Some(Colour::Ink(InkId::Red)));
    assert_eq!(moved.author, author);

    // One step over both pages; undo goes to the source page, redo to the target page.
    let undone = w.undo(s);
    assert_eq!(undone.ink.len(), 2);
    assert!(
        matches!(undone.location, Some(Location::Page { page, rect: Some(_), .. }) if page == c.page)
    );
    assert_eq!(w.ids_on(c.page), vec![id]);
    assert_eq!(w.ink(page2).records.len(), 1);
    let redone = w.redo(s);
    assert!(matches!(redone.location, Some(Location::Page { page, .. }) if page == page2));
    assert!(w.ink(c.page).records.is_empty());

    let e = w
        .core
        .run(
            &InkMoveToPage {
                to: c.page,
                from: c.page,
                ..mv.clone()
            },
            None,
        )
        .unwrap_err();
    assert_eq!(key(&e), "error.same_page");
    let other = w.course(s, "Algebra");
    let e = w
        .core
        .run(
            &InkMoveToPage {
                from: page2,
                to: other.page,
                ..mv
            },
            None,
        )
        .unwrap_err();
    assert_eq!(key(&e), "error.other_course");
}

#[test]
fn undo_walks_back_over_pages_and_courses_and_says_where() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let _: Applied = w
        .core
        .run(
            &CourseRename {
                session: s,
                course: c.course,
                title: "Analysis I".into(),
            },
            None,
        )
        .unwrap();
    let paper = Paper {
        pattern: paigares_model::PaperPattern::Dotted,
        format: paigares_model::PaperFormat::Endless,
    };
    let _: Applied = w
        .core
        .run(
            &CourseSetPaper {
                session: s,
                course: c.course,
                paper,
            },
            None,
        )
        .unwrap();
    let id = w.write(s, c.page);
    let _: Applied = w
        .core
        .run(
            &PageTrash {
                session: s,
                page: c.page,
            },
            None,
        )
        .unwrap();
    assert!(w.pages(c.course, c.section).pages.is_empty());

    let page_undo = w.undo(s);
    assert!(matches!(page_undo.location, Some(Location::Page { page, .. }) if page == c.page));
    assert_eq!(w.pages(c.course, c.section).pages.len(), 1);
    let ink_undo = w.undo(s);
    assert_eq!(ink_undo.ink[0].removed, vec![id]);
    assert!(matches!(
        ink_undo.location,
        Some(Location::Page { rect: Some(_), .. })
    ));
    assert_eq!(
        w.undo(s).location,
        Some(Location::Course { course: c.course })
    );
    assert_eq!(w.library().courses[0].paper, Paper::default());
    assert_eq!(w.undo(s).location, Some(Location::Library));
    assert_eq!(w.library().courses[0].title, "Analysis");
    // The creation itself: the course was empty, so it goes; redo brings it back.
    let gone = w.undo(s);
    assert_eq!(gone.location, Some(Location::Library));
    assert!(!gone.undo.can_undo && gone.undo.can_redo);
    assert!(w.library().courses.is_empty());
    assert!(
        w.trash().items.is_empty(),
        "an undone creation is not in the trash"
    );
    let nothing = w.undo(s);
    assert!(!nothing.applied && nothing.location.is_none());
    for _ in 0..5 {
        assert!(w.redo(s).applied);
    }
    assert!(!w.redo(s).applied);
    assert_eq!(w.library().courses[0].title, "Analysis I");
    assert!(
        w.pages(c.course, c.section).pages.is_empty(),
        "the page is in the trash again"
    );
    assert_eq!(w.ids_on(c.page), vec![id], "with its ink");
    assert_eq!(w.trash().items.len(), 1);
}

#[test]
fn undo_never_takes_back_another_windows_change() {
    let w = World::new();
    let (a, b) = (w.session(), w.session());
    let c = w.course(a, "Analysis");
    let s = w.write(a, c.page);
    let mv = |session, matrix| -> Applied {
        w.core
            .run(
                &InkTransform {
                    session,
                    page: c.page,
                    ids: vec![s],
                    matrix,
                },
                None,
            )
            .unwrap()
    };
    // The contract's example: A moves S, B moves S again, A undoes: S keeps B's move.
    mv(a, SHIFT);
    mv(b, SHIFT);
    let both = SHIFT.after(SHIFT);
    let dropped = w.undo(a);
    // The move was overridden, so that step is dropped and the one before it (adding S) is
    // undone instead: one press always changes something.
    assert!(dropped.applied);
    assert!(w.ink(c.page).records.is_empty());
    w.redo(a);
    assert_eq!(
        w.ink(c.page).records[0].xf,
        Some(both),
        "S is back with B's move"
    );

    // A stroke another window added in between stays; a stroke erased elsewhere stays erased.
    let from_b = w.write(b, c.page);
    let mine = w.write(a, c.page);
    w.erase(b, c.page, vec![mine], vec![]).unwrap();
    let result = w.undo(a);
    // A's last step (adding `mine`) has nothing left to undo; the step before it applies.
    assert!(result.applied);
    assert!(!w.ids_on(c.page).contains(&mine));
    assert!(w.ids_on(c.page).contains(&from_b));
    // B undoes its erase: `mine` is back, written by B now, and A's redo leaves it alone.
    w.undo(b);
    assert!(w.ids_on(c.page).contains(&mine));
}

#[test]
fn undoing_a_creation_keeps_what_another_window_put_there() {
    let w = World::new();
    let (a, b) = (w.session(), w.session());
    let c = w.course(a, "Analysis");
    let theirs = w.write(b, c.page);
    // A undoes creating the course: B's ink is on its first page, so everything stays.
    let result = w.undo(a);
    assert!(!result.applied);
    assert_eq!(w.library().courses.len(), 1);
    assert_eq!(w.ids_on(c.page), vec![theirs]);

    // A page created by A's stroke, with a stroke of B on it: A's stroke goes, the page stays.
    let page2 = DocId(w.id());
    let new_page = Some(NewPage {
        course: c.course,
        section: c.section,
    });
    let mine = w.stroke(1.0, 1.0);
    w.add_to(a, page2, new_page, vec![mine.clone()]).unwrap();
    let also_theirs = w.write(b, page2);
    assert!(w.undo(a).applied);
    assert_eq!(w.ids_on(page2), vec![also_theirs]);
    assert_eq!(w.pages(c.course, c.section).pages.len(), 2);
}

#[test]
fn the_journal_keeps_two_hundred_steps() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    for _ in 0..205 {
        w.write(s, c.page);
    }
    let mut undone = 0;
    while w.undo(s).applied {
        undone += 1;
    }
    assert_eq!(undone, 200);
    assert_eq!(w.ink(c.page).records.len(), 5);
    assert_eq!(
        w.library().courses.len(),
        1,
        "the creation left the journal long ago"
    );
}

#[test]
fn the_trash_lists_restores_and_purges() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Theoretische Informatik");
    let lecture2: SectionCreated = w
        .core
        .run(
            &SectionCreate {
                session: s,
                id: SectionId(w.id()),
                course: c.course,
            },
            None,
        )
        .unwrap();
    let page2 = DocId(w.id());
    w.add_to(
        s,
        page2,
        Some(NewPage {
            course: c.course,
            section: c.section,
        }),
        vec![w.stroke(1.0, 1.0)],
    )
    .unwrap();
    let trash_page =
        |page| -> Applied { w.core.run(&PageTrash { session: s, page }, None).unwrap() };
    trash_page(page2);
    w.env.advance(1000);
    let _: Applied = w
        .core
        .run(
            &SectionTrash {
                session: s,
                course: c.course,
                section: lecture2.section.id,
            },
            None,
        )
        .unwrap();
    w.env.advance(1000);
    let _: Applied = w
        .core
        .run(
            &CourseTrash {
                session: s,
                course: c.course,
            },
            None,
        )
        .unwrap();
    assert!(w.library().courses.is_empty());
    let e = w
        .core
        .run(&CourseGet { course: c.course }, None)
        .unwrap_err();
    assert_eq!((e.code, key(&e)), (ErrorCode::Conflict, "error.in_trash"));

    let items = w.trash().items;
    assert_eq!(items.len(), 3, "newest first: course, section, page");
    assert_eq!(items[0].target, TrashRef::Course { course: c.course });
    assert_eq!(items[1].section.unwrap().number, 2);
    assert_eq!(items[2].target, TrashRef::Page { page: page2 });
    assert_eq!(
        (items[2].page_number, items[2].section.unwrap().number),
        (Some(2), 1)
    );
    assert_eq!(items[2].course_title, "Theoretische Informatik");
    assert_eq!(items[2].purge_at, items[2].trashed_at + 30 * DAY_MS);

    // Restoring the page brings back the course above it, so it is reachable again.
    let restored: Restored = w
        .core
        .run(
            &TrashRestore {
                session: s,
                target: TrashRef::Page { page: page2 },
            },
            None,
        )
        .unwrap();
    assert!(matches!(restored.location, Location::Page { page, .. } if page == page2));
    assert_eq!(w.library().courses.len(), 1);
    assert_eq!(w.pages(c.course, c.section).pages.len(), 2);
    assert_eq!(w.trash().items.len(), 1);
    let e = w
        .core
        .run(
            &TrashRestore {
                session: s,
                target: TrashRef::Page { page: page2 },
            },
            None,
        )
        .unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::Conflict, "error.not_in_trash")
    );
    // Restoring is a step: undo puts page and course back into the trash.
    w.undo(s);
    assert_eq!(w.trash().items.len(), 3);
    w.redo(s);

    // Purging is for good and drops the journal steps that touch what is gone.
    let section = TrashRef::Section {
        course: c.course,
        section: lecture2.section.id,
    };
    let e = w
        .core
        .run(
            &TrashPurge {
                session: s,
                targets: vec![TrashRef::Page { page: c.page }],
            },
            None,
        )
        .unwrap_err();
    assert_eq!(key(&e), "error.not_in_trash");
    let purged: Purged = w
        .core
        .run(
            &TrashPurge {
                session: s,
                targets: vec![section],
            },
            None,
        )
        .unwrap();
    assert_eq!(purged.items, 1);
    assert!(w.trash().items.is_empty());
    let e = w
        .core
        .ink(&InkPage {
            page: lecture2.page,
        })
        .unwrap_err();
    assert_eq!(key(&e), "error.page_not_found");
    while w.undo(s).applied {}
    while w.redo(s).applied {}
    let course: Course = w.core.run(&CourseGet { course: c.course }, None).unwrap();
    assert_eq!(
        course.sections.len(),
        1,
        "no step brings the purged lecture back"
    );

    trash_page(c.page);
    trash_page(page2);
    let emptied: Purged = w.core.run(&TrashEmpty { session: s }, None).unwrap();
    assert_eq!(emptied.items, 2);
    assert!(w.pages(c.course, c.section).pages.is_empty());
}

#[test]
fn the_trash_empties_itself_after_thirty_days() {
    let mut w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let keep = w.course(s, "Algebra");
    let page2 = DocId(w.id());
    w.add_to(
        s,
        page2,
        Some(NewPage {
            course: keep.course,
            section: keep.section,
        }),
        vec![w.stroke(1.0, 1.0)],
    )
    .unwrap();
    let _: Applied = w
        .core
        .run(
            &CourseTrash {
                session: s,
                course: c.course,
            },
            None,
        )
        .unwrap();
    let _: Applied = w
        .core
        .run(
            &PageTrash {
                session: s,
                page: page2,
            },
            None,
        )
        .unwrap();
    w.env.advance(30 * DAY_MS - 1);
    assert_eq!(w.trash().items.len(), 2);
    w.env.advance(1);
    // Listing purges what is due ...
    assert!(w.trash().items.is_empty());
    assert_eq!(w.pages(keep.course, keep.section).pages.len(), 1);
    // ... and so does a start.
    let s = w.session();
    let _: Applied = w
        .core
        .run(
            &CourseTrash {
                session: s,
                course: keep.course,
            },
            None,
        )
        .unwrap();
    w.env.advance(31 * DAY_MS);
    w.restart();
    assert!(w.library().courses.is_empty());
    assert!(w.trash().items.is_empty());
}

#[test]
fn preferences_keep_person_and_device_parts() {
    let mut w = World::new();
    let prefs: Prefs = w.core.run(&PrefsGet {}, None).unwrap();
    assert_eq!(prefs, Prefs::default());
    let patch = PrefsSet {
        appearance: Some(Appearance::Dark),
        theme_dark: Some("nord-dark".into()),
        language: Some(Language::En),
        handedness: Some(Handedness::Left),
        pen_seen: Some(true),
        eraser: Some(EraserPrefs {
            mode: EraserMode::Precise,
            size: EraserSize::Small,
        }),
        // The Stift and the Textmarker belong to the person (private document).
        pen: Some(Pen {
            kind: PenKind::Pencil,
            ink: InkId::Violet,
            width: 300,
        }),
        highlighter: Some(Highlighter {
            colour: HighlighterId::Pink,
            width: 3600,
        }),
        ..PrefsSet::default()
    };
    let after: Prefs = w.core.run(&patch, None).unwrap();
    assert_eq!(after.appearance, Appearance::Dark);
    assert_eq!(after.pen.kind, PenKind::Pencil);
    assert_eq!(after.highlighter.colour, HighlighterId::Pink);
    assert_eq!(after.theme_light, "paigares-light");
    assert!(after.pen_seen);
    w.restart();
    assert_eq!(w.core.run(&PrefsGet {}, None).unwrap(), after);
    let bad = PrefsSet {
        theme_light: Some("Not A Theme".into()),
        ..PrefsSet::default()
    };
    let e = w.core.run(&bad, None).unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::BadRequest, "error.theme_unknown")
    );
}

#[test]
fn the_reading_position_is_the_latest_and_follows_its_page() {
    let w = World::new();
    let s = w.session();
    let none: LastPosition = w.core.run(&PositionLast {}, None).unwrap();
    assert!(none.position.is_none());
    let (c1, c2) = (w.course(s, "Analysis"), w.course(s, "Algebra"));
    let set = |course, page, y| {
        w.core.run(
            &PositionSet {
                session: s,
                course,
                page,
                y,
            },
            None,
        )
    };
    set(c1.course, c1.page, 120.0).unwrap();
    w.env.advance(5);
    set(c2.course, c2.page, 300.5).unwrap();
    let last: LastPosition = w.core.run(&PositionLast {}, None).unwrap();
    let p = last.position.unwrap();
    assert_eq!(
        (p.course, p.section, p.page, p.y),
        (c2.course, c2.section, c2.page, 300.5)
    );
    assert_eq!(p.at, support::START_MS + 5);
    let e = set(c1.course, c2.page, 1.0).unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::NotFound, "error.page_not_found")
    );
    // The page goes to the trash: no position to reopen.
    let _: Applied = w
        .core
        .run(
            &PageTrash {
                session: s,
                page: c2.page,
            },
            None,
        )
        .unwrap();
    let last: LastPosition = w.core.run(&PositionLast {}, None).unwrap();
    assert!(last.position.is_none());
}

#[test]
fn events_reach_the_subscribers_of_their_topic() {
    let w = World::new();
    let (a, b) = (w.session(), w.session());
    let c = w.course(a, "Analysis");
    let seen: Arc<Mutex<Vec<Event>>> = Arc::default();
    let sink = |seen: &Arc<Mutex<Vec<Event>>>| -> paigares_core::EventSink {
        let seen = seen.clone();
        Box::new(move |e| seen.lock().unwrap().push(e.clone()))
    };
    let page_sub = w.core.subscribe(
        vec![
            Topic::Page { page: c.page },
            Topic::Session { session: a },
            Topic::Library,
        ],
        None,
        sink(&seen),
    );
    let page_sub = page_sub.unwrap();
    let id = w.write(a, c.page);
    let events = std::mem::take(&mut *seen.lock().unwrap());
    assert!(events.contains(&Event::LibraryChanged));
    assert!(events.contains(&Event::UndoChanged {
        session: a,
        undo: UndoState {
            can_undo: true,
            can_redo: false
        }
    }));
    let delta = InkDelta {
        page: c.page,
        rev: 1,
        upserted: vec![id],
        removed: vec![],
    };
    assert!(events.contains(&Event::InkChanged {
        session: Some(a),
        delta
    }));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::CourseChanged { .. })),
        "not subscribed"
    );

    // Another session's undo state and another page stay out.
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
    let events = std::mem::take(&mut *seen.lock().unwrap());
    assert_eq!(events, vec![Event::LibraryChanged]);
    w.core.unsubscribe(page_sub);
    w.write(a, c.page);
    assert!(seen.lock().unwrap().is_empty());

    // Preferences and trash have their own topics.
    w.core
        .subscribe(
            vec![Topic::Prefs, Topic::Trash],
            Some("main".into()),
            sink(&seen),
        )
        .unwrap();
    let prefs: Prefs = w
        .core
        .run(
            &PrefsSet {
                handedness: Some(Handedness::Left),
                ..PrefsSet::default()
            },
            None,
        )
        .unwrap();
    let _: Applied = w
        .core
        .run(
            &PageTrash {
                session: a,
                page: page2,
            },
            None,
        )
        .unwrap();
    let events = std::mem::take(&mut *seen.lock().unwrap());
    assert_eq!(
        events,
        vec![Event::PrefsChanged { prefs }, Event::TrashChanged]
    );
    // A window that closes takes its subscriptions and sessions along.
    w.core.release("main");
    let _: Applied = w
        .core
        .run(
            &PageTrash {
                session: a,
                page: c.page,
            },
            None,
        )
        .unwrap();
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn a_closed_window_loses_its_sessions() {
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
    let (main, second) = (open("main"), open("second"));
    w.core.release("main");
    let e = w.core.run(&Undo { session: main }, None).unwrap_err();
    assert_eq!(key(&e), "error.session_unknown");
    assert!(!w.undo(second).applied);
    // Closing twice, or a session nobody knows, is fine.
    w.core.run(&SessionClose { session: second }, None).unwrap();
    w.core.run(&SessionClose { session: second }, None).unwrap();
}

#[test]
fn everything_survives_a_restart_and_the_journal_starts_empty() {
    let mut w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let id = w.write(s, c.page);
    let _: Applied = w
        .core
        .run(
            &InkTransform {
                session: s,
                page: c.page,
                ids: vec![id],
                matrix: SHIFT,
            },
            None,
        )
        .unwrap();
    let before = (w.library(), w.ink(c.page), w.pages(c.course, c.section));
    w.restart();
    assert_eq!(
        (w.library(), w.ink(c.page), w.pages(c.course, c.section)),
        before
    );
    let e = w.core.run(&Undo { session: s }, None).unwrap_err();
    assert_eq!(key(&e), "error.session_unknown", "sessions do not survive");
    let s = w.session();
    assert!(
        !w.undo(s).applied,
        "a new session starts with an empty journal"
    );
    // The change counter goes on where it was.
    w.write(s, c.page);
    assert_eq!(w.ink(c.page).rev, before.1.rev + 1);
}

#[test]
fn a_creation_undone_before_a_restart_leaves_nothing_behind() {
    let mut w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let page2 = DocId(w.id());
    w.add_to(
        s,
        page2,
        Some(NewPage {
            course: c.course,
            section: c.section,
        }),
        vec![w.stroke(1.0, 1.0)],
    )
    .unwrap();
    w.undo(s);
    let gone = w.course(s, "Algebra");
    w.undo(s);
    w.restart();
    let s = w.session();
    assert_eq!(w.library().courses.len(), 1);
    assert_eq!(w.pages(c.course, c.section).pages.len(), 1);
    // The ids are free again: the documents the undone creations left were cleared.
    let again = CourseCreate {
        session: s,
        id: gone.course,
        section: gone.section,
        title: "Algebra".into(),
    };
    let _: CourseCreated = w.core.run(&again, None).unwrap();
    w.add_to(
        s,
        page2,
        Some(NewPage {
            course: c.course,
            section: c.section,
        }),
        vec![w.stroke(1.0, 1.0)],
    )
    .unwrap();
    assert_eq!(w.pages(c.course, c.section).pages.len(), 2);
}

#[test]
fn a_failed_save_changes_nothing() {
    let w = World::new();
    let (a, b) = (w.session(), w.session());
    let c = w.course(a, "Analysis");
    let kept = w.write(a, c.page);
    w.undo(a);
    for (error, code) in [
        (BackingError::Full("disk".into()), ErrorCode::StorageFull),
        (BackingError::Other("i/o".into()), ErrorCode::Internal),
    ] {
        let before = (w.library(), w.ink(c.page), w.pages(c.course, c.section));
        w.backing.fail_apply(1, error);
        let lost = w.stroke(5.0, 5.0);
        let e = w.add(b, c.page, vec![lost.clone()]).unwrap_err();
        assert_eq!(e.code, code);
        assert!(e.retryable);
        assert_eq!(
            (w.library(), w.ink(c.page), w.pages(c.course, c.section)),
            before
        );
        // The retry with the same ids goes through, once.
        w.add(b, c.page, vec![lost.clone()]).unwrap();
        assert_eq!(w.ids_on(c.page), vec![lost.id]);
        w.undo(b);
        assert!(!w.undo(b).applied, "the failed call left no step");
    }
    // A failed undo or redo leaves the journal as it was.
    w.backing.fail_apply(1, BackingError::Other("i/o".into()));
    assert!(w.core.run(&Redo { session: a }, None).is_err());
    assert!(w.ink(c.page).records.is_empty());
    assert!(w.redo(a).applied);
    assert_eq!(w.ids_on(c.page), vec![kept]);
    // A failed creation leaves no document behind.
    w.backing.fail_apply(1, BackingError::Full("disk".into()));
    let create = CourseCreate {
        session: a,
        id: DocId(w.id()),
        section: SectionId(w.id()),
        title: "Algebra".into(),
    };
    assert!(w.core.run(&create, None).is_err());
    assert_eq!(w.library().courses.len(), 1);
    let _: CourseCreated = w.core.run(&create, None).unwrap();
    assert_eq!(w.library().courses.len(), 2);
}

#[test]
fn a_group_is_saved_with_one_write_or_not_at_all() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let add = |r: &paigares_model::wire::InkRecord| Request {
        owner: None,
        name: "ink.add".into(),
        args: serde_json::json!({"session": s, "page": c.page}),
        payload: InkBatch {
            page: c.page,
            rev: 0,
            records: vec![r.clone()],
        }
        .encode(),
    };
    let strokes: Vec<_> = (0..5)
        .map(|i| w.stroke(10.0 * f64::from(i), 10.0))
        .collect();
    let requests: Vec<Request> = strokes.iter().map(add).collect();
    let writes = w.backing.applies();
    let replies = w.core.group(&requests);
    assert!(replies.iter().all(Result::is_ok));
    assert_eq!(
        w.backing.applies(),
        writes + 1,
        "five calls, one durable write"
    );
    assert_eq!(w.ink(c.page).rev, 5);

    let more: Vec<_> = (0..3).map(|_| w.stroke(1.0, 1.0)).collect();
    let mut requests: Vec<Request> = more.iter().map(add).collect();
    requests.push(Request::json("library.list", serde_json::json!({})));
    w.backing.fail_apply(1, BackingError::Full("disk".into()));
    let replies = w.core.group(&requests);
    assert!(
        replies
            .iter()
            .all(|r| r.as_ref().is_err_and(|e| e.code == ErrorCode::StorageFull))
    );
    assert_eq!(w.ink(c.page).records.len(), 5);
    assert_eq!(w.ink(c.page).rev, 5);
}

#[test]
fn long_update_tails_become_snapshots() {
    let options = Options {
        snapshot_updates: 8,
        ..Options::default()
    };
    let mut w = World::with(options);
    let s = w.session();
    let c = w.course(s, "Analysis");
    let mut ids = Vec::new();
    for _ in 0..30 {
        ids.push(w.write(s, c.page));
        assert!(
            w.backing.tail_len(c.page) < 8,
            "{}",
            w.backing.tail_len(c.page)
        );
    }
    w.undo(s);
    ids.pop();
    w.restart();
    assert_eq!(w.ids_on(c.page), ids);
    let s = w.session();
    ids.push(w.write(s, c.page));
    assert_eq!(w.ids_on(c.page), ids);
    assert_eq!(w.ink(c.page).rev, 32);
}

#[test]
fn pages_leave_memory_and_come_back() {
    let options = Options {
        max_loaded_pages: 2,
        ..Options::default()
    };
    let w = World::with(options);
    let s = w.session();
    let c = w.course(s, "Analysis");
    let new_page = Some(NewPage {
        course: c.course,
        section: c.section,
    });
    let mut pages = vec![(c.page, w.write(s, c.page))];
    for _ in 0..5 {
        let page = DocId(w.id());
        let r = w.stroke(1.0, 1.0);
        pages.push((page, r.id));
        w.add_to(s, page, new_page, vec![r]).unwrap();
    }
    for (page, id) in &pages {
        assert_eq!(w.ids_on(*page), vec![*id]);
    }
    // Undo reaches pages that were dropped from memory in between.
    let mut undone = 0;
    while w.undo(s).applied {
        undone += 1;
    }
    assert_eq!(undone, 7);
    assert!(w.library().courses.is_empty());
}

#[test]
fn a_page_the_reader_left_folds_its_tail() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let ids: Vec<_> = (0..6).map(|_| w.write(s, c.page)).collect();
    let page = DocId(w.id());
    let r = w.stroke(1.0, 1.0);
    let new_page = Some(NewPage {
        course: c.course,
        section: c.section,
    });
    w.add_to(s, page, new_page, vec![r]).unwrap();
    let at = |page| PositionSet {
        session: s,
        course: c.course,
        page,
        y: 0.0,
    };
    w.core.run(&at(c.page), None).unwrap();
    assert!(
        w.backing.tail_len(c.page) >= 6,
        "the page being read keeps its tail"
    );
    // Scrolling on to the new page leaves the first one: it is folded, off the pen path.
    w.core.run(&at(page), None).unwrap();
    assert_eq!(w.backing.tail_len(c.page), 0, "the tail is one blob now");
    assert_eq!(w.ids_on(c.page), ids);
}

/// Folding all 64 pages in memory at once took 565 ms on R1: one `position.set` folds at most
/// `FOLDS_PER_SWITCH`, the longest tails first, and the next ones fold the rest.
#[test]
fn one_page_switch_folds_only_a_few_pages() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let new_page = || NewPage {
        course: c.course,
        section: c.section,
    };
    let mut pages = Vec::new();
    for n in 0..7 {
        let page = DocId(w.id());
        w.add_to(s, page, Some(new_page()), vec![w.stroke(1.0, 1.0)])
            .unwrap();
        // Tails of 2 to 8 updates.
        for _ in 0..=n {
            w.write(s, page);
        }
        pages.push(page);
    }
    let at = |page| PositionSet {
        session: s,
        course: c.course,
        page,
        y: 0.0,
    };
    let unfolded = |pages: &[DocId]| pages.iter().filter(|p| w.backing.tail_len(**p) > 0).count();
    w.core.run(&at(c.page), None).unwrap();
    assert_eq!(unfolded(&pages), 7 - paigares_core::FOLDS_PER_SWITCH);
    // The longest tails went first.
    assert_eq!(w.backing.tail_len(pages[6]), 0);
    assert!(w.backing.tail_len(pages[0]) > 0);
    w.core.run(&at(c.page), None).unwrap();
    assert_eq!(unfolded(&pages), 0);
}

#[test]
fn a_page_leaving_memory_folds_its_tail() {
    let options = Options {
        max_loaded_pages: 1,
        ..Options::default()
    };
    let w = World::with(options);
    let s = w.session();
    let c = w.course(s, "Analysis");
    let ids: Vec<_> = (0..6).map(|_| w.write(s, c.page)).collect();
    assert!(w.backing.tail_len(c.page) >= 6);
    // Writing on another page pushes the first one out of memory.
    let page = DocId(w.id());
    let r = w.stroke(1.0, 1.0);
    let new_page = Some(NewPage {
        course: c.course,
        section: c.section,
    });
    w.add_to(s, page, new_page, vec![r]).unwrap();
    assert_eq!(w.backing.tail_len(c.page), 0, "the tail is one blob now");
    assert_eq!(w.ids_on(c.page), ids);
}

/// Review findings: switching a database of an earlier version to incremental vacuum ran in
/// the turn of `position.set`, so the next stroke save waited for it; then it waited for the
/// last session to close, which Android rarely reports. It runs once while the core opens.
#[test]
fn an_old_database_is_rewritten_once_while_the_core_opens() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(paigares_core::DATABASE_FILE);
    {
        // A file of an earlier version: WAL, no auto_vacuum, not empty.
        let c = rusqlite::Connection::open(&file).unwrap();
        c.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE earlier(x);")
            .unwrap();
    }
    let mode = || -> i64 {
        rusqlite::Connection::open(&file)
            .unwrap()
            .query_row("PRAGMA auto_vacuum", [], |r| r.get(0))
            .unwrap()
    };
    let ask = |core: &Core, name: &str, args: serde_json::Value| core.call(name, &args).unwrap();
    let core = Core::open(CoreRole::Device, dir.path()).unwrap();
    assert_eq!(mode(), 2, "rewritten before the first session");
    let session = ask(&core, "session.open", serde_json::json!({}))["session"].clone();
    let created = ask(
        &core,
        "course.create",
        serde_json::json!({"session": session, "id": "01KCB0JR000000000000000001",
            "section": "01KCB0JR000000000000000002", "title": "Analysis"}),
    );
    ask(
        &core,
        "position.set",
        serde_json::json!({"session": session, "course": created["course"],
            "page": created["page"], "y": 0.0}),
    );
    assert_eq!(mode(), 2);
    let lib = ask(&core, "library.list", serde_json::json!({}));
    assert_eq!(lib["courses"][0]["title"], "Analysis");
}

#[test]
fn sqlite_keeps_the_library_across_processes() {
    let dir = tempfile::tempdir().unwrap();
    let ask = |core: &Core, name: &str, args: serde_json::Value| core.call(name, &args).unwrap();
    let course = "01KCB0JR000000000000000001";
    let section = "01KCB0JR000000000000000002";
    {
        let core = Core::open(CoreRole::Device, dir.path()).unwrap();
        let session = ask(&core, "session.open", serde_json::json!({}))["session"].clone();
        ask(
            &core,
            "course.create",
            serde_json::json!({"session": session, "id": course, "section": section, "title": "Analysis"}),
        );
        // One process per data directory.
        assert!(Core::open(CoreRole::Device, dir.path()).is_err());
    }
    let core = Core::open(CoreRole::Device, dir.path()).unwrap();
    let lib = ask(&core, "library.list", serde_json::json!({}));
    assert_eq!(lib["courses"][0]["title"], "Analysis");
    assert_eq!(lib["courses"][0]["id"], course);
    assert!(dir.path().join(paigares_core::DATABASE_FILE).exists());
}

#[test]
fn the_core_thread_answers_many_callers_and_groups_their_writes() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let backing = w.backing.clone();
    let strokes: Vec<_> = (0..40).map(|_| w.stroke(3.0, 3.0)).collect();
    let handle = w.core.spawn();
    let seen: Arc<Mutex<Vec<Event>>> = Arc::default();
    let sink_seen = seen.clone();
    let sub = handle
        .subscribe(
            vec![Topic::Page { page: c.page }],
            Some("main".into()),
            Box::new(move |e| sink_seen.lock().unwrap().push(e.clone())),
        )
        .wait()
        .unwrap()
        .unwrap();
    assert!(sub > 0);
    let writes = backing.applies();
    let pending: Vec<_> = strokes
        .iter()
        .map(|r| {
            handle.call(Request {
                owner: Some("main".into()),
                name: "ink.add".into(),
                args: serde_json::json!({"session": s, "page": c.page}),
                payload: InkBatch {
                    page: c.page,
                    rev: 0,
                    records: vec![r.clone()],
                }
                .encode(),
            })
        })
        .collect();
    for p in pending {
        p.wait().unwrap().unwrap();
    }
    assert!(
        backing.applies() - writes < 40,
        "calls that queue up share a write"
    );
    let frame = paigares_model::wire::CallFrame {
        name: "ink.page",
        args: serde_json::json!({"page": c.page}).to_string().as_bytes(),
        payload: &[],
    }
    .encode();
    let reply = handle
        .call_blocking(Request::from_frame(None, &frame).unwrap())
        .unwrap();
    let batch = InkBatch::decode(&reply.into_bytes()).unwrap();
    assert_eq!((batch.records.len(), batch.rev), (40, 40));
    assert_eq!(seen.lock().unwrap().len(), 40);
    let e = Request::from_frame(None, b"nope").unwrap_err();
    assert_eq!(key(&e), "error.frame_invalid");
    handle.unsubscribe(sub);
    handle.release("main");
}

/// The two undo rules beyond "the key still holds what the step wrote", and where undo goes
/// when the page of the step is gone (`docs/api/test1.md` §5 and §6.6). The MockBackend passes
/// the same two scenarios (`packages/api/src/mock.test.ts`).
#[test]
fn undo_leaves_keys_of_other_windows_and_pages_that_are_gone() {
    let w = World::new();
    let (a, b) = (w.session(), w.session());
    let c = w.course(a, "Theoretische Informatik");
    let rename = |session, title: &str| {
        let r = CourseRename {
            session,
            course: c.course,
            title: title.into(),
        };
        w.core.run::<CourseRename>(&r, None).unwrap();
    };
    let title = || w.library().courses[0].title.clone();

    // B wrote the title last, although it reads as A's step left it: A's undo skips the
    // rename and takes back A's stroke instead.
    let kept = w.write(a, c.page);
    rename(a, "A");
    rename(b, "B");
    rename(b, "A");
    let undone = w.undo(a);
    assert_eq!(undone.ink[0].removed, vec![kept]);
    assert_eq!(title(), "A");
    w.undo(b);
    assert_eq!(title(), "B");
    w.undo(b);
    assert_eq!(title(), "A");
    assert_eq!(w.redo(a).ink[0].upserted, vec![kept]);
    assert!(!w.redo(a).applied, "the skipped rename left the journal");
    assert_eq!(title(), "A");

    // A's stroke makes page 2; B writes on it and takes that back. A's undo empties the page,
    // so it goes, and the answer names the last page of the lecture without a rectangle.
    let page2 = DocId(w.id());
    let new_page = Some(NewPage {
        course: c.course,
        section: c.section,
    });
    let mine = w.stroke(1.0, 1.0);
    w.add_to(a, page2, new_page, vec![mine.clone()]).unwrap();
    w.write(b, page2);
    w.undo(b);
    let undone = w.undo(a);
    assert_eq!(undone.ink.len(), 1);
    assert_eq!(
        (undone.ink[0].page, &undone.ink[0].removed),
        (page2, &vec![mine.id])
    );
    assert_eq!(
        undone.location,
        Some(Location::Page {
            course: c.course,
            section: c.section,
            page: c.page,
            rect: None
        })
    );
    assert_eq!(w.pages(c.course, c.section).pages.len(), 1);

    // B's redo would put its stroke where nobody can reach it: nothing happens.
    assert!(!w.redo(b).applied);
    let gone = w.core.ink(&InkPage { page: page2 }).unwrap_err();
    assert_eq!(key(&gone), "error.page_not_found");

    // A's redo brings the page back with A's stroke and goes there.
    let redone = w.redo(a);
    assert!(
        matches!(redone.location, Some(Location::Page { page, rect: Some(_), .. }) if page == page2)
    );
    assert_eq!(w.ids_on(page2), vec![mine.id]);

    // With no page left in the lecture the answer is the course.
    w.undo(a);
    let trash = PageTrash {
        session: b,
        page: c.page,
    };
    w.core.run::<PageTrash>(&trash, None).unwrap();
    let page3 = DocId(w.id());
    w.add_to(a, page3, new_page, vec![w.stroke(2.0, 2.0)])
        .unwrap();
    assert_eq!(
        w.undo(a).location,
        Some(Location::Course { course: c.course })
    );
}
