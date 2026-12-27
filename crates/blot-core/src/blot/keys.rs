//! Tapping along while someone types. It only ever hears that something was
//! pressed, never what, and it is over the moment the typing is.

use super::*;

/// Seconds without a key after which the typing has stopped.
const STOPPED: f32 = 0.42;
/// Seconds after which more typing counts as something new.
const APART: f32 = 1.8;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Habit {
    /// Only watches.
    Watch,
    /// One toe.
    Toe,
    /// Left and right in turn.
    Feet,
    /// The curl, or whatever it has for a tail, swings from side to side.
    Curl,
    /// Its head goes along.
    Nod,
}

#[derive(Clone, Debug)]
pub(super) struct Keys {
    gap: f32,
    /// Keys a second, lately.
    rate: f32,
    streak: f32,
    habit: Habit,
    /// Keys until it changes to something else.
    left: u32,
    foot: usize,
    side: f32,
    /// How far each foot is off the floor.
    pub toes: [f32; 2],
    down: [f32; 2],
    nod: f32,
    swing: f32,
    /// Carried away by someone who is really going.
    pub thrill: f32,
}

impl Default for Keys {
    fn default() -> Keys {
        Keys {
            gap: 99.0,
            rate: 0.0,
            streak: 0.0,
            habit: Habit::Watch,
            left: 0,
            foot: 0,
            side: 1.0,
            toes: [0.0; 2],
            down: [9.0; 2],
            nod: 0.0,
            swing: 0.0,
            thrill: 0.0,
        }
    }
}

impl Keys {
    pub fn tapping(&self) -> bool {
        self.gap < STOPPED && self.habit != Habit::Watch || self.toes.iter().any(|t| *t > 0.2)
    }

    /// `luck` is a number from 0 to 1 that nobody could have guessed.
    fn press(&mut self, luck: f32, feet: bool) {
        let more = |a: f32, b: f32, k: f32| lerp(a, b, (luck * k).fract()) as u32;
        if self.gap > APART {
            // It takes a few keys before it notices.
            (self.streak, self.rate, self.habit) = (0.0, 0.0, Habit::Watch);
            self.left = more(3.0, 9.0, 7.0);
        } else {
            self.rate = lerp(self.rate, 1.0 / self.gap.max(0.05), 0.22);
        }
        if self.left == 0 {
            let any = [Habit::Toe, Habit::Curl, Habit::Feet, Habit::Nod, Habit::Curl, Habit::Watch];
            let next = any[(luck * any.len() as f32) as usize % any.len()];
            let none = !feet && matches!(next, Habit::Toe | Habit::Feet);
            // It loses interest as easily as it finds it.
            self.habit = if next == self.habit { Habit::Watch } else if none { Habit::Nod } else { next };
            self.left = if self.habit == Habit::Watch { more(12.0, 45.0, 13.0) } else { more(9.0, 34.0, 13.0) };
            self.foot = usize::from((luck * 31.0).fract() < 0.5);
        }
        self.left -= 1;
        self.gap = 0.0;
        // A curl cannot keep up with quick fingers, so it takes every other key.
        if self.rate < 5.0 || self.left % 2 == 0 {
            self.side = -self.side;
        }
        let excited = self.thrill > 0.5;
        match self.habit {
            Habit::Watch if !excited => {}
            Habit::Curl => self.swing = self.side,
            Habit::Nod => self.nod = 1.0,
            _ if !feet => (self.swing, self.nod) = (self.side, 0.6),
            _ => {
                if self.habit != Habit::Toe || excited {
                    self.foot = 1 - self.foot;
                }
                self.down[self.foot] = 0.0;
            }
        }
        if excited {
            self.swing = self.side;
        }
    }

    fn rest(&mut self, dt: f32, able: bool) {
        self.gap += dt;
        let going = able && self.gap < STOPPED;
        self.streak = if going { self.streak + dt } else { 0.0 };
        let fast = going && self.rate > 5.2 && self.streak > 3.5;
        self.thrill = if fast { (self.thrill + dt * 0.7).min(1.0) } else { (self.thrill - dt * 3.0).max(0.0) };
        let feet = matches!(self.habit, Habit::Toe | Habit::Feet) || self.thrill > 0.5 && self.habit == Habit::Watch;
        for j in 0..2 {
            self.down[j] += dt;
            // The toe waits in the air, so that it can come down on the key.
            let waits = going && feet && (self.habit != Habit::Toe || self.foot == j || self.thrill > 0.5);
            let up = if waits && self.down[j] > 0.07 { 3.4 + 1.6 * self.thrill } else { 0.0 };
            let pace = if up < self.toes[j] { 60.0 } else { 16.0 };
            self.toes[j] = lerp(self.toes[j], up, clamp01(dt * pace));
        }
        self.nod = lerp(self.nod, 0.0, clamp01(dt * if going { 9.0 } else { 16.0 }));
        self.swing = if going { self.swing } else { lerp(self.swing, 0.0, clamp01(dt * 12.0)) };
    }
}

impl Blot {
    pub(super) fn feel_keys(&mut self, dt: f32, s: &Senses) {
        let able = matches!(self.act, Act::Rest { .. }) && self.steady();
        self.keys.rest(dt, able);
        if s.typed && !self.asleep() && self.steady() {
            let luck = self.rng.f();
            let feet = self.body.shape.feet.is_some() && self.float < 1.5;
            if able {
                self.keys.press(luck, feet);
                let k = &self.keys;
                if k.tapping() || k.thrill > 0.0 {
                    self.body.flick(k.swing * (30.0 + 8.0 * k.thrill));
                    self.body.kick(v(0.0, 8.0 + 14.0 * k.nod.max(k.thrill)));
                }
            }
        }
    }

    /// Small enough to miss, unless one looks for it.
    pub(super) fn tap_along(&self, p: &mut Pose) {
        let k = &self.keys;
        p.face_y -= 1.7 * k.nod;
        p.tall -= 0.028 * k.nod;
        p.curl_a += 0.2 * k.swing;
        p.curl_k += 0.03 * k.swing;
        p.eye += 0.09 * k.thrill;
        p.tall += 0.04 * k.thrill;
        p.lean += self.dir * 0.03 * k.thrill;
        p.mouth = p.mouth.max(k.thrill);
        p.smile = lerp(p.smile, 1.0, k.thrill);
    }

    pub(super) fn feet(&self) -> [V2; 2] {
        let up = self.body.up() * self.body.size;
        let out = self.body.right() * (0.35 * self.body.size);
        let [a, b] = self.keys.toes;
        let k = self.groove.kick.map(|k| self.body.right() * (k.x * self.body.size) + up * k.y);
        [self.body.feet[0].pos + up * a - out * a + k[0], self.body.feet[1].pos + up * b + out * b + k[1]]
    }
}
