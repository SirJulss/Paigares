//! A simulated network for the sync properties: messages between numbered nodes, delivered
//! after a random delay, with drops, duplicates, reordering (through the delay), partitions and
//! connection resets. Deterministic for a seed, with its own clock.
//!
//! It knows nothing of Paigares: the multi-device harness in `tests/sync/` sends encoded sync
//! frames through it between cores and a hub.

use std::collections::{BTreeMap, BTreeSet};

use crate::Rng;

/// A node of the network.
pub type Node = usize;

/// How unreliable the network is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Faults {
    /// Probability that a message is lost.
    pub drop: f64,
    /// Probability that a message arrives twice.
    pub duplicate: f64,
    /// Shortest delay in ms.
    pub min_delay_ms: u64,
    /// Longest delay in ms; a range wider than the gap between two messages reorders them.
    pub max_delay_ms: u64,
}

impl Faults {
    /// A network that delivers everything once, in order, after 1 ms.
    pub const PERFECT: Faults = Faults {
        drop: 0.0,
        duplicate: 0.0,
        min_delay_ms: 1,
        max_delay_ms: 1,
    };
}

/// What happened on the network.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Messages sent.
    pub sent: u64,
    /// Lost by the fault model, a partition or a reset.
    pub dropped: u64,
    /// Delivered twice.
    pub duplicated: u64,
    /// Delivered.
    pub delivered: u64,
}

#[derive(Debug)]
struct Packet<M> {
    at: u64,
    order: u64,
    from: Node,
    to: Node,
    epoch: u64,
    msg: M,
}

/// The network.
#[derive(Debug)]
pub struct SimNet<M> {
    rng: Rng,
    now: u64,
    faults: Faults,
    queue: Vec<Packet<M>>,
    order: u64,
    epochs: BTreeMap<(Node, Node), u64>,
    cut: BTreeSet<Node>,
    stats: Stats,
    /// Extra delay in ms of everything sent to a node: a slow device.
    slow: BTreeMap<Node, u64>,
}

fn pair(a: Node, b: Node) -> (Node, Node) {
    (a.min(b), a.max(b))
}

impl<M: Clone> SimNet<M> {
    /// A network with its clock at `now`.
    pub fn new(seed: u64, now: u64, faults: Faults) -> SimNet<M> {
        SimNet {
            rng: Rng::new(seed),
            now,
            faults,
            queue: Vec::new(),
            order: 0,
            epochs: BTreeMap::new(),
            cut: BTreeSet::new(),
            stats: Stats::default(),
            slow: BTreeMap::new(),
        }
    }

    /// The network's clock in ms.
    pub fn now(&self) -> u64 {
        self.now
    }

    /// Moves the clock forward.
    pub fn advance(&mut self, ms: u64) {
        self.now += ms;
    }

    /// Changes the fault model, for example to heal the network at the end of a test.
    pub fn set_faults(&mut self, faults: Faults) {
        self.faults = faults;
    }

    /// What happened so far.
    pub fn stats(&self) -> Stats {
        self.stats
    }

    fn chance(&mut self, p: f64) -> bool {
        p > 0.0 && self.rng.unit() < p
    }

    fn delay(&mut self) -> u64 {
        let (lo, hi) = (
            self.faults.min_delay_ms,
            self.faults.max_delay_ms.max(self.faults.min_delay_ms),
        );
        lo + self.rng.next_u64() % (hi - lo + 1)
    }

    /// Sends `msg` from `from` to `to`.
    pub fn send(&mut self, from: Node, to: Node, msg: M) {
        self.stats.sent += 1;
        if self.cut.contains(&from) || self.cut.contains(&to) || self.chance(self.faults.drop) {
            self.stats.dropped += 1;
            return;
        }
        let epoch = self.epochs.get(&pair(from, to)).copied().unwrap_or(0);
        let copies = if self.chance(self.faults.duplicate) {
            self.stats.duplicated += 1;
            2
        } else {
            1
        };
        let slow = self.slow.get(&to).copied().unwrap_or(0);
        for _ in 0..copies {
            let at = self.now + self.delay() + slow;
            self.order += 1;
            self.queue.push(Packet {
                at,
                order: self.order,
                from,
                to,
                epoch,
                msg: msg.clone(),
            });
        }
    }

    /// The connection between `a` and `b` ends: what is on its way is lost.
    pub fn reset(&mut self, a: Node, b: Node) {
        *self.epochs.entry(pair(a, b)).or_insert(0) += 1;
    }

    /// Cuts `node` off: nothing reaches it or leaves it until [`SimNet::heal`].
    pub fn partition(&mut self, node: Node) {
        self.cut.insert(node);
    }

    /// Connects `node` again.
    pub fn heal(&mut self, node: Node) {
        self.cut.remove(&node);
    }

    /// Whether `node` is cut off.
    pub fn is_cut(&self, node: Node) -> bool {
        self.cut.contains(&node)
    }

    /// Makes everything sent to `node` take `extra_ms` longer: a slow device.
    pub fn slow(&mut self, node: Node, extra_ms: u64) {
        self.slow.insert(node, extra_ms);
    }

    /// The size of what is on its way from `from` to `to` and will arrive, by `len`: the
    /// backlog of a connection.
    pub fn queued(&self, from: Node, to: Node, len: impl Fn(&M) -> usize) -> usize {
        let epoch = self.epochs.get(&pair(from, to)).copied().unwrap_or(0);
        if self.cut.contains(&from) || self.cut.contains(&to) {
            return 0;
        }
        self.queue
            .iter()
            .filter(|p| p.from == from && p.to == to && p.epoch == epoch)
            .map(|p| len(&p.msg))
            .sum()
    }

    /// Nothing is on its way.
    pub fn idle(&self) -> bool {
        self.queue.is_empty()
    }

    /// The next message that arrives, moving the clock to its arrival.
    pub fn deliver(&mut self) -> Option<(Node, Node, M)> {
        loop {
            let at = self
                .queue
                .iter()
                .enumerate()
                .min_by_key(|(_, p)| (p.at, p.order))
                .map(|(i, _)| i)?;
            let p = self.queue.swap_remove(at);
            self.now = self.now.max(p.at);
            let epoch = self.epochs.get(&pair(p.from, p.to)).copied().unwrap_or(0);
            if p.epoch != epoch || self.cut.contains(&p.from) || self.cut.contains(&p.to) {
                self.stats.dropped += 1;
                continue;
            }
            self.stats.delivered += 1;
            return Some((p.from, p.to, p.msg));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_perfect_network_delivers_in_order() {
        let mut net = SimNet::new(1, 0, Faults::PERFECT);
        for i in 0..10 {
            net.send(0, 1, i);
        }
        let got: Vec<i32> = std::iter::from_fn(|| net.deliver().map(|(_, _, m)| m)).collect();
        assert_eq!(got, (0..10).collect::<Vec<_>>());
        assert_eq!(net.stats().delivered, 10);
    }

    #[test]
    fn faults_drop_duplicate_and_reorder() {
        let faults = Faults {
            drop: 0.2,
            duplicate: 0.2,
            min_delay_ms: 1,
            max_delay_ms: 50,
        };
        let mut net = SimNet::new(7, 0, faults);
        for i in 0..1000 {
            net.send(0, 1, i);
        }
        let got: Vec<i32> = std::iter::from_fn(|| net.deliver().map(|(_, _, m)| m)).collect();
        let s = net.stats();
        assert!(s.dropped > 100 && s.duplicated > 100, "{s:?}");
        assert_eq!(got.len() as u64, s.delivered);
        assert!(
            got.windows(2).any(|w| w[0] > w[1]),
            "some messages overtake others"
        );
    }

    #[test]
    fn partitions_and_resets_lose_what_is_on_its_way() {
        let mut net = SimNet::new(1, 0, Faults::PERFECT);
        net.send(0, 1, 1);
        net.reset(1, 0);
        net.send(0, 1, 2);
        net.send(0, 2, 3);
        net.partition(2);
        net.send(2, 0, 4);
        let got: Vec<i32> = std::iter::from_fn(|| net.deliver().map(|(_, _, m)| m)).collect();
        assert_eq!(got, vec![2]);
        net.heal(2);
        net.send(2, 0, 5);
        assert_eq!(net.deliver().map(|(_, _, m)| m), Some(5));
        assert!(net.idle());
    }
}
