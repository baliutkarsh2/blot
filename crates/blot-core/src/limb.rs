//! Ears, horns, tails, wings and everything else that sticks out. Each is a line
//! with a thickness, lit as if it were round.

use crate::blot::Shot;
use crate::math::*;
use crate::paint::{Canvas, Px};
use crate::shape::*;

pub const DOTS: usize = 9;

#[derive(Clone, Copy, Debug)]
pub struct Limb {
    pub p: [V2; DOTS],
    pub r: [f32; DOTS],
    pub n: usize,
    pub colour: C3,
    pub tip: Option<(C3, f32)>,
    pub rings: Option<(C3, f32)>,
    /// Eaten colours, near the end.
    pub stain: Option<(C3, f32)>,
    pub joined: bool,
    pub front: bool,
    /// Lies on top of another part, so it needs no outline of its own.
    pub inlay: bool,
    /// Colour that melts into the coat towards the root.
    pub melt: bool,
    /// The points are the corners of a wing with skin between its fingers.
    pub web: bool,
    /// Limbs of one group share an outline.
    pub group: usize,
}

impl Limb {
    fn new(colour: C3) -> Limb {
        Limb {
            p: [V2::ZERO; DOTS],
            r: [0.0; DOTS],
            n: 5,
            colour,
            tip: None,
            rings: None,
            stain: None,
            joined: false,
            front: false,
            inlay: false,
            melt: false,
            web: false,
            group: 0,
        }
    }

    pub fn bounds(&self, more: f32) -> Rect {
        let mut b = Rect::empty_at(self.p[0]);
        for i in 0..self.n {
            b.include(self.p[i], self.r[i] + more);
        }
        b
    }

    /// Distance to the surface, distance to the middle line, thickness there, and
    /// how far along it is.
    pub fn at(&self, q: V2) -> (f32, V2, f32, f32) {
        if self.web {
            return self.web_at(q);
        }
        let (mut best, mut o, mut r, mut n, mut along) = (f32::MAX, V2::ZERO, 1.0, 0, 0.0);
        // Every piece has a say in how far along this is, so stripes bend evenly.
        let (mut sum, mut share) = (0.0, 0.0);
        for i in 0..self.n - 1 {
            let ab = self.p[i + 1] - self.p[i];
            let (w, long) = (q - self.p[i], ab.dot(ab).max(1e-4));
            // The nearest spot on a tapering piece lies a little towards its thick end.
            let taper = (self.r[i] - self.r[i + 1]) / long.sqrt();
            let beside = (w.x * ab.y - w.y * ab.x).abs() / long;
            let u = clamp01(w.dot(ab) / long - beside * taper / (1.0 - (taper * taper).min(0.8)).sqrt());
            let thick = lerp(self.r[i], self.r[i + 1], u);
            let off = w - ab * u;
            let near = off.dot(off);
            let weight = (1.0 / (near + 0.3)).powi(4);
            (sum, share) = (sum + weight * (i as f32 + u), share + weight);
            let d = near.sqrt() - thick;
            if d < best {
                (best, o, r, n, along) = (d, off, thick, i, u);
            }
        }
        let last = self.n - 2;
        if (n > 0 || along > 0.0) && (n < last || along < 1.0) {
            // Turn smoothly across the joints, so light runs along it unbroken.
            let way = |i: usize| (self.p[(i + 1).min(last + 1)] - self.p[i.saturating_sub(1)]).norm();
            let t = way(n).lerp(way(n + 1), along).norm();
            let side = v(-t.y, t.x);
            o = side * if side.dot(o) < 0.0 { -o.len() } else { o.len() };
        }
        (best, o, r, sum / share.max(1e-30) / (self.n - 1) as f32)
    }

    /// A polygon with a bite taken out between each pair of fingers.
    fn web_at(&self, q: V2) -> (f32, V2, f32, f32) {
        let p = &self.p[..self.n];
        let (mut near, mut inside) = (f32::MAX, false);
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            let (e, w) = (b - a, q - a);
            near = near.min((w - e * clamp01(w.dot(e) / e.dot(e).max(1e-4))).len());
            if (a.y > q.y) != (b.y > q.y) && q.x < e.x * (q.y - a.y) / e.y + a.x {
                inside = !inside;
            }
        }
        let mut d = if inside { -near } else { near } - 0.6;
        let middle = (p[0] + p[1] + p[5]) * (1.0 / 3.0);
        for i in 2..5 {
            let (a, b) = (p[i], p[i + 1]);
            let half = (b - a) * 0.5;
            let m = a + half;
            let l = half.len().max(0.1);
            let mut away = v(-half.y, half.x) * (1.0 / l);
            if away.dot(m - middle) < 0.0 {
                away = -away;
            }
            let c = m + away * (l * 0.75);
            d = d.max(l * 1.25 - q.dist(c));
        }
        let long = p[2] - p[0];
        (d, V2::ZERO, 1.0, clamp01((q - p[0]).dot(long) / long.dot(long).max(1e-3)))
    }
}

/// How far the face has turned from the front.
pub fn facing(s: &Shot) -> f32 {
    s.yaw + s.pose.turn * 0.55
}

/// Everything needed to place parts at one moment.
struct Stance {
    face: f32,
    droop: f32,
    /// Overall size, for thickness.
    k: f32,
    /// Right and up for parts. They keep most of their shape when the body is
    /// squashed flat, just like the eyes.
    ex: V2,
    ey: V2,
    /// 1 when it is nearly a puddle, so parts lie down.
    flat: f32,
    gape: f32,
}

pub fn limbs(s: &Shot) -> Vec<Limb> {
    let shape = s.shape;
    let mut out = Vec::new();
    if shape.is_ink() {
        return out;
    }
    let (sx, sy) = (s.frame.ax.len().max(0.1), s.frame.ay.len().max(0.1));
    let droop = clamp01((s.pose.curl_a - 0.15) * 1.1);
    let perk = clamp01(0.15 - s.pose.curl_a) + clamp01(s.pose.curl_len - 1.0);
    let stance = Stance {
        face: facing(s),
        droop: droop - perk * 0.8,
        k: (sx * sy).sqrt().clamp(0.45, 1.4),
        ex: s.frame.ax * (s.size.sqrt() / sx.sqrt()),
        ey: s.frame.ay * (s.size.sqrt() / sy.sqrt()),
        flat: smooth(0.6, 0.3, sy / s.size),
        gape: clamp01(s.pose.gape),
    };
    if let Some(t) = &shape.tail {
        if t.root != Root::Top {
            out.push(tail(s, t, &stance));
        }
    }
    let (sin, cos) = stance.face.sin_cos();
    if shape.look.muzzle.is_some() && sin.abs() > 0.3 && cos > 0.0 && stance.gape < 0.5 {
        // A muzzle breaks the outline of the head once it is turned aside.
        let mut l = Limb::new(shape.coat);
        let at = v(sin * (shape.half_width(-5.0) - 4.6), -5.6 + s.pose.face_y);
        (l.n, l.joined) = (2, true);
        l.p[0] = s.frame.to_world(at);
        l.p[1] = s.frame.to_world(at + v(sin * 1.5, 0.4));
        l.r = [shape.look.muzzle_size.y * 0.92 * stance.k * lerp(0.6, 1.0, clamp01(sin.abs() * 1.4)); DOTS];
        out.push(l);
    }
    for (n, p) in shape.parts.iter().enumerate() {
        for side in [-1.0, 1.0] {
            if side < 0.0 && !p.pair {
                continue;
            }
            build(s, p, side, n * 2 + 1 + (side > 0.0) as usize, &stance, &mut out);
        }
    }
    out
}

fn build(s: &Shot, p: &Part, side: f32, group: usize, st: &Stance, out: &mut Vec<Limb>) {
    let turn = p.turn * side + st.face;
    let (sin, deep) = turn.sin_cos();
    let front = match p.layer {
        Layer::Turn => deep > -0.15,
        Layer::Front => deep > if p.pair && p.turn > 0.9 { -0.3 } else { 0.0 },
        Layer::Back => false,
    };
    // Beaks and nose horns ride up on the lip when the mouth opens wide.
    let on_face = p.layer == Layer::Front && p.turn.abs() < 0.6 && p.y < 6.0 && p.y > -11.0;
    let y = p.y + if on_face { st.gape * (19.0 - p.y * 0.3) } else { 0.0 };
    let reach = s.shape.half_width(p.y).max(4.0) * p.out;
    let beat = if p.flap > 0.0 {
        let fast = lerp(3.0, 21.0, s.air);
        (s.time * fast + side * 0.2).sin() * p.flap * lerp(0.10, 1.0, s.air)
    } else {
        0.0
    };
    // How far it leans to the side, seen from here.
    let across = if p.trail {
        s.side
    } else if p.forward {
        sin
    } else if p.turn == 0.0 {
        1.0
    } else {
        (sin / p.turn.sin().abs().max(0.2)).clamp(-1.0, 1.0)
    };
    let root = s.frame.to_world(v(if p.trail { s.side * reach } else { sin * reach }, y));
    let mut limb = Limb::new(p.colour.unwrap_or(s.shape.coat));
    limb.tip = p.tip;
    limb.rings = (p.rings > 0.0).then_some(([0.0; 3], p.rings));
    (limb.joined, limb.front, limb.group) = (p.colour.is_none(), front, group);
    let angle = |u: f32| {
        let mood = p.mood * st.droop;
        // Ears may stand up straight but never cross.
        let mood = if p.pair && p.tilt > 0.0 && p.mood > 0.0 { mood.max(0.04 - p.tilt) } else { mood };
        let a = p.tilt + p.curve * u + mood + beat - p.rise * s.air;
        lerp(a, 1.5 * if a < 0.0 { -1.0 } else { 1.0 }, if p.forward { 0.0 } else { st.flat })
    };
    let way = |a: f32| st.ex * (a.sin() * across + if p.turn == 0.0 && !p.forward && !p.trail { st.face.sin() * 0.4 } else { 0.0 }) + st.ey * a.cos();
    let sway = |u: f32| s.sway * (p.loose * u * u * p.len / 16.0);

    if p.web {
        let a = angle(0.0);
        let (along, over) = (way(a), way(a - PI * 0.5));
        (limb.web, limb.n) = (true, 6);
        for (i, (u, w)) in [(0.0, 0.12), (0.42, 0.42), (1.0, 0.20), (0.88, -0.30), (0.50, -0.52), (0.0, -0.40)].into_iter().enumerate() {
            limb.p[i] = root + along * (u * p.len) + over * (w * p.len) + sway(u);
        }
        out.push(limb);
        return;
    }
    if p.wide > 0.0 {
        // The rounded front edge of a bill, from one corner to the other.
        limb.n = DOTS;
        let drop = angle(0.0).cos() * p.len;
        for i in 0..DOTS {
            let (a, b) = ((i as f32 / (DOTS - 1) as f32 - 0.5) * PI).sin_cos();
            let (fs, fc) = (st.face.sin(), st.face.cos());
            let out = v(a * p.wide * fc + (b * p.len - 2.0) * fs, b * drop);
            limb.p[i] = root + st.ex * out.x + st.ey * out.y;
            limb.r[i] = lerp(p.r0, p.r1, b) * st.k;
        }
        out.push(limb);
        return;
    }

    // Strongly curved parts get more points, so they bend without corners.
    let n = if p.curve.abs() > 0.8 { DOTS } else { 5 };
    let step = p.len / (n - 1) as f32;
    limb.n = n;
    let thin = lerp(1.0, 0.55 + 0.45 * deep.abs(), if p.pair { 0.5 } else { 0.0 });
    let mut at = root;
    for i in 0..n {
        let u = i as f32 / (n - 1) as f32;
        limb.p[i] = at + sway(u);
        limb.r[i] = (lerp(p.r0, p.r1, u) + p.bulge * (u * PI).sin()) * st.k * thin;
        at += way(angle(u)) * step;
    }
    out.push(limb);
    for (from, turned, len) in p.tines {
        let mut t = limb;
        t.n = 5;
        let u = from * (n - 1) as f32;
        let k = (u as usize).min(n - 2);
        let start = limb.p[k].lerp(limb.p[k + 1], u - k as f32);
        let step = way(angle(*from) + turned) * (len / 4.0);
        for i in 0..5 {
            t.p[i] = start + step * i as f32;
            t.r[i] = lerp(lerp(p.r0, p.r1, *from) * 0.86, p.r1, i as f32 / 4.0) * st.k * thin;
        }
        out.push(t);
    }
    if let Some(c) = p.dipped {
        let mut d = limb;
        (d.colour, d.joined, d.front, d.inlay, d.melt) = (c, false, true, true, true);
        out.push(d);
    }
    if let (Some(c), true) = (p.inner, deep > -0.4) {
        let mut i = limb;
        i.colour = c;
        (i.tip, i.rings, i.inlay) = (None, None, true);
        (i.front, i.joined) = (limb.front || limb.joined, false);
        // Ears set behind the head only show their upper half.
        let up = if p.layer == Layer::Back { 0.9 } else { 0.35 };
        for k in 0..n - 1 {
            i.p[k] = limb.p[k].lerp(limb.p[k + 1], up);
            i.r[k] = lerp(limb.r[k], limb.r[k + 1], 0.35) * 0.54 * smooth(-0.4, 0.15, deep);
        }
        i.n = n - 1;
        out.push(i);
    }
}

fn tail(s: &Shot, t: &Tail, st: &Stance) -> Limb {
    let mut knots = [V2::ZERO; 8];
    knots[1] = s.tail_root;
    knots[2..7].copy_from_slice(&s.curl);
    let mut l = Limb::new(t.colour);
    (l.n, l.tip, l.rings) = (DOTS, t.tip, t.rings);
    if t.root == Root::Trunk {
        // Grows from the middle of the face, wherever that is looking, and swings
        // up out of the way of the mouth.
        let (sin, cos) = st.face.sin_cos();
        let y = t.y + st.gape * 19.0;
        let to = s.frame.to_world(v(sin * s.shape.half_width(t.y) * 0.78 + s.pose.look_x * 1.2, y));
        let (from, away) = (knots[1], if s.side > 0.0 { -1.0 } else { 1.0 });
        for k in &mut knots[1..7] {
            *k = to + (*k - from).rotate(-away * st.gape * 2.3);
        }
        l.front = cos > 0.0;
    }
    knots[0] = knots[1] * 2.0 - knots[2];
    knots[7] = knots[6] * 2.0 - knots[5];
    let (stain, much) = s.stains[0];
    l.stain = (much > 0.02).then_some((stain, much * 0.8));
    for i in 0..DOTS {
        let u = i as f32 / (DOTS - 1) as f32;
        let at = u * 5.0;
        let n = (at as usize).min(4);
        l.p[i] = catmull(&[knots[n], knots[n + 1], knots[n + 2], knots[n + 3]], at - n as f32);
        let fat = 1.0 - ((u - t.bulge_at) / if u < t.bulge_at { t.bulge_at.max(0.01) } else { (1.0 - t.bulge_at).max(0.18) }).powi(2);
        l.r[i] = (lerp(t.r0, t.r1, u) + t.bulge * fat.max(0.0)) * st.k * clamp01(s.pose.curl_len * 1.4);
        // It rests on the ground instead of sinking into it.
        let under = l.r[i] - (l.p[i] - s.base).dot(s.normal);
        l.p[i] += s.normal * (under.max(0.0) * (1.0 - s.air) * smooth(0.1, 0.5, u));
    }
    l
}

pub fn catmull(q: &[V2; 4], t: f32) -> V2 {
    let (t2, t3) = (t * t, t * t * t);
    (q[1] * 2.0
        + (q[2] - q[0]) * t
        + (q[0] * 2.0 - q[1] * 5.0 + q[2] * 4.0 - q[3]) * t2
        + (q[1] * 3.0 - q[0] - q[2] * 3.0 + q[3]) * t3)
        * 0.5
}

/// Rounded, softly lit colour. `n` points out of the surface.
pub fn lit(c: C3, nx: f32, ny: f32, nz: f32, gloss: f32) -> C3 {
    let toward = nx * -0.54 + ny * -0.84;
    let shade = 0.70 + 0.22 * nz + 0.24 * toward;
    let rim = (1.0 - nz) * (1.0 - nz).max(0.0).sqrt();
    let mut o = [0.0; 3];
    for i in 0..3 {
        let bright = c[i] + (1.0 - c[i]) * 0.42;
        o[i] = lerp(c[i] * shade, bright * (0.8 + 0.3 * toward.max(0.0)), rim * 0.42);
        o[i] += c[i] * 0.34 * (nx * 0.42 + ny * 0.8).max(0.0) * rim;
    }
    let spot = smooth(0.955, 0.988, toward * 0.80 + nz * 0.60);
    for v in &mut o {
        *v = lerp(*v, 1.0, spot * 0.85 * gloss);
    }
    o
}

fn each_pixel(b: Rect, scale: f32, out: &Canvas, mut f: impl FnMut(usize, V2)) {
    let k = 1.0 / scale;
    let x0 = ((b.x0 * scale).floor() as i32 - out.x).clamp(0, out.w as i32);
    let x1 = ((b.x1 * scale).ceil() as i32 + 1 - out.x).clamp(0, out.w as i32);
    let y0 = ((b.y0 * scale).floor() as i32 - out.y).clamp(0, out.h as i32);
    let y1 = ((b.y1 * scale).ceil() as i32 + 1 - out.y).clamp(0, out.h as i32);
    for y in y0..y1 {
        for x in x0..x1 {
            f(y as usize * out.w + x as usize, v((x + out.x) as f32 + 0.5, (y + out.y) as f32 + 0.5) * k);
        }
    }
}

/// The thin outline that keeps it visible on any background. `body` holds the
/// distance to the body. Where the limb lies over the body it casts a soft shadow
/// there instead.
fn paint_line(l: &Limb, line: C3, scale: f32, body: Option<&dyn Fn(usize) -> f32>, out: &mut Canvas) {
    let mut spots = Vec::new();
    each_pixel(l.bounds(3.0), scale, out, |i, p| {
        let d = l.at(p).0;
        let outside = body.map_or(1.0, |f| smooth(-0.5, 1.2, f(i)));
        let a = clamp01(1.55 - d) * clamp01(d * scale + 1.0) * 0.62 * outside;
        let shade = (1.0 - smooth(-0.5, 2.6, d)) * 0.34 * (1.0 - outside);
        if a + shade > 0.0 {
            spots.push((i, a, shade));
        }
    });
    for (i, a, shade) in spots {
        Px::flat([0.10, 0.05, 0.10], shade).onto(&mut out.px[i]);
        Px::flat(line, a).onto(&mut out.px[i]);
    }
}

/// Draws limbs in order. Those of one group are outlined together, so an antler
/// has no lines across its joints.
pub fn paint_limbs(all: &[&Limb], line: C3, scale: f32, gloss: f32, body: Option<&dyn Fn(usize) -> f32>, out: &mut Canvas) {
    for group in all.chunk_by(|a, b| a.group == b.group) {
        for l in group.iter().filter(|l| !l.inlay) {
            paint_line(l, line, scale, body, out);
        }
        for l in group {
            paint_limb(l, scale, gloss, out);
        }
    }
}

fn paint_limb(l: &Limb, scale: f32, gloss: f32, out: &mut Canvas) {
    let mut spots = Vec::new();
    each_pixel(l.bounds(1.0), scale, out, |i, p| {
        let (d, o, r, u) = l.at(p);
        let a = clamp01(0.5 - d * scale);
        if a <= 0.0 {
            return;
        }
        let mut c = l.colour;
        if l.web {
            let bone = (2..5).map(|n| to_line(p, l.p[1], l.p[n])).fold(to_line(p, l.p[0], l.p[1]), f32::min);
            c = mix(c, c.map(|x| x * 0.72), smooth(-0.2, -4.0, d) * 0.5);
            c = mix(c, c.map(|x| x + (1.0 - x) * 0.22), 1.0 - smooth(0.5, 1.4, bone));
            spots.push((i, c, a));
            return;
        }
        let k = 1.0 / r.max(0.3);
        let (nx, ny) = (o.x * k, o.y * k);
        let nz = (1.0 - (nx * nx + ny * ny).min(0.97)).sqrt();
        if let Some((other, n)) = l.rings {
            let w = ((u * n - ny * 0.12).fract() - 0.5).abs() * 2.0;
            let dark = if other == [0.0; 3] { c.map(|x| x * 0.74) } else { other };
            c = mix(c, dark, smooth(0.38, 0.56, w));
        }
        if let Some((t, from)) = l.tip {
            c = mix(c, t, smooth(from - 0.05, from + 0.05, u + nx * 0.03));
        }
        if let Some((t, much)) = l.stain {
            c = mix(c, t, much * smooth(0.70, 0.92, u));
        }
        let a = if l.melt { a * smooth(0.04, 0.5, u) } else { a };
        let c = if l.inlay && !l.melt { mix(c, c.map(|x| x * 0.8), smooth(0.4, 1.0, nx * nx + ny * ny)) } else { lit(c, nx, ny, nz, gloss) };
        spots.push((i, c, a));
    });
    for (i, c, a) in spots {
        Px::flat(c, a).onto(&mut out.px[i]);
    }
}

fn to_line(p: V2, a: V2, b: V2) -> f32 {
    let ab = b - a;
    (p - a - ab * clamp01((p - a).dot(ab) / ab.dot(ab).max(1e-4))).len()
}

pub fn mix(a: C3, b: C3, t: f32) -> C3 {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

fn ruff_place(s: &Shot, r: &Ruff) -> V2 {
    s.frame.to_world(v(facing(s).sin() * 4.0 * (1.0 - r.back) + r.back * s.side * 15.0, r.y))
}

pub fn ruff_bounds(s: &Shot, r: &Ruff) -> Rect {
    let mut b = Rect::empty_at(ruff_place(s, r));
    let k = s.frame.ax.len().max(s.frame.ay.len());
    b.include(ruff_place(s, r), (r.r + r.deep) * k + 3.0);
    b
}

/// A mane, a wreath of petals, a coat of spines or a shell.
pub fn paint_ruff(s: &Shot, r: &Ruff, line: C3, scale: f32, gloss: f32, out: &mut Canvas) {
    let c = ruff_place(s, r);
    let origin = s.frame.to_local(c);
    let spin = facing(s) * 0.35;
    let mut spots = Vec::new();
    each_pixel(ruff_bounds(s, r), scale, out, |i, p| {
        let q = s.frame.to_local(p) - origin;
        let len = q.len();
        let a = q.x.atan2(q.y);
        let mut edge = r.r;
        let mut lump = 0.0;
        if r.lumps > 0.0 {
            let u = ((a + spin) * r.lumps / TAU).rem_euclid(1.0) - 0.5;
            lump = lerp((u * PI).cos().powf(0.7), 1.0 - 2.0 * u.abs(), r.sharp);
            edge += r.deep * lump;
        }
        edge -= (r.r * 0.35 + r.deep) * r.open * smooth(-0.15, -0.95, q.y / len.max(0.01));
        let slope = if r.lumps > 0.0 { 1.0 + r.sharp * 0.9 + r.deep * r.lumps * 0.006 } else { 1.0 };
        let d = (len - edge) / slope;
        let halo = clamp01(1.55 - d) * clamp01(d * scale + 1.0) * 0.62;
        let cov = clamp01(0.5 - d * scale);
        if halo <= 0.0 && cov <= 0.0 {
            return;
        }
        let dir = q * (1.0 / len.max(0.01));
        let deep = clamp01(-d / 9.0);
        let k = (1.0 - deep) * (1.0 - deep).sqrt() * 0.85;
        let (nx, ny) = (dir.x * k, -dir.y * k);
        let nz = (1.0 - (nx * nx + ny * ny).min(0.97)).sqrt();
        let mut col = mix(r.colour, r.edge, smooth(r.r * 0.72, r.r + r.deep * 0.9, len));
        if r.lumps > 0.0 {
            col = mix(col, col.map(|x| x * 0.78), (1.0 - lump) * smooth(r.r * 0.55, r.r, len) * 0.8);
        }
        if r.swirl {
            let w = (len / r.r * 2.6 - a / TAU * s.side).rem_euclid(1.0);
            col = mix(col, r.edge.map(|x| x * 0.75), 1.0 - smooth(0.06, 0.2, (w - 0.5).abs()));
        }
        spots.push((i, halo, lit(col, nx, ny, nz, gloss), cov));
    });
    for (i, halo, col, cov) in spots {
        Px::flat(line, halo).onto(&mut out.px[i]);
        Px::flat(col, cov).onto(&mut out.px[i]);
    }
}

pub fn hat_bounds(s: &Shot, h: &Hat) -> Rect {
    let c = s.frame.to_world(v(0.0, h.y));
    let mut b = Rect::empty_at(c);
    let k = s.frame.ax.len().max(s.frame.ay.len());
    b.include(c, h.wide.max(h.tall) * k + 3.0);
    b
}

pub fn paint_hat(s: &Shot, h: &Hat, line: C3, scale: f32, gloss: f32, out: &mut Canvas) {
    let turn = facing(s);
    let mut spots = Vec::new();
    each_pixel(hat_bounds(s, h), scale, out, |i, p| {
        let q = s.frame.to_local(p) - v(turn.sin() * 2.0, h.y);
        let tall = if q.y > 0.0 { h.tall } else { h.tall * 0.24 };
        let n = v(q.x / h.wide, q.y / tall);
        let l = n.len();
        let grad = v(n.x / h.wide, n.y / tall).len().max(1e-3) / l.max(1e-3);
        let d = (l - 1.0) / grad;
        let halo = clamp01(1.55 - d) * clamp01(d * scale + 1.0) * 0.62;
        let cov = clamp01(0.5 - d * scale);
        if halo <= 0.0 && cov <= 0.0 {
            return;
        }
        let bow = clamp01(l).powi(2) * 0.9;
        let (nx, ny) = (n.x * bow, -n.y * bow);
        let nz = (1.0 - (nx * nx + ny * ny).min(0.97)).sqrt();
        let mut col = h.colour;
        if q.y <= 0.0 {
            col = mix(col, [0.96, 0.92, 0.84], smooth(0.0, -1.2, q.y));
        } else if let Some(c) = h.spots {
            let a = (q.x / h.wide).clamp(-0.99, 0.99).asin() - turn;
            for (x, y, r) in [(-0.75, 0.42, 4.2), (0.12, 0.66, 5.0), (0.85, 0.34, 3.8), (-0.18, 0.2, 2.6), (1.7, 0.6, 4.0), (-1.7, 0.6, 4.0), (0.45, 0.16, 2.0)] {
                let e = v((a - x) * h.wide * 0.9, q.y - y * h.tall).len() - r;
                col = mix(col, c, clamp01(0.5 - e * scale));
            }
        }
        spots.push((i, halo, lit(col, nx, ny, nz, gloss), cov));
    });
    for (i, halo, col, cov) in spots {
        Px::flat(line, halo).onto(&mut out.px[i]);
        Px::flat(col, cov).onto(&mut out.px[i]);
    }
}
