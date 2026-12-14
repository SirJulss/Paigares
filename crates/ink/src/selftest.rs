//! A digest of the whole ink pipeline over generated strokes. The native build and the wasm32
//! build must produce the same digest for the same seed; the tests of this crate and of
//! `@paigares/ink` compare both against one file of expected values
//! (`crates/ink/tests/golden/pipeline-digests.txt`), and `tools/devicecheck` can run it on a
//! device.
//!
//! Everything here is integer driven: the generator is a fixed xorshift, the strokes are
//! quanta, and the digest is taken over the exact bits of every result.

use alloc::vec::Vec;

use crate::codec::{decode, encode};
use crate::geom::{Affine, Capsule, P2};
use crate::path::PathBuf;
use crate::pipeline::{LiveStroke, ink_bounds, outline_path};
use crate::scene::Scene;
use crate::stroke::{Channels, Colour, HighlighterId, InkId, InputKind, Point, Stroke, Tool};

/// xorshift64*: small, fast, the same everywhere.
struct Rng(u64);

impl Rng {
    fn new(seed: u32) -> Rng {
        Rng(0x9e37_79b9_7f4a_7c15 ^ (u64::from(seed) << 1 | 1))
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// A value in `0..n`.
    fn below(&mut self, n: u32) -> u32 {
        ((self.next() >> 33) % u64::from(n.max(1))) as u32
    }

    /// A value in `lo..=hi`.
    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + self.below((hi - lo + 1) as u32) as i32
    }
}

/// FNV-1a over 64 bits.
struct Digest(u64);

impl Digest {
    fn new() -> Digest {
        Digest(0xcbf2_9ce4_8422_2325)
    }

    fn bytes(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 ^= u64::from(*b);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }

    fn f64(&mut self, v: f64) {
        self.bytes(&v.to_bits().to_le_bytes());
    }

    fn f32s(&mut self, values: &[f32]) {
        for v in values {
            self.u32(v.to_bits());
        }
    }
}

/// A pen-like stroke: a random walk with momentum, pressure that drifts and uneven times.
fn stroke(rng: &mut Rng) -> Stroke {
    let tool = Tool::ALL[rng.below(4) as usize];
    let colour = if tool == Tool::Highlighter {
        Colour::Highlighter(HighlighterId::ALL[rng.below(5) as usize])
    } else {
        Colour::Ink(InkId::ALL[rng.below(8) as usize])
    };
    let width = match tool {
        Tool::Highlighter => rng.range(800, 3000),
        _ => rng.range(60, 600),
    } as u16;
    let channels = Channels {
        pressure: rng.below(4) != 0,
        tilt: rng.below(4) == 0,
        time: rng.below(8) != 0,
    };
    let n = match rng.below(10) {
        0 => 1,
        1 => 2,
        2 => rng.range(3, 6),
        _ => rng.range(7, 160),
    } as usize;
    let mut s = Stroke::new(tool, colour, width);
    s.channels = channels;
    s.input = InputKind::Synthetic;
    s.t0 = 1_765_000_000_000 + u64::from(rng.below(1_000_000));
    let (mut x, mut y) = (rng.range(0, 20_000), rng.range(0, 28_000));
    let (mut vx, mut vy) = (rng.range(-40, 40), rng.range(-40, 40));
    let mut pressure = rng.range(100, 900);
    let mut t = 0u32;
    for i in 0..n {
        if i > 0 {
            // Now and then a sharp turn or a repeated sample.
            match rng.below(16) {
                0 => {
                    vx = -vx;
                    vy = -vy;
                }
                1 => {
                    vx = 0;
                    vy = 0;
                }
                _ => {
                    vx = (vx + rng.range(-12, 12)).clamp(-120, 120);
                    vy = (vy + rng.range(-12, 12)).clamp(-120, 120);
                }
            }
            x += vx;
            y += vy;
            pressure = (pressure + rng.range(-60, 60)).clamp(0, 1023);
            t += rng.below(24);
        }
        s.points.push(Point {
            x,
            y,
            pressure: if channels.pressure {
                pressure as u16
            } else {
                0
            },
            tilt_x: if channels.tilt {
                rng.range(-60, 60) as i8
            } else {
                0
            },
            tilt_y: if channels.tilt {
                rng.range(-60, 60) as i8
            } else {
                0
            },
            t: if channels.time { t } else { 0 },
        });
    }
    s.dur = if channels.time {
        t.div_ceil(2)
    } else {
        rng.below(5000)
    };
    s
}

/// A transform with entries that are exact in `f32`: identity for most strokes, else a move,
/// a scale or a general matrix.
fn transform(rng: &mut Rng) -> Option<Affine> {
    let sixteenth = |rng: &mut Rng, lo: i32, hi: i32| rng.range(lo, hi) as f32 / 16.0;
    let m = match rng.below(8) {
        0 => [
            1.0,
            0.0,
            0.0,
            1.0,
            sixteenth(rng, -4000, 4000),
            sixteenth(rng, -4000, 4000),
        ],
        1 => {
            let s = sixteenth(rng, 4, 64);
            [
                s,
                0.0,
                0.0,
                s,
                sixteenth(rng, -2000, 2000),
                sixteenth(rng, -2000, 2000),
            ]
        }
        2 => [
            sixteenth(rng, 8, 32),
            sixteenth(rng, -8, 8),
            sixteenth(rng, -8, 8),
            sixteenth(rng, 8, 32),
            sixteenth(rng, -2000, 2000),
            sixteenth(rng, -2000, 2000),
        ],
        _ => return None,
    };
    Affine::from_f32(m)
}

fn point(rng: &mut Rng) -> P2 {
    P2::new(
        f64::from(rng.range(-2000, 22_000)) / 16.0,
        f64::from(rng.range(-2000, 26_000)) / 16.0,
    )
}

/// Runs `rounds` rounds of the pipeline on strokes generated from `seed` and returns a digest
/// of every result. One round: 24 strokes are encoded, decoded, outlined (stored and live),
/// put on a page, erased with both erasers and selected with a lasso.
pub fn digest(seed: u32, rounds: u32) -> u64 {
    let mut rng = Rng::new(seed);
    let mut d = Digest::new();
    let mut path = PathBuf::new();
    for _ in 0..rounds {
        let mut scene = Scene::new();
        for handle in 0..24u32 {
            let s = stroke(&mut rng);
            let xf = transform(&mut rng);
            let width = (rng.below(6) == 0).then(|| rng.range(50, 900) as u16);
            let Ok(bytes) = encode(&s) else {
                d.u32(0xdead);
                continue;
            };
            d.bytes(&bytes);
            let Ok(s) = decode(&bytes) else {
                d.u32(0xbeef);
                continue;
            };

            path.clear();
            outline_path(&s, xf, width, &mut path);
            d.f32s(&path.cmds);
            let b = ink_bounds(&s, xf, width);
            for v in [b.x0, b.y0, b.x1, b.y1] {
                d.f64(v);
            }

            // The same samples through the live path, in batches, with a prediction.
            if let Ok(mut live) = LiveStroke::begin(
                s.tool,
                s.colour,
                s.width,
                s.input,
                s.channels.pressure,
                s.channels.tilt,
                s.t0,
            ) {
                let step = 1 + rng.below(6) as usize;
                for batch in s.points.chunks(step) {
                    live.push(batch);
                    path.clear();
                    live.commit(&mut path);
                    live.tip(&batch[batch.len() - 1..], &mut path);
                    d.f32s(&path.cmds);
                }
                if let Ok((_, live_bytes)) = live.finish() {
                    d.bytes(&live_bytes);
                }
            }
            scene.put(handle, s, xf, width);
        }

        let mut next = 1000;
        for _ in 0..6 {
            let eraser = Capsule {
                a: point(&mut rng),
                b: point(&mut rng),
                r: f64::from(rng.range(8, 400)) / 16.0,
            };
            for h in scene.hit(&eraser) {
                d.u32(h);
            }
            for cut in scene.erase(&eraser, next) {
                d.u32(cut.parent);
                for piece in &cut.pieces {
                    d.u32(piece.handle);
                    d.bytes(&piece.bytes);
                    for v in [
                        piece.bounds.x0,
                        piece.bounds.y0,
                        piece.bounds.x1,
                        piece.bounds.y1,
                    ] {
                        d.f64(v);
                    }
                    next = next.max(piece.handle + 1);
                }
            }
        }
        let lasso: Vec<P2> = (0..rng.range(3, 12)).map(|_| point(&mut rng)).collect();
        for h in scene.lasso(&lasso) {
            d.u32(h);
        }
        if let Some(h) = scene.pick(point(&mut rng), 40.0) {
            d.u32(h);
        }
        let all = scene.bounds_of(None);
        for v in [all.x0, all.y0, all.x1, all.y1] {
            d.f64(v);
        }
    }
    d.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_digest_depends_on_the_seed_and_nothing_else() {
        assert_eq!(digest(1, 2), digest(1, 2));
        assert_ne!(digest(1, 2), digest(2, 2));
        assert_ne!(digest(1, 2), digest(1, 3));
    }

    #[test]
    fn generated_strokes_are_valid() {
        let mut rng = Rng::new(7);
        for _ in 0..500 {
            let s = stroke(&mut rng);
            assert!(s.validate().is_ok(), "{:?}", s.validate());
        }
    }
}
