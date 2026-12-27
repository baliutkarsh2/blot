//! A ball that was once dipped in ink. It knows about weight, edges and drawing
//! itself, and nothing about who throws it.

use crate::ink::Drop;
use crate::limb::{lit, mix};
use crate::math::*;
use crate::paint::{Canvas, Px};
use crate::shape::C3;
use crate::world::*;

/// From the middle to the edge.
pub const SIZE: f32 = 11.0;
const STEP: f32 = 1.0 / 240.0;
const GRAVITY: f32 = 1900.0;
/// In one step it never moves further than its own radius, so it cannot jump
/// through an edge without touching it.
const FASTEST: f32 = 2400.0;
const GRIP: f32 = 0.55;
/// Slower than this it stays down.
const SETTLE: f32 = 60.0;
/// A hit this hard squashes it and leaves ink.
pub const HARD: f32 = 520.0;
/// A window that jumps further than this at once has not pushed anything.
const JUMP: f32 = 400.0;

const RUBBER: C3 = [0.965, 0.42, 0.285];
const INK: C3 = [0.040, 0.050, 0.125];
const GLOW: C3 = [0.185, 0.225, 0.52];
const PALE: C3 = [0.84, 0.88, 1.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Keeper {
    Nobody,
    Hand,
    Pet,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ground {
    Floor,
    Edge(WinId),
}

/// Something it ran into.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub at: V2,
    /// Points away from the surface.
    pub normal: V2,
    pub speed: f32,
    pub win: Option<WinId>,
}

/// The soft round thing that it can bounce off.
#[derive(Clone, Copy, Debug)]
pub struct Pet {
    pub c: V2,
    pub rx: f32,
    pub ry: f32,
    pub vel: V2,
}

/// A visible part of the top or the side of a window. Solid from outside only.
#[derive(Clone, Copy, Debug)]
struct Edge {
    win: WinId,
    a: V2,
    b: V2,
    out: V2,
}

/// Flat against a surface for a moment before it leaves again.
#[derive(Clone, Copy, Debug)]
struct Press {
    normal: V2,
    t: f32,
    long: f32,
    deep: f32,
}

type V3 = [f32; 3];

/// Everything needed to draw it.
#[derive(Clone, Debug)]
pub struct Look {
    pub pos: V2,
    form: [f32; 3],
    pole: V3,
    side: V3,
    grow: f32,
    /// Where its shadow falls and how dark it is.
    shadow: Option<(f32, f32)>,
    specks: Vec<Drop>,
}

#[derive(Clone, Debug)]
pub struct Ball {
    pub pos: V2,
    pub vel: V2,
    /// Radians a second. Positive when it rolls to the right.
    pub spin: f32,
    /// Turning like a top, which shows other sides of it.
    twist: f32,
    pub keeper: Keeper,
    pub on: Option<Ground>,
    pub asleep: bool,
    /// Hits since the last look.
    pub hits: Vec<Hit>,
    /// How hard it just bounced off the pet.
    pub bumped: Option<Hit>,
    /// Windows that went somewhere else, and how far.
    pub moved: Vec<(WinId, V2)>,
    /// The height of whatever is below it.
    under: f32,
    was: V2,
    left: f32,
    touching: bool,
    still: f32,
    spot: V2,
    press: Option<Press>,
    wobble: Spring,
    axis: V2,
    /// Hides a sudden correction by catching up smoothly.
    ease: V2,
    edges: Vec<Edge>,
    screens: Vec<Screen>,
    seen: Vec<(WinId, Rect)>,
    /// Windows that it is in front of, until it has left them.
    through: Vec<WinId>,
    clear: bool,
    /// How fast the edge under it is moving.
    drift: V2,
    hand: Vec<(V2, f32)>,
    grab: V2,
    time: f32,
    pole: V3,
    side: V3,
    grow: f32,
    going: bool,
    specks: Vec<Drop>,
    rng: Rng,
}

impl Ball {
    pub fn new(at: V2, seed: u64) -> Ball {
        Ball {
            pos: at,
            vel: V2::ZERO,
            spin: 0.0,
            twist: 0.0,
            keeper: Keeper::Nobody,
            on: None,
            asleep: false,
            hits: Vec::new(),
            bumped: None,
            moved: Vec::new(),
            under: at.y + 1000.0,
            was: at,
            left: 0.0,
            touching: false,
            still: 0.0,
            spot: at,
            press: None,
            wobble: Spring::default(),
            axis: v(0.0, -1.0),
            ease: V2::ZERO,
            edges: Vec::new(),
            screens: Vec::new(),
            seen: Vec::new(),
            through: Vec::new(),
            clear: false,
            drift: V2::ZERO,
            hand: Vec::new(),
            grab: V2::ZERO,
            time: 0.0,
            pole: unit([-0.62, -0.66, -0.22]),
            side: unit([0.82, -0.57, 0.0]),
            grow: 0.0,
            going: false,
            specks: Vec::new(),
            rng: Rng::new(seed),
        }
    }

    pub fn touches(&self, p: V2) -> bool {
        p.dist(self.shown()) <= SIZE + 1.6
    }

    /// Shrinks away. `gone` says when nothing is left.
    pub fn leave(&mut self) {
        self.going = true;
        self.asleep = false;
    }

    pub fn leaving(&self) -> bool {
        self.going
    }

    pub fn gone(&self) -> bool {
        self.going && self.grow <= 0.0
    }

    /// Whether anything about it still changes from one picture to the next.
    pub fn busy(&self) -> bool {
        !self.asleep || self.grow < 1.0 || !self.specks.is_empty()
    }

    /// Height, movement and spin together, for each unit of weight.
    pub fn energy(&self, floor: f32) -> f32 {
        let turn = self.spin * SIZE;
        (floor - SIZE - self.pos.y) * GRAVITY + 0.5 * self.vel.dot(self.vel) + 0.2 * turn * turn
    }

    // Hands and paws.

    pub fn grab(&mut self, cursor: V2) {
        self.grab = self.shown() - cursor;
        self.keeper = Keeper::Hand;
        self.hand.clear();
        self.hand.push((cursor, self.time));
        self.free();
        (self.vel, self.ease) = (V2::ZERO, V2::ZERO);
        self.wobble.v += 1.6;
    }

    /// Lets go of it with the speed of the hand.
    pub fn release(&mut self, s: &Senses) {
        let v = self.hand_speed();
        self.let_go(s);
        self.vel = v;
        self.spin = v.x * 0.35 / SIZE;
        self.twist = self.rng.range(-3.0, 3.0) + v.x * 0.002;
    }

    /// Carried by the pet, wherever it wants it.
    pub fn carry(&mut self, to: V2, dt: f32) {
        if self.keeper != Keeper::Pet {
            self.ease = self.shown() - to;
            self.keeper = Keeper::Pet;
            self.free();
        }
        self.vel = self.vel.lerp((to - self.pos) * (1.0 / dt.max(0.004)), 0.4).clamp_len(FASTEST);
        (self.pos, self.was) = (to, to);
        self.spin = 0.0;
    }

    /// Off it goes, whoever had it.
    pub fn strike(&mut self, vel: V2, s: &Senses) {
        self.let_go(s);
        self.vel = vel.clamp_len(FASTEST);
        self.spin = vel.x * 0.6 / SIZE;
        self.twist = self.rng.range(-5.0, 5.0);
        self.axis = vel.norm();
        self.wobble.v += 2.2 + vel.len() * 0.006;
    }

    pub fn let_go(&mut self, s: &Senses) {
        self.keeper = Keeper::Nobody;
        self.free();
        self.clear = false;
        self.enter(s);
    }

    /// Rolls it on the spot, for whoever balances it.
    pub fn turn(&mut self, by: f32) {
        self.roll(by, 0.0);
    }

    /// Turned to a certain side, for pictures.
    pub fn show_side(&mut self, spin: f32, twist: f32) {
        self.roll(spin, twist);
    }

    fn free(&mut self) {
        self.asleep = false;
        self.still = 0.0;
        self.on = None;
        self.press = None;
        self.left = 0.0;
        self.was = self.pos;
    }

    fn hand_speed(&self) -> V2 {
        let (Some(first), Some(last)) = (self.hand.first(), self.hand.last()) else { return V2::ZERO };
        let t = self.time - first.1;
        if t < 0.004 {
            return V2::ZERO;
        }
        ((last.0 - first.0) * (1.0 / t)).clamp_len(2200.0)
    }

    // One moment.

    pub fn tick(&mut self, dt: f32, s: &Senses, pet: Option<Pet>) {
        let dt = dt.clamp(0.0, 0.5);
        self.time += dt;
        self.grow = clamp01(self.grow + if self.going { -dt * 5.0 } else { dt * 4.5 });
        self.look_round(dt, s);
        match self.keeper {
            Keeper::Hand => self.follow(dt, s),
            Keeper::Pet => {}
            Keeper::Nobody => {
                if self.asleep && !pet.is_some_and(|p| self.clear && self.within(&p) < 0.9) {
                    self.age(dt);
                    return;
                }
                if self.asleep {
                    self.free();
                }
                self.left += dt;
                while self.left >= STEP {
                    self.left -= STEP;
                    self.step(s, pet.as_ref());
                }
                self.rest(dt);
                self.under = self.below(s);
            }
        }
        self.wobble.step(0.0, 7.0, 0.22, dt);
        self.ease = self.ease * 0.5f32.powf(dt / 0.045);
        self.age(dt);
    }

    fn age(&mut self, dt: f32) {
        for d in &mut self.specks {
            d.vel.y += GRAVITY * 0.55 * dt;
            d.pos += d.vel * dt;
            d.shown = d.pos;
            d.life -= dt;
        }
        self.specks.retain(|d| d.life > 0.0);
    }

    fn follow(&mut self, dt: f32, s: &Senses) {
        self.hand.push((s.cursor, self.time));
        // A hand slows down just before it lets go, so look back a little.
        let old = self.time - 0.075;
        while self.hand.len() > 2 && self.hand[1].1 < old {
            self.hand.remove(0);
        }
        self.grab = self.grab * 0.5f32.powf(dt / 0.05);
        let to = s.cursor + self.grab;
        let vel = (to - self.pos) * (1.0 / dt.max(0.004));
        self.vel = self.vel.lerp(vel.clamp_len(FASTEST), clamp01(dt * 18.0));
        self.roll((to.x - self.pos.x) * 0.012, (to.y - self.pos.y) * 0.012);
        (self.pos, self.was) = (to, to);
    }

    /// Falls asleep once it has stayed in one place for a while.
    fn rest(&mut self, dt: f32) {
        if !self.touching || self.pos.dist(self.spot) > 0.7 || self.press.is_some() {
            (self.still, self.spot) = (0.0, self.pos);
            return;
        }
        self.still += dt;
        if self.still > 0.4 && self.wobble.x.abs() < 0.01 {
            self.asleep = true;
            (self.vel, self.drift, self.ease) = (V2::ZERO, V2::ZERO, V2::ZERO);
            (self.spin, self.twist, self.left) = (0.0, 0.0, 0.0);
            self.wobble = Spring::default();
            self.was = self.pos;
        }
    }

    // What is around it.

    fn look_round(&mut self, dt: f32, s: &Senses) {
        let same = self.seen.len() == s.windows.len()
            && self.seen.iter().zip(&s.windows).all(|(a, b)| a.0 == b.id && a.1 == b.rect)
            && self.screens == s.screens;
        if same {
            self.drift = self.drift * 0.5f32.powf(dt / 0.03);
            return;
        }
        let old = std::mem::take(&mut self.seen);
        let free = self.keeper == Keeper::Nobody;
        for (i, w) in s.windows.iter().enumerate() {
            let Some((_, was)) = old.iter().find(|k| k.0 == w.id) else { continue };
            if *was != w.rect {
                self.moved.push((w.id, v(w.rect.x0 - was.x0, w.rect.y0 - was.y0)));
            }
            if free && *was != w.rect && !self.through.contains(&w.id) {
                let hidden = s.windows[..i].iter().any(|f| f.rect.contains(self.pos));
                self.pushed(w.id, *was, w.rect, hidden, dt);
            }
        }
        self.seen.extend(s.windows.iter().map(|w| (w.id, w.rect)));
        self.screens.clone_from(&s.screens);
        self.edges = edges(s);
        if free {
            let on = self.on;
            self.free();
            self.on = on;
            self.come_back(s);
            self.enter(s);
        }
    }

    /// Notes which windows it is in front of now.
    fn enter(&mut self, s: &Senses) {
        let at = self.pos;
        for w in &s.windows {
            if w.rect.contains(at) && !self.through.contains(&w.id) {
                self.through.push(w.id);
            }
        }
        self.through.retain(|id| s.win(*id).is_some_and(|w| reach(&w.rect, at) < SIZE));
    }

    /// A window moved from one place to another and may have taken it along.
    fn pushed(&mut self, id: WinId, a: Rect, b: Rect, hidden: bool, dt: f32) {
        let d = [b.x0 - a.x0, b.x1 - a.x1, b.y0 - a.y0, b.y1 - a.y1];
        let most = d.iter().fold(0.0f32, |m, k| m.max(k.abs()));
        if most > JUMP {
            return;
        }
        let per = 1.0 / dt.max(0.008);
        if self.on == Some(Ground::Edge(id)) && d[2] * per > -500.0 {
            // It clings a little, and what is left makes it roll.
            let dx = if (d[0] - d[1]).abs() < 1.5 { d[0] } else { 0.0 };
            if d[2] * per < 700.0 {
                self.pos += v(dx * 0.6, d[2]);
                self.was = self.pos;
                self.spot += v(dx * 0.6, d[2]);
            }
            let speed = v(dx * 0.4 * per, 0.0).clamp_len(900.0);
            self.drift = self.drift.lerp(speed, clamp01(dt * 16.0));
            return;
        }
        if hidden {
            return;
        }
        let n = (most / 4.0).ceil().clamp(1.0, 100.0) as i32;
        for i in 1..=n {
            let k = i as f32 / n as f32;
            let r = Rect::new(a.x0 + d[0] * k, a.y0 + d[2] * k, a.x1 + d[1] * k, a.y1 + d[3] * k);
            let near = v(self.pos.x.clamp(r.x0, r.x1), self.pos.y.clamp(r.y0, r.y1));
            let off = self.pos - near;
            let far = off.len();
            if far <= 0.01 || far >= SIZE {
                continue;
            }
            let normal = off * (1.0 / far);
            if normal.y > 0.5 {
                // Nothing is solid from below.
                continue;
            }
            self.pos += normal * (SIZE - far);
            self.was = self.pos;
            let side = if normal.x < 0.0 { d[0] } else { d[1] };
            let speed = (side * normal.x + d[2] * normal.y).max(0.0) * per;
            let now = self.vel.dot(normal);
            let want = speed.min(900.0);
            if now < want {
                self.vel += normal * (want - now);
            }
        }
    }

    /// Back onto the nearest screen when the one it was on has gone.
    fn come_back(&mut self, s: &Senses) {
        let lost = !self.pos.x.is_finite() || !self.pos.y.is_finite();
        if !lost && s.screens.iter().any(|k| k.full.grow(SIZE * 3.0).contains(self.pos)) {
            return;
        }
        let at = if lost { V2::ZERO } else { self.pos };
        let screen = s.screen_at(at);
        let edge = 60.0f32.min(screen.work.w() * 0.4);
        let x = at.x.clamp(screen.work.x0 + edge, screen.work.x1 - edge);
        self.pos = v(x, screen.full.y0 + SIZE + 2.0);
        (self.vel, self.spin, self.ease) = (V2::ZERO, 0.0, V2::ZERO);
        self.free();
    }

    // The physics.

    fn step(&mut self, s: &Senses, pet: Option<&Pet>) {
        self.was = self.pos;
        self.roll(self.spin * STEP, self.twist * STEP);
        if let Some(p) = &mut self.press {
            p.t += STEP;
            if p.t < p.long {
                return;
            }
            self.wobble = Spring { x: 0.0, v: -p.deep * 26.0 };
            self.axis = p.normal;
            self.press = None;
        }
        self.pos += self.vel * STEP + v(0.0, 0.5 * GRAVITY * STEP * STEP);
        self.vel.y += GRAVITY * STEP;
        self.vel = (self.vel * (1.0 - 0.1 * STEP)).clamp_len(FASTEST);
        self.twist *= 1.0 - 0.5 * STEP;
        self.on = None;
        self.touching = false;

        if let Some(p) = pet {
            self.meet(p);
        }
        for i in 0..self.edges.len() {
            let e = self.edges[i];
            if !self.through.contains(&e.win) {
                self.touch_edge(&e);
            }
        }
        self.touch_screen(s);

        // Squeezed in or come up from below, so it is in front of the window now.
        let at = self.pos;
        for (id, r) in &self.seen {
            if !self.through.contains(id) && r.contains(at) {
                self.through.push(*id);
            }
        }
        let seen = &self.seen;
        self.through.retain(|id| seen.iter().any(|k| k.0 == *id && reach(&k.1, at) < SIZE));
    }

    fn touch_edge(&mut self, e: &Edge) {
        let d = self.pos - e.a;
        let h = d.dot(e.out);
        if h <= 0.0 || h >= SIZE {
            return;
        }
        let long = e.b.dist(e.a);
        let along = (e.b - e.a) * (1.0 / long);
        let t = d.dot(along);
        let (normal, deep) = if (0.0..=long).contains(&t) {
            (e.out, SIZE - h)
        } else {
            let off = self.pos - if t < 0.0 { e.a } else { e.b };
            let far = off.len();
            if far >= SIZE || far < 0.01 {
                return;
            }
            (off * (1.0 / far), SIZE - far)
        };
        self.hit(normal, deep, Some(e.win));
        if normal.y < -0.7 {
            self.on = Some(Ground::Edge(e.win));
            self.slow(normal, self.drift);
        }
    }

    fn touch_screen(&mut self, s: &Senses) {
        let screen = s.screen_at(self.pos);
        for side in [-1.0f32, 1.0] {
            let wall = if side > 0.0 { screen.full.x1 } else { screen.full.x0 };
            let past = (self.pos.x + side * SIZE - wall) * side;
            if past > 0.0 && closed(s, &screen, side, self.pos.y) {
                self.hit(v(-side, 0.0), past, None);
            }
        }
        let top = screen.full.y0 + SIZE - self.pos.y;
        if top > 0.0 && !s.screens.iter().any(|k| k.full.contains(v(self.pos.x, screen.full.y0 - 4.0))) {
            self.hit(v(0.0, 1.0), top, None);
        }
        let deep = self.pos.y + SIZE - screen.work.y1;
        if deep > 0.0 {
            let up = v(0.0, -1.0);
            self.hit(up, deep, None);
            self.on = Some(Ground::Floor);
            self.slow(up, V2::ZERO);
        }
    }

    fn hit(&mut self, normal: V2, deep: f32, win: Option<WinId>) {
        self.pos += normal * deep;
        if deep > SIZE {
            self.ease -= normal * deep;
        }
        self.touching = true;
        let moving = if win.is_some() { self.drift } else { V2::ZERO };
        let speed = self.bounce(normal, moving, 1.0);
        if speed < 170.0 {
            return;
        }
        self.hits.push(Hit { at: self.pos - normal * SIZE, normal, speed, win });
        self.twist += self.rng.range(-1.0, 1.0) * (speed * 0.006).min(6.0);
        self.axis = normal;
        if speed < HARD {
            self.wobble.v += speed * 0.009;
            return;
        }
        let k = clamp01(speed / 1900.0);
        self.press = Some(Press { normal, t: 0.0, long: lerp(0.02, 0.055, k), deep: lerp(0.12, 0.44, k) });
        for _ in 0..(k * 6.0) as usize {
            let side = v(-normal.y, normal.x) * self.rng.sign();
            let vel = side * self.rng.range(60.0, 210.0) + normal * self.rng.range(60.0, 260.0) * (0.5 + k);
            let pos = self.pos - normal * (SIZE - 2.0) + side * self.rng.range(4.0, 9.0);
            let life = self.rng.range(0.2, 0.42);
            self.specks.push(Drop { pos, vel, r: self.rng.range(0.9, 2.0), life, shown: pos });
        }
    }

    /// Bounces off a surface that moves with `u` and says how hard it came in.
    fn bounce(&mut self, normal: V2, u: V2, spring: f32) -> f32 {
        let rel = self.vel - u;
        let speed = -rel.dot(normal);
        if speed <= 0.0 {
            return 0.0;
        }
        let back = if speed < SETTLE { 0.0 } else { lerp(0.77, 0.58, clamp01(speed / 2200.0)) * spring };
        let along = v(-normal.y, normal.x);
        let slip = rel.dot(along) - self.spin * SIZE;
        let most = GRIP * (1.0 + back) * speed;
        let rub = (-slip * 2.0 / 7.0).clamp(-most, most);
        self.vel += normal * (speed * (1.0 + back)) + along * rub;
        self.spin -= rub * 2.5 / SIZE;
        speed
    }

    /// Rolling costs a little.
    fn slow(&mut self, normal: V2, u: V2) {
        let along = v(-normal.y, normal.x);
        let speed = (self.vel - u).dot(along);
        let brake = ((speed.abs() * 0.85 + 42.0) * STEP).min(speed.abs()) * speed.signum();
        self.vel -= along * brake;
        let turn = self.spin * SIZE;
        self.spin = (turn - brake.clamp(-turn.abs(), turn.abs())) / SIZE;
        self.twist *= 1.0 - 2.5 * STEP;
    }

    /// 1 where it just touches the pet, less further in.
    fn within(&self, p: &Pet) -> f32 {
        let d = self.pos - p.c;
        v(d.x / (p.rx + SIZE), d.y / (p.ry + SIZE)).len()
    }

    fn meet(&mut self, p: &Pet) {
        let k = self.within(p);
        if k >= 1.0 {
            self.clear = true;
            return;
        }
        if !self.clear {
            return;
        }
        let d = self.pos - p.c;
        let (a, b) = (p.rx + SIZE, p.ry + SIZE);
        let low = self.pos.y > p.c.y;
        let normal = if low { v(d.x.signum(), 0.0) } else { v(d.x / (a * a), d.y / (b * b)).norm() };
        self.pos += normal * ((1.0 - k) * a.min(b)).min(1.5);
        self.touching = true;
        let speed = self.bounce(normal, p.vel, 0.8);
        if speed > 90.0 {
            self.axis = normal;
            self.wobble.v += speed * 0.008;
            self.bumped = Some(Hit { at: self.pos - normal * SIZE, normal, speed, win: None });
        }
    }

    /// Turns the pattern, once round the line of sight and once like a top.
    fn roll(&mut self, spin: f32, twist: f32) {
        let ((s, c), (ts, tc)) = (spin.sin_cos(), twist.sin_cos());
        let turn = |p: V3| {
            let (x, y) = (p[0] * c - p[1] * s, p[0] * s + p[1] * c);
            [x * tc + p[2] * ts, y, p[2] * tc - x * ts]
        };
        self.pole = unit(turn(self.pole));
        let side = turn(self.side);
        let k = dot(side, self.pole);
        self.side = unit([side[0] - self.pole[0] * k, side[1] - self.pole[1] * k, side[2] - self.pole[2] * k]);
    }

    // Looks.

    /// Where it is between the last two steps.
    pub fn shown(&self) -> V2 {
        self.was.lerp(self.pos, clamp01(self.left / STEP)) + self.ease
    }

    fn below(&self, s: &Senses) -> f32 {
        let floor = s.floor(self.pos).y;
        self.edges
            .iter()
            .filter(|e| e.out.y < 0.0 && !self.through.contains(&e.win))
            .filter(|e| self.pos.x > e.a.x && self.pos.x < e.b.x && e.a.y > self.pos.y + SIZE - 3.0)
            .fold(floor, |m, e| m.min(e.a.y))
    }

    pub fn look(&self) -> Look {
        let (mut w, mut n) = (self.wobble.x.clamp(-0.3, 0.45), self.axis);
        if let Some(p) = &self.press {
            (w, n) = (p.deep * hump(0.0, p.long, p.t.max(STEP)), p.normal);
        }
        let fly = if self.keeper == Keeper::Pet { 0.0 } else { smooth(450.0, 2300.0, self.vel.len()) * 0.24 };
        let fly = if self.press.is_some() { 0.0 } else { fly };
        let u = self.vel.norm();
        let shape = |a: V2, k: f32, across: f32| {
            [k * a.x * a.x + across * a.y * a.y, (k - across) * a.x * a.y, k * a.y * a.y + across * a.x * a.x]
        };
        let (p, q) = (shape(n, -w, w * 0.6), shape(u, fly, -fly * 0.55));
        let form = [1.0 + p[0] + q[0], p[1] + q[1], 1.0 + p[2] + q[2]];
        let mut pos = self.shown();
        let flat = self.press.map(|p| p.normal).or(self.on.map(|_| v(0.0, -1.0)));
        if let Some(n) = flat {
            // Stays on the surface while its shape changes.
            let reach = v(form[0] * n.x + form[1] * n.y, form[1] * n.x + form[2] * n.y).len();
            pos += n * ((reach - 1.0) * SIZE);
        }
        let shadow = (self.keeper == Keeper::Nobody).then(|| {
            let y = self.under;
            (y, (1.0 - smooth(0.0, 110.0, y - pos.y - SIZE) * 0.9) * self.grow)
        });
        let grow = self.grow;
        let grow = if self.going { grow } else { grow + 0.35 * hump(0.35, 1.0, grow) };
        Look { pos, form, pole: self.pole, side: self.side, grow, shadow, specks: self.specks.clone() }
    }
}

/// How far a point is from a rectangle. Nothing inside it.
fn reach(r: &Rect, p: V2) -> f32 {
    p.dist(v(p.x.clamp(r.x0, r.x1), p.y.clamp(r.y0, r.y1)))
}

/// Whether the side of a screen is a wall for something this high up.
fn closed(s: &Senses, screen: &Screen, side: f32, y: f32) -> bool {
    let f = screen.full;
    let x = if side > 0.0 { f.x1 + 4.0 } else { f.x0 - 4.0 };
    let y = y.clamp(f.y0 + 1.0, f.y1 - 1.0);
    match s.screens.iter().find(|k| k.full.contains(v(x, y))) {
        Some(next) => y > next.work.y1 - SIZE * 0.5,
        None => true,
    }
}

fn cut(parts: &mut Vec<(f32, f32)>, a: f32, b: f32) {
    let mut next = Vec::with_capacity(parts.len() + 1);
    for &(x0, x1) in parts.iter() {
        if b <= x0 || a >= x1 {
            next.push((x0, x1));
            continue;
        }
        if a > x0 {
            next.push((x0, a));
        }
        if b < x1 {
            next.push((b, x1));
        }
    }
    *parts = next;
}

/// The parts of tops and sides of windows that can be seen.
fn edges(s: &Senses) -> Vec<Edge> {
    let mut out = Vec::new();
    for (i, w) in s.windows.iter().enumerate() {
        let r = w.rect;
        let screen = s.screen_at(r.center());
        let (full, work) = (screen.full, screen.work);
        let fills = r.x0 <= work.x0 + 8.0 && r.x1 >= work.x1 - 8.0 && r.y0 <= work.y0 + 8.0 && r.y1 >= work.y1 - 8.0;
        if fills {
            continue;
        }
        let fronts = &s.windows[..i];
        if r.y0 - SIZE * 2.0 >= full.y0 && r.y0 < work.y1 - SIZE {
            let mut parts = vec![(r.x0.max(full.x0), r.x1.min(full.x1))];
            for f in fronts.iter().filter(|f| r.y0 >= f.rect.y0 && r.y0 < f.rect.y1) {
                cut(&mut parts, f.rect.x0, f.rect.x1);
            }
            for (a, b) in parts.into_iter().filter(|p| p.1 - p.0 > SIZE) {
                out.push(Edge { win: w.id, a: v(a, r.y0), b: v(b, r.y0), out: v(0.0, -1.0) });
            }
        }
        for side in [-1.0f32, 1.0] {
            let x = if side > 0.0 { r.x1 } else { r.x0 };
            if x < full.x0 + 3.0 || x > full.x1 - 3.0 {
                continue;
            }
            let mut parts = vec![(r.y0.max(full.y0), r.y1.min(full.y1))];
            for f in fronts.iter().filter(|f| x > f.rect.x0 && x < f.rect.x1) {
                cut(&mut parts, f.rect.y0, f.rect.y1);
            }
            // Windows that lie side by side are one wide page, not two walls.
            for f in s.windows.iter().filter(|f| f.id != w.id) {
                let other = if side > 0.0 { f.rect.x0 } else { f.rect.x1 };
                if (other - x).abs() < 10.0 {
                    cut(&mut parts, f.rect.y0, f.rect.y1);
                }
            }
            for (a, b) in parts.into_iter().filter(|p| p.1 - p.0 > SIZE) {
                out.push(Edge { win: w.id, a: v(x, a), b: v(x, b), out: v(side, 0.0) });
            }
        }
    }
    out
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: V3) -> V3 {
    let k = 1.0 / dot(a, a).sqrt().max(1e-6);
    [a[0] * k, a[1] * k, a[2] * k]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

// Drawing. The ball and what it throws on the ground are separate pictures,
// because only the ball itself may catch a click.

fn fit(r: Rect, scale: f32, out: &mut Canvas) {
    let (x, y) = ((r.x0 * scale).floor() as i32, (r.y0 * scale).floor() as i32);
    let (w, h) = ((r.x1 * scale).ceil() as i32 - x, (r.y1 * scale).ceil() as i32 - y);
    out.reset(x, y, w.max(1) as usize, h.max(1) as usize);
}

fn each(r: Rect, scale: f32, out: &mut Canvas, mut f: impl FnMut(V2, &mut u32)) {
    let k = |x: f32, o: i32, n: usize| ((x * scale).floor() as i32 - o).clamp(0, n as i32) as usize;
    let (x0, x1) = (k(r.x0, out.x, out.w), k(r.x1 + 1.0, out.x, out.w));
    let (y0, y1) = (k(r.y0, out.y, out.h), k(r.y1 + 1.0, out.y, out.h));
    for y in y0..y1 {
        for x in x0..x1 {
            let p = v((x as i32 + out.x) as f32 + 0.5, (y as i32 + out.y) as f32 + 0.5) * (1.0 / scale);
            f(p, &mut out.px[y * out.w + x]);
        }
    }
}

impl Look {
    fn bounds(&self) -> Rect {
        Rect::empty_at(self.pos).grow(SIZE * 1.4 + 3.0)
    }

    fn ground(&self) -> Option<Rect> {
        let mut r: Option<Rect> = None;
        let mut add = |p: V2, k: f32| r.get_or_insert(Rect::empty_at(p)).include(p, k);
        if let Some((y, dark)) = self.shadow {
            if dark > 0.02 {
                add(v(self.pos.x - SIZE * 1.4, y), 5.0);
                add(v(self.pos.x + SIZE * 1.4, y), 5.0);
            }
        }
        for d in &self.specks {
            add(d.shown, d.r + 2.0);
        }
        r
    }

    /// Only the ball, on a canvas just big enough for it.
    pub fn draw(&self, scale: f32, out: &mut Canvas) {
        fit(self.bounds(), scale, out);
        self.paint(scale, out);
    }

    /// Its shadow and the ink it splashes. False when there is nothing to see.
    pub fn draw_ground(&self, scale: f32, out: &mut Canvas) -> bool {
        let Some(r) = self.ground() else { return false };
        fit(r, scale, out);
        self.paint_ground(scale, out);
        true
    }

    pub fn paint_ground(&self, scale: f32, out: &mut Canvas) {
        let Some(all) = self.ground() else { return };
        if let Some((y, dark)) = self.shadow {
            let c = v(self.pos.x, y);
            each(all, scale, out, |p, slot| {
                let l = v((p.x - c.x) / (SIZE * 1.3), (p.y - c.y) / (SIZE * 0.3)).len();
                if l < 1.0 {
                    Px::flat([0.0, 0.0, 0.03], 0.36 * (1.0 - l) * dark).onto(slot);
                }
            });
        }
        for d in &self.specks {
            let r = d.r * smooth(0.0, 0.12, d.life);
            each(Rect::empty_at(d.shown).grow(r + 1.5), scale, out, |p, slot| {
                let far = p.dist(d.shown) - r;
                let line = clamp01(1.0 - far) * clamp01(far * scale + 1.0) * 0.4;
                if line > 0.0 {
                    Px::flat(PALE, line).onto(slot);
                }
                let a = clamp01(0.5 - far * scale);
                if a > 0.0 {
                    Px::flat(mix(INK, GLOW, 0.25), a).onto(slot);
                }
            });
        }
    }

    pub fn paint(&self, scale: f32, out: &mut Canvas) {
        let size = SIZE * self.grow;
        if size < 0.3 {
            return;
        }
        let [a, b, c] = self.form;
        let k = 1.0 / (a * c - b * b).max(0.1);
        let back = |p: V2| v((c * p.x - b * p.y) * k, (a * p.y - b * p.x) * k);
        let third = cross(self.pole, self.side);
        let fine = 1.1 / (size * scale);
        // Ink lies on one half with drips over the edge, and one drop has run on.
        let inked = |n: V3| {
            let q = [dot(n, self.side), dot(n, third), dot(n, self.pole)];
            let round = q[1].atan2(q[0]);
            let drip = 0.20 * (round * 5.0).cos() + 0.07 * (round * 2.0 + 1.0).sin();
            let edge = q[2] - 0.14 - drip * (1.0 - q[2] * q[2]);
            let lone = 0.27 - unit_far(q, [0.52, 0.45, -0.72]);
            let wide = fine / n[2].max(0.28);
            smooth(-wide, wide, edge.max(lone))
        };
        each(self.bounds(), scale, out, |p, slot| {
            let q = back(p - self.pos) * (1.0 / size);
            let r = q.len();
            let steep = if r > 1e-4 { back(q * (1.0 / r)).len() } else { 1.0 };
            let d = (r - 1.0) * size / steep;
            if d > 1.6 {
                return;
            }
            let k = if r > 0.999 { 0.999 / r } else { 1.0 };
            let (nx, ny) = (q.x * k, q.y * k);
            let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
            let ink = inked([nx, ny, nz]);
            let line = clamp01(1.5 - d) * clamp01(d * scale + 1.0) * 0.5;
            if line > 0.0 {
                Px::flat(PALE, line).onto(slot);
            }
            let cover = clamp01(0.5 - d * scale);
            if cover <= 0.0 {
                return;
            }
            let toward = nx * -0.54 + ny * -0.84;
            let rim = (1.0 - nz) * (1.0 - nz).sqrt();
            let mut wet = mix(INK, GLOW, 0.12 + 0.62 * rim);
            let under = (nx * 0.42 + ny * 0.8).max(0.0) * (1.0 - nz) * 0.6;
            wet = mix(wet, RUBBER, under * 0.35);
            let mut c = mix(lit(RUBBER, nx, ny, nz, 0.0), wet, ink);
            let shine = toward * 0.80 + nz * 0.60;
            c = mix(c, [1.0, 0.97, 0.95], smooth(0.945, 0.985, shine) * lerp(0.72, 0.92, ink));
            c = mix(c, [1.0, 0.98, 0.96], smooth(0.62, 0.95, shine) * 0.10);
            Px::flat(c, cover).onto(slot);
        });
    }
}

fn unit_far(a: V3, b: V3) -> f32 {
    let b = unit(b);
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    dot(d, d).sqrt()
}
