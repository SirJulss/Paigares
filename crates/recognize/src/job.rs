//! Job priorities and the scheduler's fixed numbers (architecture §8, task-scheduling skill).

use paigares_model::RegionKind;

/// Parallel jobs on a CPU: one, across all models.
pub const CPU_SLOTS: u16 = 1;

/// Retries before a region is marked "Nicht lesbar".
pub const MAX_RETRIES: u8 = 2;

/// No job starts while the pen is down and for this long after it lifts.
pub const PEN_SETTLE_MS: u64 = 300;

/// A region is read after this much quiet (or when a new line starts); UX-DELAY tunes it
/// between 1.0 and 2.5 s.
pub const QUIET_BEFORE_READING_MS: u64 = 1_500;

/// Waiting this long raises a job by one level.
const AGING_STEP_MS: u64 = 10 * 60 * 1_000;

/// Priority of a reading job; lower comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JobPriority {
    /// P0: a page someone is looking at.
    Visible = 0,
    /// P1: a page edited in the last 10 minutes.
    Recent = 1,
    /// P2: imports and gaps left by devices that read themselves (after `grace_s`).
    Gap = 2,
    /// P3: re-reads after a model upgrade, only when idle.
    Reread = 3,
}

impl JobPriority {
    /// The priority after waiting `waited_ms`: one level higher per 10 minutes, at most P0.
    pub const fn aged(self, waited_ms: u64) -> JobPriority {
        let steps = waited_ms / AGING_STEP_MS;
        let level = (self as u64).saturating_sub(steps);
        match level {
            0 => JobPriority::Visible,
            1 => JobPriority::Recent,
            2 => JobPriority::Gap,
            _ => JobPriority::Reread,
        }
    }
}

/// Most tokens a model may produce for a region of this kind.
pub const fn token_cap(kind: RegionKind) -> u32 {
    match kind {
        RegionKind::Line => 96,
        RegionKind::Math => 128,
        RegionKind::Label => 24,
        RegionKind::Code => 256,
    }
}

/// Timeout for a region of this kind, in ms, before measurements replace it with
/// max(this, 3 × measured p99).
pub const fn timeout_ms(kind: RegionKind) -> u64 {
    match kind {
        RegionKind::Line | RegionKind::Math => 20_000,
        RegionKind::Label => 10_000,
        RegionKind::Code => 30_000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aging_raises_one_level_per_ten_minutes() {
        let minute = 60_000;
        assert_eq!(JobPriority::Reread.aged(0), JobPriority::Reread);
        assert_eq!(JobPriority::Reread.aged(9 * minute), JobPriority::Reread);
        assert_eq!(JobPriority::Reread.aged(10 * minute), JobPriority::Gap);
        assert_eq!(JobPriority::Reread.aged(25 * minute), JobPriority::Recent);
        assert_eq!(JobPriority::Gap.aged(u64::MAX), JobPriority::Visible);
        assert!(JobPriority::Visible < JobPriority::Recent);
    }

    #[test]
    fn caps_per_kind() {
        assert_eq!(token_cap(RegionKind::Label), 24);
        assert_eq!(timeout_ms(RegionKind::Code), 30_000);
    }
}
