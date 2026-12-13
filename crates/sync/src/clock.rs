//! Clock offset between a client and the home server. Merging never uses the wall clock (Loro
//! orders by Lamport clock); the offset only corrects stroke start times, photo times and lecture
//! windows.

/// Estimates the server clock offset as the median of the last five `Ping`/`Pong` samples with a
/// round trip under 500 ms: offset = t_server - (t_sent + t_received) / 2.
#[derive(Clone, Debug, Default)]
pub struct ClockOffset {
    samples: [i64; ClockOffset::SAMPLES],
    len: usize,
    next: usize,
}

impl ClockOffset {
    /// Samples kept for the median.
    pub const SAMPLES: usize = 5;
    /// Samples with a longer round trip are dropped.
    pub const MAX_RTT_MS: u64 = 500;
    /// An offset beyond two minutes raises a diagnostics warning.
    pub const WARN_MS: i64 = 120_000;

    /// No samples yet.
    pub const fn new() -> ClockOffset {
        ClockOffset {
            samples: [0; ClockOffset::SAMPLES],
            len: 0,
            next: 0,
        }
    }

    /// Adds a sample from a `Ping` sent at `sent_ms` (client clock), answered with `server_ms`,
    /// and received at `received_ms` (client clock). Returns whether the sample was kept.
    pub fn observe(&mut self, sent_ms: u64, server_ms: u64, received_ms: u64) -> bool {
        let Some(rtt) = received_ms.checked_sub(sent_ms) else {
            return false;
        };
        if rtt >= Self::MAX_RTT_MS {
            return false;
        }
        let midpoint = i128::from(sent_ms) + i128::from(rtt) / 2;
        let offset = i128::from(server_ms) - midpoint;
        let Ok(offset) = i64::try_from(offset) else {
            return false;
        };
        self.samples[self.next] = offset;
        self.next = (self.next + 1) % Self::SAMPLES;
        self.len = (self.len + 1).min(Self::SAMPLES);
        true
    }

    /// The median offset in ms (server minus client), once there is a sample.
    pub fn offset_ms(&self) -> Option<i64> {
        if self.len == 0 {
            return None;
        }
        let mut kept = self.samples;
        let kept = &mut kept[..self.len];
        kept.sort_unstable();
        let mid = self.len / 2;
        Some(if self.len % 2 == 1 {
            kept[mid]
        } else {
            // Mean of the two middle samples, rounded towards negative infinity.
            (kept[mid - 1] + kept[mid]).div_euclid(2)
        })
    }

    /// Whether the clocks differ by more than two minutes.
    pub fn needs_warning(&self) -> bool {
        self.offset_ms().is_some_and(|o| o.abs() > Self::WARN_MS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_of_recent_samples() {
        let mut clock = ClockOffset::new();
        assert_eq!(clock.offset_ms(), None);
        // Server 1000 ms ahead, 100 ms round trip.
        assert!(clock.observe(10_000, 11_050, 10_100));
        assert_eq!(clock.offset_ms(), Some(1_000));
        // An outlier does not move the median of three.
        assert!(clock.observe(20_000, 25_000, 20_010));
        assert!(clock.observe(30_000, 31_010, 30_020));
        assert_eq!(clock.offset_ms(), Some(1_000));
    }

    #[test]
    fn drops_slow_and_impossible_samples() {
        let mut clock = ClockOffset::new();
        assert!(!clock.observe(0, 5_000, 600));
        assert!(!clock.observe(1_000, 5_000, 900));
        assert_eq!(clock.offset_ms(), None);
    }

    #[test]
    fn keeps_only_the_last_five() {
        let mut clock = ClockOffset::new();
        for i in 0..5 {
            clock.observe(i * 1_000, i * 1_000 + 300_000, i * 1_000);
        }
        assert!(clock.needs_warning());
        for i in 5..10 {
            clock.observe(i * 1_000, i * 1_000 - 20, i * 1_000);
        }
        assert_eq!(clock.offset_ms(), Some(-20));
        assert!(!clock.needs_warning());
    }
}
