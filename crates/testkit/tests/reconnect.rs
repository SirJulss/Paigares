//! A connection to the home server with a library of a few hundred pages (issue 55).
//!
//! On every connection a device joins each document it holds and names its version. That
//! answer used to load the document and keep it in memory: a reconnect loaded every page, far
//! beyond the pages the core keeps, and the next stroke's save had to evict them all again,
//! the page being written among them. Now the version comes from what the storage noted with
//! the document's last save, so:
//!
//! - a reconnect loads no page that did not change, after a restart of the app either (the
//!   course is read once after a start, for its list of pages);
//! - a reconnect that brings one changed page loads that page and no other;
//! - while a reconnect brings many changed pages, a stroke on the open page loads nothing,
//!   saves once and folds nothing: the work a stroke costs on a quiet device;
//! - a database of an earlier build, with no versions noted, loads each document once for
//!   its first connection and none for the next.
//!
//! The counter is [`MemoryBacking::loads`]: every document read from the storage.
//!
//! Every document held is still joined on every connection, so nothing a device or the server
//! changed is left out. What must hold for that is that a version named from the storage is
//! the version of what is stored. The last tests here go through the ways it could come
//! apart: a save that fails half-way, a page written without its version, a server restored
//! from an older backup, a page made elsewhere while the device was away.

mod sim;

use paigares_core::{Backing, HubOptions, Options, Write};
use paigares_model::ops::*;
use paigares_model::{DocId, SectionId};
use paigares_sync::Source;
use paigares_testkit::net::Faults;
use sim::Sim;

/// Pages in the library: several times what a device keeps in memory.
const PAGES: usize = 300;
/// Courses in the library. After a start of the app each course is read once, not kept, to
/// see whether it lists a page this device does not hold (`Client::want`); no page is read.
const COURSES: u64 = 1;

fn options() -> Options {
    Options {
        max_loaded_pages: 8,
        ..Options::default()
    }
}

struct Library {
    course: DocId,
    section: SectionId,
    pages: Vec<DocId>,
}

/// Two paired devices that hold one course of [`PAGES`] pages, each with a stroke, in sync.
fn library() -> (Sim, Library) {
    library_of(PAGES)
}

fn library_of(pages_n: usize) -> (Sim, Library) {
    let mut sim = Sim::new(
        55,
        &[0, 0],
        Faults::PERFECT,
        options(),
        HubOptions::default(),
    );
    sim.connect(0);
    sim.connect(1);
    let dv = &mut sim.devices[0];
    let req = CourseCreate {
        session: dv.session,
        id: DocId(dv.id()),
        section: SectionId(dv.id()),
        title: "Analysis".to_owned(),
    };
    let made = dv.core.run(&req, None).expect("a course");
    let (course, section) = (made.course, made.section);
    let mut pages = vec![made.page];
    for _ in 1..pages_n {
        let page = DocId(dv.id());
        let records = vec![dv.stroke()];
        dv.add(page, Some(NewPage { course, section }), records)
            .expect("a page with a stroke");
        pages.push(page);
    }
    sim.settle();
    sim.check_converged()
        .expect("both devices hold the library");
    (
        sim,
        Library {
            course,
            section,
            pages,
        },
    )
}

fn loads(sim: &Sim, d: usize) -> u64 {
    sim.devices[d].backing.loads()
}

/// One stroke on `page` of device `d`.
fn stroke(sim: &mut Sim, d: usize, page: DocId) {
    let dv = &mut sim.devices[d];
    let records = vec![dv.stroke()];
    dv.add(page, None, records).expect("a stroke");
}

#[test]
fn a_reconnect_loads_no_page_that_did_not_change() {
    let (mut sim, _) = library();
    for d in 0..2 {
        // The connection drops and comes back.
        sim.disconnect(d);
        let before = loads(&sim, d);
        sim.connect(d);
        sim.settle();
        assert_eq!(
            loads(&sim, d) - before,
            0,
            "device {d}: a reconnect with nothing new read documents from the storage"
        );

        // The app starts again: nothing is in memory but the library and the preferences.
        sim.restart_device(d);
        let before = loads(&sim, d);
        sim.settle();
        assert_eq!(
            loads(&sim, d) - before,
            COURSES,
            "device {d}: the first connection after a start read pages from the storage"
        );
    }
    sim.check_converged().expect("still the same everywhere");
}

#[test]
fn a_reconnect_that_brings_one_changed_page_loads_only_that_page() {
    let (mut sim, lib) = library();
    sim.restart_device(0);
    sim.restart_device(1);
    sim.settle();

    sim.partition(1);
    let changed = lib.pages[PAGES / 2];
    stroke(&mut sim, 0, changed);
    let before = loads(&sim, 1);
    sim.heal(1);
    sim.settle();
    assert_eq!(
        loads(&sim, 1) - before,
        1,
        "the device that was away loads the one page that changed"
    );
    sim.check_converged().expect("the stroke arrived");
}

#[test]
fn a_stroke_on_the_open_page_costs_the_same_while_a_reconnect_brings_other_pages() {
    let (mut sim, lib) = library();
    let open = lib.pages[0];

    // The second device goes offline with a page open and writes on it.
    sim.partition(1);
    let dv = &mut sim.devices[1];
    dv.core
        .run(
            &PositionSet {
                session: dv.session,
                course: lib.course,
                page: open,
                y: 0.0,
            },
            None,
        )
        .expect("the window is on the page");
    stroke(&mut sim, 1, open);

    // Meanwhile the first device writes on many other pages.
    for page in &lib.pages[100..160] {
        stroke(&mut sim, 0, *page);
    }
    sim.pump(200_000);

    // The second device comes back; while the pages arrive, it keeps writing.
    sim.heal(1);
    let mut strokes = 0;
    let mut quiet = false;
    while !quiet {
        quiet = sim.pump(40);
        let backing = sim.devices[1].backing.clone();
        let before = (backing.loads(), backing.applies(), backing.tail_len(open));
        stroke(&mut sim, 1, open);
        strokes += 1;
        assert_eq!(
            backing.loads() - before.0,
            0,
            "stroke {strokes}: the open page left memory during the reconnect and was read again"
        );
        assert_eq!(
            backing.applies() - before.1,
            1,
            "stroke {strokes}: one save"
        );
        assert_eq!(
            backing.tail_len(open),
            before.2 + 1,
            "stroke {strokes}: the open page was folded under the pen"
        );
        assert!(strokes < 10_000, "the reconnect never ends");
    }
    assert!(strokes > 10, "strokes fell into the reconnect: {strokes}");
    sim.settle();
    sim.check_converged().expect("everything arrived");
}

#[test]
fn a_database_of_an_earlier_build_loads_each_document_once_and_then_none() {
    let (mut sim, lib) = library();
    let held = sim.devices[1]
        .backing
        .clone()
        .catalogue()
        .expect("the catalogue")
        .len() as u64;
    sim.disconnect(1);
    sim.devices[1].backing.forget_versions();

    sim.restart_device(1);
    let before = loads(&sim, 1);
    sim.settle();
    let first = loads(&sim, 1) - before;
    assert!(
        first <= held,
        "the first connection read {first} documents for the {held} held: each at most once"
    );
    sim.check_converged()
        .expect("the copy holds what the device held");

    // The next save notes the versions that were worked out; from then on nothing is loaded
    // for a connection, after a restart either.
    stroke(&mut sim, 1, lib.pages[1]);
    sim.settle();
    sim.restart_device(1);
    let before = loads(&sim, 1);
    sim.settle();
    assert_eq!(
        loads(&sim, 1) - before,
        COURSES,
        "the second connection read pages again"
    );
}

/// The strokes of `page` as device `d` holds them.
fn ink_len(sim: &Sim, d: usize, page: DocId) -> usize {
    sim.devices[d].ink(page).expect("the page").len()
}

#[test]
fn a_save_that_fails_leaves_no_version_ahead_of_the_page() {
    let (mut sim, lib) = library_of(24);
    let page = lib.pages[20];
    sim.partition(1);
    // A kill between the write steps of a stroke, then the app starts again.
    sim.devices[1]
        .backing
        .fail_apply(1, paigares_core::BackingError::Other("killed".into()));
    let dv = &mut sim.devices[1];
    let records = vec![dv.stroke()];
    assert!(dv.add(page, None, records).is_err(), "the save failed");
    // Before the restart too: what the running app believes must not be ahead of the storage.
    sim.check_versions()
        .expect("after the failed save, still running");
    sim.restart_device(1);
    sim.check_versions().expect("after the failed save");
    // The same again with a save that succeeds, without a connection: the next one sends it.
    stroke(&mut sim, 1, page);
    let wrote = ink_len(&sim, 1, page);
    sim.check_versions().expect("after the save, still running");
    sim.restart_device(1);
    sim.check_versions().expect("after the save");
    sim.heal(1);
    sim.settle();
    sim.check_converged().expect("the stroke left the device");
    assert_eq!(ink_len(&sim, 0, page), wrote, "the other device has it");
}

#[test]
fn a_page_saved_without_its_version_is_read_again() {
    let (mut sim, lib) = library_of(24);
    let page = lib.pages[20];
    sim.restart_device(1);
    sim.settle();
    sim.partition(1);

    // Something else than this build writes the page into the device's storage (an older
    // build on the same data, a restore): the update is there, no version with it.
    stroke(&mut sim, 0, page);
    let had = sim.devices[1]
        .core
        .replicas()
        .version(page)
        .expect("the page is here");
    let data = sim.devices[0]
        .core
        .replicas()
        .export(page, &had)
        .expect("what the device lacks");
    let mut backing = sim.devices[1].backing.clone();
    backing
        .apply(vec![Write::Append {
            doc: page,
            data,
            peer: 0,
            at: 0,
        }])
        .expect("the update is stored");
    assert!(
        backing
            .versions()
            .expect("the noted versions")
            .iter()
            .all(|(doc, _)| *doc != page),
        "an update without a version leaves the noted one behind"
    );

    sim.restart_device(1);
    sim.check_versions()
        .expect("the page's version is worked out again");
    let now = sim.devices[1].core.replicas().version(page);
    assert_ne!(now, Some(had), "the version names the stored stroke");
    assert_eq!(now, sim.devices[0].core.replicas().version(page));
    sim.heal(1);
    sim.settle();
    sim.check_converged().expect("nothing differs");
}

#[test]
fn a_server_restored_from_an_older_backup_gets_everything_from_devices_just_started() {
    let (mut sim, lib) = library_of(40);
    sim.take_backup();
    // After the backup: strokes on ten pages and one new page.
    for page in &lib.pages[10..20] {
        stroke(&mut sim, 0, *page);
    }
    let dv = &mut sim.devices[0];
    let new = DocId(dv.id());
    let records = vec![dv.stroke()];
    dv.add(
        new,
        Some(NewPage {
            course: lib.course,
            section: lib.section,
        }),
        records,
    )
    .expect("a new page");
    sim.settle();

    // Both apps start again, so every version comes from the storage; then the server loses
    // everything after its backup, and its counter goes back with it.
    for d in 0..2 {
        sim.partition(d);
        sim.restart_device(d);
    }
    sim.restore_backup();
    assert!(
        sim::state(&mut sim.store.inner, new).is_none(),
        "the restored server does not know the new page"
    );
    let before = loads(&sim, 1);
    sim.heal(0);
    sim.heal(1);
    sim.settle();
    let read = loads(&sim, 1) - before;
    sim.check_converged()
        .expect("the server has everything again");
    assert!(
        sim::state(&mut sim.store.inner, new).is_some(),
        "the new page is on the server again"
    );
    for page in &lib.pages[10..20] {
        assert_eq!(
            sim::loro(&mut sim.store.inner, *page).map(|d| paigares_doc::page::strokes(&d).len()),
            Some(2),
            "the stroke written after the backup is on the server again"
        );
    }
    // Only what the server lacks is read: ten pages, the new one, and the course (once to
    // send it, once for its list of pages).
    assert!(
        read <= 12 + COURSES,
        "the device read {read} documents for 12 to send"
    );
    sim.check_versions().expect("the versions are right");
}

#[test]
fn a_page_made_elsewhere_while_the_device_was_away_arrives() {
    let (mut sim, lib) = library_of(40);
    sim.restart_device(1);
    sim.settle();
    sim.partition(1);
    let dv = &mut sim.devices[0];
    let new = DocId(dv.id());
    let records = vec![dv.stroke()];
    dv.add(
        new,
        Some(NewPage {
            course: lib.course,
            section: lib.section,
        }),
        records,
    )
    .expect("a new page");
    sim.pump(200_000);
    // The device that was away starts again before it comes back.
    sim.restart_device(1);
    let before = loads(&sim, 1);
    sim.heal(1);
    sim.settle();
    let read = loads(&sim, 1) - before;
    sim.check_converged().expect("the new page arrived");
    assert_eq!(ink_len(&sim, 1, new), 1);
    // The course changed (it lists the page) and is read for it; no other page is.
    assert!(
        read <= 2,
        "the device read {read} documents for one new page"
    );
    sim.check_versions().expect("the versions are right");
}
