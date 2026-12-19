//! What the core takes from its surroundings: the clock and randomness. Both are passed in, so
//! the core runs the same on every platform (wasm32 has neither in `std`) and tests replay.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

/// The clock and the randomness of a core.
pub trait Env: Send + Sync + 'static {
    /// Now, in ms since the Unix epoch.
    fn now_ms(&self) -> u64;
    /// Fills `out` with random bytes (session ids, Loro peers, the ids of a new installation).
    fn random(&self, out: &mut [u8]);
    /// Fills `out` with bytes for a secret (device tokens, pairing codes) and answers whether
    /// they are fit for one; a caller refuses to make the secret on `false`. [`SystemEnv`]
    /// answers `false` instead of falling back to anything weaker than the operating system's
    /// randomness. The default is [`Env::random`], for the seeded environments of tests.
    fn secret(&self, out: &mut [u8]) -> bool {
        self.random(out);
        true
    }
}

/// The system clock and the operating system's randomness.
#[cfg(feature = "native")]
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemEnv;

#[cfg(feature = "native")]
impl Env for SystemEnv {
    fn now_ms(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64)
    }

    fn random(&self, out: &mut [u8]) {
        if getrandom::fill(out).is_err() {
            // No OS randomness (never seen on our platforms): fall back to the clock, so ids
            // still differ between calls.
            let mut x = self.now_ms() ^ 0x9e37_79b9_7f4a_7c15;
            for b in out {
                x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                *b = (x >> 56) as u8;
            }
        }
    }

    fn secret(&self, out: &mut [u8]) -> bool {
        getrandom::fill(out).is_ok()
    }
}

/// A clock that only moves when told and seeded randomness: for tests and tools that must
/// replay exactly.
#[derive(Debug)]
pub struct ManualEnv {
    now: AtomicU64,
    rng: Mutex<u64>,
}

impl ManualEnv {
    /// An environment at `now_ms` whose randomness follows from `seed`.
    pub fn new(seed: u64, now_ms: u64) -> ManualEnv {
        ManualEnv {
            now: AtomicU64::new(now_ms),
            rng: Mutex::new(seed),
        }
    }

    /// Moves the clock forward.
    pub fn advance(&self, ms: u64) {
        self.now.fetch_add(ms, Ordering::Relaxed);
    }
}

impl Env for ManualEnv {
    fn now_ms(&self) -> u64 {
        self.now.load(Ordering::Relaxed)
    }

    fn random(&self, out: &mut [u8]) {
        let mut state = self.rng.lock().unwrap_or_else(|e| e.into_inner());
        for chunk in out.chunks_mut(8) {
            // SplitMix64.
            *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = *state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^= z >> 31;
            chunk.copy_from_slice(&z.to_le_bytes()[..chunk.len()]);
        }
    }
}
