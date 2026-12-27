//! Stripes, spots, patches and bellies. They are painted on a solid round body,
//! so they travel around it when it turns and never bunch up at the edges.

use crate::blot::Shot;
use crate::limb::{facing, mix};
use crate::math::*;
use crate::paint::atan2;
use crate::shape::*;

const LINES: usize = 40;
const R: f32 = 24.0;

/// Where an eye is, for markings that belong to it.
#[derive(Clone, Copy, Default)]
pub struct EyeSpot {
    pub at: V2,
    /// How narrow it looks from here, and how much of it can be seen.
    pub narrow: f32,
    pub show: f32,
}

#[derive(Clone, Copy)]
struct Dot {
    x: f32,
    y: f32,
    z: f32,
    id: f32,
}

/// Points spread evenly over the body, sorted into squares as seen from here.
struct Scatter {
    squares: Vec<Vec<Dot>>,
    across: usize,
    corner: V2,
    inv: f32,
}

pub struct Coat {
    base: C3,
    patterns: &'static [Pattern],
    sin: f32,
    cos: f32,
    /// Half the body's width at each height.
    wide: [f32; LINES],
    low: f32,
    step: f32,
    time: f32,
    eyes: [EyeSpot; 2],
    /// One pixel, in the body's own units.
    fine: f32,
    scatter: Vec<Option<Scatter>>,
    /// The middle of each patch, or the tilt of the marks around the eyes.
    fixed: Vec<[f32; 3]>,
}

fn hash(x: i32, y: i32) -> f32 {
    let h = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) as u32;
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    (h >> 12 & 0xffff) as f32 / 65535.0
}

/// Smooth bumps in three directions, between 0 and 1.
fn bumps(x: f32, y: f32, z: f32) -> f32 {
    let (fx, fy, fz) = (x.floor(), y.floor(), z.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, w, t) = (ease(x - fx), ease(y - fy), ease(z - fz));
    let (i, j, k) = (fx as i32, fy as i32, fz as i32);
    let at = |a: i32, b: i32, c: i32| hash(i + a + (k + c) * 57, j + b + (k + c) * 131);
    let flat = |c: i32| lerp(lerp(at(0, 0, c), at(1, 0, c), u), lerp(at(0, 1, c), at(1, 1, c), u), w);
    lerp(flat(0), flat(1), t)
}

impl Scatter {
    /// `gap` is the usual distance between neighbours and `loose` how uneven it is.
    /// Points further than `reach` from a pixel make no difference to it.
    fn new(shape: &Shape, gap: f32, loose: f32, reach: f32, turn: (f32, f32)) -> Scatter {
        let tall = 24.5 * shape.build.tall;
        let n = (4.0 * PI * R * R * shape.build.wide.max(shape.build.tall) / (gap * gap)).clamp(8.0, 260.0) as i32;
        let corner = v(-30.0 * shape.build.wide - gap, -tall - gap);
        let across = (-2.0 * corner.x / gap).ceil() as usize + 1;
        let down = (-2.0 * corner.y / gap).ceil() as usize + 1;
        let mut squares = vec![Vec::new(); across * down];
        for i in 0..n {
            let (a, b) = (hash(i, 7), hash(i, 91));
            let y = tall * (1.0 - 2.0 * (i as f32 + 0.5 + (a - 0.5) * loose * 4.0).clamp(0.2, n as f32 - 0.2) / n as f32);
            let r = shape.half_width(y);
            let spin = i as f32 * 2.399_963 + (b - 0.5) * loose * gap / r.max(4.0);
            let (s, c) = spin.sin_cos();
            // Turned with the body, so a pixel can be compared directly.
            let (x, z) = (r * (s * turn.1 + c * turn.0), r * (c * turn.1 - s * turn.0));
            if z < -gap * 0.7 {
                continue;
            }
            let dot = Dot { x, y, z, id: hash(i, 43) };
            let square = |at: f32, from: f32, most: usize| (((at - from) / gap).max(0.0) as usize).min(most - 1);
            for k in square(y - reach, corner.y, down)..=square(y + reach, corner.y, down) {
                for c in square(x - reach, corner.x, across)..=square(x + reach, corner.x, across) {
                    squares[k * across + c].push(dot);
                }
            }
        }
        Scatter { squares, across, corner, inv: 1.0 / gap }
    }

    /// Distance to the nearest point, its own number, and how much further the
    /// second nearest is.
    fn near(&self, x: f32, y: f32, z: f32) -> (f32, f32, f32) {
        let cx = (((x - self.corner.x) * self.inv).max(0.0) as usize).min(self.across - 1);
        let cy = ((y - self.corner.y) * self.inv).max(0.0) as usize;
        let k = (cy * self.across + cx).min(self.squares.len() - 1);
        let (mut best, mut next, mut id) = (1.0e4f32, 1.0e4f32, 0.0);
        for d in &self.squares[k] {
            let (a, b, c) = (x - d.x, y - d.y, z - d.z);
            let q = a * a + b * b + c * c;
            if q < best {
                (next, best, id) = (best, q, d.id);
            } else if q < next {
                next = q;
            }
        }
        let best = best.sqrt();
        (best, id, next.sqrt() - best)
    }
}

impl Coat {
    pub fn new(s: &Shot, eyes: [EyeSpot; 2], scale: f32) -> Coat {
        let (sin, cos) = facing(s).sin_cos();
        let grow = (s.frame.ax.len() * s.frame.ay.len()).sqrt().max(0.3);
        Coat::made(s.shape, (sin, cos), eyes, 1.0 / (scale * grow), s.time)
    }

    fn made(shape: &'static Shape, turn: (f32, f32), eyes: [EyeSpot; 2], fine: f32, time: f32) -> Coat {
        let low = -25.5 * shape.build.tall;
        let step = -2.0 * low / (LINES - 1) as f32;
        // The widest soft edge anything is painted with.
        let soft = fine * 2.4 + 0.1;
        let scatter = shape
            .patterns
            .iter()
            .map(|p| match *p {
                Pattern::Dots(_, size, gap) => Some(Scatter::new(shape, gap, 0.5, (size * 1.22 + soft).min(gap), turn)),
                Pattern::Rosettes(_, _, gap) => Some(Scatter::new(shape, gap, 0.4, (gap * 0.46 + soft).min(gap), turn)),
                Pattern::Tiles(_, gap) => Some(Scatter::new(shape, gap, 1.4, gap, turn)),
                Pattern::Wool(_, gap) => Some(Scatter::new(shape, gap, 1.0, gap, turn)),
                Pattern::Quills(_, gap) => Some(Scatter::new(shape, gap, 0.6, (gap * 0.52 + 1.6).min(gap), turn)),
                Pattern::Stars(_) => Some(Scatter::new(shape, 6.4, 0.9, 6.4, turn)),
                _ => None,
            })
            .collect();
        let wide: [f32; LINES] = std::array::from_fn(|i| shape.half_width(low + step * i as f32).max(3.0) + 0.6);
        let fixed = shape
            .patterns
            .iter()
            .map(|p| match *p {
                Pattern::Spot(_, turn, high, _) => {
                    let (a, b) = turn.sin_cos();
                    let wide = wide[((high - low) / step).clamp(0.0, LINES as f32 - 1.0) as usize];
                    [a * wide, high, b * wide]
                }
                Pattern::Patch(_, _, slant) => {
                    let (a, b) = (slant * 0.7).sin_cos();
                    [a, b, 0.0]
                }
                Pattern::Front(_, w, ..) => [R * w.min(1.5).sin(), 0.0, 0.0],
                _ => [0.0; 3],
            })
            .collect();
        Coat {
            base: shape.coat,
            patterns: &shape.patterns,
            sin: turn.0,
            cos: turn.1,
            wide,
            low,
            step,
            time,
            eyes,
            fine,
            scatter,
            fixed,
        }
    }

    /// The colour at a spot on the resting body, facing you, without speckles.
    pub fn plain(shape: &'static Shape, q: V2) -> C3 {
        let mut coat = Coat::made(shape, (0.0, 1.0), [EyeSpot::default(); 2], 1.0, 0.0);
        coat.scatter.iter_mut().for_each(|s| *s = None);
        coat.at(q)
    }

    pub fn at(&self, q: V2) -> C3 {
        let mut c = self.base;
        if self.patterns.is_empty() {
            return c;
        }
        let y = q.y;
        let n = ((y - self.low) / self.step).clamp(0.0, LINES as f32 - 1.001);
        let wide = lerp(self.wide[n as usize], self.wide[n as usize + 1], n.fract());
        // Slightly flattened, so nothing is ever seen completely edge on.
        let t = (q.x / wide).clamp(-1.0, 1.0) * 0.965;
        let deep = (1.0 - t * t).sqrt();
        let (vx, vz) = (q.x * 0.965, deep * wide);
        // Undo the turn. `x` is to its own left or right and `z` is forwards.
        let (x, z) = (vx * self.cos - vz * self.sin, vz * self.cos + vx * self.sin);
        let (sa, ca) = (t * self.cos - deep * self.sin, deep * self.cos + t * self.sin);
        let blur = self.fine * 0.62 / deep;
        let edge = |d: f32| smooth(blur, -blur, d);
        for ((p, scatter), fixed) in self.patterns.iter().zip(&self.scatter).zip(&self.fixed) {
            match *p {
                Pattern::Front(k, _, mid, h) => {
                    let w = fixed[0];
                    let n = v(x / w, (y - mid) / h);
                    if n.x.abs().max(n.y.abs()) > 1.3 {
                        continue;
                    }
                    let l = n.len().max(1e-3);
                    let grad = v(n.x / w, n.y / h).len() / l;
                    c = mix(c, k, edge((l - 1.0) / grad.max(0.01)) * smooth(-2.0, 1.0, z));
                }
                Pattern::Patch(k, size, slant) => {
                    for (i, e) in self.eyes.iter().enumerate().filter(|e| e.1.show > 0.0) {
                        let side = if i == 0 { -1.0 } else { 1.0 };
                        let d = q - e.at - v(side * slant * 2.0 * e.narrow, -slant * 1.6);
                        let (rx, ry) = (8.6 * size * e.narrow, 10.6 * size);
                        if d.x.abs().max(d.y.abs()) > ry * 1.2 {
                            continue;
                        }
                        let d = v(d.x * fixed[1] + d.y * side * fixed[0], d.y * fixed[1] - d.x * side * fixed[0]);
                        c = mix(c, k, edge((v(d.x / rx, d.y / ry).len() - 1.0) * rx.min(ry)) * e.show);
                    }
                }
                Pattern::Bars(k, w) => {
                    let off = (x.abs() - 8.6 - y * 0.10).abs() - w * smooth(-13.0, 0.0, y).sqrt();
                    c = mix(c, k, edge(off) * smooth(0.0, 4.0, z) * smooth(-13.0, -12.0, y));
                }
                Pattern::Blaze(k, w) => {
                    // Runs from the crown to the nose and ends in a soft point.
                    let w = w * R * (0.72 + 0.7 * smooth(2.0, 20.0, y)) * smooth(-8.0, 3.0, y).sqrt();
                    c = mix(c, k, edge(x.abs() - w) * smooth(-3.0, 1.0, z) * smooth(-8.0, -5.0, y));
                }
                Pattern::Saddle(k, w) => {
                    let w = w * R * (0.8 + 0.3 * smooth(20.0, -10.0, y));
                    c = mix(c, k, edge(x.abs() - w) * smooth(1.0, -3.0, z));
                }
                Pattern::Cap(k, at, dip) => c = mix(c, k, edge(at + dip * ca.max(0.0) - y)),
                Pattern::Belt(k, at, half) => c = mix(c, k, edge((y - at).abs() - half)),
                Pattern::Dip(k, at) => c = mix(c, k, edge(y + (x * 0.42).sin() * 0.7 - at)),
                Pattern::Tiger(k, gap) => {
                    // Thick on the sides, tapering to nothing at the front and
                    // thinner over the spine.
                    let side = smooth(0.88, 0.32, ca) * lerp(1.0, 0.72, smooth(-0.45, -0.95, ca));
                    let w = ((y / gap + sa * ca * 0.34 + 0.24 * sa).rem_euclid(1.0) - 0.5).abs() * gap;
                    let half = side * 0.25 * gap;
                    let mut m = edge(w - half) * smooth(0.1, 0.35, side);
                    // Three short strokes on the forehead, the middle one longest.
                    let u = (x / 4.9).round().clamp(-1.0, 1.0);
                    let tall = 14.6 + u.abs() * 1.6;
                    let half = 1.35 * smooth(tall - 0.5, tall + 4.5, y);
                    m = m.max(edge((x - u * 4.9).abs() - half) * smooth(0.0, 3.0, z) * smooth(tall - 0.5, tall + 0.6, y));
                    c = mix(c, k, m);
                }
                Pattern::Zebra(k, gap) => {
                    // Up and down, leaning a little, either side of a pale face.
                    let long = 2.5 * gap;
                    let u = (atan2(sa, ca).abs() * R + y * 0.30 + (y * 0.32).sin() * 1.3) / long;
                    let w = ((u - 0.12).rem_euclid(1.0) - 0.5).abs() * long * wide / R;
                    let thin = smooth(-22.0, -8.0, y);
                    c = mix(c, k, edge(w - 0.26 * long * wide / R * thin) * thin);
                }
                Pattern::Bands(k, gap) => {
                    let w = ((y / gap - 0.12 * ca).rem_euclid(1.0) - 0.5).abs() * gap;
                    c = mix(c, k, edge(w - 0.245 * gap));
                }
                Pattern::Dots(k, size, _) => {
                    let Some(s) = scatter else { continue };
                    let (d, id, _) = s.near(vx, y, vz);
                    c = mix(c, k, edge(d - size * (0.72 + 0.5 * id)));
                }
                Pattern::Rosettes(k, inside, gap) => {
                    let Some(s) = scatter else { continue };
                    let (d, id, _) = s.near(vx, y, vz);
                    let r = gap * (0.29 + 0.08 * id);
                    c = mix(c, inside, edge(d - r));
                    let broken = smooth(0.30, 0.42, bumps(x * 0.42 + id * 40.0, y * 0.42, z * 0.42));
                    c = mix(c, k, edge((d - r).abs() - gap * 0.085) * broken);
                }
                Pattern::Patches(k, share, size) => {
                    let s = 1.0 / size;
                    let n = bumps(x * s + 3.7, y * s + 9.1, z * s + 5.0) * 0.78 + bumps(x * 2.0 * s, y * 2.0 * s + 4.0, z * 2.0 * s) * 0.22;
                    let soft = (blur * s * 0.9).max(0.012);
                    c = mix(c, k, smooth(1.0 - share - soft, 1.0 - share + soft, n));
                }
                Pattern::Spot(k, turn, _, r) => {
                    let (dx, dy, dz) = (x - fixed[0], y - fixed[1], z - fixed[2]);
                    let far = dx * dx + dy * dy + dz * dz;
                    if far < r * r * 1.7 {
                        let rough = bumps(x * 0.12 + turn * 9.0, y * 0.12, z * 0.12) - 0.5;
                        c = mix(c, k, edge((far.sqrt() - r * (1.0 + rough * 0.55)) * 0.9));
                    }
                }
                Pattern::Tiles(k, gap) => {
                    let Some(s) = scatter else { continue };
                    let (_, _, seam) = s.near(vx, y, vz);
                    c = mix(c, k, edge(gap * 0.15 - seam) * smooth(-24.0, -19.0, y));
                }
                Pattern::Wool(k, gap) => {
                    // Each curl is a soft mound with a shadow around its edge.
                    let Some(s) = scatter else { continue };
                    let (d, _, seam) = s.near(vx, y, vz);
                    let crease = smooth(gap * 0.42, 0.0, seam) * smooth(gap * 0.2, gap * 0.55, d);
                    c = mix(c, k, crease * smooth(16.0, -8.0, vx + y) * 0.75);
                }
                Pattern::Quills(k, gap) => {
                    // Short strokes, all combed away from the face.
                    let Some(s) = scatter else { continue };
                    let (d, id, _) = s.near(vx * 0.98, y - 1.0, vz);
                    let lit = smooth(gap * 0.52, gap * 0.1, d) * (0.45 + 0.55 * id);
                    c = mix(c, k, lit);
                }
                Pattern::Ribs(k, n) => {
                    let a = atan2(sa, ca);
                    let w = (a * n.ceil()).sin().abs();
                    c = mix(c, k, (1.0 - smooth(0.0, 0.5, w)) * 0.7);
                }
                Pattern::Stars(k) => {
                    let Some(s) = scatter else { continue };
                    let (d, id, _) = s.near(vx, y, vz);
                    let blink = 0.55 + 0.45 * (self.time * (1.0 + id * 2.0) + id * 40.0).sin();
                    c = mix(c, k, edge(d - 0.45 - 0.5 * id) * blink);
                }
                Pattern::Fade(k) => c = mix(c, k, smooth(14.0, -22.0, y)),
            }
        }
        c
    }
}
