//! The versions the home server notes for its documents (issue 112): a device that connects
//! joins every document it holds, and the hub answers each without loading it.

mod support;

use std::collections::BTreeMap;
use std::sync::Arc;

use paigares_core::{BackingError, HubCore, HubOptions, ManualEnv, MemoryBacking};
use paigares_model::ops::*;
use paigares_model::{DeviceId, DocId};
use paigares_sync::{Author, HubStore, Imported, Replicas, Source, VersionVector};
use support::World;

fn open(backing: &MemoryBacking) -> HubCore {
    let env = Arc::new(ManualEnv::new(1, support::START_MS));
    HubCore::open(Box::new(backing.clone()), env, HubOptions::default()).unwrap()
}

/// Sends the hub what the device has and it lacks, as a sync connection does.
fn send(w: &World, hub: &mut HubCore) -> Vec<Imported> {
    let account = w.core.account();
    let author = Author {
        user: account.user,
        device: DeviceId(w.id()),
    };
    let mut replicas = w.core.replicas();
    let mut held = replicas.held();
    // A page is taken after its course.
    held.sort_by_key(|doc| w.library().courses.iter().all(|c| c.id != *doc));
    held.into_iter()
        .filter_map(|doc| {
            let since = hub.version(doc).unwrap_or_default();
            if replicas.version(doc).as_ref() == Some(&since) {
                return None;
            }
            let bytes = replicas.export(doc, &since).unwrap();
            Some(hub.import(doc, &bytes, &author))
        })
        .collect()
}

fn versions(source: &mut dyn Source, held: Vec<DocId>) -> BTreeMap<DocId, VersionVector> {
    held.into_iter()
        .map(|doc| (doc, source.version(doc).expect("a held document")))
        .collect()
}

#[test]
fn a_device_that_connects_is_answered_without_loading_a_document() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    w.write(s, c.page);
    for _ in 0..8 {
        let new = Some(NewPage {
            course: c.course,
            section: c.section,
        });
        w.add_to(s, DocId(w.id()), new, vec![w.stroke(100.0, 200.0)])
            .unwrap();
    }
    let backing = MemoryBacking::new();
    let mut hub = open(&backing);
    let sent = send(&w, &mut hub);
    assert!(sent.len() >= 10, "{sent:?}");
    assert!(
        sent.iter()
            .all(|i| *i == Imported::Applied { changed: true }),
        "{sent:?}"
    );
    let ours = {
        let mut r = w.core.replicas();
        let held = r.held();
        versions(&mut r, held)
    };
    drop(hub);

    // The server starts again; the device connects.
    let mut hub = open(&backing);
    let loads = backing.loads();
    let held = hub.held();
    assert_eq!(versions(&mut hub, held), ours);
    assert_eq!(backing.loads(), loads, "no document was read");

    // One page gets a stroke: only that page is read, and its version follows.
    w.write(s, c.page);
    assert_eq!(send(&w, &mut hub), [Imported::Applied { changed: true }]);
    assert!(backing.loads() <= loads + 1);
    let now = w.core.replicas().version(c.page);
    assert_ne!(now.as_ref(), ours.get(&c.page));
    assert_eq!(hub.version(c.page), now);
    assert_eq!(open(&backing).version(c.page), now);

    // A save that fails is no new version, now and after a restart.
    w.write(s, c.page);
    backing.fail_apply(1, BackingError::Full("no space".into()));
    assert!(matches!(send(&w, &mut hub)[..], [Imported::Failed(_)]));
    assert_eq!(hub.version(c.page), now);
    assert_eq!(send(&w, &mut hub), [Imported::Applied { changed: true }]);
    let last = w.core.replicas().version(c.page);
    assert_eq!(hub.version(c.page), last);

    // The storage as an earlier build left it: worked out from the documents.
    let ours = {
        let mut r = w.core.replicas();
        let held = r.held();
        versions(&mut r, held)
    };
    backing.forget_versions();
    let mut hub = open(&backing);
    let held = hub.held();
    assert_eq!(versions(&mut hub, held), ours);

    // Too few of them for a group of their own: the next change notes them along the way.
    w.write(s, c.page);
    assert_eq!(send(&w, &mut hub), [Imported::Applied { changed: true }]);
    let mut hub = open(&backing);
    let loads = backing.loads();
    let held = hub.held();
    versions(&mut hub, held);
    assert_eq!(backing.loads(), loads, "no document is read again");
}
