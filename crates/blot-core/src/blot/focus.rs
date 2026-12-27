//! Keeping someone company while they concentrate. It sits down with a pot of
//! ink and a straw and drinks slowly, and when the pot is empty the time is up.

use super::*;
use crate::pot::{Pot, Spark, SPARKS};
use crate::vigil::Vigil;

/// Seconds after the end when it is still worth telling anyone.
const LATE: f64 = 300.0;

/// What it is doing with the pot, and for how long.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sip {
    Wait,
    Drink,
    Bubbles,
    Hum,
}

#[derive(Clone, Debug)]
pub(super) struct Table {
    pub pot: Option<Pot>,
    sip: Sip,
    t: f32,
    /// Seconds until it does something again.
    next: f32,
    look: (f32, f32),
    look_t: f32,
    shut: f32,
    rang: bool,
}

impl Default for Table {
    fn default() -> Table {
        Table { pot: None, sip: Sip::Wait, t: 0.0, next: 2.0, look: (0.0, 0.0), look_t: 0.0, shut: 0.0, rang: false }
    }
}

impl Blot {
    /// Sits down with whoever is about to concentrate, for this many seconds.
    pub fn focus(&mut self, secs: f32, s: &Senses) {
        self.mind.vigil = Some(Vigil::new(s.unix, s.up, secs));
        self.events.push(Event::Save);
        self.table = Table::default();
        if !self.act.is_firm() {
            self.interrupt(if self.asleep() { Act::Wake } else { Act::Rest { dur: 0.05 } });
        }
    }

    /// Done early, which is nobody's business.
    pub fn stop_focus(&mut self) {
        self.mind.vigil = None;
        self.events.push(Event::Save);
        if self.act == Act::Focus {
            self.set(Act::Rest { dur: 12.0 });
        }
    }

    pub fn focusing(&self) -> bool {
        self.mind.vigil.is_some()
    }

    /// Seconds left, if it is keeping someone company.
    pub fn focus_left(&self, unix: f64) -> Option<f32> {
        self.mind.vigil.as_ref().map(|f| f.left(unix))
    }

    /// True once when the time is up. Not if that was long ago, because then
    /// nobody was here.
    pub fn rings(&mut self, s: &Senses) -> bool {
        let seen = self.mind.last_seen;
        if let Some(f) = self.mind.vigil.as_mut().filter(|f| !f.told) {
            f.follow(s.unix, s.up, seen);
            if f.late(s.unix) >= 0.0 {
                f.told = true;
                self.table.rang = f.late(s.unix) < LATE;
            }
        }
        std::mem::take(&mut self.table.rang)
    }

    pub(super) fn keep_vigil(&mut self, s: &Senses) {
        let seen = self.mind.last_seen;
        let Some(f) = &mut self.mind.vigil else { return };
        f.follow(s.unix, s.up, seen);
        let late = f.late(s.unix);
        if late < 0.0 {
            return;
        }
        if !f.told {
            f.told = true;
            self.table.rang = late < LATE;
        }
        if late >= LATE {
            self.mind.vigil = None;
            self.events.push(Event::Save);
            if self.act == Act::Focus {
                self.set(Act::Rest { dur: 8.0 });
            }
        } else if self.act == Act::Focus && self.table.sip == Sip::Wait {
            self.begin_cheer();
        }
    }

    pub(super) fn begin_cheer(&mut self) {
        self.mind.vigil = None;
        self.events.push(Event::Save);
        self.mind.diary.note(crate::Note::Focused);
        self.interrupt(Act::Cheer);
    }

    /// What it wants when it is keeping someone company. Nothing else will do.
    pub(super) fn sit_down(&mut self, s: &Senses) {
        if self.mind.vigil.as_ref().is_some_and(|f| f.late(s.unix) >= 0.0) {
            self.begin_cheer();
        } else {
            self.set(Act::Focus);
        }
    }

    pub(super) fn sipping(&self) -> bool {
        self.table.sip != Sip::Wait
    }

    /// The pot stands where it was put, and goes when Blot does.
    pub(super) fn tend_pot(&mut self, dt: f32) {
        let on_foot = matches!(self.on, On::Floor | On::Edge(_)) && self.act != Act::Held;
        let going = matches!(self.act, Act::Walk { .. } | Act::Leap { .. } | Act::Fly { .. } | Act::Turn | Act::Greet);
        let stays = on_foot && !going && (self.focusing() || self.act == Act::Cheer);
        if let Some(pot) = &mut self.table.pot {
            pot.step(dt, stays);
            pot.dx -= self.pace * dt;
            if pot.gone() || !on_foot && self.act != Act::Cheer {
                self.table.pot = None;
            }
        }
    }

    fn set_pot(&mut self, level: f32) {
        let shape = self.body.shape;
        let far = shape.half_width(-14.0).max(shape.half_width(0.0) * 0.92).max(FOOT_GAP + 6.0) + 18.5;
        let room = |side: f32| self.ledge.map_or(0.0, |l| if side > 0.0 { l.x1 - self.anchor.x } else { self.anchor.x - l.x0 });
        let side = if room(self.dir) > far + 16.0 || room(self.dir) >= room(-self.dir) { self.dir } else { -self.dir };
        self.dir = side;
        self.table.pot = Some(Pot::new(side * far, level));
    }

    fn pot_side(&self) -> f32 {
        self.table.pot.as_ref().map_or(self.dir, |p| p.dx.signum())
    }

    pub(super) fn run_focus(&mut self, s: &Senses, p: &mut Pose) -> bool {
        let (left, long) = self.mind.vigil.as_ref().map_or((0.0, 1.0), |f| (f.left(s.unix), f.long));
        let level = clamp01(left / long);
        let t = self.t;
        if self.start() {
            (self.table.sip, self.table.t, self.table.next) = (Sip::Wait, 0.0, 2.2);
        }
        if self.table.pot.is_none() {
            // Squashes down, and up it comes with a hop.
            if self.at(0.02) {
                self.set_pot(level);
                self.jump(210.0);
            } else if t > 0.6 {
                self.set(Act::Focus);
                self.table.next = 2.2;
            }
        }
        let side = self.pot_side();
        self.dir = side;
        let new = 1.0 - smooth(1.4, 2.0, t);
        let sit = smooth(0.3, 0.9, t);
        p.tall -= 0.06 * sit;
        p.wide += 0.04 * sit;
        p.mouth = 1.0;
        p.smile = lerp(p.smile, 0.9, sit);
        p.open = lerp(p.open, 0.86, sit * (1.0 - new));
        p.lean += (self.time * 0.31).sin() * 0.02;
        p.curl_a += (self.time * 0.52).sin() * 0.10;

        let calm = clamp01(long / 1500.0);
        let table = &mut self.table;
        table.t += self.dt;
        table.look_t -= self.dt;
        if table.look_t <= 0.0 {
            let k = self.rng.f();
            table.look_t = self.rng.range(3.0, 9.0);
            // At the pot, at nothing much, or at whoever is working.
            (table.look, table.shut) = if k < 0.42 {
                ((0.42 * side, -0.45), 0.0)
            } else if k < 0.62 {
                ((0.05 * side, -0.35), 1.0)
            } else if k < 0.85 {
                ((-0.25 * side, 0.02), 0.0)
            } else {
                ((0.0, 0.0), 0.0)
            };
        }
        self.gaze = Gaze::Dir(table.look.0, table.look.1);
        p.squint = p.squint.max(0.85 * table.shut * sit);
        if new > 0.0 {
            self.gaze = Gaze::Dir(0.42 * side, -0.4);
            p.eye = 1.0 + 0.1 * new;
        }
        let u = table.t;
        match table.sip {
            Sip::Wait => {
                table.next -= self.dt;
                if table.next <= 0.0 {
                    let k = self.rng.f();
                    // The first thing to do with a drink is to try it.
                    let first = t < 6.0;
                    let behind = table.pot.as_ref().is_some_and(|q| q.level - level > 0.05);
                    table.sip = if first || behind || k < 0.66 {
                        Sip::Drink
                    } else if k < 0.84 {
                        Sip::Bubbles
                    } else {
                        Sip::Hum
                    };
                    table.t = 0.0;
                    table.next = self.rng.range(4.0, 7.0) + self.rng.range(8.0, 26.0) * calm;
                }
            }
            Sip::Drink => {
                self.drink(u, 1.25, level, p);
                if u > 3.1 {
                    self.table.sip = Sip::Wait;
                }
            }
            Sip::Bubbles => {
                self.blow(u, p);
                if u > 3.2 {
                    self.table.sip = Sip::Wait;
                }
            }
            Sip::Hum => {
                let k = hump(0.0, 4.2, u).sqrt();
                let w = (u * 3.1).sin();
                p.squint = p.squint.max(k);
                p.lean += 0.06 * w * k;
                p.bend -= 0.09 * (u * 3.1 - 0.7).sin() * k;
                p.curl_a += 0.45 * (u * 3.1 - 1.1).sin() * k;
                self.gaze = Gaze::Dir(0.15 * w, 0.2 * k);
                if u > 4.2 {
                    self.table.sip = Sip::Wait;
                }
            }
        }
        false
    }

    /// Leans over, draws the ink up through the loop, and enjoys it.
    fn drink(&mut self, u: f32, long: f32, level: f32, p: &mut Pose) {
        let side = self.pot_side();
        let off = 0.72 + long;
        let near = smooth(0.0, 0.42, u) * (1.0 - smooth(off + 0.18, off + 0.55, u));
        let hold = smooth(0.12, 0.5, u) * (1.0 - smooth(off + 0.05, off + 0.36, u));
        let pull = smooth(0.62, 0.8, u) * (1.0 - smooth(off - 0.05, off + 0.1, u));
        let yum = smooth(off + 0.45, off + 0.6, u) * (1.0 - smooth(off + 1.0, off + 1.2, u));
        let gulp = (u * 13.0).sin() * pull;
        p.lean += side * (0.13 * near - 0.05 * hump(0.0, 0.16, u) - 0.03 * yum);
        p.bend += side * 0.10 * near;
        p.turn += side * 0.95 * near;
        p.tall += -0.04 * near + 0.025 * gulp + 0.05 * yum;
        p.wide += 0.03 * pull + 0.012 * gulp;
        p.belly += 0.07 * gulp + 0.05 * pull;
        p.mouth *= 1.0 - smooth(0.2, 0.4, near);
        p.squint = p.squint.max(0.45 * pull).max(yum);
        p.smile = lerp(p.smile, 1.0, yum);
        if near > 0.3 {
            self.gaze = Gaze::Dir(0.42 * side, -0.25);
        }
        if self.table.t >= off + 0.5 && self.table.t - self.dt < off + 0.5 {
            self.body.flick(-150.0 * side);
        }
        let dt = self.dt;
        let Some(pot) = &mut self.table.pot else { return };
        pot.reach = hold;
        pot.flow = if u < off { smooth(0.42, 0.72, u) } else { 1.0 - smooth(off, off + 0.4, u) };
        pot.pull(pull, dt);
        // The last of the ink goes down at the same moment the sip ends.
        let rest = (off - u).max(dt);
        if pull > 0.0 && pot.level > level {
            pot.level = (pot.level + (level - pot.level) * clamp01(dt / rest)).max(level);
        }
    }

    /// Blows down the straw to see what happens.
    fn blow(&mut self, u: f32, p: &mut Pose) {
        let side = self.pot_side();
        let near = smooth(0.0, 0.42, u) * (1.0 - smooth(1.9, 2.25, u));
        let puff = smooth(0.42, 0.62, u) * (1.0 - smooth(1.7, 1.8, u));
        let giggle = smooth(2.1, 2.25, u) * (1.0 - smooth(2.9, 3.2, u));
        p.lean += side * 0.13 * near;
        p.bend += side * 0.10 * near;
        p.turn += side * 0.95 * near;
        p.wide += 0.07 * hump(0.2, 0.6, u) - 0.03 * puff + 0.025 * (u * 26.0).sin() * giggle;
        p.tall += 0.03 * hump(0.2, 0.6, u) - 0.05 * near + 0.03 * (u * 26.0 + 1.5).sin() * giggle;
        p.mouth *= 1.0 - smooth(0.2, 0.4, near);
        p.eye += 0.08 * puff;
        p.squint = p.squint.max(giggle);
        p.smile = lerp(p.smile, 1.0, giggle);
        if near > 0.3 {
            self.gaze = Gaze::Dir(0.42 * side, -0.45);
        }
        let dt = self.dt;
        let Some(pot) = &mut self.table.pot else { return };
        pot.reach = near;
        pot.flow = 0.0;
        pot.fizz = lerp(pot.fizz, puff, clamp01(dt * 9.0));
        pot.pull(-0.7 * puff, dt);
    }

    /// The last slurp, a look into the empty pot, and then the party.
    pub(super) fn run_cheer(&mut self, p: &mut Pose) -> bool {
        const JUMP: f32 = 2.45;
        const AIR: f32 = 0.52;
        let t = self.t;
        if self.start() {
            if self.table.pot.is_none() {
                self.set_pot(0.03);
            }
            (self.table.sip, self.table.t) = (Sip::Wait, 0.0);
        }
        let side = self.pot_side();
        self.dir = side;
        p.mouth = 1.0;
        p.smile = 1.0;
        if t < 1.95 {
            self.drink(t, 0.95, 0.0, p);
            if self.at(0.6) {
                self.say(Sound::Slurp);
            }
            let rattle = smooth(1.0, 1.15, t) * (1.0 - smooth(1.6, 1.7, t));
            p.squint = p.squint.max(rattle) * (1.0 - smooth(1.85, 1.95, t));
            if let Some(pot) = &mut self.table.pot {
                pot.flow *= 1.0 - rattle * (0.35 + 0.35 * (t * 47.0).sin());
                pot.tip.v += rattle * (t * 61.0).sin() * 1.6;
            }
        }
        if t >= 1.95 {
            if let Some(pot) = &mut self.table.pot {
                pot.reach = lerp(pot.reach, 0.0, clamp01(self.dt * 12.0));
                pot.flow = 0.0;
            }
        }
        let oh = smooth(1.8, 1.95, t) * (1.0 - smooth(JUMP - 0.32, JUMP - 0.2, t));
        p.eye += 0.16 * oh;
        p.tall += 0.06 * oh;
        p.squint *= 1.0 - oh;
        if t > 1.7 && t < JUMP - 0.3 {
            self.gaze = Gaze::Dir(0.42 * side, -0.45);
        }
        let low = smooth(JUMP - 0.32, JUMP - 0.08, t) * (1.0 - smooth(JUMP, JUMP + 0.05, t));
        p.tall -= 0.36 * low;
        p.wide += 0.25 * low;
        p.squint = p.squint.max(0.8 * low);
        if t > JUMP - 0.32 {
            self.gaze = if t < JUMP { Gaze::Dir(0.0, 0.8) } else { Gaze::Viewer };
        }
        if self.at(JUMP) {
            self.jump(GRAVITY * AIR * 0.5);
            self.say(Sound::Boing);
        }
        if self.at(JUMP - 0.05) {
            if let Some(pot) = &mut self.table.pot {
                pot.leap();
            }
        }
        if self.at(JUMP + 0.34) {
            let sparks = std::array::from_fn(|i| {
                let turn = (i as f32 + self.rng.range(0.1, 0.9)) / SPARKS as f32 * PI - PI * 0.5;
                let vel = v(turn.sin() * self.rng.range(90.0, 190.0), -turn.cos() * self.rng.range(150.0, 330.0) - 60.0);
                Spark { at: V2::ZERO, vel, r: self.rng.range(1.5, 3.2), life: self.rng.range(0.55, 1.05), hue: self.rng.f() }
            });
            if let Some(pot) = &mut self.table.pot {
                pot.burst(sparks);
            }
            self.say(Sound::Pop);
        }
        self.yaw_extra = -side * TAU * smooth(JUMP + 0.02, JUMP + AIR * 0.96, t);
        if self.alt > 0.0 {
            p.tall += 0.17;
            p.wide -= 0.1;
        }
        let land = JUMP + AIR;
        let there = smooth(land - 0.02, land + 0.2, t) * (1.0 - smooth(land + 1.5, land + 2.0, t));
        if self.at(land) {
            self.say(Sound::Aha);
            self.body.flick(-480.0 * side);
        }
        if self.at(land + 0.62) {
            self.jump(250.0);
        }
        p.tall += 0.14 * there;
        p.wide -= 0.04 * there;
        p.lean += 0.07 * side * there;
        p.gape = p.gape.max(0.30 * there * (1.0 - smooth(land + 0.9, land + 1.2, t)));
        p.squint = p.squint.max(0.75 * there);
        p.curl_a = lerp(p.curl_a, -0.15, there);
        p.curl_k = lerp(p.curl_k, 0.12, there);
        p.curl_len = 1.0 + 0.15 * there;
        t > land + 2.0
    }
}
