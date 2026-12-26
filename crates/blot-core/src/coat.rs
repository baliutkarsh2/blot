//! Stripes, spots, patches and bellies. They are painted on the round body, so
//! they travel around it when it turns.

use crate::blot::Shot;
use crate::limb::{facing, mix};
use crate::math::*;
use crate::shape::*;

const LINES: usize = 52;

pub struct Coat {
    base: C3,
    patterns: &'static [Pattern],
    face: f32,
    /// Half the body's width at each height.
    wide: [f32; LINES],
    low: f32,
    step: f32,
    time: f32,
    eyes: [V2; 2],
}

fn hash(x: i32, y: i32) -> (f32, f32) {
    let h = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) as u32;
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h & 0xffff) as f32 / 65535.0, (h >> 16) as f32 / 65535.0)
}

/// Distance to the nearest scattered point, that point's own number, and how
/// much further the second nearest is.
fn scatter(x: f32, y: f32, loose: f32) -> (f32, f32, f32) {
    let (gx, gy) = (x.floor(), y.floor());
    let (mut best, mut next, mut id) = (9.0f32, 9.0f32, 0.0);
    for j in -1..=1 {
        for i in -1..=1 {
            let (cx, cy) = (gx as i32 + i, gy as i32 + j);
            let (a, b) = hash(cx, cy);
            let px = cx as f32 + 0.5 + (a - 0.5) * loose + if cy & 1 == 0 { 0.25 } else { -0.25 };
            let py = cy as f32 + 0.5 + (b - 0.5) * loose;
            let d = v(x - px, y - py).len();
            if d < best {
                (next, best, id) = (best, d, a);
            } else {
                next = next.min(d);
            }
        }
    }
    (best, id, next - best)
}

impl Coat {
    pub fn new(s: &Shot, eyes: [V2; 2]) -> Coat {
        let low = -26.0 * s.shape.build.tall;
        let step = -2.0 * low / (LINES - 1) as f32;
        let wide = std::array::from_fn(|i| s.shape.half_width(low + step * i as f32).max(7.0) + 1.0);
        Coat { base: s.shape.coat, patterns: &s.shape.patterns, face: facing(s), wide, low, step, time: s.time, eyes }
    }

    /// The colour at a spot on the resting body, facing you.
    pub fn plain(shape: &'static Shape, q: V2) -> C3 {
        let wide = [24.0; LINES];
        let eyes = [v(-9.6, 5.0), v(9.6, 5.0)];
        Coat { base: shape.coat, patterns: &shape.patterns, face: 0.0, wide, low: -26.0, step: 1.0, time: 0.0, eyes }.at(q)
    }

    pub fn at(&self, q: V2) -> C3 {
        let mut c = self.base;
        if self.patterns.is_empty() {
            return c;
        }
        let y = q.y;
        let n = ((y - self.low) / self.step).clamp(0.0, (LINES - 1) as f32) as usize;
        let a = (q.x / self.wide[n]).clamp(-0.995, 0.995).asin() - self.face;
        let a = wrap_angle(a);
        let soft = |edge: f32, d: f32| 1.0 - smooth(edge - 0.06, edge + 0.06, d);
        for p in self.patterns {
            match *p {
                Pattern::Front(k, w, mid, h) => {
                    let e = v(a / w, (y - mid) / h).len();
                    c = mix(c, k, soft(1.0, e));
                }
                Pattern::Patch(k, size, slant) => {
                    for (i, e) in self.eyes.iter().enumerate() {
                        let side = if i == 0 { -1.0 } else { 1.0 };
                        let d = q - *e - v(side * slant * 2.0, -slant * 1.6);
                        let d = d.rotate(-side * slant * 0.7);
                        c = mix(c, k, soft(1.0, v(d.x / (8.6 * size), d.y / (10.6 * size)).len()));
                    }
                }
                Pattern::Blaze(k, w) => {
                    let w = w * (1.0 + 0.5 * smooth(6.0, 22.0, y) + 0.9 * smooth(4.0, -8.0, y));
                    c = mix(c, k, (1.0 - smooth(w * 0.8, w * 1.15, a.abs())) * smooth(-14.0, -9.0, y));
                }
                Pattern::Cap(k, at, dip) => {
                    let edge = at + dip * a.cos().max(0.0);
                    c = mix(c, k, smooth(edge - 0.7, edge + 0.7, y));
                }
                Pattern::Dip(k, at) => c = mix(c, k, smooth(at + 0.8, at - 0.8, y + (a * 9.0).sin() * 0.7)),
                Pattern::Tiger(k, gap) => {
                    let side = smooth(0.55, 1.25, a.abs());
                    let w = ((y / gap + (a * 2.6).sin() * 0.16 + a.signum() * 0.2).rem_euclid(1.0) - 0.5).abs() * 2.0;
                    let mut m = (1.0 - smooth(side * 0.52 - 0.12, side * 0.52 + 0.08, w)) * smooth(0.0, 0.16, side);
                    // Three short strokes on the forehead.
                    let brow = smooth(14.0, 16.0, y) * smooth(0.62, 0.5, a.abs());
                    let u = ((a * 4.6 + 0.5).rem_euclid(1.0) - 0.5).abs() * 2.0;
                    m = m.max(brow * (1.0 - smooth(0.30, 0.52, u)));
                    c = mix(c, k, m);
                }
                Pattern::Zebra(k, gap) => {
                    let w = ((a.abs() * 9.0 + y * 0.8 + (y * 0.3).sin() * 1.2) / gap).sin();
                    c = mix(c, k, smooth(0.0, 0.34, w));
                }
                Pattern::Bands(k, gap) => {
                    let w = ((y / gap - 0.12 * a.cos()).rem_euclid(1.0) - 0.5).abs() * 2.0;
                    c = mix(c, k, 1.0 - smooth(0.42, 0.56, w));
                }
                Pattern::Dots(k, size, gap) => {
                    let (d, id, _) = scatter(a * 24.0 / gap, y / gap, 0.5);
                    let r = size / gap * (0.7 + 0.5 * id);
                    c = mix(c, k, 1.0 - smooth(r - 0.6 / gap, r + 0.6 / gap, d));
                }
                Pattern::Rosettes(k, inside, gap) => {
                    let (d, id, _) = scatter(a * 24.0 / gap, y / gap, 0.45);
                    let r = 0.30 + 0.08 * id;
                    c = mix(c, inside, 1.0 - smooth(r - 0.06, r, d));
                    let broken = smooth(0.25, 0.5, noise(a * 9.0 + id * 40.0, y * 0.5));
                    c = mix(c, k, (1.0 - smooth(0.05, 0.12, (d - r).abs())) * broken);
                }
                Pattern::Patches(k, share, size) => {
                    let n = noise(a * 24.0 / size + 3.7, y / size + 9.1) * 0.7 + noise(a * 48.0 / size, y * 2.0 / size + 4.0) * 0.3;
                    c = mix(c, k, smooth(1.0 - share - 0.025, 1.0 - share + 0.025, n));
                }
                Pattern::Tiles(k, gap) => {
                    let (_, _, seam) = scatter(a * 24.0 / gap, y / gap, 0.8);
                    c = mix(c, k, smooth(0.10, 0.2, seam) * smooth(-24.0, -19.0, y));
                }
                Pattern::Ribs(k, n) => {
                    let w = (a * n).sin().abs();
                    c = mix(c, k, (1.0 - smooth(0.0, 0.5, w)) * 0.7);
                }
                Pattern::Stars(k) => {
                    let (d, id, _) = scatter(a * 4.0, y / 6.0, 0.9);
                    let blink = 0.55 + 0.45 * (self.time * (1.0 + id * 2.0) + id * 40.0).sin();
                    c = mix(c, k, (1.0 - smooth(0.05, 0.16, d)) * blink);
                }
                Pattern::Fade(k) => c = mix(c, k, smooth(14.0, -22.0, y)),
            }
        }
        c
    }
}
