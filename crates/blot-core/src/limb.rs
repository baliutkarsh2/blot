//! Ears, horns, tails, wings and everything else that sticks out. Each is a line
//! with a thickness, lit as if it were round.

use crate::blot::Shot;
use crate::coat::{in_runs, lay, run, RUN};
use crate::math::*;
use crate::paint::{atan2, Canvas, Px};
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

    /// How far a point is from its surface.
    pub fn distance(&self, p: V2) -> f32 {
        if self.web {
            self.web_at(p).0
        } else {
            Bones::new(self).distance(p)
        }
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

const BONES: usize = DOTS - 1;

/// The pieces of a limb laid out so that all of them are measured at once.
pub struct Bones {
    x: [f32; BONES],
    y: [f32; BONES],
    dx: [f32; BONES],
    dy: [f32; BONES],
    inv: [f32; BONES],
    /// The nearest spot on a tapering piece lies a little towards its thick end.
    lean: [f32; BONES],
    r: [f32; BONES],
    dr: [f32; BONES],
    /// Direction at each joint, so light runs across them unbroken.
    way: [V2; DOTS],
    n: usize,
}

impl Bones {
    pub fn new(l: &Limb) -> Bones {
        const NONE: [f32; BONES] = [0.0; BONES];
        let mut b = Bones { x: [1.0e4; BONES], y: NONE, dx: NONE, dy: NONE, inv: NONE, lean: NONE, r: NONE, dr: NONE, way: [V2::ZERO; DOTS], n: l.n - 1 };
        for i in 0..b.n {
            let d = l.p[i + 1] - l.p[i];
            let long = d.dot(d).max(1e-4);
            let taper = (l.r[i] - l.r[i + 1]) / long.sqrt();
            (b.x[i], b.y[i], b.dx[i], b.dy[i], b.inv[i]) = (l.p[i].x, l.p[i].y, d.x, d.y, 1.0 / long);
            (b.r[i], b.dr[i]) = (l.r[i], l.r[i + 1] - l.r[i]);
            b.lean[i] = taper / (1.0 - (taper * taper).min(0.8)).sqrt() / long;
        }
        for i in 0..l.n {
            b.way[i] = (l.p[(i + 1).min(b.n)] - l.p[i.saturating_sub(1)]).norm();
        }
        b
    }

    /// Distance to the surface only.
    pub fn distance(&self, q: V2) -> f32 {
        let mut best = f32::MAX;
        for i in 0..BONES {
            let (wx, wy) = (q.x - self.x[i], q.y - self.y[i]);
            let beside = (wx * self.dy[i] - wy * self.dx[i]).abs();
            let u = ((wx * self.dx[i] + wy * self.dy[i]) * self.inv[i] - beside * self.lean[i]).max(0.0).min(1.0);
            let (ox, oy) = (wx - self.dx[i] * u, wy - self.dy[i] * u);
            best = best.min((ox * ox + oy * oy).sqrt() - self.r[i] - self.dr[i] * u);
        }
        best
    }

    /// Distance to the surface, distance to the middle line, thickness there, and
    /// how far along it is.
    fn at(&self, q: V2) -> (f32, V2, f32, f32) {
        let mut d = [0.0f32; BONES];
        let mut along = [0.0f32; BONES];
        let (mut sum, mut share) = ([0.0f32; BONES], [0.0f32; BONES]);
        for i in 0..BONES {
            let (wx, wy) = (q.x - self.x[i], q.y - self.y[i]);
            let beside = (wx * self.dy[i] - wy * self.dx[i]).abs();
            let u = ((wx * self.dx[i] + wy * self.dy[i]) * self.inv[i] - beside * self.lean[i]).max(0.0).min(1.0);
            let (ox, oy) = (wx - self.dx[i] * u, wy - self.dy[i] * u);
            let near = ox * ox + oy * oy;
            d[i] = near.sqrt() - self.r[i] - self.dr[i] * u;
            along[i] = u;
            // Every piece has a say in how far along this is, so stripes bend evenly.
            let w = 1.0 / (near + 0.3);
            let w = w * w * w * w;
            (sum[i], share[i]) = (w * (i as f32 + u), w);
        }
        let mut n = 0;
        for i in 1..self.n {
            if d[i] < d[n] {
                n = i;
            }
        }
        let u = along[n];
        let mut o = v(q.x - self.x[n] - self.dx[n] * u, q.y - self.y[n] - self.dy[n] * u);
        if (n > 0 || u > 0.0) && (n + 1 < self.n || u < 1.0) {
            let t = self.way[n].lerp(self.way[n + 1], u).norm();
            let side = v(-t.y, t.x);
            o = side * if side.dot(o) < 0.0 { -o.len() } else { o.len() };
        }
        let far = sum.iter().sum::<f32>() / share.iter().sum::<f32>().max(1e-30);
        (d[n], o, self.r[n] + self.dr[n] * u, far / self.n as f32)
    }
}

/// A colour on its way to ink while one shape becomes another.
pub fn melted(s: &Shot, c: C3) -> C3 {
    if s.melt > 0.0 {
        mix(c, crate::shapes::blot().coat, s.melt)
    } else {
        c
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
    if s.melt > 0.0 {
        for l in &mut out {
            // No colour of their own means darker than the limb, which melts with it.
            l.rings = l.rings.filter(|r| r.0 != [0.0; 3] || s.melt < 0.5).map(|r| if r.0 == [0.0; 3] { r } else { (melted(s, r.0), r.1) });
            l.colour = melted(s, l.colour);
            l.tip = l.tip.map(|t| (melted(s, t.0), t.1));
            l.stain = l.stain.map(|t| (t.0, t.1 * (1.0 - s.melt)));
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
        (s.beat + side * 0.2).sin() * p.flap * lerp(0.10, 1.0, s.air)
    } else {
        0.0
    };
    // How far it leans to the side, seen from here.
    let across = if p.trail {
        s.side
    } else if p.forward {
        // Even the longest beak never looks longer than this from the side.
        let most = (32.0 / p.len).min(1.0);
        sin.clamp(-most, most)
    } else if p.turn == 0.0 {
        1.0
    } else {
        (sin / p.turn.sin().abs().max(0.2)).clamp(-1.0, 1.0)
    };
    let root = s.frame.to_world(v(if p.trail { s.side * reach } else { sin * reach }, y));
    let mut limb = Limb::new(p.colour.unwrap_or(s.shape.coat));
    // Buttons, beards and small paws on its front would lie on the tongue.
    let gone = if p.layer == Layer::Front && !on_face && p.len < 14.0 && p.y < 15.0 && p.turn < 0.9 { smooth(0.1, 0.4, st.gape) } else { 0.0 };
    if gone > 0.99 {
        return;
    }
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
        limb.r[i] = (lerp(p.r0, p.r1, u) + p.bulge * (u * PI).sin()) * st.k * thin * (1.0 - gone);
        if s.shape.hover > 0.0 && p.y < -9.0 {
            // Tentacles spread out over the ground once it lands.
            let under = (limb.r[i] - (limb.p[i] - s.base).dot(s.normal)).max(0.0) * (1.0 - s.air);
            let aside = if sin.abs() < 0.05 { 0.4 } else { sin };
            limb.p[i] += s.normal * under + s.frame.ax.norm() * (under * aside * 0.9);
        }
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
#[inline(always)]
pub fn lit(c: C3, nx: f32, ny: f32, nz: f32, gloss: f32) -> C3 {
    if nz >= 1.0 {
        return c.map(|x| x * (0.70 + 0.22));
    }
    let toward = nx * -0.54 + ny * -0.84;
    let shade = 0.70 + 0.22 * nz + 0.24 * toward;
    let rim = (1.0 - nz) * (1.0 - nz).max(0.0).sqrt();
    let mut o = [0.0; 3];
    for i in 0..3 {
        let bright = c[i] + (1.0 - c[i]) * 0.42;
        o[i] = lerp(c[i] * shade, bright * (0.8 + 0.3 * toward.max(0.0)), rim * 0.42);
        o[i] += c[i] * 0.34 * (nx * 0.42 + ny * 0.8).max(0.0) * rim;
    }
    let shine = toward * 0.80 + nz * 0.60;
    if gloss <= 0.0 || shine <= 0.955 {
        return o;
    }
    let spot = smooth(0.955, 0.988, shine) * 0.85 * gloss;
    o.map(|x| lerp(x, 1.0, spot))
}

/// Where a pixel is among the distances to the body, which have a border of one.
pub fn beside(w: usize, x: usize, y: usize) -> usize {
    (y + 1) * (w + 2) + x + 1
}

/// Hands over the place of each pixel among the distances to the body, where it is
/// in the scene, and the pixel.
fn each_pixel(b: Rect, scale: f32, out: &mut Canvas, mut f: impl FnMut(usize, V2, &mut u32)) {
    let (y0, y1) = rows(b, scale, out);
    for y in y0..y1 {
        each_in_row(y, b.x0, b.x1, scale, out, &mut f);
    }
}

fn rows(b: Rect, scale: f32, out: &Canvas) -> (i32, i32) {
    let k = |y: f32| (y as i32 - out.y).clamp(0, out.h as i32);
    (k((b.y0 * scale).floor()), k((b.y1 * scale).ceil() + 1.0))
}

fn columns(from: f32, to: f32, scale: f32, out: &Canvas) -> std::ops::Range<usize> {
    let k = |x: i32| (x - out.x).clamp(0, out.w as i32) as usize;
    k((from * scale).floor() as i32)..k((to * scale).ceil() as i32 + 1)
}

fn each_in_row(y: i32, from: f32, to: f32, scale: f32, out: &mut Canvas, f: &mut impl FnMut(usize, V2, &mut u32)) {
    let k = 1.0 / scale;
    let (start, w) = (y as usize * out.w, out.w);
    for x in columns(from, to, scale, out) {
        let p = v((x as i32 + out.x) as f32 + 0.5, (y + out.y) as f32 + 0.5) * k;
        f(beside(w, x, y as usize), p, &mut out.px[start + x]);
    }
}

impl Limb {
    /// Visits the pixels near it, row by row.
    fn each_near(&self, more: f32, scale: f32, out: &mut Canvas, mut f: impl FnMut(usize, V2, &mut u32)) {
        let b = self.bounds(more);
        if self.web {
            return each_pixel(b, scale, out, f);
        }
        let (y0, y1) = rows(b, scale, out);
        for row in y0..y1 {
            let y = ((row + out.y) as f32 + 0.5) / scale;
            let (mut from, mut to) = (f32::MAX, f32::MIN);
            for i in 0..self.n - 1 {
                let (a, b) = (self.p[i], self.p[i + 1]);
                let r = self.r[i].max(self.r[i + 1]) + more;
                let d = b - a;
                let (mut u, mut w) = (0.0, 1.0);
                if d.y.abs() > 1e-3 {
                    let (s, t) = ((y - r - a.y) / d.y, (y + r - a.y) / d.y);
                    (u, w) = (clamp01(s.min(t)), clamp01(s.max(t)));
                }
                if y < a.y.min(b.y) - r || y > a.y.max(b.y) + r {
                    continue;
                }
                let (s, t) = (a.x + d.x * u, a.x + d.x * w);
                (from, to) = (from.min(s.min(t) - r), to.max(s.max(t) + r));
            }
            if from < to {
                each_in_row(row, from, to, scale, out, &mut f);
            }
        }
    }
}

/// Draws limbs in order. Those of one group are outlined together, so an antler
/// has no lines across its joints. In front of the body they cast a soft shadow
/// on it, and behind it whatever it covers is skipped. `body` holds the distances to it.
pub fn paint_limbs(all: &[&Limb], line: C3, scale: f32, gloss: f32, body: &[f32], front: bool, out: &mut Canvas) {
    let edge = |d: f32, i: usize, slot: &mut u32| {
        if d < -1.0 || d > 2.6 {
            return;
        }
        let outside = if front { smooth(-0.5, 1.2, body[i]) } else { 1.0 };
        let shade = (1.0 - smooth(-0.5, 2.6, d)) * 0.34 * (1.0 - outside);
        if shade > 0.0 {
            Px::flat([0.10, 0.05, 0.10], shade).onto(slot);
        }
        let a = clamp01(1.55 - d) * clamp01(d * scale + 1.0) * 0.62 * outside;
        if a > 0.0 {
            Px::flat(line, a).onto(slot);
        }
    };
    let hidden = |i: usize| !front && body[i] < -0.75;
    for group in all.chunk_by(|a, b| a.group == b.group) {
        let alone = group.iter().filter(|l| !l.inlay).count() == 1;
        if !alone {
            for l in group.iter().filter(|l| !l.inlay) {
                let bones = Bones::new(l);
                l.each_near(2.6, scale, out, |i, p, slot| {
                    if !hidden(i) {
                        edge(if l.web { l.web_at(p).0 } else { bones.distance(p) }, i, slot);
                    }
                });
            }
        }
        for l in group {
            let bones = Bones::new(l);
            let outlined = alone && !l.inlay;
            l.each_near(if outlined { 2.6 } else { 0.8 }, scale, out, |i, p, slot| {
                if hidden(i) {
                    return;
                }
                let spot = if l.web { l.web_at(p) } else { bones.at(p) };
                if outlined {
                    edge(spot.0, i, slot);
                }
                let a = clamp01(0.5 - spot.0 * scale);
                if a > 0.0 {
                    let (c, a) = l.shade(p, spot, a, gloss);
                    Px::flat(c, a).onto(slot);
                }
            });
        }
    }
}

impl Limb {
    fn shade(&self, p: V2, (d, o, r, u): (f32, V2, f32, f32), a: f32, gloss: f32) -> (C3, f32) {
        let mut c = self.colour;
        if self.web {
            let bone = (2..5).map(|n| to_line(p, self.p[1], self.p[n])).fold(to_line(p, self.p[0], self.p[1]), f32::min);
            c = mix(c, c.map(|x| x * 0.72), smooth(-0.2, -4.0, d) * 0.5);
            return (mix(c, c.map(|x| x + (1.0 - x) * 0.22), 1.0 - smooth(0.5, 1.4, bone)), a);
        }
        let k = 1.0 / r.max(0.3);
        let (nx, ny) = (o.x * k, o.y * k);
        let nz = (1.0 - (nx * nx + ny * ny).min(0.97)).sqrt();
        if let Some((other, n)) = self.rings {
            let w = ((u * n - ny * 0.12).fract() - 0.5).abs() * 2.0;
            let dark = if other == [0.0; 3] { c.map(|x| x * 0.74) } else { other };
            c = mix(c, dark, smooth(0.38, 0.56, w));
        }
        if let Some((t, from)) = self.tip {
            c = mix(c, t, smooth(from - 0.05, from + 0.05, u + nx * 0.03));
        }
        if let Some((t, much)) = self.stain {
            c = mix(c, t, much * smooth(0.70, 0.92, u));
        }
        if self.inlay && !self.melt {
            return (mix(c, c.map(|x| x * 0.8), smooth(0.4, 1.0, nx * nx + ny * ny)), a);
        }
        (lit(c, nx, ny, nz, gloss), if self.melt { a * smooth(0.04, 0.5, u) } else { a })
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
pub fn paint_ruff(s: &Shot, r: &Ruff, line: C3, scale: f32, gloss: f32, body: &[f32], out: &mut Canvas) {
    let c = ruff_place(s, r);
    let origin = s.frame.to_local(c);
    let spin = facing(s) * 0.35;
    let most = r.r + r.deep + 6.0;
    let b = ruff_bounds(s, r);
    let (y0, y1) = rows(b, scale, out);
    let (w, x0, y) = (out.w, out.x, out.y);
    let cols = columns(b.x0, b.x1, scale, out);
    let all = (y0 as usize..y1 as usize).flat_map(|j| cols.clone().map(move |i| (i, j)));
    let spots = all.filter(|(i, j)| body[beside(w, *i, *j)] >= -0.75).map(|(i, j)| {
        let p = v((i as i32 + x0) as f32 + 0.5, (j as i32 + y) as f32 + 0.5) * (1.0 / scale);
        (j * w + i, s.frame.to_local(p) - origin)
    });
    in_runs(spots.filter(|(_, q)| q.len() <= most), |at, q| {
        let len = run(|n| q[n].len());
        let a = run(|n| atan2(q[n].x, q[n].y));
        let mut lump = [0.0; RUN];
        if r.lumps > 0.0 {
            let u = run(|n| past_whole((a[n] + spin) * r.lumps / TAU) - 0.5);
            lump = run(|n| 1.0 - 2.0 * u[n].abs());
            if r.sharp < 1.0 {
                lump = run(|n| lerp((u[n] * PI).cos().powf(0.7), lump[n], r.sharp));
            }
        }
        let slope = if r.lumps > 0.0 { 1.0 + r.sharp * 0.9 + r.deep * r.lumps * 0.006 } else { 1.0 };
        let d = run(|n| {
            let gap = (r.r * 0.35 + r.deep) * r.open * smooth(-0.15, -0.95, q[n].y / len[n].max(0.01));
            (len[n] - (r.r + r.deep * lump[n] - gap)) / slope
        });
        let mut c = r.colour.map(|k| [k; RUN]);
        lay(&mut c, r.edge, &run(|n| smooth(r.r * 0.72, r.r + r.deep * 0.9, len[n])));
        if r.lumps > 0.0 {
            let dark = run(|n| 1.0 - 0.22 * ((1.0 - lump[n]) * smooth(r.r * 0.55, r.r, len[n]) * 0.8));
            c = c.map(|c| run(|n| c[n] * dark[n]));
        }
        if r.swirl {
            let turn = run(|n| past_whole(len[n] / r.r * 2.6 - a[n] / TAU * s.side));
            lay(&mut c, r.edge.map(|x| x * 0.75), &run(|n| 1.0 - smooth(0.06, 0.2, (turn[n] - 0.5).abs())));
        }
        if s.melt > 0.0 {
            lay(&mut c, crate::shapes::blot().coat, &[s.melt; RUN]);
        }
        let [red, green, blue] = &mut c;
        for n in 0..RUN {
            let deep = clamp01(-d[n] / 9.0);
            let k = (1.0 - deep) * (1.0 - deep).sqrt() * 0.85 / len[n].max(0.01);
            let (nx, ny) = (q[n].x * k, -q[n].y * k);
            let nz = (1.0 - (nx * nx + ny * ny).min(0.97)).sqrt();
            [red[n], green[n], blue[n]] = lit([red[n], green[n], blue[n]], nx, ny, nz, gloss);
        }
        for (n, i) in at.iter().enumerate() {
            let halo = clamp01(1.55 - d[n]) * clamp01(d[n] * scale + 1.0) * 0.62;
            let cov = clamp01(0.5 - d[n] * scale);
            if halo > 0.0 {
                Px::flat(line, halo).onto(&mut out.px[*i]);
            }
            if cov > 0.0 {
                Px::flat(c.map(|c| c[n]), cov).onto(&mut out.px[*i]);
            }
        }
    });
}
