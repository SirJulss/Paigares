//! Sync across devices (plan "Tests und CI", invariants; Test 2 acceptance: two devices
//! converge after an offline phase without losing a stroke).
//!
//! Random sequences of commands on 2 to 5 devices of one person, with a hub between them and
//! the network dropping, duplicating and reordering frames, devices going offline, devices and
//! the hub restarting, a save failing half-way (a kill between write steps) and device clocks
//! off by up to an hour (the frames a device sends about a document it deleted keep the order
//! of their connection, see `sim`). At the end the network heals and everything settles, then:
//!
//! - **I1, convergence:** every document the library reaches is on the hub and every device,
//!   with the same version and value; other documents are the same wherever they are.
//! - **I2, idempotence:** reconnecting everything once more writes nothing anywhere, and
//!   importing every document again into every device changes nothing.
//! - **I3, commutativity:** the batches the hub accepted, imported in two other random orders,
//!   give the hub's state again.
//! - **I4, no ink lost:** every stroke a device saved is on its page everywhere, unless some
//!   device's erase or undo took it; no stroke appears that nobody wrote.
//! - **I5, no duplicate stroke ids:** a stroke id is on one page at most, with the bytes it was
//!   written with.
//! - **Ink stays reachable:** the page of every stroke that was neither erased nor deleted for
//!   good is listed on the hub and on every device, in its course or in the trash; and nothing
//!   that was deleted for good is listed again (unless another device's undo, redo or restore
//!   raced with the deletion).
//! - **I12, no half stroke:** every document on every replica passes the full check (every
//!   stroke decodes and has its author), also after a last restart of every device.
//!
//! I14 (blobs match their hash) is in `blob_properties.rs`: blobs do not travel through sync
//! yet, so it holds at the level of the blob store and a simulated transfer.
//!
//! Cases also turn the knobs of the simulator (a small `Changes` page, batches of many parts, a
//! tight rate, a hub that rejects batches), let devices write before they are paired, and
//! restore the hub from a backup, also while a device is away.
//!
//! One case takes tens of milliseconds, so the property runs a fixed number of cases through
//! `TestRunner` (CLAUDE.md, "Property tests"), not scaled by `PROPTEST_CASES`, and shrinking
//! stops after a minute. Longer runs set `SYNC_CASES`.

mod sim;

use std::collections::{BTreeMap, BTreeSet};

use paigares_core::{BackingError, HubOptions, Options};
use paigares_doc::loro::{LoroDoc, VersionVector};
use paigares_doc::validate::check_doc;
use paigares_doc::{page, page_notebook};
use paigares_model::ops::*;
use paigares_model::{DocId, SectionId, StrokeId};
use paigares_sync::{HubStore, Imported, Replicas, Source};
use paigares_testkit::Rng;
use paigares_testkit::net::Faults;
use proptest::prelude::*;
use proptest::test_runner::{Config, TestCaseError, TestRunner};
use sim::{Knobs, Sim};

/// Cases per run; enough to catch a client that moves its cursor before it caught up.
const CASES: u32 = 256;

fn cases() -> u32 {
    std::env::var("SYNC_CASES")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(CASES)
}

fn small_options() -> Options {
    // Low snapshot thresholds, so compaction happens inside a case.
    Options {
        snapshot_updates: 12,
        snapshot_bytes: 64 * 1024,
        max_loaded_pages: 4,
    }
}

fn small_hub() -> HubOptions {
    HubOptions {
        snapshot_updates: 12,
        snapshot_bytes: 64 * 1024,
        max_loaded: 6,
        ..HubOptions::default()
    }
}

/// What the commands told the test about the ink.
#[derive(Default)]
struct Model {
    courses: Vec<DocId>,
    sections: Vec<(DocId, SectionId)>,
    pages: Vec<DocId>,
    /// Every stroke a device saved, with its page and bytes.
    added: BTreeMap<StrokeId, (DocId, Vec<u8>)>,
    /// Strokes some command may have removed (erase, undo).
    removed: BTreeSet<StrokeId>,
    /// Where each page was made: its course and section.
    page_at: BTreeMap<DocId, (DocId, SectionId)>,
    /// What a device deleted for good, with the device. Ink in it is gone by its owner's
    /// will, also ink the deleting device could not know of.
    purged: Vec<(TrashRef, usize)>,
    /// Devices that ran an undo, a redo or a restore from the trash: any of them may put an
    /// entry back that another device deleted for good at the same time.
    undid: BTreeSet<usize>,
}

#[derive(Clone, Debug)]
enum Op {
    Course(u8),
    Section {
        d: u8,
        course: u8,
    },
    Add {
        d: u8,
        page: u8,
        n: u8,
    },
    AddPage {
        d: u8,
        section: u8,
    },
    Erase {
        d: u8,
        page: u8,
        pick: u8,
    },
    Transform {
        d: u8,
        page: u8,
        pick: u8,
    },
    Restyle {
        d: u8,
        page: u8,
        pick: u8,
    },
    Rename {
        d: u8,
        course: u8,
        title: u8,
    },
    TrashPage {
        d: u8,
        page: u8,
    },
    Restore {
        d: u8,
    },
    Undo(u8),
    Redo(u8),
    Prefs {
        d: u8,
        theme: u8,
    },
    Offline(u8),
    Online(u8),
    Pump(u16),
    Wait(u8),
    RestartDevice(u8),
    RestartHub,
    Crash(u8),
    Backup,
    RestoreBackup,
    /// The connection drops after a few frames and comes back (flaky wifi).
    Bounce {
        d: u8,
        after: u8,
    },
    /// The device's storage is one of before the versions of documents were noted (issue 55),
    /// and the app starts on it.
    EarlierBuild(u8),
    /// A page goes to the trash and is deleted for good in one sitting, so another device
    /// sees both in one import.
    DeletePage {
        d: u8,
        page: u8,
    },
    /// A course goes to the trash.
    TrashCourse {
        d: u8,
        course: u8,
    },
    /// A lecture goes to the trash.
    TrashSection {
        d: u8,
        section: u8,
    },
    /// The first item of the device's trash is deleted for good.
    Purge(u8),
    /// A course goes to the trash and is deleted for good in one sitting.
    DeleteCourse {
        d: u8,
        course: u8,
    },
    /// Several steps back at once: far enough to take back the creation of a page, a
    /// lecture or a course that other devices may have written in or moved to their trash.
    Undos {
        d: u8,
        n: u8,
    },
}

fn op() -> impl Strategy<Value = Op> {
    let d = || any::<u8>();
    let b = || any::<u8>();
    prop_oneof![
        2 => d().prop_map(Op::Course),
        2 => (d(), b()).prop_map(|(d, course)| Op::Section { d, course }),
        14 => (d(), b(), 1u8..4).prop_map(|(d, page, n)| Op::Add { d, page, n }),
        3 => (d(), b()).prop_map(|(d, section)| Op::AddPage { d, section }),
        4 => (d(), b(), b()).prop_map(|(d, page, pick)| Op::Erase { d, page, pick }),
        3 => (d(), b(), b()).prop_map(|(d, page, pick)| Op::Transform { d, page, pick }),
        2 => (d(), b(), b()).prop_map(|(d, page, pick)| Op::Restyle { d, page, pick }),
        2 => (d(), b(), 0u8..3).prop_map(|(d, course, title)| Op::Rename { d, course, title }),
        1 => (d(), b()).prop_map(|(d, page)| Op::TrashPage { d, page }),
        1 => d().prop_map(|d| Op::Restore { d }),
        4 => d().prop_map(Op::Undo),
        2 => d().prop_map(Op::Redo),
        1 => (d(), 0u8..3).prop_map(|(d, theme)| Op::Prefs { d, theme }),
        3 => d().prop_map(Op::Offline),
        3 => d().prop_map(Op::Online),
        6 => (1u16..400).prop_map(Op::Pump),
        1 => (1u8..30).prop_map(Op::Wait),
        2 => d().prop_map(Op::RestartDevice),
        1 => Just(Op::RestartHub),
        1 => d().prop_map(Op::Crash),
        1 => Just(Op::Backup),
        1 => Just(Op::RestoreBackup),
        4 => (d(), 0u8..40).prop_map(|(d, after)| Op::Bounce { d, after }),
        1 => d().prop_map(Op::EarlierBuild),
        2 => (d(), b()).prop_map(|(d, page)| Op::DeletePage { d, page }),
        1 => (d(), b()).prop_map(|(d, course)| Op::TrashCourse { d, course }),
        1 => (d(), b()).prop_map(|(d, section)| Op::TrashSection { d, section }),
        1 => d().prop_map(Op::Purge),
        1 => (d(), b()).prop_map(|(d, course)| Op::DeleteCourse { d, course }),
        3 => (d(), 2u8..9).prop_map(|(d, n)| Op::Undos { d, n }),
    ]
}

#[derive(Clone, Debug)]
struct Case {
    seed: u64,
    skews: Vec<i64>,
    faults: (u8, u8, u8),
    knobs: Knobs,
    /// Strokes each later device writes in a course of its own before it is paired.
    before_pairing: u8,
    /// Pages the first device holds before the others connect: with more of them than a
    /// device keeps in memory, the commands below meet a library that is partly synced, and
    /// every reconnect has pages to name that are not loaded (issue 55).
    library: u8,
    /// Deliveries before the commands start: how far the library got.
    synced: u16,
    /// The library's pages are asked for in the first section anyone made, which with
    /// `before_pairing` is in a course the first device does not hold: the course of the
    /// library stays empty. Only for the fixed case that was found this way.
    stray_library: bool,
    ops: Vec<Op>,
}

fn knobs() -> impl Strategy<Value = Knobs> {
    let page = prop_oneof![3 => Just(1000u32), 1 => 1u32..4];
    let parts = prop_oneof![3 => Just(paigares_sync::MAX_PART_BYTES), 1 => 512usize..4096];
    let rate = prop_oneof![3 => Just((50u32, 200u32)), 1 => (1u32..4, 2u32..8)];
    let reject = prop_oneof![4 => Just(0u32), 1 => 10u32..150];
    // A small backlog limit and a slow last device steer the hub into pacing.
    let backlog = prop_oneof![3 => Just(paigares_sync::MAX_BATCH_BYTES), 1 => 256usize..4096];
    let slow = prop_oneof![3 => Just(0u64), 1 => 50u64..2_000];
    (page, parts, rate, reject, backlog, slow).prop_map(
        |(changes_page, part_bytes, rate, reject, backlog_bytes, slow_ms)| Knobs {
            rate,
            changes_page,
            part_bytes,
            reject_per_mille: reject,
            backlog_bytes,
            slow_ms,
        },
    )
}

fn case() -> impl Strategy<Value = Case> {
    (
        any::<u64>(),
        proptest::collection::vec(-3_600_000i64..=3_600_000, 2..=4),
        (0u8..30, 0u8..30, 0u8..200),
        knobs(),
        prop_oneof![3 => Just(0u8), 1 => 1u8..6],
        prop_oneof![1 => Just(0u8), 1 => 6u8..40],
        0u16..600,
        proptest::collection::vec(op(), 1..40),
    )
        .prop_map(
            |(seed, skews, faults, knobs, before_pairing, library, synced, ops)| Case {
                seed,
                skews,
                faults,
                knobs,
                before_pairing,
                library,
                synced,
                stray_library: false,
                ops,
            },
        )
}

fn faults(f: (u8, u8, u8)) -> Faults {
    Faults {
        drop: f64::from(f.0) / 100.0,
        duplicate: f64::from(f.1) / 100.0,
        min_delay_ms: 1,
        max_delay_ms: 1 + u64::from(f.2),
    }
}

fn pick<T: Copy>(list: &[T], n: u8) -> Option<T> {
    (!list.is_empty()).then(|| list[usize::from(n) % list.len()])
}

const TITLES: [&str; 3] = ["Analysis", "Lineare Algebra", "Theoretische Informatik"];
const MATRICES: [Matrix; 2] = [
    Matrix([1.0, 0.0, 0.0, 1.0, 40.0, -15.0]),
    Matrix([2.0, 0.0, 0.0, 2.0, 0.0, 0.0]),
];

fn removed_by(model: &mut Model, deltas: &[InkDelta]) {
    for delta in deltas {
        model.removed.extend(delta.removed.iter().copied());
    }
}

/// Device `d` deletes `target` for good.
fn purge(sim: &mut Sim, model: &mut Model, d: usize, target: TrashRef) {
    let dv = &mut sim.devices[d];
    let purge = TrashPurge {
        session: dv.session,
        targets: vec![target],
    };
    if dv.core.run(&purge, None).is_ok() {
        model.purged.push((target, d));
    }
}

/// Whether `target`, deleted for good, held `page`.
fn held_in(model: &Model, target: TrashRef, page: DocId) -> bool {
    let at = model.page_at.get(&page);
    match target {
        TrashRef::Page { page: p } => p == page,
        TrashRef::Section { course, section } => at == Some(&(course, section)),
        TrashRef::Course { course } => at.is_some_and(|(c, _)| *c == course),
    }
}

/// What a replica's library and course say of a page: the library lists its course, the
/// course lists the page, and the lecture the page is in exists. In the trash counts: the
/// person finds it there.
fn listed(src: &mut dyn Source, library: DocId, course: DocId, page: DocId) -> bool {
    let in_library = sim::loro(src, library)
        .is_some_and(|lib| paigares_doc::library::course(&lib, course).is_some());
    in_library
        && sim::loro(src, course).is_some_and(|nb| {
            paigares_doc::notebook::page(&nb, page)
                .is_some_and(|entry| paigares_doc::notebook::section(&nb, entry.section).is_some())
        })
}

/// Whether device `d` shows `page` somewhere, so that a person could write on it.
fn shown(sim: &mut Sim, d: usize, model: &Model, page: DocId) -> bool {
    let Some((course, _)) = model.page_at.get(&page).copied() else {
        return false;
    };
    let library = sim.account.library;
    listed(&mut sim.devices[d].core.replicas(), library, course, page)
}

/// Whether device `d` shows the lecture `section` of `course`.
fn section_shown(sim: &mut Sim, d: usize, course: DocId, section: SectionId) -> bool {
    let library = sim.account.library;
    let src = &mut sim.devices[d].core.replicas();
    sim::loro(src, library).is_some_and(|lib| paigares_doc::library::course(&lib, course).is_some())
        && sim::loro(src, course)
            .is_some_and(|nb| paigares_doc::notebook::section(&nb, section).is_some())
}

fn run(sim: &mut Sim, model: &mut Model, op: &Op) {
    let n = sim.devices.len();
    let dev = |d: u8| usize::from(d) % n;
    sim.wait(5);
    match *op {
        Op::Course(d) => {
            let d = dev(d);
            let dv = &mut sim.devices[d];
            let req = CourseCreate {
                session: dv.session,
                id: DocId(dv.id()),
                section: SectionId(dv.id()),
                title: TITLES[model.courses.len() % 3].to_owned(),
            };
            if let Ok(c) = dv.core.run(&req, None) {
                model.courses.push(c.course);
                model.sections.push((c.course, c.section));
                model.pages.push(c.page);
                model.page_at.insert(c.page, (c.course, c.section));
            }
        }
        Op::Section { d, course } => {
            let Some(course) = pick(&model.courses, course) else {
                return;
            };
            let dv = &mut sim.devices[dev(d)];
            let req = SectionCreate {
                session: dv.session,
                id: SectionId(dv.id()),
                course,
            };
            if let Ok(c) = dv.core.run(&req, None) {
                model.sections.push((course, c.section.id));
                model.pages.push(c.page);
                model.page_at.insert(c.page, (course, c.section.id));
            }
        }
        Op::Add { d, page, n } => {
            let Some(page) = pick(&model.pages, page) else {
                return;
            };
            // As in the app: nobody writes on a page that no list of the device shows.
            if !shown(sim, dev(d), model, page) {
                return;
            }
            let dv = &mut sim.devices[dev(d)];
            let records: Vec<_> = (0..n).map(|_| dv.stroke()).collect();
            if dv.add(page, None, records.clone()).is_ok() {
                for r in records {
                    model.added.insert(r.id, (page, r.stroke));
                }
            }
        }
        Op::AddPage { d, section } => {
            let Some((course, section)) = pick(&model.sections, section) else {
                return;
            };
            if !section_shown(sim, dev(d), course, section) {
                return;
            }
            let dv = &mut sim.devices[dev(d)];
            let page = DocId(dv.id());
            let records = vec![dv.stroke()];
            if dv
                .add(page, Some(NewPage { course, section }), records.clone())
                .is_ok()
            {
                model.pages.push(page);
                model.page_at.insert(page, (course, section));
                for r in records {
                    model.added.insert(r.id, (page, r.stroke));
                }
            }
        }
        Op::Erase { d, page, pick: p } => {
            let Some(page) = pick(&model.pages, page) else {
                return;
            };
            let dv = &mut sim.devices[dev(d)];
            let Some(on) = dv.ink(page) else {
                return;
            };
            let Some((id, _)) = pick(&on.iter().map(|(i, _)| (*i, ())).collect::<Vec<_>>(), p)
            else {
                return;
            };
            let req = InkErase {
                session: dv.session,
                page,
                remove: vec![id],
                parents: vec![],
            };
            let batch = paigares_model::wire::InkBatch {
                page,
                rev: 0,
                records: vec![],
            };
            if dv.core.run(&req, Some(&batch)).is_ok() {
                model.removed.insert(id);
            }
        }
        Op::Transform { d, page, pick: p } | Op::Restyle { d, page, pick: p } => {
            let Some(page) = pick(&model.pages, page) else {
                return;
            };
            let dv = &mut sim.devices[dev(d)];
            let Some(on) = dv.ink(page) else {
                return;
            };
            let ids: Vec<StrokeId> = on.iter().map(|(i, _)| *i).collect();
            let Some(id) = pick(&ids, p) else {
                return;
            };
            let session = dv.session;
            let _ = if matches!(op, Op::Transform { .. }) {
                dv.core
                    .run(
                        &InkTransform {
                            session,
                            page,
                            ids: vec![id],
                            matrix: MATRICES[usize::from(p) % 2],
                        },
                        None,
                    )
                    .map(|_| ())
            } else {
                dv.core
                    .run(
                        &InkRestyle {
                            session,
                            page,
                            ids: vec![id],
                            colour: PenColour::Ink(paigares_ink::InkId::Red),
                        },
                        None,
                    )
                    .map(|_| ())
            };
        }
        Op::Rename { d, course, title } => {
            let Some(course) = pick(&model.courses, course) else {
                return;
            };
            let dv = &mut sim.devices[dev(d)];
            let _ = dv.core.run(
                &CourseRename {
                    session: dv.session,
                    course,
                    title: TITLES[usize::from(title)].to_owned(),
                },
                None,
            );
        }
        Op::TrashPage { d, page } => {
            let Some(page) = pick(&model.pages, page) else {
                return;
            };
            let dv = &mut sim.devices[dev(d)];
            let _ = dv.core.run(
                &PageTrash {
                    session: dv.session,
                    page,
                },
                None,
            );
        }
        Op::Restore { d } => {
            model.undid.insert(dev(d));
            let dv = &mut sim.devices[dev(d)];
            if let Ok(trash) = dv.core.run(&TrashList {}, None)
                && let Some(item) = trash.items.first()
            {
                let _ = dv.core.run(
                    &TrashRestore {
                        session: dv.session,
                        target: item.target,
                    },
                    None,
                );
            }
        }
        Op::Undo(d) | Op::Redo(d) => {
            model.undid.insert(dev(d));
            let dv = &mut sim.devices[dev(d)];
            let session = dv.session;
            let r = if matches!(op, Op::Undo(_)) {
                dv.core.run(&Undo { session }, None)
            } else {
                dv.core.run(&Redo { session }, None)
            };
            if let Ok(r) = r {
                removed_by(model, &r.ink);
            }
        }
        Op::Prefs { d, theme } => {
            let dv = &mut sim.devices[dev(d)];
            let _ = dv.core.run(
                &PrefsSet {
                    theme_light: Some(["paigares", "nord", "kanagawa"][usize::from(theme)].into()),
                    ..PrefsSet::default()
                },
                None,
            );
        }
        Op::Offline(d) => sim.partition(dev(d)),
        Op::Online(d) => sim.heal(dev(d)),
        Op::Pump(steps) => {
            sim.pump(usize::from(steps));
        }
        Op::Wait(s) => sim.wait(u64::from(s) * 1_000),
        Op::RestartDevice(d) => sim.restart_device(dev(d)),
        Op::RestartHub => sim.restart_hub(),
        Op::Backup => sim.take_backup(),
        Op::Bounce { d, after } => {
            sim.pump(usize::from(after));
            sim.disconnect(dev(d));
        }
        Op::RestoreBackup => sim.restore_backup(),
        Op::EarlierBuild(d) => sim.as_an_earlier_build(dev(d)),
        Op::DeletePage { d, page } => {
            let Some(page) = pick(&model.pages, page) else {
                return;
            };
            let d = dev(d);
            let dv = &mut sim.devices[d];
            let session = dv.session;
            if dv.core.run(&PageTrash { session, page }, None).is_err() {
                return;
            }
            purge(sim, model, d, TrashRef::Page { page });
        }
        Op::TrashCourse { d, course } => {
            let Some(course) = pick(&model.courses, course) else {
                return;
            };
            let dv = &mut sim.devices[dev(d)];
            let session = dv.session;
            let _ = dv.core.run(&CourseTrash { session, course }, None);
        }
        Op::TrashSection { d, section } => {
            let Some((course, section)) = pick(&model.sections, section) else {
                return;
            };
            let dv = &mut sim.devices[dev(d)];
            let session = dv.session;
            let trash = SectionTrash {
                session,
                course,
                section,
            };
            let _ = dv.core.run(&trash, None);
        }
        Op::Purge(d) => {
            let d = dev(d);
            let first = sim.devices[d]
                .core
                .run(&TrashList {}, None)
                .ok()
                .and_then(|t| t.items.first().map(|i| i.target));
            if let Some(target) = first {
                purge(sim, model, d, target);
            }
        }
        Op::DeleteCourse { d, course } => {
            let Some(course) = pick(&model.courses, course) else {
                return;
            };
            let d = dev(d);
            let dv = &mut sim.devices[d];
            let session = dv.session;
            if dv.core.run(&CourseTrash { session, course }, None).is_err() {
                return;
            }
            purge(sim, model, d, TrashRef::Course { course });
        }
        Op::Undos { d, n } => {
            model.undid.insert(dev(d));
            let dv = &mut sim.devices[dev(d)];
            let session = dv.session;
            for _ in 0..n {
                if let Ok(r) = dv.core.run(&Undo { session }, None) {
                    removed_by(model, &r.ink);
                }
            }
        }
        Op::Crash(d) => {
            // A kill between write steps: the next save fails, then the process is gone.
            let d = dev(d);
            sim.devices[d]
                .backing
                .fail_apply(1, BackingError::Other("killed".into()));
            let dv = &mut sim.devices[d];
            if let Some(page) = pick(&model.pages, d as u8) {
                let r = dv.stroke();
                let _ = dv.add(page, None, vec![r]);
            }
            sim.restart_device(d);
        }
    }
}

/// The ink of every page as the hub holds it.
fn hub_ink(sim: &mut Sim) -> BTreeMap<DocId, BTreeMap<StrokeId, Vec<u8>>> {
    let mut out = BTreeMap::new();
    for doc in sim.store.inner.held() {
        let Some(d) = sim::loro(&mut sim.store.inner, doc) else {
            continue;
        };
        if page_notebook(&d).is_none() {
            continue;
        }
        let ink = page::strokes(&d)
            .into_iter()
            .map(|(id, s)| (id, s.stroke))
            .collect();
        out.insert(doc, ink);
    }
    out
}

fn check(sim: &mut Sim, model: &Model) -> Result<(), String> {
    // I1
    sim.check_converged()?;

    // Deleted for good stays deleted: no page of something a device purged is shown again
    // anywhere, also not on a device that holds ink of it (the rule that brings back what an
    // undone creation took must not bring back what its owner deleted). Left out when another
    // device ran an undo, a redo or a restore, which may write the entry at the same time and
    // win.
    let library = sim.account.library;
    let gone = |model: &Model, page: DocId| {
        model
            .purged
            .iter()
            .any(|(target, _)| held_in(model, *target, page))
    };
    for (page, (course, _)) in &model.page_at {
        let certain = model.purged.iter().any(|(target, by)| {
            held_in(model, *target, *page) && !model.undid.iter().any(|d| d != by)
        });
        if !certain {
            continue;
        }
        if listed(&mut sim.store.inner, library, *course, *page) {
            return Err(format!(
                "page {page}, deleted for good, is listed again on the hub"
            ));
        }
        for (i, dev) in sim.devices.iter_mut().enumerate() {
            if listed(&mut dev.core.replicas(), library, *course, *page) {
                return Err(format!(
                    "page {page}, deleted for good, is listed again on device {i}"
                ));
            }
        }
    }

    // Ink that nobody deleted for good is where its owner finds it: on the hub and on every
    // device the page of every stroke that was not erased is listed, in its course or in the
    // trash. An undone creation on a device that did not know of the ink, or of the trash
    // another device moved it to, must not leave the ink in a document nothing lists.
    for (id, (page, _)) in &model.added {
        if model.removed.contains(id) || gone(model, *page) {
            continue;
        }
        let Some((course, _)) = model.page_at.get(page).copied() else {
            continue;
        };
        if !listed(&mut sim.store.inner, library, course, *page) {
            return Err(format!(
                "stroke {id}: its page {page} is in no list and no trash on the hub"
            ));
        }
        for (i, dev) in sim.devices.iter_mut().enumerate() {
            if !listed(&mut dev.core.replicas(), library, course, *page) {
                return Err(format!(
                    "stroke {id}: its page {page} is in no list and no trash on device {i}"
                ));
            }
        }
    }

    // I4 and I5
    let ink = hub_ink(sim);
    let mut seen: BTreeMap<StrokeId, DocId> = BTreeMap::new();
    for (page, strokes) in &ink {
        for (id, bytes) in strokes {
            if let Some(other) = seen.insert(*id, *page) {
                return Err(format!("I5: stroke {id} is on {other} and {page}"));
            }
            match model.added.get(id) {
                None => return Err(format!("I4: stroke {id} on {page} was never written")),
                Some((_, b)) if b != bytes => {
                    return Err(format!("I5: the bytes of stroke {id} changed"));
                }
                Some(_) => {}
            }
        }
    }
    for (id, (page, _)) in &model.added {
        if model.removed.contains(id) || gone(model, *page) {
            continue;
        }
        if !ink.get(page).is_some_and(|s| s.contains_key(id)) {
            return Err(format!("I4: stroke {id} on {page} was lost"));
        }
    }

    // I12: every document passes the full check everywhere.
    let mut docs: BTreeSet<DocId> = sim.store.inner.held().into_iter().collect();
    for dev in &mut sim.devices {
        docs.extend(dev.core.replicas().held());
    }
    for doc in &docs {
        if let Some(d) = sim::loro(&mut sim.store.inner, *doc) {
            check_doc(&d, None).map_err(|e| format!("I12: hub {doc}: {e}"))?;
        }
        for (i, dev) in sim.devices.iter_mut().enumerate() {
            if let Some(d) = sim::loro(&mut dev.core.replicas(), *doc) {
                check_doc(&d, None).map_err(|e| format!("I12: device {i} {doc}: {e}"))?;
            }
        }
    }

    // I3: the accepted batches in two other orders give the same documents.
    let mut by_doc: BTreeMap<DocId, Vec<Vec<u8>>> = BTreeMap::new();
    for (doc, bytes) in &sim.store.log {
        by_doc.entry(*doc).or_default().push(bytes.clone());
    }
    let mut rng = Rng::new(sim.store.log.len() as u64);
    for (doc, batches) in &by_doc {
        let want = sim::state(&mut sim.store.inner, *doc);
        for round in 0..2 {
            let mut order = batches.clone();
            if round == 0 {
                order.reverse();
            } else {
                for i in (1..order.len()).rev() {
                    let j = (rng.next_u64() % (i as u64 + 1)) as usize;
                    order.swap(i, j);
                }
            }
            let d = LoroDoc::new();
            for b in &order {
                d.import(b).map_err(|e| format!("I3: {doc}: {e}"))?;
            }
            let got = Some((d.oplog_vv(), d.get_deep_value()));
            if got != want {
                return Err(format!(
                    "I3: {doc} differs when its batches come in another order"
                ));
            }
        }
    }

    // I2: once more, nothing changes: reconnecting writes nothing, and importing everything
    // again into every device is a no-op.
    let before: Vec<u64> = sim.devices.iter().map(|d| d.backing.applies()).collect();
    let hub_before = sim.hub_backing.applies();
    for d in 0..sim.devices.len() {
        sim.disconnect(d);
    }
    sim.settle();
    let after: Vec<u64> = sim.devices.iter().map(|d| d.backing.applies()).collect();
    if after != before || sim.hub_backing.applies() != hub_before {
        return Err(format!(
            "I2: a reconnect wrote: devices {before:?} -> {after:?}, hub {hub_before} -> {}",
            sim.hub_backing.applies()
        ));
    }
    sim.check_converged()?;
    for doc in &docs {
        let Ok(all) = sim.store.inner.export(*doc, &VersionVector::default()) else {
            continue;
        };
        for (i, dev) in sim.devices.iter_mut().enumerate() {
            // A document this device deleted (an undone course) is not "again" here: deleting
            // does not sync yet, so the hub still has it.
            if dev.core.replicas().version(*doc).is_none() {
                continue;
            }
            let r = dev.core.replicas().import(*doc, &all);
            if r != (Imported::Applied { changed: false }) {
                return Err(format!("I2: importing {doc} again into device {i}: {r:?}"));
            }
        }
    }

    // I12 after a last restart: every device opens and loads every document.
    for d in 0..sim.devices.len() {
        sim.restart_device(d);
        let dev = &mut sim.devices[d];
        for doc in dev.core.replicas().held() {
            if dev.core.replicas().version(doc).is_none() {
                return Err(format!("I12: device {d} cannot load {doc} after a restart"));
            }
        }
    }
    let _ = sim.store.head();
    Ok(())
}

fn run_case(c: &Case) -> Result<(), String> {
    run_sim(c).map(|_| ())
}

fn run_sim(c: &Case) -> Result<Sim, String> {
    run_sim_seen(c, &mut |_, _| {})
}

/// [`run_sim`] with a look at the simulation after every step (for a test that follows one
/// document through a case). The look must not run commands: they would change the case.
fn run_sim_seen(c: &Case, look: &mut dyn FnMut(&mut Sim, &str)) -> Result<Sim, String> {
    let mut sim = Sim::with(
        c.seed,
        &c.skews,
        faults(c.faults),
        small_options(),
        small_hub(),
        c.knobs,
    );
    let mut model = Model::default();
    // Later devices may hold a course of their own when they are paired.
    for d in 1..sim.devices.len() {
        if c.before_pairing > 0 {
            run(&mut sim, &mut model, &Op::Course(d as u8));
            let page = (model.pages.len() - 1) as u8;
            for _ in 0..c.before_pairing {
                run(
                    &mut sim,
                    &mut model,
                    &Op::Add {
                        d: d as u8,
                        page,
                        n: 1,
                    },
                );
            }
        }
        sim.pair(d);
    }
    if c.library > 0 {
        run(&mut sim, &mut model, &Op::Course(0));
        // The course just made is the last one; earlier ones belong to devices that wrote
        // before they were paired, and the first device does not hold them yet.
        let section = if c.stray_library {
            0
        } else {
            (model.sections.len() - 1) as u8
        };
        for _ in 1..c.library {
            run(&mut sim, &mut model, &Op::AddPage { d: 0, section });
        }
    }
    for d in 0..sim.devices.len() {
        sim.connect(d);
    }
    sim.pump(usize::from(c.synced));
    sim.check_versions()?;
    for op in &c.ops {
        run(&mut sim, &mut model, op);
        sim.check_versions()?;
        look(&mut sim, &format!("{op:?}"));
    }
    sim.settle();
    sim.check_versions()?;
    look(&mut sim, "settled");
    check(&mut sim, &model)?;
    look(&mut sim, "checked");
    sim.check_versions()?;
    Ok(sim)
}

#[test]
fn devices_converge_without_losing_ink() {
    let mut runner = TestRunner::new(Config {
        cases: cases(),
        failure_persistence: None,
        // A failing case shrinks for at most a minute.
        max_shrink_time: 60_000,
        ..Config::default()
    });
    let result = runner.run(&case(), |c| run_case(&c).map_err(TestCaseError::fail));
    if let Err(e) = result {
        panic!("{e}");
    }
}

/// Test 2 acceptance, spelled out: two devices write offline, come back, and both hold
/// everything.
#[test]
fn two_devices_converge_after_an_offline_phase() {
    let mut sim = Sim::new(
        7,
        &[0, 90_000],
        Faults::PERFECT,
        Options::default(),
        HubOptions::default(),
    );
    sim.connect(0);
    sim.connect(1);
    let mut model = Model::default();
    run(&mut sim, &mut model, &Op::Course(0));
    sim.settle();
    let page = model.pages[0];
    assert!(
        sim.devices[1].ink(page).is_some(),
        "the second device has the course"
    );

    sim.partition(0);
    sim.partition(1);
    for i in 0..30u8 {
        run(
            &mut sim,
            &mut model,
            &Op::Add {
                d: i % 2,
                page: 0,
                n: 2,
            },
        );
    }
    run(&mut sim, &mut model, &Op::Section { d: 1, course: 0 });
    run(
        &mut sim,
        &mut model,
        &Op::Add {
            d: 1,
            page: 1,
            n: 3,
        },
    );
    run(
        &mut sim,
        &mut model,
        &Op::Erase {
            d: 0,
            page: 0,
            pick: 3,
        },
    );
    assert_eq!(model.added.len(), 63);

    sim.settle();
    check(&mut sim, &model).unwrap();
    for dev in &sim.devices {
        let on_first: BTreeSet<StrokeId> =
            dev.ink(page).unwrap().into_iter().map(|(i, _)| i).collect();
        assert_eq!(on_first.len(), 59, "60 strokes, one erased");
    }
}

/// The hub restored from an older backup: devices send everything it lacks again.
#[test]
fn a_hub_restored_from_an_older_backup_is_filled_again() {
    let mut sim = Sim::new(
        11,
        &[0, 0],
        Faults::PERFECT,
        Options::default(),
        HubOptions::default(),
    );
    sim.connect(0);
    sim.connect(1);
    let mut model = Model::default();
    run(&mut sim, &mut model, &Op::Course(0));
    run(
        &mut sim,
        &mut model,
        &Op::Add {
            d: 0,
            page: 0,
            n: 3,
        },
    );
    sim.settle();
    sim.take_backup();
    run(
        &mut sim,
        &mut model,
        &Op::Add {
            d: 1,
            page: 0,
            n: 3,
        },
    );
    sim.settle();
    // Restore: the hub loses the last three strokes, and its hub_seq goes back.
    sim.restore_backup();
    sim.settle();
    check(&mut sim, &model).unwrap();
    let ink = hub_ink(&mut sim);
    assert_eq!(ink.values().map(BTreeMap::len).sum::<usize>(), 6);
}

/// A server that needs a newer app: the device stops and keeps its data.
#[test]
fn an_old_app_stops_at_min_client() {
    use paigares_sync::{Client, Frame, Phase, Welcome};
    let mut sim = Sim::new(
        3,
        &[0],
        Faults::PERFECT,
        Options::default(),
        HubOptions::default(),
    );
    let dev = &mut sim.devices[0];
    let mut client = Client::new(
        paigares_sync::ClientConfig::new("0.3.9", "linux", 1, paigares_model::ReadingRoute::Auto),
        paigares_sync::Cursor::default(),
    );
    client.connect(0);
    let out = client.receive(
        Frame::Welcome(Welcome {
            protocol: paigares_model::PROTOCOL,
            server: "0.4.0".into(),
            min_client: "0.4.0-alpha.0".into(),
            user: sim.account.user,
            device: paigares_model::DeviceId(paigares_model::Id::from_u128(1)),
            hub_seq: 0,
            epoch: 1,
            now_ms: 0,
        }),
        &mut dev.core.replicas(),
        1,
    );
    assert!(out.is_empty());
    assert_eq!(client.phase(), Phase::Upgrade);
    assert!(
        client.connect(2).is_empty(),
        "no reconnect until the app is updated"
    );
}

/// Found by the property test: device 1 is offline while another device creates a course,
/// the hub restarts, and the frames that name the new documents to the other devices are
/// lost. The next ping tells them the hub is ahead of their cursor.
#[test]
fn a_lost_doc_changed_is_found_by_the_next_ping() {
    let c = Case {
        seed: 3970949867906657170,
        skews: vec![0, 0, 0, 0],
        faults: (5, 3, 22),
        knobs: Knobs::default(),
        before_pairing: 0,
        library: 0,
        synced: 0,
        stray_library: false,
        ops: vec![
            Op::Section { d: 0, course: 0 },
            Op::Course(70),
            Op::Offline(89),
            Op::RestartHub,
            Op::RestartDevice(12),
            Op::Course(145),
            Op::Section { d: 0, course: 0 },
            Op::Restore { d: 19 },
            Op::Pump(359),
        ],
    };
    run_case(&c).unwrap();
}

/// Found by the property test: a device undoes the course it created after the hub has it.
/// The hub keeps the documents (deleting does not sync yet); the device stays without them.
#[test]
fn an_undone_course_stays_gone_on_its_device() {
    let c = Case {
        seed: 0,
        skews: vec![0, 0, 0],
        faults: (0, 0, 0),
        knobs: Knobs::default(),
        before_pairing: 0,
        library: 0,
        synced: 0,
        stray_library: false,
        ops: vec![
            Op::Course(34),
            Op::Undo(79),
            Op::Pump(167),
            Op::RestartDevice(190),
        ],
    };
    run_case(&c).unwrap();
}

/// Review finding: a device is offline while the hub is restored from a backup, and the hub's
/// counter climbs past the device's cursor again with new documents before it comes back. The
/// device must still learn of them.
#[test]
fn a_device_offline_during_a_restore_learns_of_new_documents() {
    let mut sim = Sim::new(
        11,
        &[0, 0],
        Faults::PERFECT,
        Options::default(),
        HubOptions::default(),
    );
    sim.connect(0);
    sim.connect(1);
    let mut model = Model::default();
    run(&mut sim, &mut model, &Op::Course(0));
    sim.settle();
    sim.take_backup();
    for _ in 0..20 {
        run(
            &mut sim,
            &mut model,
            &Op::Add {
                d: 0,
                page: 0,
                n: 1,
            },
        );
        sim.settle();
    }
    let behind = sim.devices[1].client.cursor().seq;
    sim.partition(1);
    sim.restore_backup();
    assert!(sim.pump(200_000));
    run(&mut sim, &mut model, &Op::Course(0));
    assert!(sim.pump(200_000));
    while sim.store.head() < behind {
        run(
            &mut sim,
            &mut model,
            &Op::Add {
                d: 0,
                page: 0,
                n: 1,
            },
        );
        assert!(sim.pump(200_000));
    }
    sim.heal(1);
    sim.settle();
    let course = *model.courses.last().unwrap();
    assert!(sim.devices[1].core.replicas().version(course).is_some());
    check(&mut sim, &model).unwrap();
}

/// The hub's storage loses acknowledged writes while it runs (a disk that lied about a sync):
/// the devices still believe the hub has them. The next batch builds on what the hub lost, so
/// the hub cannot import it and must ask for what it lacks (`Want`), not acknowledge it.
///
/// This stays a deterministic test, not a property op: a hub that loses writes while its
/// connections stay heals only for documents written again or at the next reconnect, and a
/// reconnect also hides an `Ack` sent in place of `Want`, so a random case cannot tell the
/// two apart.
#[test]
fn a_hub_that_lost_acknowledged_writes_asks_for_them() {
    let mut sim = Sim::new(
        5,
        &[0, 0],
        Faults::PERFECT,
        Options::default(),
        HubOptions::default(),
    );
    sim.connect(0);
    sim.connect(1);
    let mut model = Model::default();
    run(&mut sim, &mut model, &Op::Course(0));
    sim.settle();
    sim.take_backup();
    for _ in 0..3 {
        run(
            &mut sim,
            &mut model,
            &Op::Add {
                d: 0,
                page: 0,
                n: 2,
            },
        );
        assert!(sim.pump(200_000));
    }
    sim.forget_on_the_hub();
    // One more stroke: its batch needs the six the hub forgot.
    run(
        &mut sim,
        &mut model,
        &Op::Add {
            d: 0,
            page: 0,
            n: 1,
        },
    );
    assert!(sim.pump(200_000));
    let page = model.pages[0];
    let on_hub = sim::state(&mut sim.store.inner, page).map(|s| s.0);
    let on_device = sim::state(&mut sim.devices[0].core.replicas(), page).map(|s| s.0);
    assert_eq!(on_hub, on_device, "the hub has the page again");
    sim.settle();
    check(&mut sim, &model).unwrap();
}

/// A connection drops in the middle of a change round, right when the device's cursor moved:
/// the cursor may move only once the documents the round named are here, or the device never
/// hears of them again.
#[test]
fn a_device_cut_off_in_the_middle_of_a_round_still_gets_the_course() {
    let mut sim = Sim::new(
        9,
        &[0, 0],
        Faults::PERFECT,
        Options::default(),
        HubOptions::default(),
    );
    sim.connect(0);
    sim.connect(1);
    let mut model = Model::default();
    run(&mut sim, &mut model, &Op::Course(0));
    sim.settle();
    sim.partition(1);
    run(&mut sim, &mut model, &Op::Course(0));
    run(
        &mut sim,
        &mut model,
        &Op::Add {
            d: 0,
            page: 1,
            n: 3,
        },
    );
    assert!(sim.pump(200_000));
    let head = sim.store.head();
    sim.heal(1);
    // Frame by frame until the cursor reaches the hub's counter, then the connection drops.
    for _ in 0..10_000 {
        if sim.devices[1].client.cursor().seq >= head {
            break;
        }
        sim.pump(1);
    }
    sim.disconnect(1);
    sim.settle();
    let course = model.courses[1];
    assert!(sim.devices[1].core.replicas().version(course).is_some());
    check(&mut sim, &model).unwrap();
}

/// The knobs reach the paths a home network rarely takes, each in one case: a `Changes`
/// answer with more pages, batches of many parts, `SlowDown`, a rejected batch with the
/// device starting again, and a device paired with a course of its own.
#[test]
fn the_knobs_reach_the_rare_paths() {
    let ops: Vec<Op> = [
        Op::Course(0),
        Op::Course(1),
        Op::Offline(1),
        Op::Course(0),
        Op::Section { d: 0, course: 2 },
        Op::Add {
            d: 0,
            page: 0,
            n: 3,
        },
        Op::Online(1),
        Op::Pump(300),
    ]
    .into_iter()
    .chain((0..40).map(|i| Op::Add {
        d: i % 2,
        page: i,
        n: 3,
    }))
    .collect();
    let base = Case {
        seed: 42,
        skews: vec![0, 0],
        faults: (0, 0, 0),
        knobs: Knobs::default(),
        before_pairing: 0,
        library: 0,
        synced: 0,
        stray_library: false,
        ops,
    };
    let with = |knobs: Knobs, before_pairing: u8| {
        run_sim(&Case {
            knobs,
            before_pairing,
            ..base.clone()
        })
        .unwrap()
        .seen
    };
    let paged = with(
        Knobs {
            changes_page: 1,
            ..Knobs::default()
        },
        0,
    );
    assert!(
        paged.get("changes_more").is_some_and(|n| *n > 0),
        "{paged:?}"
    );
    let parts = with(
        Knobs {
            part_bytes: 512,
            ..Knobs::default()
        },
        0,
    );
    assert!(
        parts.get("update_parts").is_some_and(|n| *n > 0),
        "{parts:?}"
    );
    let slow = with(
        Knobs {
            rate: (1, 2),
            ..Knobs::default()
        },
        0,
    );
    assert!(slow.get("slow_down").is_some_and(|n| *n > 0), "{slow:?}");
    let rejecting = with(
        Knobs {
            reject_per_mille: 300,
            ..Knobs::default()
        },
        0,
    );
    assert!(
        rejecting.get("error").is_some_and(|n| *n > 0),
        "{rejecting:?}"
    );
    let paced = with(
        Knobs {
            backlog_bytes: 512,
            slow_ms: 500,
            ..Knobs::default()
        },
        0,
    );
    assert!(paced.get("paced").is_some_and(|n| *n > 0), "{paced:?}");
    let paired = run_sim(&Case {
        before_pairing: 4,
        library: 0,
        synced: 0,
        stray_library: false,
        ..base.clone()
    })
    .unwrap();
    assert!(paired.devices[1].core.account() == paired.account);
}

/// A rejection still on the wire when the network heals arrives after the device was checked
/// for blocked documents; the simulator restarts it then too (found by 10,000 cases).
#[test]
fn a_late_rejection_is_cleared_by_a_restart() {
    let c = Case {
        seed: 12_615_790_679_583_737_807,
        skews: vec![0, 0],
        faults: (4, 16, 43),
        knobs: Knobs {
            reject_per_mille: 50,
            ..Knobs::default()
        },
        before_pairing: 0,
        library: 0,
        synced: 0,
        stray_library: false,
        ops: vec![Op::Pump(30)],
    };
    run_case(&c).unwrap();
}

/// A `Changes` page asked twice (its first answer was slow) must not be counted from both
/// answers: a document that changed in between leaves the page, the older answer's frames
/// fill the newer one's count, and the cursor passed a document the device never heard of
/// (found by 10,000 cases).
#[test]
fn a_page_asked_twice_is_not_counted_from_both_answers() {
    let c = Case {
        seed: 7_010_248_079_271_967_938,
        skews: vec![0, -5, 0, 0],
        faults: (17, 28, 1),
        knobs: Knobs {
            changes_page: 3,
            ..Knobs::default()
        },
        before_pairing: 1,
        library: 0,
        synced: 0,
        stray_library: false,
        ops: vec![
            Op::Section { d: 27, course: 47 },
            Op::Bounce { d: 0, after: 5 },
            Op::RestartHub,
            Op::Pump(207),
        ],
    };
    run_case(&c).unwrap();
}

/// Found by CI on PR #35 (19 December 2026, seed 6499030221661206937): device 1 undid a course
/// it had joined while a change round named it. The round waited for the deleted document to
/// catch up, which it never did, so device 1 never went quiet again until it reconnected.
#[test]
fn a_course_undone_during_a_change_round_does_not_hold_it_open() {
    let c = Case {
        seed: 6499030221661206937,
        skews: vec![-954145, -1515656],
        faults: (23, 16, 8),
        knobs: Knobs {
            rate: (50, 200),
            changes_page: 1000,
            part_bytes: 262080,
            reject_per_mille: 0,
            // Found before pacing knobs existed: no pacing, no slow device.
            ..Knobs::default()
        },
        before_pairing: 0,
        library: 0,
        synced: 0,
        stray_library: false,
        ops: vec![
            Op::Add {
                d: 25,
                page: 159,
                n: 3,
            },
            Op::Erase {
                d: 159,
                page: 195,
                pick: 41,
            },
            Op::Add {
                d: 225,
                page: 206,
                n: 3,
            },
            Op::Course(203),
            Op::Section { d: 37, course: 128 },
            Op::Erase {
                d: 109,
                page: 120,
                pick: 198,
            },
            Op::Restyle {
                d: 81,
                page: 46,
                pick: 86,
            },
            Op::Undo(173),
            Op::Add {
                d: 106,
                page: 13,
                n: 1,
            },
            Op::Erase {
                d: 167,
                page: 66,
                pick: 217,
            },
            Op::Add {
                d: 156,
                page: 189,
                n: 1,
            },
            Op::Erase {
                d: 3,
                page: 215,
                pick: 62,
            },
            Op::Online(207),
            Op::Crash(147),
            Op::Erase {
                d: 116,
                page: 6,
                pick: 151,
            },
            Op::RestartHub,
            Op::Erase {
                d: 92,
                page: 86,
                pick: 12,
            },
            Op::Backup,
            Op::Add {
                d: 98,
                page: 155,
                n: 2,
            },
            Op::Undo(126),
            Op::Undo(94),
            Op::Pump(307),
            Op::Erase {
                d: 73,
                page: 0,
                pick: 160,
            },
            Op::Backup,
        ],
    };
    run_case(&c).unwrap();
}

/// Found by CI on PR #37 (19 December 2026, seed 1351092310974791577), and on `main` as well:
/// device 1 added a page, the hub accepted its batch, then the hub was restored from a backup
/// taken before it, and an undo removed the page from the lecture. Nothing reaches the page
/// any more, so no device sends it again and the hub rightly does not hold it, but the log of
/// accepted batches still had it, and I3 found the replay different from the hub. A restore
/// now takes the log back to the backup as well.
#[test]
fn a_restored_hub_forgets_the_batches_after_its_backup() {
    let c = Case {
        seed: 1351092310974791577,
        skews: vec![0, 322851],
        faults: (21, 28, 53),
        knobs: Knobs {
            rate: (50, 200),
            changes_page: 1,
            part_bytes: 262080,
            reject_per_mille: 0,
            backlog_bytes: 16777216,
            slow_ms: 0,
        },
        before_pairing: 1,
        library: 0,
        synced: 0,
        stray_library: false,
        ops: vec![
            Op::Backup,
            Op::Pump(128),
            Op::Erase {
                d: 11,
                page: 0,
                pick: 0,
            },
            Op::Add {
                d: 30,
                page: 0,
                n: 1,
            },
            Op::Bounce { d: 19, after: 14 },
            Op::AddPage { d: 19, section: 0 },
            Op::Prefs { d: 0, theme: 0 },
            Op::Section { d: 0, course: 0 },
            Op::Course(1),
            Op::Add {
                d: 0,
                page: 5,
                n: 1,
            },
            Op::RestoreBackup,
            Op::Undo(29),
            Op::Section { d: 0, course: 35 },
            Op::Pump(59),
            Op::RestartDevice(19),
            Op::RestoreBackup,
        ],
    };
    run_case(&c).unwrap();
}

/// Found by 5,000 cases: the first device makes a course and takes its creation back while
/// the course is empty, as far as it knows. The second device, which has not heard of that,
/// adds a page with a stroke to the course, and the hub turns the page's batch down, so the
/// page stays on the second device alone. When that device started again, its library no
/// longer listed the course, and the sweep of leftovers deleted the page with the only copy
/// of the stroke. Now the page stays, and the course is back in the library everywhere.
#[test]
fn ink_in_a_course_another_device_took_back_is_not_swept() {
    let c = Case {
        seed: 3791585367672944294,
        skews: vec![793057, 793118, -1472022],
        faults: (20, 17, 149),
        knobs: Knobs {
            rate: (50, 200),
            changes_page: 1000,
            part_bytes: 262080,
            reject_per_mille: 109,
            backlog_bytes: 16777216,
            slow_ms: 0,
        },
        before_pairing: 1,
        library: 6,
        synced: 534,
        stray_library: true,
        ops: vec![
            Op::Add {
                d: 109,
                page: 116,
                n: 1,
            },
            Op::Restyle {
                d: 119,
                page: 137,
                pick: 46,
            },
            Op::Erase {
                d: 109,
                page: 65,
                pick: 120,
            },
            Op::Redo(228),
            Op::RestartDevice(4),
            Op::Offline(216),
            Op::Undo(210),
            Op::Pump(10),
            Op::Pump(300),
            Op::AddPage {
                d: 123,
                section: 180,
            },
            Op::Add {
                d: 13,
                page: 153,
                n: 3,
            },
            Op::Pump(65),
            Op::Erase {
                d: 202,
                page: 12,
                pick: 96,
            },
            Op::Undo(214),
            Op::Add {
                d: 14,
                page: 192,
                n: 1,
            },
            Op::Restyle {
                d: 79,
                page: 176,
                pick: 98,
            },
            Op::Add {
                d: 203,
                page: 121,
                n: 1,
            },
            Op::Bounce { d: 228, after: 20 },
            Op::Crash(180),
            Op::Erase {
                d: 225,
                page: 40,
                pick: 224,
            },
            Op::AddPage {
                d: 193,
                section: 158,
            },
            Op::Bounce { d: 246, after: 19 },
            Op::TrashPage { d: 223, page: 92 },
            Op::Add {
                d: 156,
                page: 58,
                n: 2,
            },
            Op::Bounce { d: 70, after: 27 },
            Op::RestartHub,
            Op::Add {
                d: 4,
                page: 191,
                n: 3,
            },
            Op::Bounce { d: 194, after: 33 },
            Op::Transform {
                d: 84,
                page: 193,
                pick: 52,
            },
            Op::RestartDevice(125),
            Op::Wait(7),
            Op::Online(11),
            Op::Add {
                d: 182,
                page: 227,
                n: 3,
            },
            Op::Redo(188),
            Op::Pump(11),
            Op::Redo(254),
            Op::AddPage {
                d: 136,
                section: 121,
            },
        ],
    };
    run_case(&c).unwrap();
}

fn lists_course(sim: &mut Sim, d: usize, course: DocId) -> bool {
    let dev = &mut sim.devices[d];
    dev.core
        .run(&LibraryList {}, None)
        .expect("the library")
        .courses
        .iter()
        .any(|c| c.id == course)
}

/// The same, step by step, and what the person sees afterwards: one device takes the creation
/// of a course back while another, which has not heard of it, writes on a new page of the
/// course. The ink stays, the course is back in the library of both devices, and the device
/// that took it back, which had deleted its empty copy of the course, has it again with the
/// written page.
#[test]
fn a_course_taken_back_while_another_device_wrote_in_it_comes_back_with_the_ink() {
    for restart_before_it_hears in [false, true] {
        let mut sim = Sim::new(47, &[0, 0], Faults::PERFECT, small_options(), small_hub());
        sim.connect(0);
        sim.connect(1);
        let mut model = Model::default();
        run(&mut sim, &mut model, &Op::Course(0));
        sim.settle();
        let course = model.courses[0];
        assert!(
            lists_course(&mut sim, 1, course),
            "the second device has the course"
        );

        // The second device is away and writes on a new page of the course.
        sim.partition(1);
        run(&mut sim, &mut model, &Op::AddPage { d: 1, section: 0 });
        let page = *model.pages.last().expect("the new page");
        assert_eq!(sim.devices[1].ink(page).map(|i| i.len()), Some(1));

        // The first device takes the course back (it is empty, as far as it knows) and
        // starts again: its copy of the course is a leftover and goes.
        run(&mut sim, &mut model, &Op::Undo(0));
        assert!(
            !lists_course(&mut sim, 0, course),
            "the creation is taken back"
        );
        sim.restart_device(0);
        sim.pump(2_000);
        assert!(
            sim.devices[0].core.replicas().version(course).is_none(),
            "the empty course is gone from the device that took it back"
        );

        if restart_before_it_hears {
            sim.restart_device(1);
            sim.partition(1);
        }
        sim.heal(1);
        sim.settle();
        // The app of the second device starts again: nothing is swept.
        sim.restart_device(1);
        sim.settle();
        check(&mut sim, &model).unwrap();
        for d in 0..2 {
            assert!(
                lists_course(&mut sim, d, course),
                "device {d} lists the course"
            );
            assert_eq!(
                sim.devices[d].ink(page).map(|i| i.len()),
                Some(1),
                "device {d} has the page with its stroke"
            );
        }
        assert!(sim.reachable().contains(&page));
    }
}

/// Found by 5,000 cases once pages could be deleted for good: a device deletes a page while
/// the answer to its `Join` is on its way; the late `Joined` marked the page joined again, and
/// when the hub named the page after a restore, the device never asked for it and its change
/// round never ended (`crates/sync/tests/round.rs` has the frames one by one).
#[test]
fn a_page_deleted_while_its_join_is_answered_does_not_hold_the_round_open() {
    let c = Case {
        seed: 1386522929728746360,
        skews: vec![-3435058, -2817721],
        faults: (8, 21, 110),
        knobs: Knobs {
            rate: (1, 3),
            changes_page: 1000,
            part_bytes: 262080,
            reject_per_mille: 0,
            backlog_bytes: 16777216,
            slow_ms: 0,
        },
        before_pairing: 3,
        library: 33,
        synced: 560,
        stray_library: false,
        ops: vec![
            Op::Section {
                d: 198,
                course: 116,
            },
            Op::Undo(173),
            Op::Add {
                d: 246,
                page: 148,
                n: 3,
            },
            Op::Rename {
                d: 188,
                course: 8,
                title: 2,
            },
            Op::Pump(327),
            Op::Erase {
                d: 8,
                page: 189,
                pick: 205,
            },
            Op::Offline(52),
            Op::Pump(328),
            Op::Undo(222),
            Op::Prefs { d: 176, theme: 2 },
            Op::Online(94),
            Op::Bounce { d: 72, after: 34 },
            Op::Erase {
                d: 180,
                page: 35,
                pick: 19,
            },
            Op::Section { d: 54, course: 209 },
            Op::Online(188),
            Op::Transform {
                d: 39,
                page: 181,
                pick: 86,
            },
            Op::Add {
                d: 189,
                page: 163,
                n: 2,
            },
            Op::Bounce { d: 231, after: 21 },
            Op::Rename {
                d: 202,
                course: 75,
                title: 0,
            },
            Op::Wait(3),
            Op::Section { d: 139, course: 3 },
            Op::Erase {
                d: 28,
                page: 149,
                pick: 89,
            },
            Op::RestartDevice(33),
            Op::Transform {
                d: 218,
                page: 143,
                pick: 99,
            },
            Op::DeletePage { d: 188, page: 163 },
            Op::Bounce { d: 123, after: 15 },
            Op::Erase {
                d: 108,
                page: 10,
                pick: 29,
            },
            Op::Pump(321),
            Op::Add {
                d: 118,
                page: 240,
                n: 2,
            },
            Op::Redo(34),
            Op::RestoreBackup,
            Op::Undo(53),
            Op::Add {
                d: 100,
                page: 249,
                n: 2,
            },
            Op::Prefs { d: 96, theme: 1 },
        ],
    };
    run_case(&c).unwrap();
}

/// Found by the property on the CI's macOS machine (24 December 2026), twice in one day, with
/// courses deleted for good. A device writes on a page and deletes the course; the batch with
/// its strokes is still on its way when the device asks for the page again, with nothing in
/// hand. The simulator let the batch arrive behind that `Join`, late or as a second copy. The
/// hub then took the device to hold its own strokes, sent it the rest only, and the device
/// kept a page without them until the connection ended.
///
/// No connection delivers that way: a WebSocket keeps the order, and in that order the `Join`
/// corrects what the hub believes (`crates/sync/tests/deleted.rs` shows both orders at the
/// hub). The simulator now keeps the order where the protocol needs it, for the frames a
/// device sends about a document it deleted, and loses, doubles and reorders everything else
/// as before.
#[test]
fn a_batch_sent_before_a_page_was_deleted_does_not_overtake_the_next_join() {
    let c = Case {
        seed: 13915943973433273138,
        skews: vec![1065126, -1289531, -1799370, -3465741],
        faults: (26, 7, 128),
        knobs: Knobs {
            rate: (50, 200),
            changes_page: 3,
            part_bytes: 262080,
            reject_per_mille: 0,
            backlog_bytes: 16777216,
            slow_ms: 0,
        },
        before_pairing: 0,
        library: 14,
        synced: 314,
        stray_library: false,
        ops: vec![
            Op::Pump(221),
            Op::RestoreBackup,
            Op::Add {
                d: 100,
                page: 193,
                n: 1,
            },
            Op::Redo(209),
            Op::Pump(66),
            Op::Erase {
                d: 213,
                page: 101,
                pick: 214,
            },
            Op::Undo(142),
            Op::Online(132),
            Op::AddPage {
                d: 142,
                section: 35,
            },
            Op::DeletePage { d: 212, page: 90 },
            Op::Add {
                d: 72,
                page: 110,
                n: 1,
            },
            Op::Add {
                d: 40,
                page: 200,
                n: 3,
            },
            Op::Add {
                d: 128,
                page: 105,
                n: 1,
            },
            Op::Transform {
                d: 237,
                page: 86,
                pick: 6,
            },
            Op::Add {
                d: 131,
                page: 162,
                n: 3,
            },
            Op::Transform {
                d: 80,
                page: 40,
                pick: 196,
            },
            Op::Add {
                d: 103,
                page: 187,
                n: 2,
            },
            Op::Add {
                d: 191,
                page: 83,
                n: 1,
            },
            Op::Offline(45),
            Op::AddPage {
                d: 105,
                section: 128,
            },
            Op::Restyle {
                d: 235,
                page: 103,
                pick: 191,
            },
            Op::Erase {
                d: 199,
                page: 56,
                pick: 154,
            },
            Op::Bounce { d: 8, after: 15 },
            Op::Erase {
                d: 138,
                page: 0,
                pick: 205,
            },
            Op::Undo(42),
            Op::Add {
                d: 77,
                page: 243,
                n: 1,
            },
            Op::DeleteCourse { d: 55, course: 98 },
            Op::Undo(143),
        ],
    };
    run_case(&c).unwrap();
}

/// The second case of that day, the same cause seen from the other side. The first device
/// deletes a course while the batches of two of its pages are on their way, and asks for the
/// pages again. One batch arrived behind the `Join` as a second copy, the other late: the hub
/// took the device to hold both pages and sent neither. For one of them the device knew the
/// hub had something it lacked, so its change round never ended and the replicas did not go
/// quiet; the other it would have missed without a word.
#[test]
fn a_second_copy_of_a_batch_does_not_arrive_behind_the_next_join() {
    let c = Case {
        seed: 10930243380774807887,
        skews: vec![0, 0],
        faults: (11, 13, 65),
        knobs: Knobs {
            rate: (50, 200),
            changes_page: 3,
            part_bytes: 262080,
            reject_per_mille: 0,
            backlog_bytes: 719,
            slow_ms: 0,
        },
        before_pairing: 0,
        library: 27,
        synced: 194,
        stray_library: false,
        ops: vec![
            Op::Erase {
                d: 180,
                page: 0,
                pick: 170,
            },
            Op::Pump(32),
            Op::Rename {
                d: 128,
                course: 96,
                title: 0,
            },
            Op::Bounce { d: 193, after: 39 },
            Op::DeleteCourse { d: 104, course: 54 },
            Op::TrashPage { d: 3, page: 242 },
            Op::Add {
                d: 172,
                page: 227,
                n: 2,
            },
            Op::Prefs { d: 17, theme: 1 },
            Op::Course(4),
            Op::Add {
                d: 41,
                page: 14,
                n: 1,
            },
        ],
    };
    run_case(&c).unwrap();
}

/// The third case, a day later on the same machine and with the same cause: a page's batch
/// arrived behind the `Join` its device sent after it had deleted the course. Here everything
/// went quiet with the device one document short, and only the reconnect of I2, which starts
/// every bound afresh, brought it: "a reconnect wrote".
#[test]
fn a_reconnect_has_nothing_left_to_bring_after_a_course_was_deleted() {
    let c = Case {
        seed: 4416144051784918165,
        skews: vec![207640, -1849063, 3513701, 3367708],
        faults: (26, 28, 178),
        knobs: Knobs {
            rate: (50, 200),
            changes_page: 1000,
            part_bytes: 3685,
            reject_per_mille: 0,
            backlog_bytes: 294,
            slow_ms: 0,
        },
        before_pairing: 0,
        library: 12,
        synced: 158,
        stray_library: false,
        ops: vec![
            Op::Add {
                d: 165,
                page: 74,
                n: 3,
            },
            Op::RestoreBackup,
            Op::Pump(15),
            Op::Crash(205),
            Op::Online(89),
            Op::Pump(264),
            Op::AddPage {
                d: 141,
                section: 74,
            },
            Op::Redo(48),
            Op::Add {
                d: 117,
                page: 42,
                n: 3,
            },
            Op::Add {
                d: 186,
                page: 173,
                n: 2,
            },
            Op::RestartDevice(223),
            Op::Offline(14),
            Op::Add {
                d: 61,
                page: 3,
                n: 2,
            },
            Op::Section { d: 82, course: 236 },
            Op::TrashPage { d: 121, page: 14 },
            Op::RestoreBackup,
            Op::Section { d: 147, course: 79 },
            Op::Pump(275),
            Op::RestoreBackup,
            Op::Add {
                d: 142,
                page: 135,
                n: 3,
            },
            Op::Transform {
                d: 84,
                page: 64,
                pick: 15,
            },
            Op::Bounce { d: 116, after: 15 },
            Op::DeletePage { d: 226, page: 220 },
            Op::Rename {
                d: 229,
                course: 69,
                title: 1,
            },
            Op::AddPage {
                d: 124,
                section: 49,
            },
            Op::AddPage {
                d: 169,
                section: 31,
            },
            Op::Bounce { d: 216, after: 7 },
            Op::Offline(218),
            Op::Crash(51),
            Op::Add {
                d: 89,
                page: 36,
                n: 3,
            },
            Op::Undo(118),
            Op::Add {
                d: 252,
                page: 114,
                n: 3,
            },
            Op::DeleteCourse {
                d: 249,
                course: 220,
            },
        ],
    };
    run_case(&c).unwrap();
}
