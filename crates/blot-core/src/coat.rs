//! Stripes, spots, patches and bellies. They are painted on a solid round body,
//! so they travel around it when it turns and never bunch up at the edges.

use crate::blot::Shot;
use crate::limb::facing;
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

/// How many spots are coloured together.
pub const RUN: usize = 16;
pub type Run = [f32; RUN];

#[inline(always)]
pub fn run(f: impl Fn(usize) -> f32) -> Run {
    let mut out = [0.0; RUN];
    for (n, slot) in out.iter_mut().enumerate() {
        *slot = f(n);
    }
    out
}

/// Hands over numbered spots, `RUN` at a time. The last few come with copies of
/// nothing after them.
pub fn in_runs(mut spots: impl Iterator<Item = (usize, V2)>, mut f: impl FnMut(&[usize], &[V2; RUN])) {
    loop {
        let (mut at, mut q, mut len) = ([0; RUN], [V2::ZERO; RUN], 0);
        while len < RUN {
            let Some(spot) = spots.next() else { break };
            (at[len], q[len]) = spot;
            len += 1;
        }
        if len > 0 {
            f(&at[..len], &q);
        }
        if len < RUN {
            return;
        }
    }
}

/// Paints one colour over what is there, this much of it at each spot.
pub fn lay(c: &mut [Run; 3], k: C3, much: &Run) {
    for (c, k) in c.iter_mut().zip(k) {
        for n in 0..RUN {
            c[n] = lerp(c[n], k, much[n]);
        }
    }
}

const LANES: usize = 4;

/// A few dots side by side, so they are compared all at once.
#[derive(Clone, Copy)]
struct Few {
    x: [f32; LANES],
    y: [f32; LANES],
    z: [f32; LANES],
    id: [f32; LANES],
}

/// The dots that matter to one square of the body.
#[derive(Clone, Default)]
struct Square {
    dots: Vec<Few>,
    n: usize,
}

impl Square {
    fn push(&mut self, d: Dot) {
        const NONE: [f32; LANES] = [1.0e4; LANES];
        let lane = self.n % LANES;
        if lane == 0 {
            self.dots.push(Few { x: NONE, y: NONE, z: NONE, id: NONE });
        }
        let few = &mut self.dots[self.n / LANES];
        (few.x[lane], few.y[lane], few.z[lane], few.id[lane]) = (d.x, d.y, d.z, d.id);
        self.n += 1;
    }
}

/// Points spread evenly over the body, sorted into squares as seen from here.
struct Scatter {
    /// Before the body turns. `x` and `z` are a direction, and the last number is
    /// how far out the dot lies.
    dots: Vec<(Dot, f32)>,
    /// How the body was turned and how far the dots reached when they were sorted.
    sorted: ((f32, f32), f32),
    squares: Vec<Square>,
    across: usize,
    down: usize,
    corner: V2,
    gap: f32,
}

/// Everything about a coat that stays the same while it is worn.
pub struct Pelt {
    pub shape: &'static Shape,
    /// Half the body's width at each height.
    wide: [f32; LINES],
    low: f32,
    step: f32,
    scatter: Vec<Option<Scatter>>,
    /// The middle of each patch, or the tilt of the marks around the eyes.
    fixed: Vec<[f32; 3]>,
}

/// A coat as it looks at one moment.
pub struct Coat<'a> {
    pelt: &'a Pelt,
    sin: f32,
    cos: f32,
    time: f32,
    eyes: [EyeSpot; 2],
    /// One pixel, in the body's own units.
    fine: f32,
}

fn hash(x: i32, y: i32) -> f32 {
    let h = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) as u32;
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    (h >> 12 & 0xffff) as f32 / 65535.0
}

/// Smooth bumps in three directions, between 0 and 1.
#[inline(always)]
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
    fn new(shape: &Shape, gap: f32, loose: f32) -> Scatter {
        let tall = 24.5 * shape.build.tall;
        let n = (4.0 * PI * R * R * shape.build.wide.max(shape.build.tall) / (gap * gap)).clamp(8.0, 260.0) as i32;
        let corner = v(-30.0 * shape.build.wide - gap, -tall - gap);
        let across = (-2.0 * corner.x / gap).ceil() as usize + 1;
        let down = (-2.0 * corner.y / gap).ceil() as usize + 1;
        let dot = |i: i32| {
            let (a, b) = (hash(i, 7), hash(i, 91));
            let y = tall * (1.0 - 2.0 * (i as f32 + 0.5 + (a - 0.5) * loose * 4.0).clamp(0.2, n as f32 - 0.2) / n as f32);
            let r = shape.half_width(y);
            let (x, z) = (i as f32 * 2.399_963 + (b - 0.5) * loose * gap / r.max(4.0)).sin_cos();
            (Dot { x, y, z, id: hash(i, 43) }, r)
        };
        let squares = vec![Square::default(); across * down];
        Scatter { dots: (0..n).map(dot).collect(), sorted: ((0.0, 0.0), 0.0), squares, across, down, corner, gap }
    }

    /// Turns the dots with the body, so a pixel can be compared directly. Points
    /// further than `reach` from a pixel make no difference to it.
    fn sort(&mut self, turn: (f32, f32), reach: f32) {
        // In steps, so breathing does not sort them all again.
        let reach = ((reach * 4.0).ceil() * 0.25).min(self.gap);
        if self.sorted == (turn, reach) {
            return;
        }
        self.sorted = (turn, reach);
        for s in &mut self.squares {
            s.dots.clear();
            s.n = 0;
        }
        let (gap, corner) = (self.gap, self.corner);
        let square = |at: f32, from: f32, most: usize| (((at - from) / gap).max(0.0) as usize).min(most - 1);
        for (d, r) in &self.dots {
            let (x, z) = (r * (d.x * turn.1 + d.z * turn.0), r * (d.z * turn.1 - d.x * turn.0));
            if z < -gap * 0.7 {
                continue;
            }
            for k in square(d.y - reach, corner.y, self.down)..=square(d.y + reach, corner.y, self.down) {
                for c in square(x - reach, corner.x, self.across)..=square(x + reach, corner.x, self.across) {
                    self.squares[k * self.across + c].push(Dot { x, z, ..*d });
                }
            }
        }
    }

    /// Distance to the nearest point, its own number, and how much further the
    /// second nearest is.
    fn near(&self, x: &Run, y: &Run, z: &Run) -> [Run; 3] {
        let mut out = [[0.0; RUN]; 3];
        for n in 0..RUN {
            [out[0][n], out[1][n], out[2][n]] = self.nearest(x[n], y[n], z[n]);
        }
        out
    }

    fn nearest(&self, x: f32, y: f32, z: f32) -> [f32; 3] {
        let inv = 1.0 / self.gap;
        let cx = (((x - self.corner.x) * inv).max(0.0) as usize).min(self.across - 1);
        let cy = ((y - self.corner.y) * inv).max(0.0) as usize;
        let k = (cy * self.across + cx).min(self.squares.len() - 1);
        let less = |a: f32, b: f32| if a < b { a } else { b };
        let (mut best, mut next, mut id) = ([1.0e4f32; LANES], [1.0e4f32; LANES], [0.0; LANES]);
        for d in &self.squares[k].dots {
            for n in 0..LANES {
                let (a, b, c) = (x - d.x[n], y - d.y[n], z - d.z[n]);
                let q = a * a + b * b + c * c;
                let closer = q < best[n];
                next[n] = less(if closer { best[n] } else { q }, next[n]);
                id[n] = if closer { d.id[n] } else { id[n] };
                best[n] = if closer { q } else { best[n] };
            }
        }
        for n in 1..LANES {
            if best[n] < best[0] {
                (next[0], best[0], id[0]) = (less(best[0], next[n]), best[n], id[n]);
            } else {
                next[0] = less(next[0], best[n]);
            }
        }
        let best = best[0].sqrt();
        [best, id[0], next[0].sqrt() - best]
    }
}

impl Pelt {
    pub fn new(shape: &'static Shape) -> Pelt {
        let low = -25.5 * shape.build.tall;
        let step = -2.0 * low / (LINES - 1) as f32;
        let scatter = shape
            .patterns
            .iter()
            .map(|p| match *p {
                Pattern::Dots(_, _, gap) => Some(Scatter::new(shape, gap, 0.5)),
                Pattern::Rosettes(_, _, gap) => Some(Scatter::new(shape, gap, 0.4)),
                Pattern::Tiles(_, gap) => Some(Scatter::new(shape, gap, 1.4)),
                Pattern::Wool(_, gap) => Some(Scatter::new(shape, gap, 1.0)),
                Pattern::Quills(_, gap) => Some(Scatter::new(shape, gap, 0.6)),
                Pattern::Stars(_) => Some(Scatter::new(shape, 6.4, 0.9)),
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
        Pelt { shape, wide, low, step, scatter, fixed }
    }

    /// The colour at a spot on the resting body, facing you, without speckles.
    pub fn plain(&self, q: V2) -> C3 {
        let coat = Coat { pelt: self, sin: 0.0, cos: 1.0, time: 0.0, eyes: Default::default(), fine: 1.0 };
        coat.colours(&[q; RUN], false).map(|c| c[0])
    }
}

impl Coat<'_> {
    pub fn new<'a>(pelt: &'a mut Pelt, s: &Shot, eyes: [EyeSpot; 2], scale: f32) -> Coat<'a> {
        let (sin, cos) = facing(s).sin_cos();
        let grow = (s.frame.ax.len() * s.frame.ay.len()).sqrt().max(0.3);
        let fine = 1.0 / (scale * grow);
        // The widest soft edge anything is painted with.
        let soft = fine * 2.4 + 0.1;
        for (p, scatter) in pelt.shape.patterns.iter().zip(&mut pelt.scatter) {
            let Some(scatter) = scatter else { continue };
            let reach = match *p {
                Pattern::Dots(_, size, _) => size * 1.22 + soft,
                Pattern::Rosettes(_, _, gap) => gap * 0.46 + soft,
                Pattern::Quills(_, gap) => gap * 0.52 + 1.6,
                _ => scatter.gap,
            };
            scatter.sort((sin, cos), reach);
        }
        Coat { pelt, sin, cos, time: s.time, eyes, fine }
    }

    /// Fills in the colours at these spots on the body, each at its own number.
    /// `light` gets the numbers, the spots and their colours, and finishes them.
    pub fn fill(&self, spots: impl Iterator<Item = (usize, V2)>, light: impl Fn(&[usize], &[V2; RUN], &mut [Run; 3]), out: &mut [C3]) {
        in_runs(spots, |at, q| {
            let mut c = self.colours(q, true);
            light(at, q, &mut c);
            for (n, i) in at.iter().enumerate() {
                out[*i] = c.map(|c| c[n]);
            }
        });
    }

    /// Each step runs over all the spots before the next one begins, which lets the
    /// processor work on several of them at once.
    fn colours(&self, q: &[V2; RUN], speckled: bool) -> [Run; 3] {
        let pelt = self.pelt;
        let mut c = pelt.shape.coat.map(|k| [k; RUN]);
        if pelt.shape.patterns.is_empty() {
            return c;
        }
        let (qx, y) = (run(|n| q[n].x), run(|n| q[n].y));
        let high = run(|n| ((y[n] - pelt.low) / pelt.step).clamp(0.0, LINES as f32 - 1.001));
        let wide = run(|n| lerp(pelt.wide[high[n] as usize], pelt.wide[high[n] as usize + 1], high[n].fract()));
        // Slightly flattened, so nothing is ever seen completely edge on.
        let t = run(|n| (qx[n] / wide[n]).clamp(-1.0, 1.0) * 0.965);
        let deep = run(|n| (1.0 - t[n] * t[n]).sqrt());
        let (vx, vz) = (run(|n| qx[n] * 0.965), run(|n| deep[n] * wide[n]));
        // Undo the turn. `x` is to its own left or right and `z` is forwards.
        let x = run(|n| vx[n] * self.cos - vz[n] * self.sin);
        let z = run(|n| vz[n] * self.cos + vx[n] * self.sin);
        let sa = run(|n| t[n] * self.cos - deep[n] * self.sin);
        let ca = run(|n| deep[n] * self.cos + t[n] * self.sin);
        let blur = run(|n| self.fine * 0.62 / deep[n]);
        let edge = |n: usize, d: f32| smooth(blur[n], -blur[n], d);
        for ((p, scatter), fixed) in pelt.shape.patterns.iter().zip(&pelt.scatter).zip(&pelt.fixed) {
            let near = match scatter {
                Some(_) if !speckled => continue,
                Some(s) if matches!(p, Pattern::Quills(..)) => s.near(&run(|n| vx[n] * 0.98), &run(|n| y[n] - 1.0), &vz),
                Some(s) => s.near(&vx, &y, &vz),
                None => [[0.0; RUN]; 3],
            };
            let [d, id, seam] = &near;
            let (k, much) = match *p {
                Pattern::Front(k, _, mid, h) => {
                    let w = fixed[0];
                    let much = |n: usize| {
                        let e = v(x[n] / w, (y[n] - mid) / h);
                        let l = e.len().max(1e-3);
                        let grad = v(e.x / w, e.y / h).len() / l;
                        let inside = edge(n, (l - 1.0) / grad.max(0.01)) * smooth(-2.0, 1.0, z[n]);
                        if e.x.abs().max(e.y.abs()) > 1.3 { 0.0 } else { inside }
                    };
                    (k, run(much))
                }
                Pattern::Patch(k, size, slant) => {
                    for (i, e) in self.eyes.iter().enumerate().filter(|e| e.1.show > 0.0) {
                        let side = if i == 0 { -1.0 } else { 1.0 };
                        let at = e.at + v(side * slant * 2.0 * e.narrow, -slant * 1.6);
                        let (rx, ry) = (8.6 * size * e.narrow, 10.6 * size);
                        let much = |n: usize| {
                            let d = v(qx[n] - at.x, y[n] - at.y);
                            let l = v((d.x * fixed[1] + d.y * side * fixed[0]) / rx, (d.y * fixed[1] - d.x * side * fixed[0]) / ry).len();
                            let inside = edge(n, (l - 1.0) * rx.min(ry)) * e.show;
                            if d.x.abs().max(d.y.abs()) > ry * 1.2 { 0.0 } else { inside }
                        };
                        lay(&mut c, k, &run(much));
                    }
                    continue;
                }
                Pattern::Bars(k, w) => {
                    let off = |n: usize| (x[n].abs() - 8.6 - y[n] * 0.10).abs() - w * smooth(-13.0, 0.0, y[n]).sqrt();
                    (k, run(|n| edge(n, off(n)) * smooth(0.0, 4.0, z[n]) * smooth(-13.0, -12.0, y[n])))
                }
                Pattern::Blaze(k, w) => {
                    // Runs from the crown to the nose and ends in a soft point.
                    let w = |y: f32| w * R * (0.72 + 0.7 * smooth(2.0, 20.0, y)) * smooth(-8.0, 3.0, y).sqrt();
                    (k, run(|n| edge(n, x[n].abs() - w(y[n])) * smooth(-3.0, 1.0, z[n]) * smooth(-8.0, -5.0, y[n])))
                }
                Pattern::Saddle(k, w) => {
                    let w = |y: f32| w * R * (0.8 + 0.3 * smooth(20.0, -10.0, y));
                    (k, run(|n| edge(n, x[n].abs() - w(y[n])) * smooth(1.0, -3.0, z[n])))
                }
                Pattern::Cap(k, at, dip) => (k, run(|n| edge(n, at + dip * ca[n].max(0.0) - y[n]))),
                Pattern::Belt(k, at, half) => (k, run(|n| edge(n, (y[n] - at).abs() - half))),
                Pattern::Dip(k, at) => (k, run(|n| edge(n, y[n] + (x[n] * 0.42).sin() * 0.7 - at))),
                Pattern::Tiger(k, gap) => {
                    // Thick on the sides, tapering to nothing at the front and
                    // thinner over the spine.
                    let sides = run(|n| {
                        let side = smooth(0.88, 0.32, ca[n]) * lerp(1.0, 0.72, smooth(-0.45, -0.95, ca[n]));
                        let w = (past_whole(y[n] / gap + sa[n] * ca[n] * 0.34 + 0.24 * sa[n]) - 0.5).abs() * gap;
                        edge(n, w - side * 0.25 * gap) * smooth(0.1, 0.35, side)
                    });
                    // Three short strokes on the forehead, the middle one longest.
                    let brow = run(|n| {
                        let u = (x[n] / 4.9).round().clamp(-1.0, 1.0);
                        let tall = 14.6 + u.abs() * 1.6;
                        let half = 1.35 * smooth(tall - 0.5, tall + 4.5, y[n]);
                        edge(n, (x[n] - u * 4.9).abs() - half) * smooth(0.0, 3.0, z[n]) * smooth(tall - 0.5, tall + 0.6, y[n])
                    });
                    (k, run(|n| sides[n].max(brow[n])))
                }
                Pattern::Zebra(k, gap) => {
                    // Up and down, leaning a little, either side of a pale face.
                    let long = 2.5 * gap;
                    let lean = run(|n| (y[n] * 0.32).sin() * 1.3);
                    let much = |n: usize| {
                        let u = (atan2(sa[n], ca[n]).abs() * R + y[n] * 0.30 + lean[n]) / long;
                        let w = (past_whole(u - 0.12) - 0.5).abs() * long * wide[n] / R;
                        let thin = smooth(-22.0, -8.0, y[n]);
                        edge(n, w - 0.26 * long * wide[n] / R * thin) * thin
                    };
                    (k, run(much))
                }
                Pattern::Bands(k, gap) => {
                    let w = |n: usize| (past_whole(y[n] / gap - 0.12 * ca[n]) - 0.5).abs() * gap;
                    (k, run(|n| edge(n, w(n) - 0.245 * gap)))
                }
                Pattern::Dots(k, size, _) => (k, run(|n| edge(n, d[n] - size * (0.72 + 0.5 * id[n])))),
                Pattern::Rosettes(k, inside, gap) => {
                    let r = run(|n| gap * (0.29 + 0.08 * id[n]));
                    lay(&mut c, inside, &run(|n| edge(n, d[n] - r[n])));
                    let broken = run(|n| bumps(x[n] * 0.42 + id[n] * 40.0, y[n] * 0.42, z[n] * 0.42));
                    (k, run(|n| edge(n, (d[n] - r[n]).abs() - gap * 0.085) * smooth(0.30, 0.42, broken[n])))
                }
                Pattern::Patches(k, share, size) => {
                    let s = 1.0 / size;
                    let big = run(|n| bumps(x[n] * s + 3.7, y[n] * s + 9.1, z[n] * s + 5.0));
                    let small = run(|n| bumps(x[n] * 2.0 * s, y[n] * 2.0 * s + 4.0, z[n] * 2.0 * s));
                    let soft = |n: usize| (blur[n] * s * 0.9).max(0.012);
                    (k, run(|n| smooth(1.0 - share - soft(n), 1.0 - share + soft(n), big[n] * 0.78 + small[n] * 0.22)))
                }
                Pattern::Spot(k, turn, _, r) => {
                    let far = run(|n| {
                        let (dx, dy, dz) = (x[n] - fixed[0], y[n] - fixed[1], z[n] - fixed[2]);
                        dx * dx + dy * dy + dz * dz
                    });
                    if far.iter().all(|far| *far >= r * r * 1.7) {
                        continue;
                    }
                    let rough = run(|n| bumps(x[n] * 0.12 + turn * 9.0, y[n] * 0.12, z[n] * 0.12) - 0.5);
                    let much = |n: usize| edge(n, (far[n].sqrt() - r * (1.0 + rough[n] * 0.55)) * 0.9);
                    (k, run(|n| if far[n] < r * r * 1.7 { much(n) } else { 0.0 }))
                }
                Pattern::Tiles(k, gap) => (k, run(|n| edge(n, gap * 0.15 - seam[n]) * smooth(-24.0, -19.0, y[n]))),
                Pattern::Wool(k, gap) => {
                    // Each curl is a soft mound with a shadow around its edge.
                    let crease = |n: usize| smooth(gap * 0.42, 0.0, seam[n]) * smooth(gap * 0.2, gap * 0.55, d[n]);
                    (k, run(|n| crease(n) * smooth(16.0, -8.0, vx[n] + y[n]) * 0.75))
                }
                // Short strokes, all combed away from the face.
                Pattern::Quills(k, gap) => (k, run(|n| smooth(gap * 0.52, gap * 0.1, d[n]) * (0.45 + 0.55 * id[n]))),
                Pattern::Ribs(k, count) => {
                    let w = run(|n| (atan2(sa[n], ca[n]) * count.ceil()).sin().abs());
                    (k, run(|n| (1.0 - smooth(0.0, 0.5, w[n])) * 0.7))
                }
                Pattern::Stars(k) => {
                    let blink = run(|n| 0.55 + 0.45 * (self.time * (1.0 + id[n] * 2.0) + id[n] * 40.0).sin());
                    (k, run(|n| edge(n, d[n] - 0.45 - 0.5 * id[n]) * blink[n]))
                }
                Pattern::Fade(k) => (k, run(|n| smooth(14.0, -22.0, y[n]))),
            };
            lay(&mut c, k, &much);
        }
        c
    }
}
