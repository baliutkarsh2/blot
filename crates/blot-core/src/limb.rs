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
    pub joined: bool,
    pub front: bool,
    /// Lies on top of another part, so it needs no outline of its own.
    pub inlay: bool,
}

impl Limb {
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
        let mut best = (f32::MAX, V2::ZERO, 1.0, 0.0);
        for i in 0..self.n - 1 {
            let ab = self.p[i + 1] - self.p[i];
            let u = clamp01((q - self.p[i]).dot(ab) / ab.dot(ab).max(1e-4));
            let r = lerp(self.r[i], self.r[i + 1], u);
            let o = q - self.p[i] - ab * u;
            let d = o.len() - r;
            if d < best.0 {
                best = (d, o, r, (i as f32 + u) / (self.n - 1) as f32);
            }
        }
        best
    }
}

/// How far the face has turned from the front.
pub fn facing(s: &Shot) -> f32 {
    s.yaw + s.pose.turn * 0.55
}

pub fn limbs(s: &Shot) -> Vec<Limb> {
    let shape = s.shape;
    let mut out = Vec::new();
    if shape.is_ink() {
        return out;
    }
    let k = (s.frame.ax.len() * s.frame.ay.len()).sqrt().clamp(0.45, 1.4);
    if let Some(t) = &shape.tail {
        if t.root != Root::Top {
            out.push(tail(s, t, k));
        }
    }
    let face = facing(s);
    let droop = clamp01((s.pose.curl_a - 0.15) * 1.1);
    let perk = clamp01(0.15 - s.pose.curl_a) + clamp01(s.pose.curl_len - 1.0);
    for p in &shape.parts {
        for side in [-1.0, 1.0] {
            if side < 0.0 && !p.pair {
                continue;
            }
            build(s, p, side, face, droop - perk * 0.8, k, &mut out);
        }
    }
    out
}

fn build(s: &Shot, p: &Part, side: f32, face: f32, droop: f32, k: f32, out: &mut Vec<Limb>) {
    let turn = p.turn * side + face;
    let (sin, deep) = turn.sin_cos();
    let front = match p.layer {
        Layer::Turn => deep > -0.15,
        Layer::Front => true,
        Layer::Back => false,
    };
    let reach = s.shape.half_width(p.y).max(4.0) * p.out;
    let beat = if p.flap > 0.0 {
        let fast = lerp(3.0, 21.0, s.air);
        (s.time * fast + side * 0.2).sin() * p.flap * lerp(0.10, 1.0, s.air)
    } else {
        0.0
    };
    let mut at = v(sin * reach, p.y);
    let lean = if p.turn == 0.0 { 1.0 } else { p.turn.sin().abs().max(0.2).recip() * side * p.turn.signum() };
    let step = p.len / 4.0;
    let mut limb = Limb {
        p: [V2::ZERO; DOTS],
        r: [0.0; DOTS],
        n: 5,
        colour: p.colour.unwrap_or(s.shape.coat),
        tip: p.tip,
        rings: (p.rings > 0.0).then_some(([0.0; 3], p.rings)),
        joined: p.colour.is_none(),
        front,
        inlay: false,
    };
    let flat = lerp(1.0, 0.55 + 0.45 * deep.abs(), if p.pair { 0.5 } else { 0.0 });
    for i in 0..5 {
        let u = i as f32 / 4.0;
        limb.p[i] = s.frame.to_world(at) + s.sway * (p.loose * u * u * p.len / 16.0);
        limb.r[i] = (lerp(p.r0, p.r1, u) + p.bulge * (u * PI).sin()) * k * flat;
        let a = p.tilt + p.curve * u + p.mood * droop + beat;
        // A pair leans apart, and turning the body swings that round with it.
        let across = if p.turn == 0.0 { a.sin() * if p.pair { side } else { 1.0 } + face.sin() * 0.4 } else { a.sin() * sin * lean * lean.signum() };
        at += v(across, a.cos()) * step;
    }
    out.push(limb);
    if let (Some(c), true) = (p.inner, deep > 0.0) {
        let mut i = limb;
        i.colour = c;
        (i.tip, i.rings, i.joined, i.inlay) = (None, None, false, true);
        i.n = 4;
        for n in 0..5 {
            i.r[n] *= 0.52;
        }
        out.push(i);
    }
}

fn tail(s: &Shot, t: &Tail, k: f32) -> Limb {
    let mut knots = [V2::ZERO; 8];
    knots[1] = s.tail_root;
    knots[2..7].copy_from_slice(&s.curl);
    knots[0] = knots[1] * 2.0 - knots[2];
    knots[7] = knots[6] * 2.0 - knots[5];
    let mut l = Limb {
        p: [V2::ZERO; DOTS],
        r: [0.0; DOTS],
        n: DOTS,
        colour: t.colour,
        tip: t.tip,
        rings: t.rings,
        joined: false,
        front: t.root == Root::Trunk,
        inlay: false,
    };
    for i in 0..DOTS {
        let u = i as f32 / (DOTS - 1) as f32;
        let at = u * 5.0;
        let n = (at as usize).min(4);
        l.p[i] = catmull(&[knots[n], knots[n + 1], knots[n + 2], knots[n + 3]], at - n as f32);
        let fat = 1.0 - ((u - t.bulge_at) / if u < t.bulge_at { t.bulge_at.max(0.01) } else { (1.0 - t.bulge_at).max(0.18) }).powi(2);
        l.r[i] = (lerp(t.r0, t.r1, u) + t.bulge * fat.max(0.0)) * k * clamp01(s.pose.curl_len * 1.4);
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
/// distance to the body, so the line never crosses it.
pub fn paint_line(l: &Limb, line: C3, scale: f32, body: Option<&dyn Fn(usize) -> f32>, out: &mut Canvas) {
    let mut spots = Vec::new();
    each_pixel(l.bounds(2.0), scale, out, |i, p| {
        let d = l.at(p).0;
        let a = clamp01(1.55 - d) * clamp01(d * scale + 1.0) * 0.62;
        let a = a * body.map_or(1.0, |f| smooth(-0.5, 1.2, f(i)));
        if a > 0.0 {
            spots.push((i, a));
        }
    });
    for (i, a) in spots {
        Px::flat(line, a).onto(&mut out.px[i]);
    }
}

pub fn paint_limb(l: &Limb, scale: f32, gloss: f32, out: &mut Canvas) {
    let mut spots = Vec::new();
    each_pixel(l.bounds(1.0), scale, out, |i, p| {
        let (d, o, r, u) = l.at(p);
        let a = clamp01(0.5 - d * scale);
        if a <= 0.0 {
            return;
        }
        let k = 1.0 / r.max(0.3);
        let (nx, ny) = (o.x * k, o.y * k);
        let nz = (1.0 - (nx * nx + ny * ny).min(0.97)).sqrt();
        let mut c = l.colour;
        if let Some((other, n)) = l.rings {
            let w = ((u * n - ny * 0.12).fract() - 0.5).abs() * 2.0;
            let dark = if other == [0.0; 3] { c.map(|x| x * 0.74) } else { other };
            c = mix(c, dark, smooth(0.38, 0.56, w));
        }
        if let Some((t, from)) = l.tip {
            c = mix(c, t, smooth(from - 0.05, from + 0.05, u + nx * 0.03));
        }
        let c = if l.inlay { mix(c, c.map(|x| x * 0.8), smooth(0.4, 1.0, nx * nx + ny * ny)) } else { lit(c, nx, ny, nz, gloss) };
        spots.push((i, c, a));
    });
    for (i, c, a) in spots {
        Px::flat(c, a).onto(&mut out.px[i]);
    }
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
