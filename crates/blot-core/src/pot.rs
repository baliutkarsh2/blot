//! The pot of ink Blot drinks from while someone concentrates. How full it is
//! says how much time is left. The straw has a loop in it, like Blot has.

use crate::blot::Shot;
use crate::math::*;
use crate::paint::{Canvas, Px};
use crate::shape::C3;

pub const SPARKS: usize = 16;

const GLASS: C3 = [0.80, 0.88, 1.0];
const LINE: C3 = [0.10, 0.12, 0.27];
const LIP: C3 = [0.62, 0.52, 0.66];
const DARK: C3 = [0.115, 0.02, 0.085];
const GLOW: C3 = [0.84, 0.88, 1.0];
/// The ink, from the bottom of the pot to the top.
const DEEP: C3 = [0.86, 0.16, 0.44];
const WARM: C3 = [1.0, 0.60, 0.30];
const FOAM: C3 = [1.0, 0.82, 0.62];

/// Where the ink can be, measured up from the floor.
const LOW: f32 = 2.4;
const FULL: f32 = 17.6;
const STRAW: usize = 34;
/// Radius of the straw, and of its loop.
const TUBE: f32 = 1.55;
const LOOP: f32 = 4.7;
/// How far towards Blot the loop is, and how high it starts.
const LOOP_AT: f32 = 4.2;
const LOOP_LOW: f32 = 29.6;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spark {
    /// From where the pot stands.
    pub at: V2,
    pub vel: V2,
    pub r: f32,
    pub life: f32,
    pub hue: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Pot {
    /// How far along the floor from Blot it stands.
    pub dx: f32,
    /// 1 is full.
    pub level: f32,
    /// 1 when the end of the straw is at the mouth, 0 when it is let go.
    pub reach: f32,
    /// How far up the straw the ink is.
    pub flow: f32,
    pub fizz: f32,
    pub size: Spring,
    pub tip: Spring,
    slosh: Spring,
    lift: f32,
    lift_v: f32,
    time: f32,
    burst: bool,
    sparks: [Spark; SPARKS],
}

impl Pot {
    pub fn new(dx: f32, level: f32) -> Pot {
        Pot {
            dx,
            level,
            reach: 0.0,
            flow: 0.0,
            fizz: 0.0,
            size: Spring::at(0.0),
            tip: Spring::at(0.0),
            slosh: Spring { x: 0.0, v: 7.0 },
            lift: 0.0,
            lift_v: 120.0,
            time: 0.0,
            burst: false,
            sparks: [Spark::default(); SPARKS],
        }
    }

    pub fn step(&mut self, dt: f32, stays: bool) {
        self.time += dt;
        let want = if stays && !self.burst { 1.0 } else { 0.0 };
        let hz = if want > 0.0 { 3.6 } else { 5.0 };
        self.size.step(want, hz, if want > 0.0 { 0.42 } else { 1.0 }, dt);
        self.tip.step(0.0, 3.4, 0.22, dt);
        self.slosh.step(0.0, 2.1, 0.13, dt);
        if self.lift > 0.0 || self.lift_v > 0.0 {
            self.lift_v -= 1100.0 * dt;
            self.lift += self.lift_v * dt;
            if self.lift <= 0.0 {
                // Comes down with a wobble, and the ink goes on moving.
                self.tip.v += self.lift_v * 0.022 * self.dx.signum();
                self.slosh.v -= self.lift_v * 0.03;
                self.size.v += self.lift_v * 0.012;
                (self.lift, self.lift_v) = (0.0, 0.0);
            }
        }
        if !stays {
            self.reach = lerp(self.reach, 0.0, clamp01(dt * 10.0));
            self.flow = lerp(self.flow, 0.0, clamp01(dt * 10.0));
        }
        self.fizz = (self.fizz - dt * 1.6).max(0.0);
        for k in self.sparks.iter_mut().filter(|k| k.life > 0.0) {
            k.vel.y += 720.0 * dt;
            k.at += k.vel * dt;
            k.life -= dt;
        }
    }

    pub fn gone(&self) -> bool {
        self.time > 0.3 && self.size.x < 0.03 && self.sparks.iter().all(|k| k.life <= 0.0)
    }

    /// Ink leaves through the straw, or air comes in when this is negative.
    pub fn pull(&mut self, how: f32, dt: f32) {
        self.slosh.v += how * (self.time * 17.0).sin() * 9.0 * dt;
        self.tip.v += how * (self.time * 23.0).sin() * 0.8 * dt;
    }

    /// Jumps for joy, turning over.
    pub fn leap(&mut self) {
        (self.lift, self.lift_v) = (0.01, 330.0);
        self.tip.v = 9.0 * self.dx.signum();
    }

    pub fn burst(&mut self, sparks: [Spark; SPARKS]) {
        self.burst = true;
        self.size = Spring::at(0.0);
        self.sparks = sparks;
        for k in &mut self.sparks {
            k.at = v(0.0, -self.lift - 12.0);
        }
    }

    fn foot(&self, s: &Shot) -> V2 {
        s.base + v(self.dx, 0.0)
    }

    /// The straw from the bottom of the pot, round its loop, to its free end.
    fn straw(&self, s: &Shot) -> [V2; STRAW] {
        let k = self.scale();
        let foot = self.foot(s);
        let to = -self.dx.signum();
        let turn = |x: f32, y: f32| {
            let (sin, cos) = self.tip.x.sin_cos();
            let (x, y) = (x * k.x * to, y * k.y);
            foot + v(x * cos + y * sin, x * sin - y * cos - self.lift)
        };
        let mouth = s.frame.to_world(mouth(s));
        let free = turn(16.0, 33.6 + 0.7 * (self.time * 1.3).sin());
        // It dips on its way to the mouth, so it never passes in front of an eye.
        let dip = (self.reach * PI).sin();
        let end = free.lerp(mouth, self.reach) + v(0.0, 11.0 * dip);
        let over = turn(13.0, 29.2 - 1.6 * self.reach - 4.0 * dip);
        let mut out = [V2::ZERO; STRAW];
        for (i, p) in out.iter_mut().enumerate() {
            *p = match i {
                0..=7 => {
                    let t = i as f32 / 7.0;
                    let (a, b) = (v(-4.6, 3.4).lerp(v(-0.8, 28.4), t), v(-0.8, 28.4).lerp(v(LOOP_AT, LOOP_LOW), t));
                    let q = a.lerp(b, t);
                    turn(q.x, q.y)
                }
                8..=25 => {
                    // Once round like a roller coaster, then on towards Blot.
                    let (sin, cos) = ((i - 7) as f32 / 18.0 * TAU).sin_cos();
                    turn(LOOP_AT + LOOP * sin, LOOP_LOW + LOOP * (1.0 - cos))
                }
                _ => {
                    let t = (i - 25) as f32 / (STRAW - 26) as f32;
                    turn(LOOP_AT, LOOP_LOW).lerp(over, t).lerp(over.lerp(end, t), t)
                }
            };
        }
        out
    }

    /// Wide and flat while it lands, tall while it flies.
    fn scale(&self) -> V2 {
        let k = self.size.x.max(0.0);
        let squash = (self.size.v * 0.016).clamp(-0.22, 0.22);
        v(k * (1.0 - squash), k * (1.0 + squash))
    }

    pub fn bounds(&self, s: &Shot) -> Rect {
        let mut r = Rect::empty_at(self.foot(s));
        if self.size.x > 0.02 {
            r.include(self.foot(s) + v(0.0, -14.0 - self.lift), 26.0);
            for p in self.straw(s) {
                r.include(p, 4.0);
            }
        }
        for k in self.sparks.iter().filter(|k| k.life > 0.0) {
            r.include(self.foot(s) + k.at, k.r + 3.0);
        }
        r
    }
}

/// Where the closed mouth is on the face.
fn mouth(s: &Shot) -> V2 {
    let p = &s.pose;
    let x = (s.yaw + p.turn * 0.55).sin() * 19.0 + p.look_x * 1.5;
    v(x, -6.5 + p.face_y + p.look_y - if s.shape.look.muzzle.is_some() { 1.2 } else { 0.0 })
}

fn block(p: V2, c: V2, half: V2, round: f32) -> f32 {
    let q = v((p.x - c.x).abs() - half.x + round, (p.y - c.y).abs() - half.y + round);
    v(q.x.max(0.0), q.y.max(0.0)).len() + q.x.max(q.y).min(0.0) - round
}

/// The glass, standing on 0 with up being positive.
fn glass(q: V2) -> f32 {
    let wide = 13.4 - 0.16 * (q.y - 6.0).max(0.0);
    let body = block(q, v(0.0, 9.6), v(wide, 9.6), 6.4);
    let neck = block(q, v(0.0, 20.5), v(6.4, 4.0), 1.0);
    let lip = block(q, v(0.0, 24.6), v(8.3, 1.7), 1.6);
    smin(smin(body, neck, 5.0), lip, 1.6)
}

fn mix(a: C3, b: C3, t: f32) -> C3 {
    std::array::from_fn(|i| lerp(a[i], b[i], t))
}

/// Draws it in front of whatever is on the canvas already.
pub fn paint(pot: &Pot, s: &Shot, scale: f32, out: &mut Canvas) {
    let one = 1.0 / scale;
    let foot = pot.foot(s);
    let within = |r: Rect, out: &Canvas| {
        let span = |a: f32, b: f32, from: i32, most: usize| {
            let k = |x: f32| x.clamp(0.0, most as f32) as usize;
            k((a * scale).floor() - from as f32 - 1.0)..k((b * scale).ceil() - from as f32 + 1.0)
        };
        (span(r.x0, r.x1, out.x, out.w), span(r.y0, r.y1, out.y, out.h))
    };
    let (ox, oy) = (out.x as f32, out.y as f32);
    let world = |i: usize, j: usize| v((ox + i as f32 + 0.5) * one, (oy + j as f32 + 0.5) * one);
    // Thin lines stay visible on coarse screens.
    let fine = (0.62f32).max(0.52 * one);

    if pot.size.x > 0.02 {
        let straw = pot.straw(s);
        // Lips around the straw.
        let open = smooth(0.75, 0.95, pot.reach);
        if open > 0.0 {
            let c = s.frame.to_world(mouth(s));
            let r = 3.0 * open * s.size;
            let (is, js) = within(Rect::empty_at(c).grow(r + 2.0), out);
            for j in js {
                for i in is.clone() {
                    let d = (world(i, j) - c) * (1.0 / r);
                    let d = (d.len() - 1.0) * r;
                    let slot = &mut out.px[j * out.w + i];
                    Px::flat(LIP, 0.45 * clamp01(1.3 - (d - 0.3).abs())).onto(slot);
                    Px::flat(DARK, clamp01(0.5 - d * scale)).onto(slot);
                }
            }
        }
        let mut room = Rect::empty_at(straw[0]);
        straw.iter().for_each(|p| room.include(*p, 4.0));
        let (xs, ys) = within(room, out);
        let (w, h) = (xs.len(), ys.len());
        // How far each pixel is from the straw, and how far along it.
        let mut near = vec![(99.0f32, 0.0f32); w * h];
        for n in 0..STRAW - 1 {
            let (a, d) = (straw[n], straw[n + 1] - straw[n]);
            let inv = 1.0 / d.dot(d).max(1e-4);
            let mut r = Rect::empty_at(a);
            r.include(a, 3.6);
            r.include(straw[n + 1], 3.6);
            let (is, js) = within(r, out);
            for j in js {
                for i in is.clone() {
                    if i < xs.start || i >= xs.end || j < ys.start || j >= ys.end {
                        continue;
                    }
                    let p = world(i, j);
                    let u = clamp01((p - a).dot(d) * inv);
                    let far = p.dist(a + d * u);
                    let slot = &mut near[(j - ys.start) * w + i - xs.start];
                    // The loop passes in front of itself.
                    let along = (n as f32 + u) / (STRAW - 1) as f32;
                    if far < slot.0 || far < TUBE && along - slot.1 > 0.3 {
                        *slot = (far, along);
                    }
                }
            }
        }
        let tube = |i: usize, j: usize| {
            let inside = xs.contains(&i) && ys.contains(&j);
            if inside { near[(j - ys.start) * w + i - xs.start] } else { (99.0, 0.0) }
        };

        let k = pot.scale();
        let (sin, cos) = pot.tip.x.sin_cos();
        let mut r = Rect::empty_at(foot);
        r.include(foot + v(0.0, -14.0 * k.y - pot.lift), 21.0);
        r.include(v(room.x0, room.y0), 0.0);
        r.include(v(room.x1, room.y1), 0.0);
        let (is, js) = within(r, out);
        let slosh = pot.slosh.x.clamp(-0.32, 0.32);
        let top = lerp(LOW, FULL, pot.level);
        let any = smooth(0.0, 0.035, pot.level);
        for j in js {
            for i in is.clone() {
                let p = world(i, j);
                let slot = &mut out.px[j * out.w + i];
                let d = p - foot;
                let shade = v(d.x / 17.0, d.y / 3.2);
                if shade.dot(shade) < 1.0 && pot.lift < 30.0 {
                    Px::flat([0.0, 0.0, 0.03], 0.30 * (1.0 - shade.dot(shade)) * k.x.min(1.0) * (1.0 - pot.lift / 30.0)).onto(slot);
                }
                let d = d + v(0.0, pot.lift);
                let q = v((d.x * cos + d.y * sin) / k.x.max(0.05), (d.x * sin - d.y * cos) / k.y.max(0.05));
                let small = k.x.min(k.y);
                let g = if q.x.abs() < 24.0 && q.y > -6.0 && q.y < 33.0 { glass(q) * small } else { 99.0 };
                let (far, along) = tube(i, j);
                let wall = far - TUBE * small.min(1.0);
                if g > 3.0 && wall > 3.0 {
                    continue;
                }
                let cover = |d: f32| clamp01(0.5 - d * scale);
                let inside = cover(g);
                // A pale edge outside the dark one, so it shows on any desktop.
                Px::flat(GLOW, 0.5 * clamp01(2.0 - (g - 0.4).max(wall.min(9.0) - 9.0)) * cover(-g) * clamp01(2.0 - g)).onto(slot);
                Px::flat(GLASS, 0.34 * inside).onto(slot);

                let draw_tube = |slot: &mut u32| {
                    if wall < 2.0 {
                        Px::flat(GLOW, 0.45 * clamp01(1.5 - wall) * cover(-wall)).onto(slot);
                        Px::flat([0.90, 0.94, 1.0], 0.72 * cover(wall)).onto(slot);
                        let full = smooth(along - 0.012, along + 0.012, pot.flow) * smooth(0.0, 0.02, pot.flow);
                        Px::flat(mix(WARM, DEEP, 0.55), 0.96 * full * cover(wall + 0.35)).onto(slot);
                        Px::flat(LINE, 0.85 * cover((wall + fine * 0.6).abs() - fine * 0.62)).onto(slot);
                    }
                };
                draw_tube(slot);
                if inside > 0.0 && any > 0.0 {
                    let ripple = 0.28 * (q.x * 0.55 + pot.time * 2.1).sin() + pot.fizz * 0.9 * (q.x * 1.3 + pot.time * 21.0).sin();
                    let deep = top + slosh * q.x + ripple - q.y;
                    let wet = cover(-deep).min(cover(g + 1.7)) * any;
                    if wet > 0.0 {
                        let mut c = mix(DEEP, WARM, smooth(0.0, 17.0, q.y));
                        c = mix(c, FOAM, 0.75 * smooth(1.7, 0.6, deep));
                        // A little light through the side it comes in from.
                        c = mix(c, WARM, 0.35 * smooth(5.0, 11.0, q.x) * smooth(16.0, 4.0, q.y));
                        Px::flat(c, 0.93 * wet).onto(slot);
                        if pot.fizz > 0.02 {
                            for b in 0..5 {
                                let up = (pot.time * 1.5 + b as f32 * 0.37).fract();
                                let at = v(-3.6 * -pot.dx.signum() + ((b * 7 % 5) as f32 - 2.0) * 2.1, lerp(3.0, top + 1.0, up));
                                let ring = q.dist(at) - (1.0 + 0.9 * up);
                                Px::flat([1.0, 0.93, 0.84], pot.fizz.min(1.0) * 0.85 * wet * cover(ring.abs() - 0.5)).onto(slot);
                            }
                        }
                    }
                }
                Px::flat(LINE, 0.9 * cover((g + fine * 0.8).abs() - fine)).onto(slot);
                // The rim of the neck, then light on the glass.
                Px::flat(LINE, 0.55 * inside * cover(block(q, v(0.0, 22.5), v(6.2, 0.4), 0.3))).onto(slot);
                let shine = block(q, v(-8.9, 10.2), v(1.15, 4.6), 1.1).min(q.dist(v(-7.9, 16.9)) - 1.1);
                Px::flat([1.0; 3], 0.82 * cover(shine * small)).onto(slot);
                Px::flat([1.0; 3], 0.30 * cover(block(q, v(9.9, 7.6), v(0.7, 2.8), 0.6) * small)).onto(slot);
            }
        }
    }

    for k in pot.sparks.iter().filter(|k| k.life > 0.0) {
        let c = foot + k.at;
        let r = k.r * smooth(0.0, 0.22, k.life);
        let mut b = Rect::empty_at(c);
        b.include(c, r + 2.0);
        let (is, js) = within(b, out);
        for j in js {
            for i in is.clone() {
                let p = world(i, j);
                let d = p.dist(c) - r;
                let slot = &mut out.px[j * out.w + i];
                Px::flat(GLOW, 0.5 * clamp01(1.2 - d) * clamp01(0.5 + d * scale)).onto(slot);
                Px::flat(mix(DEEP, WARM, k.hue), clamp01(0.5 - d * scale)).onto(slot);
                let shine = p.dist(c + v(-r * 0.35, -r * 0.35)) - r * 0.28;
                Px::flat([1.0; 3], 0.7 * clamp01(0.5 - shine * scale)).onto(slot);
            }
        }
    }
}
