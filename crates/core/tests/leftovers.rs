//! Leftovers and ink (found by the sync property, 23 December 2026): a page with ink is never
//! deleted because nothing lists it, and an entry that ink hangs on comes back when another
//! device takes it away without knowing of the ink.
//!
//! Before, the sweep at the start of the app deleted every document of this device that no
//! course of the library owned. When another device had undone the creation of a course
//! while this one wrote in it, that was the only copy of the ink if the page had not reached
//! the server yet.

mod support;

use paigares_doc::loro::VersionVector;
use paigares_model::ops::*;
use paigares_model::{DocId, SectionId, SessionId};
use paigares_sync::{Imported, Replicas, Source};
use support::World;

/// Brings everything `from` holds to `to`, as the server would.
fn send(from: &World, to: &World) {
    let mut held = from.core.replicas().held();
    // The library and the courses after their pages, so no list names a page not here yet.
    held.reverse();
    for doc in held {
        let since = to
            .core
            .replicas()
            .version(doc)
            .unwrap_or_else(VersionVector::default);
        let bytes = from.core.replicas().export(doc, &since).unwrap();
        let got = to.core.sync_import(doc, &bytes);
        assert!(matches!(got, Imported::Applied { .. }), "{doc}: {got:?}");
    }
}

fn lists(w: &World, course: DocId) -> bool {
    w.library().courses.iter().any(|c| c.id == course)
}

/// Two devices of one account that both hold an empty course the first one made, and the
/// session of the first that made it.
fn two_devices() -> (World, World, SessionId, CourseCreated) {
    let a = World::new();
    let b = World::second();
    assert!(b.core.adopt_account(a.core.account()).unwrap());
    let session = a.session();
    let c = a.course(session, "Analysis");
    send(&a, &b);
    assert!(lists(&b, c.course));
    (a, b, session, c)
}

#[test]
fn a_course_taken_back_elsewhere_stays_with_the_ink_written_here() {
    let (a, mut b, a_session, c) = two_devices();
    // The second device writes on a new page of the course.
    let session = b.session();
    let page = DocId(b.id());
    let new_page = Some(NewPage {
        course: c.course,
        section: c.section,
    });
    b.add_to(session, page, new_page, vec![b.stroke(40.0, 60.0)])
        .unwrap();

    // The first device, which knows nothing of that page, takes the course back: it is
    // empty as far as it sees.
    a.undo(a_session);
    assert!(!lists(&a, c.course));

    send(&a, &b);
    assert!(
        lists(&b, c.course),
        "the course is back in the library: ink written here hangs on it"
    );
    // The app starts again: nothing is swept, the page is where it was.
    b.restart();
    assert!(lists(&b, c.course));
    assert_eq!(b.ink(page).records.len(), 1);
    assert!(
        b.pages(c.course, c.section)
            .pages
            .iter()
            .any(|p| p.id == page && p.strokes == 1)
    );

    // The entry travels back: the first device lists the course again.
    send(&b, &a);
    assert!(lists(&a, c.course));
    assert_eq!(a.ink(page).records.len(), 1);
}

#[test]
fn a_leftover_page_with_ink_is_not_swept_and_an_empty_one_is() {
    let (a, mut b, a_session, c) = two_devices();
    let session = b.session();
    let new_page = Some(NewPage {
        course: c.course,
        section: c.section,
    });
    let (written, empty) = (DocId(b.id()), DocId(b.id()));
    b.add_to(session, written, new_page, vec![b.stroke(40.0, 60.0)])
        .unwrap();
    let stroke = b.stroke(40.0, 90.0);
    let id = stroke.id;
    b.add_to(session, empty, new_page, vec![stroke]).unwrap();
    b.erase(session, empty, vec![id], vec![]).unwrap();
    assert_eq!(b.ink(empty).records.len(), 0);

    // The course leaves the library while it is in the trash: deleted for good elsewhere.
    // Nothing brings it back, and this device keeps what it wrote all the same.
    a.core
        .run(
            &CourseTrash {
                session: a_session,
                course: c.course,
            },
            None,
        )
        .unwrap();
    send(&a, &b);
    assert!(!lists(&b, c.course), "in the trash");
    a.core
        .run(
            &TrashPurge {
                session: a_session,
                targets: vec![TrashRef::Course { course: c.course }],
            },
            None,
        )
        .unwrap();
    send(&a, &b);
    assert!(!lists(&b, c.course), "deleted for good stays gone");
    b.restart();
    let held = b.core.replicas().held();
    assert!(held.contains(&written), "the page with ink is kept");
    assert!(!held.contains(&empty), "the empty page of this device goes");
}

#[test]
fn a_lecture_taken_back_elsewhere_stays_with_the_page_written_here() {
    let (a, mut b, a_session, c) = two_devices();
    let lecture = a
        .core
        .run(
            &SectionCreate {
                session: a_session,
                id: SectionId(a.id()),
                course: c.course,
            },
            None,
        )
        .unwrap();
    let section = lecture.section.id;
    send(&a, &b);

    let session = b.session();
    let page = DocId(b.id());
    let new_page = Some(NewPage {
        course: c.course,
        section,
    });
    b.add_to(session, page, new_page, vec![b.stroke(40.0, 60.0)])
        .unwrap();

    // The first device takes the lecture back; it has not seen the page.
    a.undo(a_session);
    let sections = |w: &World| {
        let got = w.core.run(&CourseGet { course: c.course }, None).unwrap();
        got.sections.iter().any(|s| s.id == section)
    };
    assert!(!sections(&a));

    send(&a, &b);
    assert!(sections(&b), "the lecture is back: a written page is in it");
    b.restart();
    assert!(sections(&b));
    assert!(
        b.pages(c.course, section)
            .pages
            .iter()
            .any(|p| p.id == page && p.strokes == 1)
    );
    assert_eq!(b.ink(page).records.len(), 1);
    send(&b, &a);
    assert!(sections(&a));
    assert_eq!(a.ink(page).records.len(), 1);
}

/// A second lecture of the course with a page the second device wrote, known to both devices.
fn written_lecture(
    a: &World,
    b: &World,
    a_session: SessionId,
    c: &CourseCreated,
) -> (SectionId, DocId) {
    let lecture = a
        .core
        .run(
            &SectionCreate {
                session: a_session,
                id: SectionId(a.id()),
                course: c.course,
            },
            None,
        )
        .unwrap();
    let section = lecture.section.id;
    send(a, b);
    let page = DocId(b.id());
    let new_page = Some(NewPage {
        course: c.course,
        section,
    });
    b.add_to(b.session(), page, new_page, vec![b.stroke(40.0, 60.0)])
        .unwrap();
    send(b, a);
    assert_eq!(
        a.ink(page).records.len(),
        1,
        "the first device knows the ink"
    );
    (section, page)
}

fn has_section(w: &World, course: DocId, section: SectionId) -> bool {
    let got = w.core.run(&CourseGet { course }, None).unwrap();
    got.sections.iter().any(|s| s.id == section)
}

fn has_page(w: &World, course: DocId, section: SectionId, page: DocId) -> bool {
    w.pages(course, section).pages.iter().any(|p| p.id == page)
}

/// Review of the first fix: the owner deletes something on one device and empties the trash
/// in one sitting while the other device is off. That device sees "to the trash" and "deleted
/// for good" in one import, holds ink in it, and must not bring it back.
#[test]
fn deleted_for_good_in_one_sitting_stays_gone_on_a_device_that_holds_its_ink() {
    for what in ["course", "lecture", "page"] {
        let (a, mut b, a_session, c) = two_devices();
        let (section, page) = written_lecture(&a, &b, a_session, &c);
        let (trash, target): (Box<dyn Fn()>, TrashRef) = match what {
            "course" => (
                Box::new(|| {
                    a.core
                        .run(
                            &CourseTrash {
                                session: a_session,
                                course: c.course,
                            },
                            None,
                        )
                        .unwrap();
                }),
                TrashRef::Course { course: c.course },
            ),
            "lecture" => (
                Box::new(|| {
                    a.core
                        .run(
                            &SectionTrash {
                                session: a_session,
                                course: c.course,
                                section,
                            },
                            None,
                        )
                        .unwrap();
                }),
                TrashRef::Section {
                    course: c.course,
                    section,
                },
            ),
            _ => (
                Box::new(|| {
                    a.core
                        .run(
                            &PageTrash {
                                session: a_session,
                                page,
                            },
                            None,
                        )
                        .unwrap();
                }),
                TrashRef::Page { page },
            ),
        };
        trash();
        a.core
            .run(
                &TrashPurge {
                    session: a_session,
                    targets: vec![target],
                },
                None,
            )
            .unwrap();
        drop(trash);

        let gone = |w: &World| match what {
            "course" => !lists(w, c.course),
            "lecture" => lists(w, c.course) && !has_section(w, c.course, section),
            _ => has_section(w, c.course, section) && !has_page(w, c.course, section, page),
        };
        assert!(gone(&a), "{what}: deleted on the first device");
        // Both steps reach the second device in one import.
        send(&a, &b);
        assert!(gone(&b), "{what}: deleted for good, also where its ink is");
        send(&b, &a);
        assert!(gone(&a), "{what}: nothing came back to the first device");
        b.restart();
        assert!(gone(&b), "{what}: gone after a start of the app");
        send(&b, &a);
        send(&a, &b);
        assert!(gone(&a) && gone(&b), "{what}: gone after syncing again");
        assert!(a.trash().items.is_empty() && b.trash().items.is_empty());
    }
}

/// To the trash and out of it again, then the creation undone, all in one import: the entry
/// was not in the trash when it went, so this is an undone creation, and the ink written
/// meanwhile brings it back.
#[test]
fn trashed_restored_and_taken_back_in_one_import_comes_back_with_the_ink() {
    let (a, mut b, a_session, c) = two_devices();
    let session = b.session();
    let page = DocId(b.id());
    let new_page = Some(NewPage {
        course: c.course,
        section: c.section,
    });
    b.add_to(session, page, new_page, vec![b.stroke(40.0, 60.0)])
        .unwrap();

    a.core
        .run(
            &CourseTrash {
                session: a_session,
                course: c.course,
            },
            None,
        )
        .unwrap();
    assert!(!lists(&a, c.course));
    a.undo(a_session);
    assert!(lists(&a, c.course), "out of the trash again");
    a.undo(a_session);
    assert!(!lists(&a, c.course), "the creation is taken back");
    assert!(a.trash().items.is_empty());

    send(&a, &b);
    assert!(
        lists(&b, c.course),
        "ink written here brings the course back"
    );
    b.restart();
    assert!(lists(&b, c.course));
    assert_eq!(b.ink(page).records.len(), 1);
    send(&b, &a);
    assert!(lists(&a, c.course));
    assert_eq!(a.ink(page).records.len(), 1);
}
