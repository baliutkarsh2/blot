use crate::blot::Shot;
use crate::body::*;
use crate::coat::*;
use crate::ink::*;
use crate::limb::*;
use crate::math::*;
use crate::mind::Food;
use crate::sail::*;
use crate::shape::{Eyes, Look, Nose, Pattern, Shape, C3};

const CORE: C3 = [0.040, 0.050, 0.125];
const EDGE: C3 = [0.185, 0.225, 0.52];
const RIM_LIGHT: C3 = [0.84, 0.88, 1.0];
const EYE: C3 = [0.985, 0.965, 0.905];
const PUPIL: C3 = [0.035, 0.04, 0.10];
const THROAT: C3 = [0.115, 0.02, 0.085];
const GUM: C3 = [0.40, 0.07, 0.22];
const TONGUE: C3 = [0.94, 0.38, 0.50];
const PAPER: C3 = [0.975, 0.97, 0.95];

/// Pixels in 0xAARRGGBB with colour already multiplied by alpha.
#[derive(Clone, Debug, Default)]
pub struct Canvas {
    pub x: i32,
    pub y: i32,
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

impl Canvas {
    pub fn reset(&mut self, x: i32, y: i32, w: usize, h: usize) {
        (self.x, self.y, self.w, self.h) = (x, y, w, h);
        self.px.clear();
        self.px.resize(w * h, 0);
    }
}

#[derive(Default)]
pub struct Painter {
    field: Vec<f32>,
    /// The same distances blurred, so light rolls over creases.
    soft: Vec<f32>,
    row: Vec<f32>,
    sums: Vec<f32>,
    /// How far along the curl each pixel is.
    tip: Vec<f32>,
    coarse: Vec<(f32, f32)>,
    /// Dye colour and wisp strength at every second pixel.
    dyes: Vec<[f32; 4]>,
    /// The coat it drew last, since it is nearly always the same one.
    pelt: Option<Pelt>,
    /// The colours of that coat along one row, with light and feet.
    hues: Vec<C3>,
}

/// Blue, green, red and alpha, with the colour already multiplied by alpha.
#[derive(Clone, Copy)]
pub(crate) struct Px([f32; 4]);

impl Px {
    const NONE: Px = Px([0.0; 4]);

    pub fn flat(c: C3, a: f32) -> Px {
        Px([c[2] * a, c[1] * a, c[0] * a, a])
    }

    /// Lays this over a finished pixel.
    pub fn onto(self, slot: &mut u32) {
        let under = 1.0 - self.0[3];
        if *slot == 0 || under <= 0.0 {
            *slot = self.pack();
            return;
        }
        let below = slot.to_le_bytes().map(|b| b as f32 / 255.0);
        *slot = Px(std::array::from_fn(|n| self.0[n] + below[n] * under)).pack();
    }

    fn over(&mut self, c: C3, a: f32) {
        let a = clamp01(a);
        if a <= 0.0 {
            return;
        }
        let c = [c[2], c[1], c[0], 1.0];
        for n in 0..4 {
            self.0[n] = c[n] * a + self.0[n] * (1.0 - a);
        }
    }

    fn pack(&self) -> u32 {
        u32::from_le_bytes(self.0.map(|x| (x.max(0.0).min(1.0) * 255.0 + 0.5) as i32).map(|x| x as u8))
    }
}

fn add(a: C3, b: C3, k: f32) -> C3 {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

const RAYS: usize = 128;

struct Outline {
    c: V2,
    r: [f32; RAYS],
    slope: [f32; RAYS],
    max: f32,
}

impl Outline {
    fn new(rim: &[V2; RIM]) -> Outline {
        let mut c = V2::ZERO;
        for p in rim {
            c += *p;
        }
        c = c * (1.0 / RIM as f32);
        let mut r = [0.0f32; RAYS];
        const SUB: usize = 12;
        let mut prev: Option<(f32, f32)> = None;
        let mut first = (0.0, 0.0);
        let mut fill = |a: (f32, f32), b: (f32, f32)| {
            let span = wrap_angle(b.0 - a.0);
            let k = RAYS as f32 / TAU;
            let n = (span.abs() * k).ceil().max(1.0) as i32 + 1;
            for i in 0..=n {
                let t = i as f32 / n as f32;
                let slot = ((a.0 + span * t).rem_euclid(TAU) * k) as usize % RAYS;
                r[slot] = r[slot].max(lerp(a.1, b.1, t));
            }
        };
        for i in 0..RIM {
            let q = [rim[(i + RIM - 1) % RIM], rim[i], rim[(i + 1) % RIM], rim[(i + 2) % RIM]];
            for s in 0..SUB {
                let t = s as f32 / SUB as f32;
                let d = catmull(&q, t) - c;
                let here = (d.y.atan2(d.x), d.len());
                match prev {
                    Some(p) => fill(p, here),
                    None => first = here,
                }
                prev = Some(here);
            }
        }
        fill(prev.unwrap(), first);
        for i in 0..RAYS {
            if r[i] <= 0.0 {
                r[i] = r[(i + RAYS - 1) % RAYS];
            }
        }
        let mut smooth = r;
        for _ in 0..2 {
            let from = smooth;
            for i in 0..RAYS {
                smooth[i] = (from[(i + RAYS - 1) % RAYS] + from[i] * 2.0 + from[(i + 1) % RAYS]) * 0.25;
            }
        }
        let mut slope = [0.0; RAYS];
        let mut max = 0.0f32;
        for i in 0..RAYS {
            slope[i] = (smooth[(i + 1) % RAYS] - smooth[(i + RAYS - 1) % RAYS]) * RAYS as f32 / (2.0 * TAU);
            max = max.max(smooth[i]);
        }
        Outline { c, r: smooth, slope, max }
    }

    fn distance(&self, p: V2) -> f32 {
        let d = p - self.c;
        let len = d.len();
        if len > self.max + 14.0 {
            return len - self.max;
        }
        let turn = atan2(d.y, d.x) * (1.0 / TAU);
        let k = (if turn < 0.0 { turn + 1.0 } else { turn }) * RAYS as f32 - 0.5;
        let k = if k < 0.0 { k + RAYS as f32 } else { k };
        let i = k as usize % RAYS;
        let (j, t) = ((i + 1) % RAYS, k - (k as usize) as f32);
        let r = lerp(self.r[i], self.r[j], t);
        let s = lerp(self.slope[i], self.slope[j], t) / r.max(4.0);
        (len - r) / (1.0 + s * s).sqrt()
    }
}

pub(crate) fn atan2(y: f32, x: f32) -> f32 {
    let (ax, ay) = (x.abs(), y.abs());
    let a = ax.min(ay) / ax.max(ay).max(1e-6);
    let s = a * a;
    let r = ((-0.046_496_475 * s + 0.159_314_22) * s - 0.327_622_76) * s * a + a;
    let r = if ay > ax { PI * 0.5 - r } else { r };
    let r = if x < 0.0 { PI - r } else { r };
    if y < 0.0 {
        -r
    } else {
        r
    }
}

/// The curl as one smooth tapering line.
fn curl_line<const DOTS: usize>(s: &Shot, up: V2) -> [V2; DOTS] {
    let root = s.rim[0] - up * (8.0 * s.size);
    let mut k = [V2::ZERO; CURL + 3];
    k[0] = root - up * (8.0 * s.size);
    k[1] = root;
    k[2..CURL + 2].copy_from_slice(&s.curl);
    k[CURL + 2] = s.curl[CURL - 1] * 2.0 - s.curl[CURL - 2];
    let mut out = [V2::ZERO; DOTS];
    for (i, o) in out.iter_mut().enumerate() {
        let u = i as f32 / (DOTS - 1) as f32 * CURL as f32;
        let n = (u as usize).min(CURL - 1);
        *o = catmull(&[k[n], k[n + 1], k[n + 2], k[n + 3]], u - n as f32);
    }
    out
}

fn curl_radius(u: f32) -> f32 {
    lerp(10.0, 2.0, 1.0 - (1.0 - u).powf(1.35))
}

/// The tapering pieces of the curl, laid out so several are measured at once.
struct Lock<const N: usize> {
    x: [f32; N],
    y: [f32; N],
    dx: [f32; N],
    dy: [f32; N],
    inv: [f32; N],
    lean: [f32; N],
    r: [f32; N],
    dr: [f32; N],
    room: Rect,
}

impl<const N: usize> Lock<N> {
    fn new(line: &[V2], size: f32, scale: f32) -> Lock<N> {
        let mut k = Lock {
            x: [0.0; N],
            y: [0.0; N],
            dx: [0.0; N],
            dy: [0.0; N],
            inv: [0.0; N],
            lean: [0.0; N],
            r: [0.0; N],
            dr: [0.0; N],
            room: Rect::empty_at(line[0]),
        };
        for p in line {
            k.room.include(*p, 24.0);
        }
        let wide = |n: usize| curl_radius(n as f32 / N as f32) * size;
        for n in 0..N {
            let d = line[n + 1] - line[n];
            (k.x[n], k.y[n], k.dx[n], k.dy[n]) = (line[n].x, line[n].y, d.x, d.y);
            k.inv[n] = 1.0 / d.dot(d).max(1e-4);
            k.r[n] = wide(n);
            k.dr[n] = wide(n + 1) - k.r[n];
            // The nearest spot lies a little towards the thick end. Leaving that out
            // only shows on very sharp screens, where the edge would look scalloped.
            let taper = -k.dr[n] * k.inv[n].sqrt();
            k.lean[n] = taper / (1.0 - (taper * taper).min(0.8)).sqrt() * k.inv[n] * smooth(2.1, 2.8, scale);
        }
        k
    }

    /// Distance to the curl, and how far along it the nearest spot is.
    fn distance(&self, p: V2) -> (f32, f32) {
        let (mut q, mut t) = ([0.0f32; N], [0.0f32; N]);
        for n in 0..N {
            let (x, y) = (p.x - self.x[n], p.y - self.y[n]);
            let beside = (x * self.dy[n] - y * self.dx[n]).abs();
            let u = ((x * self.dx[n] + y * self.dy[n]) * self.inv[n] - beside * self.lean[n]).max(0.0).min(1.0);
            let (x, y) = (x - self.dx[n] * u, y - self.dy[n] * u);
            q[n] = (x * x + y * y).sqrt() - self.r[n] - self.dr[n] * u;
            t[n] = u;
        }
        let mut best = 0;
        for n in 1..N {
            if q[n] < q[best] {
                best = n;
            }
        }
        (q[best], (best as f32 + t[best]) / N as f32)
    }
}

/// Eleven pieces look round until he is drawn big, and more of them take longer.
enum Curl {
    Small(Lock<11>),
    Sharp(Lock<22>),
    Huge(Lock<44>),
}

impl Curl {
    fn new(s: &Shot, up: V2, size: f32, scale: f32) -> Curl {
        match s.size * scale {
            k if k <= 1.6 => Curl::Small(Lock::new(&curl_line::<12>(s, up), size, scale)),
            k if k <= 3.2 => Curl::Sharp(Lock::new(&curl_line::<23>(s, up), size, scale)),
            _ => Curl::Huge(Lock::new(&curl_line::<45>(s, up), size, scale)),
        }
    }
    fn room(&self) -> &Rect {
        match self {
            Curl::Small(l) => &l.room,
            Curl::Sharp(l) => &l.room,
            Curl::Huge(l) => &l.room,
        }
    }
    fn distance(&self, p: V2) -> (f32, f32) {
        match self {
            Curl::Small(l) => l.distance(p),
            Curl::Sharp(l) => l.distance(p),
            Curl::Huge(l) => l.distance(p),
        }
    }
}

struct Page {
    pts: [V2; 9],
    half: [f32; 9],
    food: C3,
    len: f32,
    alpha: f32,
}

/// The file, from a flat page to a strand being sucked in.
fn page(n: &Noodle, mouth: V2, size: f32) -> Page {
    let t = n.t;
    let full_h = 21.0 * size;
    let pull = smooth(0.0, 0.55, t);
    let tail = n.from.lerp(mouth, smooth(0.35, 1.0, t));
    let head = n.from.lerp(mouth, smooth(0.0, 0.32, t));
    let d = mouth - n.from;
    let axis = if d.len() > 4.0 { d.norm() } else { v(0.0, 1.0) };
    let axis = v(0.0, 1.0).lerp(axis, smooth(0.0, 0.25, t)).norm();
    let mut pts = [V2::ZERO; 9];
    let mut half = [0.0; 9];
    let side = v(-axis.y, axis.x);
    let body = full_h * (1.0 - smooth(0.7, 1.0, t));
    let (a, b) = (tail - axis * body, head + axis * (full_h * (1.0 - pull)));
    for i in 0..9 {
        let u = i as f32 / 8.0;
        let wave = (u * 9.0 - t * 26.0).sin() * 5.0 * pull * (1.0 - u) * (1.0 - smooth(0.75, 1.0, t));
        pts[i] = a.lerp(b, u) + side * (wave * size);
        let thin = lerp(1.0, 0.14, smooth(0.0, 0.75, u * 0.8 + pull * 0.7 - 0.25) * pull);
        half[i] = 15.5 * size * thin * (1.0 - 0.6 * smooth(0.8, 1.0, t));
    }
    Page { pts, half, food: n.food.colour(), len: a.dist(b), alpha: 1.0 - smooth(0.97, 1.0, t) }
}

impl Page {
    /// Signed distance, position along it in units, and position across it from -1 to 1.
    fn at(&self, p: V2) -> (f32, f32, f32) {
        let mut best = (f32::MAX, 0.0, 0.0);
        for i in 0..8 {
            let (a, b) = (self.pts[i], self.pts[i + 1]);
            let ab = b - a;
            let l = ab.len().max(1e-3);
            let dir = ab * (1.0 / l);
            let d = p - a;
            let along = d.dot(dir);
            let across = d.x * -dir.y + d.y * dir.x;
            let u = clamp01(along / l);
            let h = lerp(self.half[i], self.half[i + 1], u);
            let over = if i == 0 && along < 0.0 {
                -along
            } else if i == 7 && along > l {
                along - l
            } else if along < 0.0 || along > l {
                // Neighbouring pieces overlap a little so a bend never shows a crack.
                (along - along.clamp(0.0, l)).abs() - h * 0.3
            } else {
                -1.0e3
            };
            let dist = (across.abs() - h).max(over);
            if dist < best.0 {
                best = (dist, (i as f32 + u) / 8.0 * self.len, across / h.max(0.1));
            }
        }
        best
    }
}

/// The area the body covers, without anything that sticks out.
fn body_bounds(s: &Shot) -> Rect {
    let mut r = Rect::empty_at(s.frame.c);
    for p in &s.rim {
        r.include(*p, 3.0);
    }
    for p in &s.curl {
        r.include(*p, 8.0);
    }
    for p in &s.feet {
        r.include(*p, 9.0);
    }
    for d in &s.drops {
        r.include(d.shown, d.r + 4.0);
    }
    if let Some(t) = &s.twin {
        r.include(t.pos, t.r + 8.0);
    }
    if let Some(n) = &s.noodle {
        r.include(n.from, 38.0);
    }
    for k in &s.rings {
        r.include(k.pos, 26.0);
    }
    if s.pose.gape > 0.02 {
        r.include(s.frame.c, 52.0 * s.pose.gape + 20.0);
    }
    if s.bubble > 0.0 {
        r.include(s.frame.c, 40.0);
    }
    if s.glow > 0.0 {
        r.include(s.curl[CURL - 1], 26.0);
    }
    r.include(s.base + s.normal * -5.0, 4.0);
    r
}

/// The area this moment covers, in the same units as the screen.
pub fn bounds(s: &Shot) -> Rect {
    reach(s, &limbs(s))
}

fn reach(s: &Shot, limbs: &[Limb]) -> Rect {
    let mut r = body_bounds(s);
    if !s.shape.is_ink() {
        let mut add = |b: Rect| {
            r.include(v(b.x0, b.y0), 0.0);
            r.include(v(b.x1, b.y1), 0.0);
        };
        limbs.iter().for_each(|l| add(l.bounds(3.0)));
        sail_bounds(s, limbs).into_iter().for_each(&mut add);
        s.shape.ruff.iter().for_each(|x| add(ruff_bounds(s, x)));
    }
    if let Some(pot) = &s.pot {
        let b = pot.bounds(s);
        r.include(v(b.x0, b.y0), 0.0);
        r.include(v(b.x1, b.y1), 0.0);
    }
    r
}

/// Further from the body than anything looks.
const AWAY: f32 = 1000.0;

/// The pixels the body can touch, as first and one past the last.
#[derive(Clone, Copy)]
struct Room {
    x: (usize, usize),
    y: (usize, usize),
}

impl Painter {
    pub fn draw(&mut self, s: &Shot, scale: f32, out: &mut Canvas) {
        let limbs = limbs(s);
        let r = reach(s, &limbs);
        let x = (r.x0 * scale).floor() as i32 - 2;
        let y = (r.y0 * scale).floor() as i32 - 2;
        let w = ((r.x1 * scale).ceil() as i32 + 2 - x).clamp(1, 4000) as usize;
        let h = ((r.y1 * scale).ceil() as i32 + 2 - y).clamp(1, 4000) as usize;
        out.reset(x, y, w, h);
        self.draw_with(s, &limbs, scale, out);
    }

    /// Draws over whatever part of the scene the canvas covers.
    pub fn draw_into(&mut self, s: &Shot, scale: f32, out: &mut Canvas) {
        self.draw_with(s, &limbs(s), scale, out);
    }

    fn draw_with(&mut self, s: &Shot, limbs: &[Limb], scale: f32, out: &mut Canvas) {
        let (w, h) = (out.w, out.h);
        let k = 1.0 / scale;
        let shape = Outline::new(&s.rim);
        let size = s.size;
        let up = (s.rim[0] - s.frame.c).norm();
        let clen = clamp01(s.pose.curl_len * 1.4);
        let lock = Curl::new(s, up, clen * size, scale);
        let right = v(-s.normal.y, s.normal.x);
        let across = v(-s.up.y, s.up.x);
        let drops: Vec<(V2, f32)> = s.drops.iter().map(|d| (d.shown, d.r * smooth(0.0, 0.14, d.life))).collect();

        let (ox, oy) = (out.x as f32, out.y as f32);
        let world = |i: usize, j: usize| v((ox + i as f32 - 0.5) * k, (oy + j as f32 - 0.5) * k);
        let joined: Vec<(Bones, Rect)> = limbs.iter().filter(|l| l.joined).map(|l| (Bones::new(l), l.bounds(9.0))).collect();
        let line = mix(outline_colour(s.shape), RIM_LIGHT, s.melt);
        let is_ink = s.shape.is_ink();
        let has_feet = s.legs > 0.02 && s.shape.feet.is_some();
        let foot = |n: usize, p: V2| {
            let q = s.feet[n] + s.up * (3.2 * size) - p;
            if q.x.abs() > 16.0 || q.y.abs() > 14.0 {
                return 9.0;
            }
            let toe = if n == 0 { -1.0 } else { 1.0 };
            let grow = size * s.legs;
            let a = v((q.dot(across) + toe * 0.8) / (7.4 * s.shape.feet_size), q.dot(s.up) / 4.4) * (1.0 / grow);
            (a.len() - 1.0) * 4.6 * grow
        };
        let (curls, deep) = s.shape.fluff;
        let probe = |p: V2| -> (f32, f32) {
            let mut d = shape.distance(p);
            let mut tip = 0.0;
            if curls > 0.0 && d.abs() < deep + 6.0 {
                let q = p - s.frame.c;
                let a = atan2(q.dot(right), q.dot(s.normal));
                d -= deep * size * ((a * curls * 0.5).cos().abs().sqrt() - 0.62);
            }
            for (l, room) in &joined {
                if d > -9.0 && room.contains(p) {
                    d = smin(d, l.distance(p), 3.2);
                }
            }
            if is_ink && clen > 0.12 && d > -14.0 && lock.room().contains(p) {
                let c;
                (c, tip) = lock.distance(p);
                tip *= smooth(-6.0, 6.0, d - c);
                d = smin(d, c, 9.0 * size);
            }
            let near_edge = d > -8.0;
            if has_feet && near_edge {
                for n in 0..2 {
                    let f = foot(n, p);
                    if f < 8.9 {
                        d = smin(d, f, 2.6 * size);
                    }
                }
            }
            for (c, r) in &drops {
                let q = p.dist(*c) - r;
                if q < 9.0 {
                    d = smin(d, q, 5.0);
                }
            }
            if let Some(t) = &s.twin {
                d = smin(d, twin_distance(t, p, s.normal, right), 9.0);
            }
            (d, tip)
        };
        let bare = page_free(s);
        // Wide wings leave a lot of canvas that the body never reaches.
        let room = if is_ink || !bare {
            Room { x: (0, w), y: (0, h) }
        } else {
            let mut b = body_bounds(s);
            for l in limbs.iter().filter(|l| l.joined) {
                let l = l.bounds(0.0);
                b.include(v(l.x0, l.y0), 0.0);
                b.include(v(l.x1, l.y1), 0.0);
            }
            for side in [-31.0, 31.0] {
                b.include(s.base + right * (side * s.pose.wide * size), 4.0);
            }
            let b = b.grow(9.0);
            let span = |from: f32, to: f32, at: f32, most: usize| {
                let k = |x: f32| (x * scale - at).clamp(0.0, most as f32) as usize;
                (k(from), k(to))
            };
            Room { x: span(b.x0, b.x1, ox, w), y: span(b.y0, b.y1, oy, h) }
        };
        self.measure(w + 2, h + 2, room, k, world, probe);
        // Tips are too thin to be guessed from their neighbours.
        let tips = joined.iter().map(|(_, room)| {
            let b = room.grow(-7.0);
            let across = |from: f32, to: f32, at: f32, most: usize| {
                let k = |x: f32| (x * scale - at).clamp(0.0, most as f32) as usize;
                k(from)..k(to) + 1
            };
            (across(b.x0, b.x1, ox, w + 1), across(b.y0, b.y1, oy, h + 1))
        });
        let tips: Vec<_> = tips.collect();
        for (n, (x, y)) in tips.iter().enumerate() {
            for j in y.clone() {
                for i in x.clone() {
                    let at = j * (w + 2) + i;
                    let done = || tips[..n].iter().any(|(x, y)| x.contains(&i) && y.contains(&j));
                    if (-4.0..7.0).contains(&self.field[at]) && !done() {
                        self.field[at] = probe(world(i, j)).0;
                    }
                }
            }
        }
        if !is_ink {
            paint_behind(s, limbs, line, scale, &self.field, out);
        }

        self.soften(w + 2, room, (1.7 * scale * size).round().max(1.0) as usize);

        let gape = clamp01(s.pose.gape);
        let page = s.noodle.as_ref().map(|n| page(n, s.frame.to_world(v(0.0, -7.0)), size));
        let mut pelt = self.pelt.take().filter(|p| std::ptr::eq(p.shape, s.shape)).unwrap_or_else(|| Pelt::new(s.shape));
        let face = Face::new(s, &pelt);
        let origin = s.frame.to_local(V2::ZERO);
        let (qx, qy) = (s.frame.to_local(v(1.0, 0.0)) - origin, s.frame.to_local(v(0.0, 1.0)) - origin);
        let coat = (!is_ink).then(|| {
            let spot = |e: &Eye| EyeSpot { at: e.c, narrow: e.narrow, show: e.show };
            Coat::new(&mut pelt, s, [spot(&face.eyes[0]), spot(&face.eyes[1])], scale)
        });
        let shine = v(-0.52 * s.shape.half_width(13.0 * s.shape.build.tall), 14.5 * s.shape.build.tall);
        let tilt = 0.62f32.sin_cos();
        let sock = s.shape.feet.unwrap_or(s.shape.coat);
        let lip = if is_ink { [0.42, 0.48, 0.9] } else { s.shape.coat.map(|x| x * 0.42) };
        let light = v(-0.54, -0.84);
        let stained = if is_ink { s.stains[0].1 } else { 0.0 };
        let dw = w / 2 + 2;
        if stained > 0.01 {
            self.dyes.clear();
            for j in 0..h / 2 + 2 {
                for i in 0..dw {
                    let near = self.field[(j * 2 + 1).min(h + 1) * (w + 2) + (i * 2 + 1).min(w + 1)] < 4.0 * k + 1.0;
                    self.dyes.push(if near {
                        let p = world(i * 2 + 1, j * 2 + 1);
                        let q = origin + qx * p.x + qy * p.y;
                        let c = dye(q, clamp01((q.y + 26.0) / 60.0), s);
                        [c[0], c[1], c[2], wisps(q, s)]
                    } else {
                        [0.0; 4]
                    });
                }
            }
        }
        let lead = if s.stains[0].1 > 0.0 { s.stains[0].0 } else { [0.36, 0.45, 0.95] };

        let mut hues = std::mem::take(&mut self.hues);
        hues.resize(w, [0.0; 3]);
        for j in room.y.0..room.y.1 {
            if let Some(coat) = &coat {
                let row = &self.field[beside(w, 0, j)..];
                let spot = |i: usize| {
                    let p = world(i + 1, j + 1);
                    (i, origin + qx * p.x + qy * p.y)
                };
                let light = |at: &[usize], q: &[V2; RUN], c: &mut [Run; 3]| {
                    let depth = run(|n| at.get(n).map_or(0.0, |i| (-row[*i]).max(0.0)));
                    let slope = |n: usize| {
                        let Some(i) = at.get(n) else { return V2::ZERO };
                        let at = beside(w, *i, j);
                        v(self.soft[at + 1] - self.soft[at - 1], self.soft[at + w + 2] - self.soft[at - w - 2])
                    };
                    let slope: [V2; RUN] = std::array::from_fn(slope);
                    if has_feet && q.iter().any(|q| q.y < -10.0) {
                        let f = run(|n| {
                            let Some(i) = at.get(n).filter(|_| q[n].y < -10.0) else { return 9.0 };
                            let p = world(i + 1, j + 1);
                            foot(0, p).min(foot(1, p))
                        });
                        lay(c, sock, &run(|n| smooth(0.6, -0.6, f[n])));
                        let crease = run(|n| 1.0 - 0.18 * (smooth(2.4, 0.2, f[n]) * smooth(-1.2, 0.2, f[n]) * smooth(0.0, 2.0, depth[n])));
                        for c in c.iter_mut() {
                            *c = run(|n| c[n] * crease[n]);
                        }
                    }
                    if s.melt > 0.0 {
                        lay(c, crate::shapes::blot().coat, &[s.melt; RUN]);
                    }
                    let [r, g, b] = c;
                    for n in 0..RUN {
                        let [nx, ny, nz] = normal(slope[n] * (0.5 * scale), depth[n] / (17.0 * size));
                        [r[n], g[n], b[n]] = lit([r[n], g[n], b[n]], nx, ny, nz, 0.0);
                    }
                    // One clean highlight, whatever grows out of the head.
                    let bright = run(|n| {
                        let g = v(q[n].x - shine.x, q[n].y - shine.y);
                        let g = v(g.x * tilt.1 + g.y * tilt.0, g.y * tilt.1 - g.x * tilt.0);
                        1.0 - smooth(0.55, 1.0, v(g.x / 7.4, g.y / 3.3).len())
                    });
                    lay(c, [1.0; 3], &run(|n| bright[n] * 0.62 * s.shape.gloss));
                    lay(c, [1.0, 0.95, 0.75], &[s.glow * 0.25; RUN]);
                };
                coat.fill((room.x.0..room.x.1).filter(|i| row[*i] * scale < 0.5).map(spot), light, &mut hues);
            }
            for i in room.x.0..room.x.1 {
                let at = beside(w, i, j);
                let d = self.field[at];
                let p = world(i + 1, j + 1);
                let q = p - s.base;
                let near_floor = s.shadow > 0.0 && q.dot(s.normal).abs() < 3.6;
                if bare && d > 1.6 && !near_floor {
                    continue;
                }
                let mut px = Px::NONE;

                if near_floor {
                    let a = v(q.dot(right) / (30.0 * s.pose.wide * size), q.dot(s.normal) / 3.6);
                    let l = a.dot(a);
                    if l < 1.0 {
                        px.over([0.0, 0.0, 0.03], 0.34 * (1.0 - l) * s.shadow);
                    }
                }

                let cov = clamp01(0.5 - d * scale);
                let halo = clamp01(1.55 - d) * clamp01(d * scale + 1.0);
                if halo > 0.0 && cov < 1.0 {
                    px.over(line, halo.min(1.0) * 0.62);
                }
                if cov > 0.0 {
                    let depth = (-d).max(0.0);
                    let q = origin + qx * p.x + qy * p.y;
                    let c = if !is_ink {
                        hues[i]
                    } else {
                        let slope = v(self.soft[at + 1] - self.soft[at - 1], self.soft[at + w + 2] - self.soft[at - w - 2]);
                        let [nx, ny, nz] = normal(slope * (0.5 * scale), depth / (17.0 * size));
                        let high = clamp01((q.y + 26.0) / 60.0);
                        let mut glow = EDGE;
                        let mut lit = [0.36, 0.46, 1.0];
                        let mut wisp = 0.0;
                        if stained > 0.01 {
                            let at = j / 2 * dw + i / 2;
                            let (u, t) = ((i & 1) as f32 * 0.5, (j & 1) as f32 * 0.5);
                            let [a, b, c, d] = [&self.dyes[at], &self.dyes[at + 1], &self.dyes[at + dw], &self.dyes[at + dw + 1]];
                            let k: [f32; 4] = std::array::from_fn(|n| lerp(lerp(a[n], b[n], u), lerp(c[n], d[n], u), t));
                            wisp = k[3];
                            let k = [k[0], k[1], k[2]];
                            glow = mix(EDGE, [k[0] * 0.72, k[1] * 0.72, k[2] * 0.72], stained * 0.9);
                            lit = mix(lit, k, stained * 0.95);
                        }
                        let mut c = mix(CORE, glow, 0.10 + 0.20 * high + 0.62 * (1.0 - nz) * (1.0 - nz).sqrt());
                        if stained > 0.01 {
                            c = mix(c, lit, 0.30 * stained * wisp * nz * (1.0 - 0.5 * high));
                        }
                        let tip = self.tip[at];
                        if tip > 0.0 {
                            c = mix(c, lead, (0.5 + 0.35 * stained) * tip * tip.sqrt().sqrt());
                        }
                        if s.glow > 0.0 {
                            c = mix(c, [1.0, 0.95, 0.75], s.glow * (0.12 + 0.6 * tip));
                        }
                        let toward = nx * light.x + ny * light.y;
                        let gloss = (toward * 0.80 + nz * 0.60).max(0.0);
                        if gloss > 0.5 {
                            let g2 = gloss * gloss;
                            c = add(c, [0.62, 0.7, 1.0], 0.22 * g2 * g2 * g2 * gloss);
                            c = mix(c, [0.94, 0.97, 1.0], smooth(0.965, 0.988, gloss) * 0.93);
                        }
                        let under = (nx * 0.42 + ny * 0.8).max(0.0) * (1.0 - nz);
                        c = add(c, lit, 0.75 * under);
                        c
                    };
                    let thin = if is_ink { lerp(0.88, 1.0, smooth(0.0, 4.0, depth)) } else { 1.0 };
                    px.over(c, cov * thin);

                    if !is_ink {
                        face.muzzle(&mut px, q, cov, scale);
                    }
                    if gape > 0.02 {
                        self::mouth(&mut px, q, gape, s, cov, lip);
                    }
                    if !is_ink {
                        face.nose(&mut px, q, cov, scale);
                    }
                    face.paint(&mut px, q, cov, scale);
                    if let Some(t) = &s.twin {
                        twin_eyes(&mut px, t, p, s, cov);
                    }
                }

                if let Some(g) = &page {
                    paint_page(&mut px, g, p, scale);
                }
                if s.bubble > 0.0 {
                    let r = (3.0 + 5.5 * s.bubble) * size;
                    let side = if s.curl[2].x > s.frame.c.x { -1.0 } else { 1.0 };
                    let c = s.frame.to_world(v(side * 13.0, -8.0)) + v(side * r * 0.8, r * 0.1);
                    let q = p.dist(c) - r;
                    if q < 1.0 {
                        let edge = clamp01(1.0 - (q + 0.6).abs() * 0.9);
                        px.over([0.75, 0.84, 1.0], 0.16 * clamp01(0.5 - q * scale) + 0.6 * edge);
                        let g = p.dist(c + v(-r * 0.36, -r * 0.4)) - r * 0.16;
                        px.over([1.0; 3], 0.9 * clamp01(0.5 - g * scale));
                    }
                }
                for ring in &s.rings {
                    let r = 5.0 + ring.age * 34.0;
                    let q = (p.dist(ring.pos) - r).abs();
                    let a = clamp01(1.4 - q) * (1.0 - ring.age / 0.6);
                    px.over([0.72, 0.8, 1.0], a * 0.85);
                }
                if px.0[3] > 0.0 {
                    px.onto(&mut out.px[j * w + i]);
                }
            }
        }
        (self.pelt, self.hues) = (Some(pelt), hues);
        if !s.shape.is_ink() {
            if s.shape.sails.iter().any(Sail::is_hat) {
                paint_sails(s, limbs, Sail::is_hat, line, scale, |_| false, out);
                // The eyes stay in front of a brim, also when they are pushed up under it.
                for e in &face.eyes {
                    let c = s.frame.to_world(e.c);
                    let r = (e.rx.max(e.ry) + 3.0) * s.frame.ax.len().max(s.frame.ay.len());
                    let span = |at: f32, from: i32, most: usize| {
                        let k = |x: f32| ((x * scale) as i32 - from).clamp(0, most as i32) as usize;
                        k(at - r)..k(at + r)
                    };
                    for j in span(c.y, out.y, h) {
                        for i in span(c.x, out.x, w) {
                            let p = world(i + 1, j + 1);
                            let cov = clamp01(0.5 - self.field[(j + 1) * (w + 2) + i + 1] * scale);
                            let mut px = Px::NONE;
                            face.eye(e, &mut px, origin + qx * p.x + qy * p.y, cov, scale);
                            if px.0[3] > 0.0 {
                                px.onto(&mut out.px[j * w + i]);
                            }
                        }
                    }
                }
            }
            let front: Vec<&Limb> = limbs.iter().filter(|l| l.front && !l.joined).collect();
            paint_limbs(&front, line, scale, s.shape.gloss, &self.field, true, out);
            paint_sails(s, limbs, |f| f.front && !f.is_hat(), line, scale, |_| false, out);
        }
        if let Some(pot) = &s.pot {
            crate::pot::paint(pot, s, scale, out);
        }
    }

    /// Fills in distances. They change so evenly that every second pixel is enough
    /// near an edge and every fourth elsewhere. The rest are blended.
    fn measure(&mut self, w: usize, h: usize, room: Room, k: f32, world: impl Fn(usize, usize) -> V2, probe: impl Fn(V2) -> (f32, f32)) {
        const UNKNOWN: (f32, f32) = (f32::MAX, 0.0);
        let mean = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
        let (gw, gh) = (w.div_ceil(4) * 2 + 1, h.div_ceil(4) * 2 + 1);
        // Whole squares of four, one field pixel wider than the room on each side.
        let part = |r: (usize, usize), most: usize| (r.0 / 4 * 2, ((r.1 + 2).div_ceil(4) * 2 + 1).min(most));
        let ((i0, i1), (j0, j1)) = (part(room.x, gw), part(room.y, gh));
        let g = &mut self.coarse;
        g.clear();
        g.resize(gw * gh, UNKNOWN);
        for j in (j0..j1).step_by(2) {
            for i in (i0..i1).step_by(2) {
                g[j * gw + i] = probe(world(i * 2, j * 2));
            }
        }
        for j in (j0 + 1..j1).step_by(2) {
            for i in (i0 + 1..i1).step_by(2) {
                let at = j * gw + i;
                let c = [g[at - gw - 1], g[at - gw + 1], g[at + gw - 1], g[at + gw + 1]];
                let plain = c.iter().all(|c| c.0 > 3.8 * k + 1.6) || c.iter().all(|c| c.0 < -3.8 * k - 0.6);
                let sides = [(at - gw, c[0], c[1]), (at - 1, c[0], c[2]), (at + 1, c[1], c[3]), (at + gw, c[2], c[3])];
                for (n, a, b) in sides {
                    if plain && g[n] == UNKNOWN {
                        g[n] = mean(a, b);
                    } else if !plain {
                        g[n] = probe(world(n % gw * 2, n / gw * 2));
                    }
                }
                g[at] = if plain { mean(mean(c[0], c[1]), mean(c[2], c[3])) } else { probe(world(i * 2, j * 2)) };
            }
        }
        self.field.clear();
        self.tip.clear();
        self.field.resize(w * h, AWAY);
        self.tip.resize(w * h, 0.0);
        let ends = |a: usize, b: usize, most: usize| a * 2..((b - 1) * 2 + 1).min(most);
        for j in ends(j0, j1, h) {
            let (top, low) = (&g[j / 2 * gw..][..gw], &g[j.div_ceil(2) * gw..][..gw]);
            let (field, tip) = (&mut self.field[j * w..][..w], &mut self.tip[j * w..][..w]);
            for i in ends(i0, i1, w) {
                let (a, b) = (i / 2, i.div_ceil(2));
                (field[i], tip[i]) = mean(mean(top[a], top[b]), mean(low[a], low[b]));
            }
        }
    }

    fn soften(&mut self, w: usize, room: Room, r: usize) {
        // One field pixel wider than the room on each side.
        let (x, y) = (room.x.0..room.x.1 + 2, room.y.0..room.y.1 + 2);
        let (across, down) = (x.len(), y.len());
        let share = (2 * r + 1) as f32;
        self.soft.resize(self.field.len(), 0.0);
        // Along each row first, into a sheet as wide as the room.
        let mut sheet = std::mem::take(&mut self.row);
        sheet.resize(across * down, 0.0);
        for (line, j) in sheet.chunks_exact_mut(across).zip(y.clone()) {
            let from = &self.field[j * w..][x.clone()];
            let at = |i: usize| from[i.min(across - 1)].min(6.0);
            let mut sum = (0..=r).map(at).sum::<f32>() + at(0) * r as f32;
            for (i, slot) in line.iter_mut().enumerate() {
                *slot = sum / share;
                sum += at(i + r + 1) - at(i.saturating_sub(r));
            }
        }
        // Then down all columns at once.
        let row = |j: usize| &sheet[j.min(down - 1) * across..][..across];
        self.sums.clear();
        self.sums.resize(across, 0.0);
        for j in 0..=r {
            self.sums.iter_mut().zip(row(j)).for_each(|(sum, d)| *sum += d);
        }
        self.sums.iter_mut().zip(row(0)).for_each(|(sum, d)| *sum += d * r as f32);
        for j in 0..down {
            let to = &mut self.soft[(y.start + j) * w..][x.clone()];
            let (next, last) = (row(j + r + 1), row(j.saturating_sub(r)));
            for (((slot, sum), a), b) in to.iter_mut().zip(&mut self.sums).zip(next).zip(last) {
                *slot = *sum / share;
                *sum += a - b;
            }
        }
        self.row = sheet;
    }

    /// Footprints, drawn separately because they stay behind.
    pub fn draw_marks(&mut self, marks: &[Mark], scale: f32, out: &mut Canvas) {
        let k = 1.0 / scale;
        for m in marks {
            let r = m.r + 3.0;
            let x0 = (((m.pos.x - r) * scale) as i32 - out.x).max(0);
            let x1 = (((m.pos.x + r) * scale) as i32 + 1 - out.x).min(out.w as i32);
            let y0 = (((m.pos.y - r) * scale) as i32 - out.y).max(0);
            let y1 = (((m.pos.y + r) * scale) as i32 + 1 - out.y).min(out.h as i32);
            let (sin, cos) = m.tilt.sin_cos();
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = v((x + out.x) as f32 + 0.5, (y + out.y) as f32 + 0.5) * k - m.pos;
                    let q = v(p.x * cos + p.y * sin, p.y * cos - p.x * sin);
                    let rough = (noise(q.x * 0.4 + m.pos.x, q.y * 0.4 + m.pos.y) - 0.5) * 0.3;
                    let d = (v(q.x / m.r, q.y / (m.r * 0.6)).len() - 1.0 + rough) * m.r * 0.7;
                    let a = clamp01(0.5 - d * scale) * m.alpha() * 0.88;
                    if a <= 0.0 {
                        continue;
                    }
                    let edge = clamp01(1.0 + d * 0.7);
                    let mut px = Px::NONE;
                    px.over(m.tint.map_or(mix(CORE, EDGE, 0.25 + edge * 0.35), |t| mix(t.map(|x| x * 0.8), t, edge)), a);
                    let shine = clamp01(1.0 - (q - v(-1.6, -0.9)).len() * 0.8) * m.wet();
                    px.over([0.9, 0.94, 1.0], shine * a);
                    out.px[y as usize * out.w + x as usize] = px.pack();
                }
            }
        }
    }
}

/// Which way the body faces, from how the distance changes there. `deep` is 1 where
/// it is flat.
#[inline(always)]
fn normal(slope: V2, deep: f32) -> [f32; 3] {
    let t = clamp01(deep);
    let g = slope.clamp_len(1.0) * ((1.0 - t) * (1.0 - t).sqrt().sqrt());
    [g.x, g.y, (1.0 - g.dot(g).min(0.98)).sqrt()]
}

/// A soft line around the edge. Pale on dark coats and dark on pale ones, so it
/// shows up on any background.
fn outline_colour(shape: &Shape) -> C3 {
    if shape.is_ink() {
        return RIM_LIGHT;
    }
    let c = shape.coat;
    let bright = c[0] * 0.3 + c[1] * 0.6 + c[2] * 0.1;
    if bright > 0.38 {
        c.map(|x| x * x * 0.42)
    } else {
        c.map(|x| 0.62 + x * 0.38)
    }
}

/// The tail is always furthest back, then the collar, then ears and wings.
fn paint_behind(s: &Shot, limbs: &[Limb], line: C3, scale: f32, body: &[f32], out: &mut Canvas) {
    let gloss = s.shape.gloss;
    let behind: Vec<&Limb> = limbs.iter().filter(|l| !l.front && !l.joined).collect();
    let tails = behind.iter().take_while(|l| l.group == 0).count();
    paint_limbs(&behind[..tails], line, scale, gloss, body, false, out);
    paint_sails(s, limbs, |f| !f.front, line, scale, |i| body[i] < -0.75, out);
    if let Some(r) = &s.shape.ruff {
        paint_ruff(s, r, line, scale, gloss, body, out);
    }
    paint_limbs(&behind[tails..], line, scale, gloss, body, false, out);
}

/// Nothing is drawn away from the body itself.
fn page_free(s: &Shot) -> bool {
    s.noodle.is_none() && s.bubble <= 0.0 && s.rings.is_empty()
}

pub fn marks_bounds(marks: &[Mark]) -> Option<Rect> {
    let first = marks.first()?;
    let mut r = Rect::empty_at(first.pos);
    for m in marks {
        r.include(m.pos, m.r + 4.0);
    }
    Some(r)
}

/// The colour of the dye at a point, drifting slowly. Favourite food at the top,
/// second at the bottom, third between.
fn dye(q: V2, high: f32, s: &Shot) -> C3 {
    let t = s.time * 0.11;
    let sway = noise(q.x * 0.045 + t + 7.0, q.y * 0.045 - t) - 0.5;
    let h = clamp01(high + sway * 0.7);
    let [a, b, c] = s.stains;
    let kb = (b.1 / (a.1 + 0.001)).min(1.0);
    let kc = (c.1 / (a.1 + 0.001)).min(1.0);
    let low = mix(a.0, b.0, kb * smooth(0.62, 0.20, h));
    mix(low, c.0, kc * hump(0.38, 0.74, h) * 0.8)
}

/// Thin threads of dye that have not finished mixing.
fn wisps(q: V2, s: &Shot) -> f32 {
    let t = s.time * 0.09;
    let u = q * 0.05 + s.slosh * 0.12;
    let w = v(noise(u.x + t, u.y + 3.0) - 0.5, noise(u.x + 40.0, u.y - t) - 0.5);
    let n = noise(u.x * 1.3 + w.x * 3.2 + 11.0, u.y * 1.3 + w.y * 3.2 - t);
    let thread = 1.0 - ((n - 0.5).abs() * 5.0).min(1.0);
    thread * thread * (3.0 - 2.0 * thread)
}

struct Eye {
    c: V2,
    rx: f32,
    ry: f32,
    side: f32,
    /// How much narrower it looks when it is round the side.
    narrow: f32,
    show: f32,
}

struct Face {
    eyes: [Eye; 2],
    look: V2,
    pupil: f32,
    open: f32,
    squint: f32,
    brow: f32,
    line: f32,
    smile: f32,
    mouth: V2,
    alpha: f32,
    gape: f32,
    /// The middle of the face. How far round it is, how narrow it looks and how
    /// much of it can be seen.
    side: f32,
    narrow: f32,
    show: f32,
    /// Less than 1 while cheeks and nose sink into the ink.
    painted: f32,
    /// Keeps the nose its own shape when the body is squashed.
    keep: V2,
    has: Look,
    ink: C3,
    lash: C3,
}

impl Face {
    fn new(s: &Shot, pelt: &Pelt) -> Face {
        let p = &s.pose;
        let gape = clamp01(p.gape);
        // Eyes keep their own shape when the body is squashed flat or stretched.
        let sx = s.frame.ax.len().max(0.2) / s.size;
        let sy = s.frame.ay.len().max(0.2) / s.size;
        let keep = |k: f32| k.powf(-0.62);
        let a = s.yaw + p.turn * 0.55;
        let has = s.shape.look;
        let y = 5.0 + p.face_y + p.look_y * 2.0 + gape * 11.0 + has.eye_lift;
        let one = has.eyes == Eyes::One;
        let big = has.eye_size * if one { 1.75 } else { 1.0 };
        let reach = (s.shape.half_width(5.0 + has.eye_lift * 0.5) * 0.93).min(23.5);
        let eye = |side: f32| {
            let b = a + if one { 0.0 } else { side * 0.42 * has.eye_gap };
            let show = smooth(0.02, 0.4, b.cos());
            let narrow = lerp(0.35, 1.0, clamp01(b.cos() * 1.15));
            let rx = 6.4 * big * p.eye * keep(sx) * narrow;
            let mut x = b.sin() * reach * lerp(1.0, 1.1, gape) + p.look_x * 1.8;
            if !s.shape.is_ink() {
                // Eyes stay whole on a round head and slide along its edge.
                let room = (s.shape.half_width(y.min(12.0)) - rx - 1.2).max(2.0);
                x = x.clamp(-room, room);
            }
            Eye {
                c: v(x, y),
                rx,
                narrow,
                ry: 7.9 * big * p.eye * keep(sy) * lerp(1.0, 0.8, gape),
                side: if one { 0.0 } else { side },
                show: if one && side > 0.0 { 0.0 } else { show },
            }
        };
        let show = smooth(0.0, 0.3, a.cos());
        let beak = s.shape.parts.iter().any(|p| p.forward && p.turn == 0.0 && p.y < 6.0);
        let (ink, lash) = face_lines(pelt);
        Face {
            eyes: [eye(-1.0), eye(1.0)],
            look: v(p.look_x, p.look_y),
            pupil: p.pupil,
            open: p.open.clamp(0.0, 1.1),
            squint: clamp01(p.squint),
            brow: p.brow,
            line: if beak { 0.0 } else { clamp01(p.mouth).max(if has.teeth.is_some() { 0.85 } else { 0.0 }) * (1.0 - smooth(0.02, 0.09, gape)) * if s.shape.is_ink() { 1.0 } else { show } },
            smile: p.smile,
            mouth: v(a.sin() * 19.0 + p.look_x * 1.5, -6.5 + p.face_y + p.look_y - if has.muzzle.is_some() { 1.2 } else { 0.0 }),
            alpha: s.face,
            gape,
            side: a.sin(),
            narrow: lerp(0.4, 1.0, a.cos().max(0.0)),
            show: show * (1.0 - s.melt),
            painted: 1.0 - s.melt,
            keep: v(keep(sx), keep(sy)),
            has,
            ink,
            lash,
        }
    }

    fn paint(&self, px: &mut Px, q: V2, cov: f32, scale: f32) {
        if self.alpha <= 0.0 {
            return;
        }
        let aa = scale.max(0.6);
        for e in &self.eyes {
            self.eye(e, px, q, cov, scale);
        }
        if self.line > 0.02 {
            let d = q - self.mouth;
            let half = lerp(2.4, 5.2, self.smile.abs());
            let x = d.x / half;
            if x.abs() < 1.4 && d.y.abs() < 6.0 {
                let y = (x * x - 0.45) * 3.0 * self.smile;
                let slope = (2.0 * x * 3.0 * self.smile / half).abs();
                let line = ((d.y - y).abs() / (1.0 + slope * slope).sqrt() - 0.95).max((x.abs() - 1.0) * half);
                px.over(self.ink, clamp01(0.5 - line * aa) * self.line * cov * self.alpha * 0.95);
            }
        }
    }
}

impl Face {
    fn eye(&self, e: &Eye, px: &mut Px, q: V2, cov: f32, scale: f32) {
        let aa = scale.max(0.6);
        if e.show <= 0.0 {
            return;
        }
        let d = q - e.c;
        if d.x.abs() > e.rx + 2.0 || d.y.abs() > e.ry + 2.5 {
            return;
        }
        let n = v(d.x / e.rx, d.y / e.ry);
        let ball = (n.len() - 1.0) * e.rx.min(e.ry);
        let shut = 1.0 - self.open.min(1.0);
        let slant = -self.brow * e.side * n.x * 0.42 * (1.0 - shut * 0.8);
        let brow_drop = self.brow.max(0.0) * 0.22 + (-self.brow).max(0.0) * 0.06;
        let lid = 1.08 - shut * 1.62 - brow_drop - slant - 0.10 * n.x * n.x * (1.0 - shut);
        let lower = -1.08 + self.squint * (1.28 - 0.62 * n.x * n.x) + shut * 0.62;
        let above = (n.y - lid) * e.ry;
        let below = (lower - n.y) * e.ry;
        let hidden = above.max(below);
        let ink = ball.max(hidden);
        let a = clamp01(0.5 - ink * aa) * cov * self.alpha * e.show;
        if let Some(ring) = self.has.ring {
            px.over(ring, clamp01(1.7 - ink) * clamp01(ink * aa + 0.8) * 0.75 * cov * self.alpha * e.show);
        }
        // A closed eye leaves a soft line.
        if ball < 0.5 && lid - lower < 0.34 {
            let y = (lid + lower) * 0.5 + if self.squint > 0.4 { 0.0 } else { -0.10 + 0.22 * n.x * n.x };
            let line = ((n.y - y) * e.ry).abs() - 0.85;
            let end = (n.x.abs() - 0.86) * e.rx;
            let a = clamp01(0.5 - line.max(end) * aa) * cov * self.alpha * e.show;
            px.over(self.lash, a * 0.92);
            return;
        }
        if a <= 0.0 {
            return;
        }
        let shade = smooth(-0.1, 1.2, n.y) * 0.16;
        let white = match self.has.eyes {
            Eyes::Slit(c) | Eyes::Glow(c) => c,
            _ => EYE,
        };
        px.over(mix(white, white.map(|w| w * 0.62), shade * 1.6), a);
        // Pupils are measured inside the eye, so they squash exactly as it does.
        let pr = 3.75 * self.pupil;
        let pc = v(self.look.x * (6.4 - pr * 0.72), self.look.y * (7.9 - pr * 0.9));
        let pd = v(n.x * 6.4, n.y * 7.9) - pc;
        let pupil = match self.has.eyes {
            Eyes::Slit(_) if !self.has.round => (v(pd.x * 2.1, pd.y * 0.78).len() - pr) * 0.6,
            _ => v(pd.x, pd.y * 0.92).len() - pr,
        };
        px.over(PUPIL, clamp01(0.5 - pupil * aa) * a);
        let glint = (pd - v(-pr * 0.34, pr * 0.40)).len() - pr * 0.31;
        px.over([1.0; 3], clamp01(0.5 - glint * aa) * a * 0.96);
    }

    /// Cheeks and muzzle, which the mouth opens in.
    fn muzzle(&self, px: &mut Px, q: V2, cov: f32, scale: f32) {
        let (k, has, aa) = (cov * self.alpha * self.show, &self.has, scale.max(0.6));
        if let Some(c) = has.cheeks {
            for e in &self.eyes {
                let d = q - e.c - v(e.side * 4.6 * e.narrow, -9.6 - has.eye_lift * 0.9);
                if d.x.abs() > 9.0 || d.y.abs() > 9.0 {
                    continue;
                }
                let l = v(d.x / (4.2 * e.narrow * self.keep.x), d.y / (2.8 * self.keep.y)).len();
                px.over(c, (1.0 - smooth(0.5, 1.15, l)) * 0.85 * cov * self.alpha * e.show * self.painted * (1.0 - smooth(0.1, 0.4, self.gape)));
            }
        }
        let Some(c) = has.muzzle else { return };
        let open = smooth(0.05, 0.6, self.gape);
        let r = v(lerp(has.muzzle_size.x, 25.0, open) * self.narrow * self.keep.x, lerp(has.muzzle_size.y, 20.0, open) * self.keep.y);
        let e = self.middle(q, 1.6);
        let e = v(e.x / r.x, e.y / r.y);
        if e.x.abs() > 1.2 || e.y.abs() > 1.2 {
            return;
        }
        let l = e.len();
        let a = clamp01(0.5 - (l - 1.0) * r.x.min(r.y) * aa) * k * (1.0 - smooth(0.4, 0.8, self.gape));
        if a > 0.0 {
            px.over(lit(c, e.x * l * 0.6, -e.y * l * 0.6, 1.0 - 0.3 * l * l, 0.0), a);
        }
    }

    /// From the middle of the muzzle, or this far above the mouth.
    fn middle(&self, q: V2, up: f32) -> V2 {
        q - self.mouth - v(self.side * 2.4, up * self.keep.y)
    }

    /// Nose, whiskers and teeth. The nose rides up on the lip when it eats.
    fn nose(&self, px: &mut Px, q: V2, cov: f32, scale: f32) {
        let (k, has, aa) = (cov * self.alpha * self.show, &self.has, scale.max(0.6));
        if k <= 0.0 {
            return;
        }
        // Nothing on the nose reaches this far.
        if (q.x - self.mouth.x).abs() > 26.0 || (q.y - self.mouth.y).abs() > 34.0 {
            return;
        }
        let closed = 1.0 - smooth(0.05, 0.35, self.gape);
        if let Some(c) = has.whiskers.filter(|_| closed > 0.0) {
            for side in [-1.0f32, 1.0] {
                for tilt in [0.16f32, -0.12] {
                    let d = self.middle(q, 1.6) - v(side * 8.0 * self.narrow, 0.4 + tilt * 8.0);
                    let x = d.x * side / self.narrow;
                    let line = (d.y - x * tilt).abs() - 0.42;
                    let a = clamp01(0.5 - line * aa) * smooth(0.0, 1.0, x) * smooth(11.0, 9.0, x);
                    px.over(c, a * k * closed * 0.8);
                }
            }
        }
        if let Some(n) = has.teeth.filter(|_| self.gape < 0.05) {
            let fangs = !(0.7..0.95).contains(&n);
            let half = lerp(2.4, 5.2, self.smile.abs());
            for side in [-1.0f32, 1.0] {
                let apart = if fangs { half * 0.66 } else { 1.35 };
                let top = if fangs { 0.2 } else { -0.4 };
                let d = q - self.mouth - v(side * apart * self.narrow, top * self.keep.y);
                let (long, wide) = (if fangs { 3.4 } else { 3.6 } * n * self.keep.y, 1.4 * self.narrow * self.keep.x);
                // Fangs come to a point. Front teeth are rounded, with a gap between.
                let edge = if fangs {
                    let at = wide * (1.0 - (-d.y / long).max(0.0) * 0.8);
                    (d.x.abs() - at).max(-d.y - long).max(d.y - 0.4)
                } else {
                    let round = 0.7 * self.narrow;
                    let out = v(d.x.abs() - wide * 0.8 + round, (d.y + long * 0.45).abs() - long * 0.5 + round);
                    v(out.x.max(0.0), out.y.max(0.0)).len() + out.x.max(out.y).min(0.0) - round
                };
                px.over([0.99, 0.98, 0.93], clamp01(0.5 - edge * aa) * k);
            }
        }
        let small = 1.0 - 0.3 * self.gape;
        let size = self.keep * small;
        let up = has.muzzle_size.y * 0.72;
        // The top edge of the open mouth.
        let lip = lerp(-2.0, 17.5, smooth(0.08, 1.0, self.gape)) - self.mouth.y;
        let lift = lerp(up * self.keep.y, lip.max(up * self.keep.y), smooth(0.04, 0.3, self.gape));
        let d = q - self.mouth - v(self.side * 3.4, lift);
        if d.x.abs() > 14.0 || d.y.abs() > 14.0 {
            return;
        }
        let holes = |px: &mut Px, d: V2, apart: f32, c: C3| {
            for side in [-1.0f32, 1.0] {
                let h = v((d.x / size.x - side * apart * self.narrow) / (1.45 * self.narrow), d.y / size.y / 2.0).len();
                px.over(c, clamp01(0.5 - (h - 1.0) * 1.6 * aa) * k);
            }
        };
        let (w, c) = match has.nose {
            Nose::None => return,
            Nose::Heart(w, c) | Nose::Oval(w, c) => (w, c),
            Nose::Nostrils(c) => return holes(px, d, 3.9, c),
            Nose::Snout(c, dark) => {
                let d = d + v(0.0, 2.2 * (1.0 - self.gape));
                let r = v(8.6 * self.narrow * size.x, 5.8 * size.y);
                let e = v(d.x / r.x, d.y / r.y);
                let l = e.len();
                let edge = (l - 1.0) * r.x.min(r.y);
                px.over(c.map(|x| x * 0.6), clamp01(1.4 - edge.max(0.0)) * 0.35 * k);
                px.over(lit(c, e.x * l * 0.8, -e.y * l * 0.8, 1.0 - 0.4 * l * l, 0.5), clamp01(0.5 - edge * aa) * k);
                return holes(px, d - v(0.0, 0.3), 3.0, dark);
            }
        };
        let (wide, tall) = (w * self.narrow * size.x, w * has.nose_tall * size.y);
        let y = d.y / tall;
        // A heart is an oval that narrows towards the bottom.
        let narrow = if matches!(has.nose, Nose::Heart(..)) { lerp(0.45, 1.12, smooth(-1.0, 0.5, y)) } else { 1.0 };
        let a = clamp01(0.5 - (v(d.x / (wide * narrow), y).len() - 1.0) * wide.min(tall) * aa) * k;
        px.over(c, a);
        let glint = v((d.x + wide * 0.3) / (wide * 0.36), (d.y - tall * 0.42) / (tall * 0.26)).len();
        px.over([1.0; 3], (1.0 - smooth(0.6, 1.2, glint)) * a * 0.6);
    }
}

/// Colours for the mouth and for a closed eye. Pale on dark coats and dark on
/// pale ones.
fn face_lines(pelt: &Pelt) -> (C3, C3) {
    let shape = pelt.shape;
    const PALE: C3 = [0.80, 0.84, 1.0];
    if shape.is_ink() {
        return (PALE, PALE);
    }
    let on = |c: C3| if c[0] * 0.3 + c[1] * 0.6 + c[2] * 0.1 > 0.36 { c.map(|x| x * 0.26) } else { PALE };
    let around = shape.patterns.iter().rev().find_map(|p| match p {
        Pattern::Patch(c, ..) | Pattern::Bars(c, _) => Some(*c),
        _ => None,
    });
    let cheek = |x: f32, y: f32| pelt.plain(v(x, y));
    (on(shape.look.muzzle.unwrap_or_else(|| cheek(0.0, -6.0))), on(around.unwrap_or_else(|| cheek(9.6, 5.0))))
}

fn mouth(px: &mut Px, q: V2, gape: f32, s: &Shot, cov: f32, lip: C3) {
    let small = gape < 0.12;
    let rx = if small { 2.0 + gape * 26.0 } else { lerp(4.6, 27.5, smooth(0.08, 0.95, gape)) };
    let ry = if small { 2.0 + gape * 26.0 } else { lerp(4.4, 21.0, smooth(0.08, 1.0, gape)) };
    let c = v(s.pose.turn * 6.0 + s.yaw.sin() * 16.0, lerp(-7.0, -5.0, gape));
    let d = q - c;
    let n = v(d.x / rx, d.y / ry);
    let l = (n.x.abs().powf(2.4) + n.y.abs().powf(2.2)).powf(1.0 / 2.3);
    let e = (l - 1.0) * rx.min(ry);
    let a = clamp01(0.5 - e * 1.1) * cov;
    px.over(lip, clamp01(1.3 - (e - 0.3).abs()) * cov * 0.5);
    if a <= 0.0 {
        return;
    }
    let deep = clamp01(-e / 9.0);
    px.over(if small { THROAT } else { mix(GUM, THROAT, smooth(0.0, 0.8, deep)) }, a);
    if !small {
        let t = v(d.x / (rx * 0.62), (d.y + ry * 0.92) / (ry * 0.78));
        let tongue = (t.len() - 1.0) * ry * 0.6;
        let groove = 1.0 - 0.20 * clamp01(1.0 - d.x.abs() * 0.7);
        let col = [TONGUE[0] * groove, TONGUE[1] * groove, TONGUE[2] * groove];
        px.over(mix(col, THROAT, 0.35 * smooth(-0.6, 0.3, t.y)), clamp01(0.5 - tongue) * a);
        // Small round teeth along the top, more of them the wider it opens.
        let k = smooth(0.18, 0.5, gape);
        if k > 0.0 {
            let step = 6.4;
            let slot = (d.x / step).round();
            let x = d.x - slot * step;
            let at = (slot * step / rx).abs();
            if at < 0.86 {
                let roof = ry * (1.0 - at.powf(2.4)).powf(1.0 / 2.2);
                let long = 5.4 * k * (1.0 - at * at * 0.55);
                let tooth = (v(x / 2.7, (d.y - roof) / long).len() - 1.0) * 2.7;
                px.over([0.98, 0.95, 0.88], clamp01(0.5 - tooth) * a);
            }
        }
    }
}

fn twin_distance(t: &Twin, p: V2, normal: V2, right: V2) -> f32 {
    let k = t.squash.x.clamp(0.4, 1.6);
    let q = p - t.pos;
    let a = v(q.dot(right) * k.sqrt(), q.dot(normal) / k);
    let body = a.len() - t.r;
    let bump = (v(q.dot(right) - 1.5, q.dot(normal) - t.r * k - 1.0)).len() - 3.0;
    smin(body, bump, 7.0)
}

fn twin_eyes(px: &mut Px, t: &Twin, p: V2, s: &Shot, cov: f32) {
    let right = v(-s.normal.y, s.normal.x);
    let q = p - t.pos;
    let (x, y) = (q.dot(right), q.dot(s.normal));
    let face = if (t.pos - s.frame.c).dot(right) > 0.0 { -1.0 } else { 1.0 };
    let cov = cov * smooth(24.0, 34.0, t.pos.dist(s.frame.c));
    for side in [-1.0f32, 1.0] {
        let d = v(x - side * 5.0 - face * 2.0, y - 2.5);
        let e = v(d.x / 3.3, d.y / (4.2 * t.blink.max(0.12)));
        let a = clamp01(0.5 - (e.len() - 1.0) * 3.3) * cov;
        px.over(EYE, a);
        let g = (d - v(face * 1.0, 0.2)).len() - 2.1;
        px.over(PUPIL, clamp01(0.5 - g) * a);
    }
}

fn paint_page(px: &mut Px, g: &Page, p: V2, scale: f32) {
    let (d, along, across) = g.at(p);
    if d > 2.0 {
        return;
    }
    px.over([0.05, 0.06, 0.16], clamp01(1.4 - d.max(0.0)) * 0.34 * g.alpha);
    let a = clamp01(0.5 - d * scale) * g.alpha;
    if a <= 0.0 {
        return;
    }
    let u = along / g.len.max(1.0);
    let mut c = PAPER;
    if u < 0.3 {
        c = g.food;
    } else {
        let row = (u * 13.0).fract();
        if row > 0.35 && row < 0.62 && across.abs() < 0.68 && u < 0.92 {
            c = mix(PAPER, g.food, 0.42);
        }
    }
    c = mix(c, [0.55, 0.58, 0.72], across.abs().powi(3) * 0.35);
    px.over(c, a);
}

pub fn food_colour(f: Food) -> C3 {
    f.colour()
}
