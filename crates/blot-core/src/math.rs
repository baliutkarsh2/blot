use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

pub const TAU: f32 = std::f32::consts::TAU;
pub const PI: f32 = std::f32::consts::PI;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V2 {
    pub x: f32,
    pub y: f32,
}

pub const fn v(x: f32, y: f32) -> V2 {
    V2 { x, y }
}

impl V2 {
    pub fn rotate(self, a: f32) -> V2 {
        let (s, c) = a.sin_cos();
        V2 { x: self.x * c - self.y * s, y: self.x * s + self.y * c }
    }
    pub const ZERO: V2 = v(0.0, 0.0);

    pub fn dot(self, o: V2) -> f32 {
        self.x * o.x + self.y * o.y
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn dist(self, o: V2) -> f32 {
        (self - o).len()
    }
    pub fn norm(self) -> V2 {
        let l = self.len();
        if l > 1e-6 {
            self * (1.0 / l)
        } else {
            V2::ZERO
        }
    }
    pub fn clamp_len(self, max: f32) -> V2 {
        let l = self.len();
        if l > max {
            self * (max / l)
        } else {
            self
        }
    }
    pub fn lerp(self, o: V2, t: f32) -> V2 {
        self + (o - self) * t
    }
}

impl Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        v(self.x + o.x, self.y + o.y)
    }
}
impl Sub for V2 {
    type Output = V2;
    fn sub(self, o: V2) -> V2 {
        v(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f32> for V2 {
    type Output = V2;
    fn mul(self, k: f32) -> V2 {
        v(self.x * k, self.y * k)
    }
}
impl Neg for V2 {
    type Output = V2;
    fn neg(self) -> V2 {
        v(-self.x, -self.y)
    }
}
impl AddAssign for V2 {
    fn add_assign(&mut self, o: V2) {
        *self = *self + o;
    }
}
impl SubAssign for V2 {
    fn sub_assign(&mut self, o: V2) {
        *self = *self - o;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Rect {
    pub const fn new(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect { x0, y0, x1, y1 }
    }
    pub fn w(&self) -> f32 {
        self.x1 - self.x0
    }
    pub fn h(&self) -> f32 {
        self.y1 - self.y0
    }
    pub fn center(&self) -> V2 {
        v((self.x0 + self.x1) * 0.5, (self.y0 + self.y1) * 0.5)
    }
    pub fn contains(&self, p: V2) -> bool {
        p.x >= self.x0 && p.x < self.x1 && p.y >= self.y0 && p.y < self.y1
    }
    pub fn grow(&self, k: f32) -> Rect {
        Rect::new(self.x0 - k, self.y0 - k, self.x1 + k, self.y1 + k)
    }
    pub fn include(&mut self, p: V2, r: f32) {
        self.x0 = self.x0.min(p.x - r);
        self.y0 = self.y0.min(p.y - r);
        self.x1 = self.x1.max(p.x + r);
        self.y1 = self.y1.max(p.y + r);
    }
    pub fn empty_at(p: V2) -> Rect {
        Rect::new(p.x, p.y, p.x, p.y)
    }
}

pub fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}
/// How far past the last whole number this is.
pub fn past_whole(t: f32) -> f32 {
    t - t.floor()
}
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn smooth(a: f32, b: f32, t: f32) -> f32 {
    let k = clamp01((t - a) / (b - a));
    k * k * (3.0 - 2.0 * k)
}
/// Rises and falls once between `a` and `b`.
pub fn hump(a: f32, b: f32, t: f32) -> f32 {
    if t <= a || t >= b {
        0.0
    } else {
        ((t - a) / (b - a) * PI).sin()
    }
}
pub fn wrap_angle(mut a: f32) -> f32 {
    while a > PI {
        a -= TAU;
    }
    while a < -PI {
        a += TAU;
    }
    a
}
/// Smooth union of two distances.
pub fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
}

impl Spring {
    pub fn at(x: f32) -> Spring {
        Spring { x, v: 0.0 }
    }
    pub fn step(&mut self, target: f32, hz: f32, damping: f32, dt: f32) {
        let w = TAU * hz;
        let steps = ((dt * w / 0.35).ceil() as i32).clamp(1, 16);
        let h = dt / steps as f32;
        for _ in 0..steps {
            self.v += (w * w * (target - self.x) - 2.0 * damping * w * self.v) * h;
            self.x += self.v * h;
        }
    }
}

#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15 | 1)
    }
    /// Seeds that lie close together only drift apart after a few steps.
    pub fn warm_up(&mut self) {
        for _ in 0..4 {
            self.next();
        }
    }
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
    pub fn sign(&mut self) -> f32 {
        if self.chance(0.5) {
            1.0
        } else {
            -1.0
        }
    }
    /// Waiting time with the given average.
    pub fn wait(&mut self, mean: f32) -> f32 {
        -(1.0 - self.f()).max(1e-4).ln() * mean
    }
    pub fn pick_weighted(&mut self, w: &[f32]) -> usize {
        let total: f32 = w.iter().sum();
        let mut t = self.f() * total;
        for (i, k) in w.iter().enumerate() {
            t -= k;
            if t <= 0.0 && *k > 0.0 {
                return i;
            }
        }
        w.iter().position(|k| *k > 0.0).unwrap_or(0)
    }
}

fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

pub fn noise(x: f32, y: f32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (x - xi, y - yi);
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (a, b) = (xi as i32, yi as i32);
    lerp(
        lerp(hash(a, b), hash(a + 1, b), ux),
        lerp(hash(a, b + 1), hash(a + 1, b + 1), ux),
        uy,
    )
}
