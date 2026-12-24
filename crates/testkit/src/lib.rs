//! # paigares-testkit
//!
//! Shared test support, used only as a dev-dependency (plan "Tests und CI"):
//! - [`Rng`]: a small deterministic PRNG, so fixtures and property tests replay from a seed;
//! - [`synth`]: synthetic handwriting as valid format v1 strokes (later: Hershey glyphs, ported
//!   from 0.3 `tools/synth.mjs`);
//! - [`net`]: a simulated network (drop, duplicate, reorder, partition, reset, and lanes that
//!   keep the order of a connection) for the multi-device simulator; the simulator itself drives cores and a hub and lives with the sync
//!   properties in `tests/sim/` and `tests/sync_properties.rs`, because this library stays on
//!   `ink` and `model`;
//! - [`fake_llama`]: a stand-in for llama-server (also the binary `fake-llama-server`), so the
//!   reader's client and supervisor are tested without a model;
//! - later: fixture courses for `paigares serve --demo` and the golden harness for exports and
//!   the handwriting set.

pub mod fake_llama;
pub mod net;
pub mod synth;

/// SplitMix64: tiny, fast and good enough for test data. Not for anything secret.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    /// A generator from a seed; the same seed gives the same sequence on every platform.
    pub const fn new(seed: u64) -> Rng {
        Rng(seed)
    }

    /// The next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform in [lo, hi).
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    /// Ten random bytes, as UUIDv7 ids need.
    pub fn id_bytes(&mut self) -> [u8; 10] {
        let a = self.next_u64().to_le_bytes();
        let b = self.next_u64().to_le_bytes();
        [a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], b[0], b[1]]
    }
}

/// The number of cases of a property that runs a fixed count through `TestRunner` because one
/// case is slow (CLAUDE.md, "Property tests"): `default`, or what the variable `var` asks for
/// in a longer run. The value is taken as it is, with no upper limit.
pub fn fixed_cases(var: &str, default: u32) -> u32 {
    cases_from(std::env::var(var).ok().as_deref(), default)
}

/// [`fixed_cases`] for a variable set to `set` (`None`: not set). A value that is no number,
/// or 0, counts as not set, so a typo never turns a property off.
pub fn cases_from(set: Option<&str>, default: u32) -> u32 {
    set.and_then(|v| v.trim().parse::<u32>().ok())
        .filter(|n| *n > 0)
        .unwrap_or(default)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        // Reference value of SplitMix64 for seed 0.
        assert_eq!(Rng::new(0).next_u64(), 0xe220_a839_7b1d_cdaf);
        let u = Rng::new(7).unit();
        assert!((0.0..1.0).contains(&u));
    }
}
