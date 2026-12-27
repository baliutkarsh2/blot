use crate::math::*;
use crate::pose::*;
use crate::shape::{Build, Gait, Root, Shape};

pub const RIM: usize = 16;
pub const CURL: usize = 5;
pub const R: f32 = 27.0;
pub const TALL: f32 = 49.0;
pub const FOOT_GAP: f32 = 11.5;
const H: f32 = 1.0 / 240.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Foot {
    pub pos: V2,
    pub from: V2,
    pub to: V2,
    /// 1.0 when planted, otherwise progress through the step.
    pub t: f32,
    pub dur: f32,
}

#[derive(Clone, Debug)]
pub struct Body {
    pub rim: [V2; RIM],
    rim_v: [V2; RIM],
    pub curl: [V2; CURL],
    curl_v: [V2; CURL],
    pub feet: [Foot; 2],
    feet_v: [V2; 2],
    /// Point where the body touches what it stands on.
    pub base: V2,
    pub vel: V2,
    pub rot: f32,
    pub springs: PoseSprings,
    pub size: f32,
    pub curl_side: f32,
    pub grounded: bool,
    /// Which way is up from the surface it stands on.
    pub normal: V2,
    pub shape: &'static Shape,
    /// A loose point above the head. Ears and wings lag behind the way it does.
    tuft: V2,
    tuft_v: V2,
    carry: f32,
}

/// Maps the resting body, centred on its middle with y up, onto where it is now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame {
    pub c: V2,
    pub ax: V2,
    pub ay: V2,
}

impl Frame {
    pub fn to_world(&self, q: V2) -> V2 {
        self.c + self.ax * q.x + self.ay * q.y
    }
    pub fn to_local(&self, p: V2) -> V2 {
        let d = p - self.c;
        let det = self.ax.x * self.ay.y - self.ax.y * self.ay.x;
        let k = 1.0 / if det.abs() < 1e-3 { 1e-3f32.copysign(det) } else { det };
        v((d.x * self.ay.y - d.y * self.ay.x) * k, (self.ax.x * d.y - self.ax.y * d.x) * k)
    }
}

fn outline(p: &Pose, i: usize, b: &Build) -> V2 {
    let a = i as f32 / RIM as f32 * TAU;
    let square = |x: f32| x.signum() * x.abs().powf(1.0 - 0.45 * b.boxy);
    let up = (1.0 + square(a.cos())) * 0.5;
    let pinch = 1.0 - p.tip * b.tip * 0.5 * smooth(0.5, 1.0, up);
    let belly = 1.0 + (p.belly + b.belly) * (0.62 - up) * 1.15;
    let hx = square(a.sin()) * R * p.wide * b.wide * pinch * belly;
    let hy = ((up - 0.05).max(0.0) / 0.95) * TALL * p.tall * b.tall;
    let k = up * p.tall;
    v(hx + p.lean * hy + p.bend * k * k * R, hy + 3.0 + p.lift)
}

impl Body {
    pub fn new(base: V2, shape: &'static Shape) -> Body {
        let pose = Pose::default();
        let mut b = Body {
            rim: [V2::ZERO; RIM],
            rim_v: [V2::ZERO; RIM],
            curl: [V2::ZERO; CURL],
            curl_v: [V2::ZERO; CURL],
            feet: [Foot { t: 1.0, dur: 0.2, ..Default::default() }; 2],
            feet_v: [V2::ZERO; 2],
            base,
            vel: V2::ZERO,
            rot: 0.0,
            springs: PoseSprings::at(&pose),
            size: 1.0,
            curl_side: -1.0,
            grounded: true,
            normal: v(0.0, -1.0),
            shape,
            tuft: base,
            tuft_v: V2::ZERO,
            carry: 0.0,
        };
        b.snap();
        b
    }

    pub fn up(&self) -> V2 {
        v(self.rot.sin(), -self.rot.cos())
    }
    pub fn right(&self) -> V2 {
        v(self.rot.cos(), self.rot.sin())
    }
    pub fn local(&self, q: V2) -> V2 {
        self.base + (self.right() * q.x + self.up() * q.y) * self.size
    }
    pub fn center(&self) -> V2 {
        let mut c = V2::ZERO;
        for p in &self.rim {
            c += *p;
        }
        c * (1.0 / RIM as f32)
    }

    /// Puts every point exactly where the pose wants it.
    pub fn snap(&mut self) {
        let p = self.springs.now();
        for i in 0..RIM {
            self.rim[i] = self.local(outline(&p, i, &self.shape.build));
            self.rim_v[i] = self.vel;
        }
        (self.tuft, self.tuft_v) = (self.crown(), self.vel);
        for i in 0..CURL {
            self.curl[i] = self.curl_target(&p, i);
            self.curl_v[i] = self.vel;
        }
        for j in 0..2 {
            let f = self.foot_home(j);
            self.feet[j] = Foot { pos: f, from: f, to: f, t: 1.0, dur: 0.2 };
        }
    }

    /// Swaps the shape while everything is flat, so only the soft parts notice.
    pub fn become_shape(&mut self, shape: &'static Shape) {
        self.shape = shape;
        let p = self.springs.now();
        (self.tuft, self.tuft_v) = (self.crown(), self.vel);
        for i in 0..CURL {
            self.curl[i] = self.curl_target(&p, i);
            self.curl_v[i] = self.vel;
        }
    }

    pub fn shift(&mut self, d: V2) {
        self.base += d;
        self.tuft += d;
        for p in self.rim.iter_mut().chain(self.curl.iter_mut()) {
            *p += d;
        }
        for f in &mut self.feet {
            f.pos += d;
            f.from += d;
            f.to += d;
        }
    }

    /// For long simulations that skip the soft parts, moves them along stiffly.
    pub fn follow(&mut self) {
        let d = self.base + self.normal * (26.0 * self.size) - self.center();
        for p in self.rim.iter_mut().chain(self.curl.iter_mut()) {
            *p += d;
        }
    }

    /// Moves what it stands on without moving the soft parts, so they swing.
    pub fn carry(&mut self, d: V2) {
        self.base += d;
        for f in &mut self.feet {
            f.pos += d;
            f.from += d;
            f.to += d;
        }
        for p in self.rim.iter_mut().chain(self.curl.iter_mut()) {
            *p += d * 0.55;
        }
    }

    pub fn foot_home(&self, j: usize) -> V2 {
        let side = if j == 0 { -1.0 } else { 1.0 };
        let wide = self.springs.wide.x;
        self.local(v(side * FOOT_GAP * lerp(1.0, wide, 0.7), 0.0))
    }

    fn crown(&self) -> V2 {
        self.local(v(0.0, 56.0 * self.shape.build.tall))
    }

    /// How far soft parts are trailing behind the body.
    pub fn sway(&self) -> V2 {
        (self.tuft - self.crown()).clamp_len(15.0)
    }

    pub fn curl_root(&self) -> V2 {
        let from_middle = |x: f32, y: f32| {
            let p = self.springs.now();
            self.local(v(x * p.wide, (y + 24.5 * self.shape.build.tall) * p.tall + 3.0 + p.lift))
        };
        match &self.shape.tail {
            Some(t) if t.root == Root::Tail => {
                from_middle(self.curl_side * (self.shape.half_width(t.y) - t.r0 * 0.9), t.y)
            }
            Some(t) if t.root == Root::Trunk => from_middle(-self.curl_side * 10.0, t.y),
            _ => self.rim[0] - self.up() * (3.0 * self.size),
        }
    }

    /// Angle of a piece of the curl, measured from straight up, and its length.
    fn curl_piece(&self, p: &Pose, n: usize) -> (f32, f32) {
        let side = self.curl_side;
        let n = n as f32;
        let body = p.lean + p.bend * 0.8;
        match &self.shape.tail {
            Some(t) if t.root == Root::Tail => {
                (side * (1.32 + 0.62 * p.curl_a - p.curl_k * 0.95 * t.hook * n), t.len / CURL as f32)
            }
            // A trunk hangs down in front and curls up with interest.
            Some(t) if t.root == Root::Trunk => {
                (PI + side * (0.12 + (0.62 - 0.5 * p.curl_a).max(0.0) * p.curl_k * 1.5 * n), t.len / CURL as f32)
            }
            _ => (body + side * (p.curl_a + p.curl_k * n), 7.9 - n * 0.42),
        }
    }

    /// Where a point of the curl belongs. Half follows the shape as designed and
    /// half follows the point before it, so a flick travels along like a whip.
    fn curl_target(&self, p: &Pose, i: usize) -> V2 {
        let up = self.up();
        let right = self.right();
        let mut at = self.curl_root();
        for n in 0..=i {
            let (a, len) = self.curl_piece(p, n);
            let step = (up * a.cos() + right * a.sin()) * (len * p.curl_len * self.size);
            if n == i && i > 0 {
                return (at + step).lerp(self.curl[i - 1] + step, 0.45);
            }
            at += step;
        }
        at
    }

    pub fn kick(&mut self, impulse: V2) {
        for i in 0..RIM {
            let up = (1.0 + (i as f32 / RIM as f32 * TAU).cos()) * 0.5;
            self.rim_v[i] += impulse * (0.3 + 0.7 * up);
        }
        for q in &mut self.curl_v {
            *q += impulse * 1.3;
        }
        self.tuft_v += impulse * 0.8;
    }

    pub fn flick(&mut self, power: f32) {
        let r = self.right();
        for (i, q) in self.curl_v.iter_mut().enumerate() {
            *q += r * (power * (i as f32 + 1.0) / CURL as f32);
        }
        self.tuft_v += r * (power * 0.35);
    }

    pub fn step(&mut self, target: &Pose, dt: f32) {
        self.springs.step(target, dt);
        self.carry += dt.min(0.1);
        while self.carry >= H {
            self.carry -= H;
            self.substep();
        }
    }

    fn substep(&mut self) {
        let p = self.springs.now();
        let up = self.up();
        let mut want = [V2::ZERO; RIM];
        for (i, w) in want.iter_mut().enumerate() {
            *w = self.local(outline(&p, i, &self.shape.build));
        }
        let gap = area(&want) - area(&self.rim);
        let press = (gap / (R * TALL * 2.0 * self.size)).clamp(-0.6, 0.6) * 5200.0;

        let mut force = [V2::ZERO; RIM];
        for i in 0..RIM {
            let (a, b) = ((i + RIM - 1) % RIM, (i + 1) % RIM);
            let off = want[i] - self.rim[i];
            let near = ((want[a] - self.rim[a]) + (want[b] - self.rim[b])) * 0.5;
            let edge = self.rim[b] - self.rim[a];
            let out = v(edge.y, -edge.x).norm();
            force[i] = off * 900.0 + (off - near) * 420.0 + (self.vel - self.rim_v[i]) * 19.0 + out * press;
        }
        for i in 0..RIM {
            self.rim_v[i] += force[i] * H;
            self.rim[i] += self.rim_v[i] * H;
            if self.grounded {
                let n = self.normal;
                let depth = (self.rim[i] - self.base).dot(n) - 1.5 * self.size;
                if depth < 0.0 {
                    self.rim[i] -= n * depth;
                    let into = self.rim_v[i].dot(n);
                    if into < 0.0 {
                        self.rim_v[i] -= n * into;
                    }
                    self.rim_v[i] = self.rim_v[i] * 0.985;
                }
            }
        }
        for i in 0..CURL {
            let t = self.curl_target(&p, i);
            let hz = 7.4 - i as f32 * 0.8;
            let w = TAU * hz;
            self.curl_v[i] += ((t - self.curl[i]) * (w * w) + (self.vel - self.curl_v[i]) * (2.0 * 0.3 * w)) * H;
            self.curl[i] += self.curl_v[i] * H;
        }
        for i in 0..CURL {
            let prev = if i == 0 { self.curl_root() } else { self.curl[i - 1] };
            let d = self.curl[i] - prev;
            let max = self.curl_piece(&p, i).1.max(7.0) * 1.16 * p.curl_len.max(0.3) * self.size;
            if d.len() > max {
                self.curl[i] = prev + d.norm() * max;
            }
        }
        let (w, crown) = (TAU * 4.6, self.crown());
        self.tuft_v += ((crown - self.tuft) * (w * w) + (self.vel - self.tuft_v) * (0.62 * w)) * H;
        self.tuft += self.tuft_v * H;
        let hang = if self.grounded { None } else { Some(self.frame()) };
        for j in 0..2 {
            // In the air the feet belong to the body, wherever it has wobbled to.
            let home = match &hang {
                Some(f) => f.to_world(v(if j == 0 { -FOOT_GAP } else { FOOT_GAP }, -25.0)),
                None => self.foot_home(j),
            };
            let f = &mut self.feet[j];
            if self.grounded {
                if f.t < 1.0 {
                    f.t = (f.t + H / f.dur).min(1.0);
                    let k = f.t * f.t * (3.0 - 2.0 * f.t);
                    f.pos = f.from.lerp(f.to, k) + up * ((f.t * PI).sin() * 6.0 * self.size);
                }
                self.feet_v[j] = V2::ZERO;
            } else {
                let w = TAU * 7.0;
                self.feet_v[j] += ((home - f.pos) * (w * w) + (self.vel - self.feet_v[j]) * (0.8 * w)) * H;
                f.pos += self.feet_v[j] * H;
                f.pos = home + (f.pos - home).clamp_len(3.5 * self.size);
                f.t = 1.0;
            }
        }
    }

    /// Steps whichever foot has been left behind. Returns the foot that just landed.
    pub fn walk_feet(&mut self, speed: f32) -> Option<usize> {
        let dir = self.right();
        // Short legs take small slow steps.
        let (short, slow) = if self.shape.gait == Gait::Waddle { (0.7, 1.35) } else { (1.0, 1.0) };
        let stride = (7.0 + speed.abs() * 0.085) * short;
        let dur = (0.22 - speed.abs() * 0.00045).clamp(0.09, 0.22) * slow;
        let mut landed = None;
        for j in 0..2 {
            if self.feet[j].t < 1.0 {
                if self.feet[j].t + 0.02 / self.feet[j].dur >= 1.0 {
                    landed = Some(j);
                }
                continue;
            }
            let home = self.foot_home(j);
            let off = (home - self.feet[j].pos).dot(dir);
            let still = speed.abs() < 4.0;
            let limit = if still { 3.0 } else { stride * 0.6 };
            if off.abs() > limit && self.feet[1 - j].t >= 0.75 {
                let ahead = if still { 0.0 } else { speed * dur + stride * 0.45 * speed.signum() };
                let f = &mut self.feet[j];
                f.from = f.pos;
                f.to = home + dir * ahead;
                f.t = 0.0;
                f.dur = dur;
            }
        }
        landed
    }

    /// Lands on whichever side is down. The points are renamed so the lowest one
    /// becomes the bottom, and it does not have to roll upright through the floor.
    pub fn right_itself(&mut self, upright: f32) {
        let off = wrap_angle(self.rot - upright);
        let shift = (off / TAU * RIM as f32).round() as i32;
        if shift != 0 {
            let k = shift.rem_euclid(RIM as i32) as usize;
            self.rim.rotate_right(k);
            self.rim_v.rotate_right(k);
        }
        self.rot = upright + off - shift as f32 * TAU / RIM as f32;
    }

    pub fn plant_feet(&mut self) {
        for j in 0..2 {
            let h = self.foot_home(j);
            self.feet[j] = Foot { pos: h, from: h, to: h, t: 1.0, dur: 0.2 };
        }
    }

    pub fn frame(&self) -> Frame {
        let c = self.center();
        let rest = Pose::default();
        let mut mean = V2::ZERO;
        let mut q = [V2::ZERO; RIM];
        for (i, k) in q.iter_mut().enumerate() {
            *k = outline(&rest, i, &self.shape.build);
            mean += *k;
        }
        mean = mean * (1.0 / RIM as f32);
        let (mut sxx, mut syy) = (0.0, 0.0);
        let (mut ax, mut ay) = (V2::ZERO, V2::ZERO);
        for i in 0..RIM {
            let k = q[i] - mean;
            let d = self.rim[i] - c;
            sxx += k.x * k.x;
            syy += k.y * k.y;
            ax += d * k.x;
            ay += d * k.y;
        }
        Frame { c, ax: ax * (1.0 / sxx), ay: ay * (1.0 / syy) }
    }
}

fn area(p: &[V2; RIM]) -> f32 {
    let mut a = 0.0;
    for i in 0..RIM {
        let q = p[(i + 1) % RIM];
        a += p[i].x * q.y - q.x * p[i].y;
    }
    a.abs() * 0.5
}
