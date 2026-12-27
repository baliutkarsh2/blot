//! Playing with the ball. Everything here is skipped while no ball is out.

use super::*;
use crate::ball::{Ball, Ground, Keeper, Look, Pet, HARD, SIZE};
use crate::mind::Game;

/// The ball goes back by itself when nobody has touched it for this long.
const IGNORED: f32 = 360.0;
/// Seconds of running about before it needs a rest.
const STAMINA: f32 = 270.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Play {
    Watch { dur: f32 },
    Chase,
    Kick,
    Pounce,
    Grab,
    Bring,
    Offer,
    Juggle,
    Balance { dur: f32 },
    /// The ball is where it cannot go.
    Ask,
}

impl Play {
    pub(super) fn on_foot(self) -> bool {
        matches!(self, Play::Chase | Play::Bring | Play::Juggle)
    }
    /// Flyers come down to the ball for these.
    pub(super) fn is_low(self) -> bool {
        matches!(self, Play::Kick | Play::Pounce | Play::Grab)
    }
    /// It handles the ball itself, so its body is not in the way.
    fn has_ball(self) -> bool {
        !matches!(self, Play::Watch { .. } | Play::Chase | Play::Ask)
    }
}

/// Where it holds the ball.
#[derive(Clone, Copy, Debug)]
enum Hold {
    Mouth,
    Head(f32),
}

#[derive(Clone, Debug)]
pub struct Fun {
    /// Seconds until it has had enough for now.
    bout: f32,
    next_bout: f32,
    /// 1 when it is fresh.
    breath: f32,
    tired: bool,
    /// Seconds since the person last touched the ball.
    alone: f32,
    game: Game,
    last: Option<(Game, f32)>,
    hold: Option<Hold>,
    heads: u32,
    glide: f32,
    done: bool,
    hush: f32,
    /// How far a horn reaches above the head.
    horn: f32,
}

impl Default for Fun {
    fn default() -> Fun {
        Fun {
            bout: 0.0,
            next_bout: 0.0,
            breath: 1.0,
            tired: false,
            alone: 0.0,
            game: Game::Kick,
            last: None,
            hold: None,
            heads: 0,
            glide: 0.0,
            done: false,
            hush: 0.0,
            horn: 0.0,
        }
    }
}

impl Blot {
    // What the app around it can do and ask.

    pub fn ball(&self) -> Option<&Ball> {
        self.ball.as_ref()
    }

    pub fn ball_out(&self) -> bool {
        self.ball.as_ref().is_some_and(|b| !b.leaving())
    }

    pub fn ball_held(&self) -> bool {
        self.ball.as_ref().is_some_and(|b| b.keeper == Keeper::Hand)
    }

    pub fn ball_look(&self) -> Option<Look> {
        self.ball.as_ref().map(Ball::look)
    }

    pub fn touches_ball(&self, p: V2) -> bool {
        self.ball.as_ref().is_some_and(|b| !b.leaving() && b.touches(p))
    }

    /// It pops up out of its head.
    pub fn take_out_ball(&mut self, s: &Senses) {
        if self.ball_out() {
            return;
        }
        let dir = if self.rng.chance(0.5) { self.dir } else { -self.dir };
        let mut ball = Ball::new(self.head(), self.rng.next());
        ball.strike(v(dir * 130.0, -460.0), s);
        self.ball = Some(ball);
        self.fun.breath = self.fun.breath.max(0.5);
        self.fun.tired = false;
        self.body.kick(v(0.0, 150.0));
        self.say(Sound::Pop);
        self.ball_touched();
        if self.asleep() && !s.mic && !self.calm {
            self.interrupt(Act::Wake);
        }
    }

    pub fn put_away_ball(&mut self) {
        if let Some(b) = self.ball.as_mut().filter(|b| !b.leaving()) {
            b.leave();
            self.say(Sound::Pop);
        }
    }

    /// The person takes hold of it, even out of its mouth.
    pub fn grab_ball(&mut self, p: V2) -> bool {
        if !self.touches_ball(p) {
            return false;
        }
        // Being thrown the ball right after a game is how it learns what to play.
        if let Some((game, when)) = self.fun.last.take() {
            if self.time - when < 9.0 {
                self.mind.enjoyed(game);
                self.events.push(Event::Save);
            }
        }
        if let Some(b) = &mut self.ball {
            b.grab(p);
        }
        if matches!(self.act, Act::Play(_)) {
            self.plan.clear();
            self.set(Act::Play(Play::Watch { dur: 1.0 }));
        }
        self.ball_touched();
        true
    }

    pub fn drop_ball(&mut self, s: &Senses) {
        if let Some(b) = self.ball.as_mut().filter(|b| b.keeper == Keeper::Hand) {
            b.release(s);
            self.ball_touched();
        }
    }

    /// Throws it without a hand, for scenes that play by themselves.
    pub fn throw_ball(&mut self, vel: V2, s: &Senses) {
        if let Some(b) = self.ball.as_mut().filter(|b| !b.leaving()) {
            b.strike(vel, s);
            self.ball_touched();
        }
    }

    fn ball_touched(&mut self) {
        self.fun.alone = 0.0;
        let keen = lerp(75.0, 45.0, self.quirks.lazy) * lerp(0.7, 1.1, self.mind.energy);
        self.fun.bout = self.fun.bout.max(keen);
        self.attend();
    }

    // Wanting to.

    fn can_play(&self, s: &Senses) -> bool {
        let stands = matches!(self.on, On::Edge(_) | On::Floor) && self.ledge.is_some();
        self.ball_out()
            && stands
            && !s.mic
            && !self.calm
            && !self.fun.tired
            && !self.asleep()
            && self.food_at.is_none()
            && self.to_be.is_none()
            && self.mind.energy > 0.12
    }

    pub(super) fn wants_ball(&mut self, s: &Senses) -> bool {
        if !self.can_play(s) {
            return false;
        }
        if self.fun.bout <= 0.0 && self.time > self.fun.next_bout && self.fun.breath > 0.5 && s.idle < 75.0 {
            // Now and then it starts by itself.
            self.fun.bout = self.rng.range(12.0, 28.0);
            self.fun.next_bout = self.time + self.rng.range(80.0, 170.0);
        }
        self.fun.bout > 0.0
    }

    /// Decides what to do with it from where it is.
    pub(super) fn plan_play(&mut self, s: &Senses) {
        let Some(ball) = &self.ball else { return };
        let (at, on, held) = (ball.pos, ball.on, ball.keeper == Keeper::Hand);
        let calm = ball.vel.len() < 40.0;
        if held {
            self.set(Act::Play(Play::Watch { dur: 1.0 }));
            return;
        }
        if self.on_my_ledge(at) || !calm || on.is_none() {
            self.fun.game = self.pick_game(s);
            self.set(Act::Play(Play::Chase));
            return;
        }
        let there = match on {
            Some(Ground::Edge(w)) => s.ledge_under(w, at.x),
            _ => Some(s.floor(at)),
        };
        match there {
            Some(l) if self.anchor.y - l.y < REACH => self.hurry(l, at.x),
            _ => self.set(Act::Play(Play::Ask)),
        }
    }

    fn pick_game(&mut self, s: &Senses) -> Game {
        let mut w = self.mind.games();
        if let Some((g, _)) = self.fun.last {
            w[g as usize] *= 0.4;
        }
        // It only brings the ball to somebody who is there.
        w[Game::Fetch as usize] *= if s.idle < 20.0 { 0.4 + self.mind.joy } else { 0.1 };
        Game::ALL[self.rng.pick_weighted(&w)]
    }

    /// Runs and leaps to another edge without looking around first.
    fn hurry(&mut self, l: Ledge, x: f32) {
        let Some(here) = self.ledge else { return };
        let side = (self.anchor.x - x).signum();
        let x = l.clamp(x + side * (self.girth() + SIZE + 6.0), 20.0);
        let start = here.clamp(x + (self.anchor.x - x).clamp(-210.0, 210.0), 14.0);
        if (start - self.anchor.x).abs() > 10.0 {
            self.plan.push_back(Act::Walk { to: start, speed: 215.0 });
        }
        self.plan.push_back(Act::Leap { to: v(x, l.y), on: l.win.map_or(On::Floor, On::Edge) });
        if let Some(a) = self.plan.pop_front() {
            self.set(a);
        }
    }

    /// Lies down beside the ball if it is near.
    pub(super) fn bed_by_ball(&mut self) -> bool {
        let Some(ball) = self.ball.as_ref().filter(|b| !b.leaving() && b.keeper == Keeper::Nobody) else {
            return false;
        };
        let at = ball.pos;
        if !ball.asleep {
            // Waits to see where it ends up, unless somebody keeps throwing it.
            let waits = self.fun.alone > 2.0;
            if waits {
                self.set(Act::Look { at, dur: 0.8 });
            }
            return waits;
        }
        let Some(l) = self.ledge.filter(|_| self.on_my_ledge(at) && (at.x - self.anchor.x).abs() < 900.0) else {
            return false;
        };
        let room = self.girth() * 1.17 + SIZE + 1.0;
        let mut side = if self.anchor.x > at.x { 1.0 } else { -1.0 };
        if !l.holds(at.x + side * (room + 20.0)) {
            side = -side;
        }
        let x = l.clamp(at.x + side * room, 14.0);
        if (x - self.anchor.x).abs() > 6.0 {
            self.plan.push_back(Act::Walk { to: x, speed: 60.0 });
        }
        self.plan.push_back(Act::Look { at, dur: 1.1 });
        self.plan.push_back(Act::Yawn);
        self.plan.push_back(Act::Sleep);
        if let Some(a) = self.plan.pop_front() {
            self.set(a);
        }
        true
    }

    pub(super) fn worn_out(&self) -> bool {
        self.fun.tired && self.ball_out()
    }

    fn on_my_ledge(&self, at: V2) -> bool {
        self.ledge.is_some_and(|l| l.holds(at.x) && (at.y + SIZE - l.y).abs() < 10.0)
    }

    /// Half its width.
    fn girth(&self) -> f32 {
        27.0 * self.body.shape.build.wide * self.body.size
    }

    /// The top of its head, or the tip of a horn that is in the way.
    fn head(&self) -> V2 {
        self.body.rim[0] + self.above() * self.fun.horn
    }

    fn above(&self) -> V2 {
        self.body.up() + self.body.right() * self.body.springs.lean.x
    }

    fn feel_horn(&mut self) {
        self.fun.horn = 0.0;
        let shot = self.shot();
        let limbs = limbs(&shot);
        let (from, up) = (self.body.rim[0], self.above());
        for i in 1..40 {
            let p = from + up * i as f32;
            if limbs.iter().any(|l| l.distance(p) < 0.5) {
                self.fun.horn = i as f32;
            }
        }
    }

    // Every moment.

    /// Notices the ball, gets tired, and stops when there is something better.
    pub(super) fn mind_ball(&mut self, dt: f32, s: &Senses) {
        let Some(ball) = &self.ball else { return };
        let (at, speed, held) = (ball.shown(), ball.vel.len(), ball.keeper == Keeper::Hand);
        let playing = matches!(self.act, Act::Play(_));
        let f = &mut self.fun;
        f.alone += dt;
        f.hush -= dt;
        let runs = playing || f.bout > 0.0 && matches!(self.act, Act::Walk { .. } | Act::Fly { .. });
        if runs {
            f.breath -= dt / STAMINA;
            self.mind.energy = (self.mind.energy - dt * 0.0004).max(0.0);
        } else {
            f.breath = (f.breath + dt / 520.0).min(1.0);
        }
        f.bout -= if self.act == Act::Sleep { 0.0 } else { dt };
        if f.breath <= 0.0 || self.mind.energy <= 0.12 {
            f.tired = true;
        } else if f.breath > 0.4 {
            f.tired = false;
        }
        if held {
            f.alone = 0.0;
        }
        if f.alone > IGNORED && !playing {
            if let Some(b) = &mut self.ball {
                b.leave();
            }
        }

        let could = self.can_play(s);
        if playing && !could {
            self.plan.clear();
            let dur = self.rng.range(1.5, 3.0);
            self.set(Act::Rest { dur });
        }
        let news = held || speed > 120.0;
        let idle = matches!(self.act, Act::Rest { .. } | Act::Look { .. } | Act::Lean { .. } | Act::Walk { .. });
        if news && could && idle && self.alt <= 0.0 && self.fun.bout > 0.0 {
            self.plan.clear();
            self.set(Act::Play(Play::Watch { dur: 0.25 }));
        }
        let looks = self.gaze == Gaze::Free && !matches!(self.act, Act::Pet) && !s.mic;
        if looks && news && at.dist(self.position()) < 1100.0 {
            self.gaze = Gaze::At(at);
        }
    }

    /// Moves the ball, after the body has found its place.
    pub(super) fn move_ball(&mut self, dt: f32, s: &Senses) {
        let hold = self.fun.hold.take();
        let Some(mut ball) = self.ball.take() else { return };
        if ball.keeper != Keeper::Hand && !ball.leaving() {
            match hold {
                Some(Hold::Mouth) => {
                    let wide = self.girth() * self.body.springs.wide.x;
                    let high = 5.0 + 11.0 * self.body.springs.tall.x.min(1.1);
                    let to = self.body.local(v(self.dir * (wide * 0.9 + 2.0), high));
                    ball.carry(to, dt);
                }
                Some(Hold::Head(x)) => {
                    let top = self.head() + self.body.right() * x;
                    let round = if self.fun.horn > 6.0 { SIZE } else { self.girth() * 0.8 };
                    let dip = x * x / (round * 2.0);
                    ball.carry(top - self.body.up() * (dip + 1.5 - SIZE), dt);
                }
                None if ball.keeper == Keeper::Pet => ball.let_go(s),
                None => {}
            }
        }
        let busy = match self.act {
            Act::Play(Play::Chase) => ball.on.is_some(),
            Act::Play(p) => p.has_ball(),
            a => matches!(a, Act::Eat { .. } | Act::Burp | Act::Spit | Act::Smell | Act::Turn | Act::Hatch | Act::Peek { .. }),
        };
        let flat = matches!(self.on, On::Behind(_) | On::Glass(_));
        let pet = (!busy && !flat).then(|| Pet {
            c: self.position(),
            rx: self.girth() * self.body.springs.wide.x,
            ry: TALL * 0.5 * self.body.shape.build.tall * self.body.springs.tall.x * self.body.size,
            vel: self.body.vel.clamp_len(900.0),
        });
        ball.tick(dt, s, pet);
        for (id, d) in ball.moved.drain(..) {
            // Its own window already takes the marks along.
            let mine = matches!(self.on, On::Edge(w) | On::Behind(w) | On::Glass(Some(w)) if w == id);
            for m in self.marks.iter_mut().filter(|m| !mine && m.win == Some(id)) {
                m.pos += d;
            }
        }
        for h in std::mem::take(&mut ball.hits) {
            if h.speed > 300.0 && self.fun.hush <= 0.0 {
                self.fun.hush = 0.12;
                self.say(Sound::Tap);
            }
            if h.speed > HARD && h.normal.y < 0.5 {
                if self.marks.len() >= MAX_MARKS {
                    self.marks.remove(0);
                }
                let r = lerp(3.4, 6.4, clamp01((h.speed - HARD) / 1300.0));
                let tilt = if h.normal.y < -0.5 { self.rng.range(-0.12, 0.12) } else { PI * 0.5 };
                let life = self.rng.range(12.0, 20.0);
                let pos = h.at - h.normal * (r * 0.6 + 1.0);
                self.marks.push(Mark { pos, r, tilt, age: 0.0, life, win: h.win, tint: None });
            }
        }
        if let Some(h) = ball.bumped.take() {
            self.body.kick(h.normal * (-h.speed * 0.4));
            if self.fun.hush <= 0.0 && h.speed > 200.0 {
                self.fun.hush = 0.15;
                self.say(Sound::Boing);
            }
            if self.asleep() && h.speed > 600.0 {
                self.interrupt(Act::Wake);
            }
        }
        if !ball.gone() {
            self.ball = Some(ball);
        }
    }

    fn hit_ball(&mut self, vel: V2, s: &Senses) {
        if let Some(b) = &mut self.ball {
            b.strike(vel, s);
        }
    }

    /// Remembers what it just did, in case the person likes it.
    fn played(&mut self) {
        self.fun.last = Some((self.fun.game, self.time));
    }

    // Playing. Returns true when this part is over.

    pub(super) fn run_play(&mut self, play: Play, s: &Senses, p: &mut Pose) -> bool {
        let Some(ball) = self.ball.as_ref().filter(|b| !b.leaving()) else { return true };
        let (at, vel, held, lies) = (ball.shown(), ball.vel, ball.keeper == Keeper::Hand, ball.on.is_some());
        let t = self.t;
        let off = at.x - self.anchor.x;
        let side = if off < 0.0 { -1.0 } else { 1.0 };
        let near = self.girth() + SIZE;
        let low = lies && self.on_my_ledge(ball.pos);
        self.gaze = Gaze::At(at);
        p.pupil = 1.2;
        p.eye = 1.07;
        p.smile = p.smile.max(0.5);
        if held && !matches!(play, Play::Watch { .. }) {
            self.set(Act::Play(Play::Watch { dur: 1.0 }));
            return false;
        }
        match play {
            Play::Watch { dur } => {
                p.lean += (off * 0.0006).clamp(-0.12, 0.12);
                p.tall += 0.03;
                p.curl_a -= 0.15;
                let above = self.anchor.y - at.y;
                let teased = held && off.abs() < 150.0 && above > 20.0 && above < 260.0;
                if teased && self.alt <= 0.0 {
                    // Up on its toes, and now and then a hop for it.
                    p.tall += 0.09 + 0.03 * (t * 9.0).sin();
                    p.wide -= 0.05;
                    p.mouth = 0.6;
                    let beat = t % 1.1;
                    if beat > 0.8 {
                        p.tall -= 0.3;
                        p.wide += 0.16;
                    }
                    if beat < self.dt && t > 0.5 {
                        let up = self.rng.range(260.0, 400.0);
                        self.jump(up);
                    }
                }
                return if held { t > 14.0 } else { t > dur && self.alt <= 0.0 };
            }
            Play::Chase => {
                let Some(l) = self.ledge else { return true };
                let (start, slow) = match self.fun.game {
                    Game::Kick => (near + 7.0, 400.0),
                    Game::Pounce => (near + 48.0, 260.0),
                    Game::Fetch | Game::Juggle => (near + 1.0, 260.0),
                };
                if low && off.abs() < start && vel.len() < slow && self.alt <= 0.0 {
                    self.dir = side;
                    self.set(Act::Play(match self.fun.game {
                        Game::Kick => Play::Kick,
                        Game::Pounce => Play::Pounce,
                        Game::Fetch | Game::Juggle => Play::Grab,
                    }));
                    return false;
                }
                if lies && !low && vel.len() < 40.0 && t > 0.2 || t > 7.0 {
                    return self.alt <= 0.0;
                }
                let lead = at.x + vel.x * 0.24;
                let past = if low && self.fun.game == Game::Kick { side * 26.0 } else { 0.0 };
                let short = if low && self.fun.game == Game::Pounce { -side * near } else { 0.0 };
                let to = l.clamp(lead + past + short, 14.0);
                if (to - self.anchor.x).abs() < 9.0 && self.alt <= 0.0 {
                    // Under it, or as close as it gets.
                    self.pace = 0.0;
                    p.tall += 0.05 * (t * 14.0).sin();
                    return low && t > 0.6;
                }
                p.mouth = 0.5;
                let keen = lerp(0.85, 1.15, self.quirks.bold) * lerp(0.8, 1.05, self.fun.breath);
                self.step_along(to, 205.0 * keen, p);
            }
            Play::Kick => {
                const TOUCH: f32 = 0.13;
                let (dir, back) = (self.dir, smooth(0.0, TOUCH * 0.8, t));
                let after = smooth(TOUCH, TOUCH + 0.05, t) * (1.0 - smooth(0.26, 0.44, t));
                p.lean = dir * (-0.2 * back * (1.0 - smooth(TOUCH - 0.02, TOUCH, t)) + 0.34 * after);
                p.tall += 0.10 * after - 0.10 * back * (1.0 - after);
                p.mouth = after;
                if t > 0.07 && t < 0.32 {
                    let lead = if self.body.feet[0].pos.x * dir > self.body.feet[1].pos.x * dir { 0 } else { 1 };
                    let to = self.body.local(v(dir * (self.girth() * 0.7 + 8.0), 8.0));
                    let foot = &mut self.body.feet[lead];
                    foot.pos = foot.pos.lerp(to, 0.45);
                }
                if self.at(TOUCH) && low && off * dir > 0.0 && off.abs() < near + 22.0 {
                    let kick = self.aim_kick(dir, at, s);
                    self.hit_ball(kick, s);
                    self.body.kick(v(dir * 90.0, -60.0));
                    self.say(Sound::Boing);
                    self.played();
                }
                if t > 0.46 {
                    self.body.plant_feet();
                    self.plan.push_front(Act::Play(Play::Watch { dur: 0.22 }));
                    return true;
                }
            }
            Play::Pounce => return self.run_pounce(at, vel, low, near, s, p),
            Play::Grab => {
                let k = hump(0.0, 0.4, t);
                p.lean = self.dir * 0.26 * k;
                p.tall -= 0.26 * k;
                p.wide += 0.12 * k;
                if t > 0.15 && off.abs() < near + 16.0 || self.fun.done {
                    self.fun.done = true;
                    self.fun.hold = Some(Hold::Mouth);
                }
                if t > 0.38 {
                    let got = std::mem::take(&mut self.fun.done);
                    if got {
                        let juggles = self.fun.game == Game::Juggle;
                        self.set(Act::Play(if juggles { Play::Juggle } else { Play::Bring }));
                        self.fun.heads = 0;
                        self.feel_horn();
                        self.fun.hold = Some(Hold::Mouth);
                        return false;
                    }
                    return true;
                }
            }
            Play::Bring => {
                self.fun.hold = Some(Hold::Mouth);
                self.gaze = Gaze::Cursor;
                p.tall += 0.04;
                p.curl_a -= 0.3;
                p.eye = 1.1;
                let Some(l) = self.ledge else { return true };
                let to = l.clamp(self.cursor.x, 24.0);
                if t > 8.0 || self.step_along(to, 128.0, p) {
                    self.plan.push_front(Act::Play(Play::Offer));
                    return true;
                }
            }
            Play::Offer => {
                const TOSS: f32 = 0.24;
                if t < TOSS {
                    self.fun.hold = Some(Hold::Mouth);
                    let k = smooth(0.0, TOSS, t);
                    p.tall -= 0.22 * k;
                    p.lean = -self.dir * 0.12 * k;
                } else {
                    if self.at(TOSS) {
                        let high = (at.y - self.cursor.y).clamp(24.0, 120.0);
                        let toward = (self.cursor.x - at.x).clamp(-60.0, 60.0);
                        let toward = if toward.abs() < 12.0 { self.dir * 40.0 } else { toward };
                        self.hit_ball(v(toward, -(2.0 * GRAVITY * high).sqrt()), s);
                        self.body.kick(v(0.0, -120.0));
                        self.played();
                    }
                    self.gaze = if vel.len() > 60.0 { Gaze::At(at) } else { Gaze::Cursor };
                    p.mouth = 0.8;
                    p.smile = 1.0;
                    p.curl_a = (t * 12.0).sin() * 0.5;
                    if (self.at(1.0) || self.at(1.5)) && self.alt <= 0.0 {
                        self.jump(230.0);
                    }
                }
                return t > 2.6 && self.alt <= 0.0;
            }
            Play::Juggle => return self.run_juggle(at, vel, lies, s, p),
            Play::Balance { dur } => {
                let sway = |t: f32| (t * 2.7).sin() * (0.25 + 0.75 * smooth(0.0, dur, t));
                let far = if self.fun.horn > 6.0 { 3.0 } else { self.girth() * 0.36 };
                let x = sway(t) * far;
                let step = x - sway(t - self.dt) * far;
                if let Some(b) = &mut self.ball {
                    b.turn(step / SIZE);
                }
                self.fun.hold = Some(Hold::Head(x));
                self.gaze = Gaze::Dir(sway(t) * 0.5, 0.95);
                p.lean = -sway(t + 0.12) * 0.13;
                p.tall += 0.03 + 0.02 * (t * 7.0).sin();
                p.curl_len = 0.45;
                p.curl_a = 0.9;
                p.mouth = 0.15;
                p.eye = 1.12;
                if t > dur {
                    let fall = if x < 0.0 { -1.0 } else { 1.0 };
                    let out = self.rng.range(110.0, 190.0);
                    self.hit_ball(v(fall * out, -170.0), s);
                    self.fun.hold = None;
                    self.played();
                    self.plan.push_front(Act::Play(Play::Watch { dur: 0.5 }));
                    return true;
                }
            }
            Play::Ask => {
                self.gaze = if t < 1.1 || t > 2.2 { Gaze::At(at) } else { Gaze::Viewer };
                p.tall += 0.16 * hump(0.1, 1.1, t);
                p.wide -= 0.06 * hump(0.1, 1.1, t);
                p.brow = -0.35 * smooth(1.0, 1.3, t);
                p.smile = lerp(0.5, -0.3, smooth(1.0, 1.3, t));
                if self.at(0.5) {
                    self.jump(300.0);
                }
                if t > 2.9 && self.alt <= 0.0 {
                    // Nothing to be done, so it soon gives up.
                    self.fun.bout -= 14.0;
                    return true;
                }
            }
        }
        false
    }

    fn aim_kick(&mut self, dir: f32, at: V2, s: &Senses) -> V2 {
        let power = lerp(0.8, 1.2, self.quirks.bold);
        let screen = s.screen_at(at);
        let wall = if dir > 0.0 { screen.full.x1 } else { screen.full.x0 };
        let room = (wall - at.x) * dir;
        if room < 170.0 {
            // Against the wall and back over its head.
            return v(dir * self.rng.range(260.0, 380.0), -self.rng.range(620.0, 780.0));
        }
        let edge = matches!(self.on, On::Edge(_));
        if self.rng.chance(if edge { 0.7 } else { 0.4 }) {
            return v(dir * self.rng.range(170.0, 280.0), -self.rng.range(60.0, 200.0)) * power;
        }
        v(dir * self.rng.range(380.0, 680.0), -self.rng.range(160.0, 560.0)) * power
    }

    fn run_pounce(&mut self, at: V2, vel: V2, low: bool, near: f32, s: &Senses, p: &mut Pose) -> bool {
        const GO: f32 = 0.46;
        const UP: f32 = 350.0;
        let t = self.t;
        let off = at.x - self.anchor.x;
        p.pupil = 1.35;
        if t < GO {
            // Down on its belly, and its bottom goes from side to side.
            let k = smooth(0.0, 0.16, t);
            p.tall -= 0.36 * k;
            p.wide += 0.2 * k;
            p.lean = self.dir * 0.16 * k + (t * 36.0).sin() * 0.075 * smooth(0.12, 0.22, t);
            p.curl_a += 0.4 * k;
            if off * self.dir < 0.0 {
                self.dir = -self.dir;
            }
            return !low && t > 0.2;
        }
        if self.at(GO) {
            let time = 2.0 * UP / GRAVITY;
            self.fun.glide = ((off + vel.x * time) / time).clamp(-420.0, 420.0);
            self.jump(UP);
            self.say(Sound::Boing);
        }
        if self.alt > 0.0 {
            let l = self.ledge.map_or(at.x, |l| l.clamp(self.anchor.x + self.fun.glide * self.dt, 12.0));
            self.anchor.x = l;
            let up = clamp01(self.alt_v / UP);
            p.tall += 0.2 * up;
            p.wide -= 0.12 * up;
            p.lean = self.dir * 0.24;
            p.mouth = 0.7;
            return false;
        }
        if self.fun.glide != 0.0 {
            // Down again, on top of it or beside it.
            self.fun.glide = 0.0;
            if low && off.abs() < near * 0.8 {
                self.played();
                if self.rng.chance(0.5) {
                    self.dir = if off < 0.0 { -1.0 } else { 1.0 };
                    if self.rng.chance(0.4) {
                        self.fun.game = Game::Juggle;
                    }
                    self.fun.done = true;
                    self.set(Act::Play(Play::Grab));
                    return false;
                }
                let away = if off.abs() < 3.0 { self.dir } else { off.signum() };
                let slip = v(away * self.rng.range(230.0, 430.0), -self.rng.range(180.0, 380.0));
                self.hit_ball(slip, s);
            }
        }
        p.eye = 1.2;
        t > GO + 0.62
    }

    fn run_juggle(&mut self, at: V2, vel: V2, lies: bool, s: &Senses, p: &mut Pose) -> bool {
        const TOSS: f32 = 0.2;
        let t = self.t;
        if t < TOSS {
            self.fun.hold = Some(Hold::Mouth);
            let k = smooth(0.0, TOSS, t);
            p.tall -= 0.26 * k;
            p.wide += 0.14 * k;
            return false;
        }
        let head = self.head();
        let off = at.x - self.anchor.x;
        if self.at(TOSS) {
            let up = (2.0 * GRAVITY * (at.y - head.y + SIZE + 62.0)).sqrt();
            self.hit_ball(v(-off * GRAVITY / (2.0 * up), -up), s);
            self.body.kick(v(0.0, -160.0));
            return false;
        }
        if lies || t > 9.0 {
            // Dropped it.
            self.played();
            return true;
        }
        let gap = head.y - at.y - SIZE;
        p.lean = (off * 0.006).clamp(-0.12, 0.12);
        if vel.y > 0.0 && gap < 46.0 {
            p.tall -= 0.13;
        } else if vel.y < 0.0 && gap < 60.0 {
            p.tall += 0.12;
            p.mouth = 0.6;
        }
        if vel.y > 0.0 && gap < 3.0 && gap > -26.0 && off.abs() < self.girth() {
            self.fun.heads += 1;
            let enough = 2 + (self.quirks.silly * 3.0) as u32;
            if self.fun.heads > enough {
                let dur = self.rng.range(2.4, 4.2);
                self.body.kick(v(0.0, 70.0));
                self.set(Act::Play(Play::Balance { dur }));
                self.fun.hold = Some(Hold::Head(0.0));
                return false;
            }
            let up = self.rng.range(400.0, 520.0);
            let stray = self.rng.range(-34.0, 34.0);
            self.hit_ball(v(-off * 1.4 + stray, -up), s);
            self.body.kick(v(0.0, 130.0));
            self.say(Sound::Boing);
        }
        let to = self.ledge.map_or(at.x, |l| l.clamp(at.x + vel.x * 0.12, 14.0));
        if (to - self.anchor.x).abs() > 5.0 {
            self.step_along(to, 150.0, p);
        } else {
            self.pace = 0.0;
        }
        false
    }
}
