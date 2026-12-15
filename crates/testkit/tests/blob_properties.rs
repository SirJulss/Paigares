//! I14: a blob's bytes match its hash on every device (plan "Tests und CI", invariants).
//!
//! Blobs do not travel through sync in Test 2 (photos and PDFs are local), so this property
//! holds at the level of the blob store: blobs go from one device's store to others through a
//! transfer that truncates, flips bytes, breaks off with an error or delivers twice, and the
//! receiver stores what came with the hash it expects, trying again until it has the blob.
//! Whatever happens, a blob file in any store has exactly the bytes of its hash, a failed
//! transfer leaves nothing behind, and every blob arrives in the end.

use std::collections::BTreeMap;
use std::io::{self, Read};

use paigares_model::Hash;
use paigares_store::{BlobState, BlobStore, FsBlobStore};
use paigares_testkit::Rng;
use proptest::prelude::*;
use proptest::test_runner::{Config, TestCaseError, TestRunner};

/// A case writes files and syncs them, so the count is fixed (CLAUDE.md, "Property tests");
/// longer runs set `BLOB_CASES`.
const CASES: u32 = 64;

fn cases() -> u32 {
    std::env::var("BLOB_CASES")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(CASES)
}

/// What the network does to one transfer.
#[derive(Clone, Copy, Debug)]
enum Fault {
    None,
    /// Ends early, without an error.
    Truncate(usize),
    /// One byte changed.
    Flip(usize, u8),
    /// The connection breaks after some bytes.
    Break(usize),
    /// An extra byte at the end.
    Extend(u8),
}

fn fault() -> impl Strategy<Value = Fault> {
    prop_oneof![
        3 => Just(Fault::None),
        1 => any::<usize>().prop_map(Fault::Truncate),
        2 => (any::<usize>(), 1u8..=255).prop_map(|(i, x)| Fault::Flip(i, x)),
        1 => any::<usize>().prop_map(Fault::Break),
        1 => any::<u8>().prop_map(Fault::Extend),
    ]
}

/// A reader over the bytes as the faulty network delivers them, in small random chunks.
struct Wire {
    bytes: Vec<u8>,
    at: usize,
    break_at: Option<usize>,
    rng: Rng,
}

impl Wire {
    fn new(src: &[u8], fault: Fault, seed: u64) -> Wire {
        let mut bytes = src.to_vec();
        let mut break_at = None;
        match fault {
            Fault::None => {}
            Fault::Truncate(n) => bytes.truncate(n % (bytes.len().max(1))),
            Fault::Flip(i, x) if !bytes.is_empty() => {
                let i = i % bytes.len();
                bytes[i] ^= x;
            }
            Fault::Flip(..) => bytes.push(1),
            Fault::Break(n) => break_at = Some(n % (bytes.len() + 1)),
            Fault::Extend(x) => bytes.push(x),
        }
        Wire {
            bytes,
            at: 0,
            break_at,
            rng: Rng::new(seed),
        }
    }
}

impl Read for Wire {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.break_at.is_some_and(|b| self.at >= b) {
            return Err(io::Error::new(io::ErrorKind::ConnectionReset, "broken"));
        }
        let end = self
            .break_at
            .unwrap_or(self.bytes.len())
            .min(self.bytes.len());
        let chunk = 1 + (self.rng.next_u64() % 9000) as usize;
        let n = chunk.min(buf.len()).min(end - self.at);
        buf[..n].copy_from_slice(&self.bytes[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

#[derive(Clone, Debug)]
struct Case {
    seed: u64,
    devices: usize,
    /// Sizes of the blobs the first device has.
    sizes: Vec<usize>,
    /// Per transfer attempt: (blob, to device, fault, deliver twice).
    transfers: Vec<(u8, u8, Fault, bool)>,
}

fn case() -> impl Strategy<Value = Case> {
    (
        any::<u64>(),
        2usize..=4,
        proptest::collection::vec(0usize..200_000, 1..6),
        proptest::collection::vec((any::<u8>(), any::<u8>(), fault(), any::<bool>()), 0..40),
    )
        .prop_map(|(seed, devices, sizes, transfers)| Case {
            seed,
            devices,
            sizes,
            transfers,
        })
}

fn check_store(root: &std::path::Path, store: &FsBlobStore) -> Result<usize, String> {
    let mut n = 0;
    for dir in std::fs::read_dir(root).map_err(|e| e.to_string())? {
        let dir = dir.map_err(|e| e.to_string())?.path();
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        if name == ".tmp" {
            let left = std::fs::read_dir(&dir).map_err(|e| e.to_string())?.count();
            if left != 0 {
                return Err(format!("{left} temporary files left behind"));
            }
            continue;
        }
        for file in std::fs::read_dir(&dir).map_err(|e| e.to_string())? {
            let path = file.map_err(|e| e.to_string())?.path();
            let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
            let hash = Hash::of(&bytes);
            if store.path(&hash) != path {
                return Err(format!("{} holds bytes of {hash}", path.display()));
            }
            n += 1;
        }
    }
    Ok(n)
}

fn run_case(c: &Case) -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let stores: Vec<(std::path::PathBuf, FsBlobStore)> = (0..c.devices)
        .map(|i| {
            let root = dir.path().join(format!("device-{i}"));
            let s = FsBlobStore::open(&root).expect("a blob store");
            (root, s)
        })
        .collect();
    let mut rng = Rng::new(c.seed);
    let mut blobs: BTreeMap<Hash, Vec<u8>> = BTreeMap::new();
    for &size in &c.sizes {
        let bytes: Vec<u8> = (0..size).map(|_| rng.next_u64() as u8).collect();
        let meta = stores[0]
            .1
            .put(None, &mut bytes.as_slice())
            .map_err(|e| e.to_string())?;
        if meta.hash != Hash::of(&bytes) || meta.size != bytes.len() as u64 {
            return Err("the store named a blob wrongly".into());
        }
        blobs.insert(meta.hash, bytes);
    }
    let hashes: Vec<Hash> = blobs.keys().copied().collect();
    let send = |to: usize, hash: Hash, fault: Fault, seed: u64| {
        let mut wire = Wire::new(&blobs[&hash], fault, seed);
        stores[to].1.put(Some(hash), &mut wire)
    };
    for (i, &(b, to, fault, twice)) in c.transfers.iter().enumerate() {
        let hash = hashes[usize::from(b) % hashes.len()];
        let to = 1 + usize::from(to) % (c.devices - 1);
        let had = stores[to].1.state(&hash) == BlobState::Present;
        for _ in 0..if twice { 2 } else { 1 } {
            let r = send(to, hash, fault, c.seed ^ i as u64);
            let clean = matches!(fault, Fault::None);
            match (&r, clean) {
                (Ok(meta), _) if meta.hash != hash => {
                    return Err(format!("stored {} for {hash}", meta.hash));
                }
                (Err(e), true) => return Err(format!("a clean transfer failed: {e}")),
                _ => {}
            }
            if r.is_err() && !had && stores[to].1.state(&hash) == BlobState::Present {
                return Err("a failed transfer left the blob behind".into());
            }
        }
    }
    // Retry until every device has every blob, as the sync of blob references would.
    for (to, (_, store)) in stores.iter().enumerate().skip(1) {
        for &hash in &hashes {
            if store.state(&hash) != BlobState::Present {
                send(to, hash, Fault::None, 0).map_err(|e| e.to_string())?;
            }
        }
    }
    for (root, store) in &stores {
        let n = check_store(root, store)?;
        if n != blobs.len() {
            return Err(format!("{} blobs on a device, {} expected", n, blobs.len()));
        }
        for (hash, bytes) in &blobs {
            let mut back = Vec::new();
            store
                .open(hash)
                .map_err(|e| e.to_string())?
                .ok_or("a blob is missing")?
                .read_to_end(&mut back)
                .map_err(|e| e.to_string())?;
            if &back != bytes {
                return Err(format!("the bytes of {hash} differ"));
            }
        }
    }
    Ok(())
}

#[test]
fn blobs_match_their_hash_on_every_device() {
    let mut runner = TestRunner::new(Config {
        cases: cases(),
        failure_persistence: None,
        max_shrink_time: 60_000,
        ..Config::default()
    });
    let result = runner.run(&case(), |c| run_case(&c).map_err(TestCaseError::fail));
    if let Err(e) = result {
        panic!("{e}");
    }
}
