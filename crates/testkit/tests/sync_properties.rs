//! Sync across devices (plan "Tests und CI", invariants; Test 2 acceptance: two devices
//! converge after an offline phase without losing a stroke).
//!
//! Random sequences of commands on 2 to 5 devices of one person, with a hub between them and
//! the network dropping, duplicating and reordering frames, devices going offline, devices and
//! the hub restarting, a save failing half-way (a kill between write steps) and device clocks
//! off by up to an hour. At the end the network heals and everything settles, then:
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
//! - **I12, no half stroke:** every document on every replica passes the full check (every
//!   stroke decodes and has its author), also after a last restart of every device.
//!
//! I14 (blobs match their hash) is in `blob_properties.rs`: blobs do not travel through sync
//! yet, so it holds at the level of the blob store and a simulated transfer.
//!
//! One case takes tens to hundreds of milliseconds, so the properties run a fixed number of
//! cases through `TestRunner` (CLAUDE.md, "Property tests"); `PROPTEST_CASES` above the default
//! raises it.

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
use sim::Sim;

const CASES: u32 = 32;

fn cases() -> u32 {
    std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .map_or(CASES, |n| n.max(CASES))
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
}

#[derive(Clone, Debug)]
enum Op {
    Course(u8),
    Section { d: u8, course: u8 },
    Add { d: u8, page: u8, n: u8 },
    AddPage { d: u8, section: u8 },
    Erase { d: u8, page: u8, pick: u8 },
    Transform { d: u8, page: u8, pick: u8 },
    Restyle { d: u8, page: u8, pick: u8 },
    Rename { d: u8, course: u8, title: u8 },
    TrashPage { d: u8, page: u8 },
    Restore { d: u8 },
    Undo(u8),
    Redo(u8),
    Prefs { d: u8, theme: u8 },
    Offline(u8),
    Online(u8),
    Pump(u16),
    Wait(u8),
    RestartDevice(u8),
    RestartHub,
    Crash(u8),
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
    ]
}

#[derive(Clone, Debug)]
struct Case {
    seed: u64,
    skews: Vec<i64>,
    faults: (u8, u8, u8),
    ops: Vec<Op>,
}

fn case() -> impl Strategy<Value = Case> {
    (
        any::<u64>(),
        proptest::collection::vec(-3_600_000i64..=3_600_000, 2..=5),
        (0u8..30, 0u8..30, 0u8..200),
        proptest::collection::vec(op(), 1..60),
    )
        .prop_map(|(seed, skews, faults, ops)| Case {
            seed,
            skews,
            faults,
            ops,
        })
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
            }
        }
        Op::Add { d, page, n } => {
            let Some(page) = pick(&model.pages, page) else {
                return;
            };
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
            let dv = &mut sim.devices[dev(d)];
            let page = DocId(dv.id());
            let records = vec![dv.stroke()];
            if dv
                .add(page, Some(NewPage { course, section }), records.clone())
                .is_ok()
            {
                model.pages.push(page);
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
        if model.removed.contains(id) {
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
    let mut sim = Sim::new(
        c.seed,
        &c.skews,
        faults(c.faults),
        small_options(),
        small_hub(),
    );
    for d in 0..sim.devices.len() {
        sim.connect(d);
    }
    let mut model = Model::default();
    for op in &c.ops {
        run(&mut sim, &mut model, op);
    }
    sim.settle();
    check(&mut sim, &model)
}

#[test]
fn devices_converge_without_losing_ink() {
    let mut runner = TestRunner::new(Config {
        cases: cases(),
        failure_persistence: None,
        // A case is slow; a shorter shrink still finds a small one.
        max_shrink_iters: 512,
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
    // The backup.
    let backup = paigares_core::MemoryBacking::new();
    copy(&sim.hub_backing, &backup, &mut sim.store.inner);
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
    sim.hub_backing = backup;
    sim.restart_hub();
    sim.settle();
    check(&mut sim, &model).unwrap();
    let ink = hub_ink(&mut sim);
    assert_eq!(ink.values().map(BTreeMap::len).sum::<usize>(), 6);
}

/// Copies every document of a hub into another backing, as a backup does.
fn copy(
    from: &paigares_core::MemoryBacking,
    to: &paigares_core::MemoryBacking,
    hub: &mut paigares_core::HubCore,
) {
    use paigares_core::{Backing, Write};
    let mut from = from.clone();
    let mut to = to.clone();
    let mut writes = Vec::new();
    for meta in from.catalogue().unwrap() {
        writes.push(Write::Create {
            doc: meta.id,
            kind: meta.kind,
            parent: meta.parent,
            at: 0,
        });
        writes.push(Write::Append {
            doc: meta.id,
            data: hub.snapshot(meta.id).unwrap(),
            peer: 0,
            at: 0,
        });
        writes.push(Write::HubSeq {
            doc: meta.id,
            seq: meta.hub_seq,
        });
    }
    to.apply(writes).unwrap();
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
        paigares_sync::ClientConfig {
            app: "0.3.9".into(),
            platform: "linux".into(),
            main_peer: 1,
            routing: paigares_model::ReadingRoute::Auto,
            caps_digest: 0,
        },
        0,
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
        ops: vec![
            Op::Course(34),
            Op::Undo(79),
            Op::Pump(167),
            Op::RestartDevice(190),
        ],
    };
    run_case(&c).unwrap();
}
