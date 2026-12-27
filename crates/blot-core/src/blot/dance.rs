//! Dancing to whatever the computer plays. Moves are counted in beats. Anything
//! that takes time to arrive sets off early, so it is there when the beat is.

use super::*;
use crate::beat::Music;

/// Beats in one phrase.
const PHRASE: f32 = 8.0;
/// What he dances to when nothing is playing.
const HUM: Music = Music { beats: 0.0, period: 0.52, power: 0.7 };
/// How long a body takes to get where a pose wants it, and to reach the screen.
const SOFT: f32 = 0.105;
const SCREEN: f32 = 0.03;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Nod,
    Sway,
    Bounce,
    Side,
    Twist,
    Hop,
    Shimmy,
    Pump,
    Strike,
}

pub const MOVES: usize = 9;
const STEPS: [Step; MOVES] =
    [Step::Nod, Step::Sway, Step::Bounce, Step::Side, Step::Twist, Step::Hop, Step::Shimmy, Step::Pump, Step::Strike];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    /// Something reaches its ears.
    Listen,
    Dance,
    /// One last big jump, and a pose to end on.
    Finish,
    Puff,
    /// The music stopped in the middle.
    Huh,
}

#[derive(Clone, Debug)]
pub(super) struct Groove {
    /// The tune is in his own head.
    hum: bool,
    /// The beat it dances to, following the one it hears.
    beat: f64,
    was: f64,
    period: f32,
    power: f32,
    /// Very fast music is danced at half the pace.
    half: bool,
    part: Part,
    /// The beat this part or phrase began on, and how many seconds ago.
    since: f64,
    secs: f32,
    step: Step,
    side: f32,
    /// Ends the phrase with a turn.
    turn: bool,
    left: u32,
    /// How far side steps have carried it.
    shift: f32,
    amp: f32,
    quiet: f32,
    /// Seconds until it feels like dancing again.
    ready: f32,
    /// 0 is fresh, 1 has danced a lot today.
    worn: f32,
    /// The only move it may do, when someone wants to see that one.
    only: Option<usize>,
    /// How far out and up each foot is held.
    pub kick: [V2; 2],
}

impl Default for Groove {
    fn default() -> Groove {
        Groove {
            hum: false,
            beat: 0.0,
            was: 0.0,
            period: 0.5,
            power: 0.5,
            half: false,
            part: Part::Listen,
            since: 0.0,
            secs: 0.0,
            step: Step::Nod,
            side: 1.0,
            turn: false,
            left: 0,
            shift: 0.0,
            amp: 1.0,
            quiet: 0.0,
            ready: 12.0,
            worn: 0.0,
            only: None,
            kick: [V2::ZERO; 2],
        }
    }
}

impl Groove {
    /// Beats since this part began.
    fn count(&self) -> f32 {
        (self.beat - self.since) as f32
    }

    /// True in the one moment that a beat of this part goes by, seen this many
    /// seconds ahead.
    fn at(&self, beat: f32, ahead: f32) -> bool {
        let early = (ahead / self.period) as f64;
        let mark = self.since + beat as f64;
        self.beat + early >= mark && self.was + early < mark
    }

    fn keep_time(&mut self, dt: f32, music: Option<Music>) {
        self.was = self.beat;
        self.secs += dt;
        self.beat += (dt / self.period) as f64;
        self.quiet = if music.is_some() { 0.0 } else { self.quiet + dt };
        let Some(m) = music else { return };
        let slow = if self.half { 2.0 } else { 1.0 };
        let off = (m.beats / slow) as f64 - self.beat;
        // It catches up over about a beat, so nothing jumps.
        self.beat = (self.beat + (off - off.round()) * clamp01(dt * 3.0) as f64).max(self.was);
        self.period = lerp(self.period, m.period * slow, clamp01(dt * 3.0));
        self.power = lerp(self.power, m.power, clamp01(dt));
    }

    /// Its feet know where to go, so they need not chase after the body.
    pub fn treading(&self) -> bool {
        self.part == Part::Dance && self.step == Step::Side
    }

    fn begin(&mut self, part: Part, on: f64) {
        (self.part, self.since, self.secs) = (part, on, 0.0);
    }
}

/// 1 on the beat and 0 between beats. It sinks quickly and rises slowly.
fn dip(b: f32) -> f32 {
    let f = b.rem_euclid(1.0);
    (1.0 - f).powi(2).max(smooth(0.68, 1.0, f))
}

/// 1 on even beats and -1 on odd ones, resting a little at each end.
fn swing(b: f32) -> f32 {
    let side = if (b.floor() as i64).rem_euclid(2) == 0 { 1.0 } else { -1.0 };
    side * (1.0 - 2.0 * smooth(0.22, 1.0, b.rem_euclid(1.0)))
}

impl Blot {
    /// Whether it would like to know what is playing. The rest of the time
    /// nobody needs to listen at all.
    pub fn listening(&self) -> bool {
        let up = !self.calm && !self.asleep() && !self.focusing() && self.mind.energy > 0.12;
        up && (self.act == Act::Dance || self.groove.ready < 12.0)
    }

    /// Dances now, if there is music.
    pub fn dance(&mut self) {
        (self.groove.ready, self.groove.worn, self.since_typed) = (0.0, 0.0, 99.0);
        if !self.act.is_firm() && self.act != Act::Dance {
            self.interrupt(Act::Rest { dur: 3.0 });
        }
    }

    /// Dances to a tune in his own head, music or not.
    pub fn boogie(&mut self) {
        if !self.free_for(Wish::Dance) {
            return;
        }
        if !matches!(self.on, On::Floor | On::Edge(_)) || !self.steady() || self.act.is_firm() {
            self.perform(Trick::Spin);
            return;
        }
        self.begin_dance(HUM);
        self.groove.hum = true;
        self.groove.left = self.groove.left.clamp(3, 4);
    }

    /// Dances with one move only, or with all of them again.
    pub fn rehearse(&mut self, step: Option<usize>) {
        self.groove.only = step.map(|i| i % MOVES);
        self.dance();
    }

    pub(super) fn feel_music(&mut self, dt: f32, s: &Senses) {
        let g = &mut self.groove;
        g.kick = g.kick.map(|k| k * (1.0 - clamp01(dt * 20.0)));
        g.ready = (g.ready - dt).max(0.0);
        g.worn = (g.worn - dt / 3600.0).max(0.0);
        if self.act == Act::Dance {
            let hum = g.hum;
            g.keep_time(dt, s.music.or(hum.then(|| Music { beats: g.beat as f32, ..HUM })));
            if (s.mic || self.calm) && !hum {
                self.set(Act::Rest { dur: 6.0 });
            }
            return;
        }
        g.hum = false;
        let Some(m) = s.music.filter(|_| self.groove.ready <= 0.0 && matches!(self.act, Act::Rest { .. })) else { return };
        let here = matches!(self.on, On::Floor | On::Edge(_)) && self.steady() && self.ledge.is_some_and(|l| l.len() > 80.0);
        let free = !s.mic && !self.calm && !self.focusing() && self.undo <= 0.0 && self.since_typed > 2.5 && s.idle < 300.0;
        if here && free && self.mind.energy > 0.12 {
            self.begin_dance(m);
        }
    }

    fn begin_dance(&mut self, m: Music) {
        let (rng, g) = (&mut self.rng, &mut self.groove);
        g.half = m.period < 0.415;
        let slow = if g.half { 2.0 } else { 1.0 };
        g.period = m.period * slow;
        g.beat = (m.beats / slow) as f64;
        (g.was, g.power, g.quiet, g.shift) = (g.beat, m.power, 0.0, 0.0);
        g.side = rng.sign();
        g.begin(Part::Listen, g.beat.ceil() - 1.0);
        let fit = 1.6 + self.mind.energy * 2.4 + self.quirks.silly * 1.4 - g.worn * 2.0;
        g.left = (fit + rng.range(0.0, 1.6)).max(1.0) as u32;
        // Long enough to miss it a little, and longer every time.
        g.ready = rng.range(300.0, 720.0) * (1.2 - 0.5 * self.quirks.silly) * (1.0 + g.worn * 1.5);
        g.worn = (g.worn + 0.25).min(1.0);
        self.mind.energy = (self.mind.energy - 0.012).max(0.0);
        self.mind.diary.note(crate::Note::Danced);
        self.interrupt(Act::Dance);
    }

    fn pick_step(&mut self) -> Step {
        if let Some(i) = self.groove.only {
            return STEPS[i];
        }
        let (joy, energy, q, g) = (self.mind.joy, self.mind.energy, self.quirks, &self.groove);
        let lively = clamp01(0.5 * g.power + 0.3 * joy + 0.35 * energy - 0.12);
        let own = (self.mind.seed % MOVES as u64) as usize;
        let w: [f32; MOVES] = std::array::from_fn(|i| {
            let k = match STEPS[i] {
                Step::Nod => 1.3 * (1.0 - lively) + 0.1,
                Step::Sway => 1.2 * (1.0 - (lively - 0.3).abs()),
                Step::Bounce => 0.9,
                Step::Side => 0.9,
                Step::Twist => 0.3 + 0.8 * lively,
                Step::Hop => 1.8 * (lively - 0.35).max(0.0),
                Step::Shimmy => (0.4 + q.silly) * lively,
                Step::Pump => 0.15 + 0.8 * q.silly,
                Step::Strike => 0.25 + 0.7 * q.bold,
            };
            let low = joy < 0.35 && !matches!(STEPS[i], Step::Nod | Step::Sway | Step::Bounce);
            let again = STEPS[i] == g.step && g.part == Part::Dance;
            // Everyone has a move of their own that keeps coming back.
            k * if i == own { 1.9 } else { 1.0 } * if low || again { 0.0 } else { 1.0 }
        });
        STEPS[self.rng.pick_weighted(&w)]
    }

    fn next_phrase(&mut self) {
        let on = self.groove.since + if self.groove.part == Part::Listen { 4.0 } else { PHRASE as f64 };
        if self.groove.left == 0 {
            self.groove.begin(Part::Finish, on);
            return;
        }
        let step = self.pick_step();
        let turn = self.rng.chance(0.25 + 0.4 * self.groove.power) && self.groove.only.is_none();
        let g = &mut self.groove;
        g.left -= 1;
        (g.step, g.turn, g.side) = (step, turn, -g.side);
        g.begin(Part::Dance, on);
    }

    pub(super) fn run_dance(&mut self, p: &mut Pose) -> bool {
        let b = self.groove.count();
        let ending = matches!(self.groove.part, Part::Puff | Part::Huh);
        if self.groove.quiet > 0.05 && !ending {
            self.groove.begin(Part::Huh, self.groove.beat);
            // It did not get to finish, so it is up for more before long.
            self.groove.ready = self.groove.ready.min(self.rng.range(60.0, 150.0));
        }
        let j = self.mind.joy;
        let typing = if self.since_typed < 4.0 { 0.5 } else { 1.0 };
        let want = lerp(0.6, 1.0, j) * lerp(0.75, 1.1, self.groove.power) * (1.0 - 0.3 * self.groove.worn) * typing;
        self.groove.amp = lerp(self.groove.amp, want, clamp01(self.dt * 4.0));
        p.mouth = 1.0;
        p.smile = lerp(0.6, 1.0, j);
        let secs = self.groove.secs;
        match self.groove.part {
            Part::Listen => {
                let c = self.groove.side;
                let up = smooth(0.0, 0.18, self.t) * (1.0 - smooth(1.6, 2.4, b));
                p.tall += 0.09 * up;
                p.wide -= 0.04 * up;
                p.eye = 1.0 + 0.14 * up;
                p.curl_a = lerp(p.curl_a, -0.1, up);
                p.curl_k = lerp(p.curl_k, 0.12, up);
                p.lean += c * 0.07 * up;
                self.gaze = Gaze::Dir(c * 0.42, 0.55 * up);
                self.nod(b + SOFT / self.groove.period, 0.9 * smooth(1.2, 3.2, b), p);
                if b >= 4.0 {
                    self.next_phrase();
                }
            }
            Part::Dance => {
                let turning = self.groove.turn && b >= PHRASE - 2.0;
                if turning {
                    self.turn_about(b - (PHRASE - 2.0), p);
                } else {
                    self.dance_step(b, p);
                }
                if b >= PHRASE {
                    self.next_phrase();
                }
            }
            Part::Finish => self.finish_dance(b, p),
            Part::Puff => {
                let k = 1.0 - smooth(1.7, 2.3, secs);
                let breath = (secs * 15.0).sin();
                p.tall += (0.05 * breath - 0.05) * k;
                p.wide += (0.05 - 0.035 * breath) * k;
                p.gape = (0.10 + 0.03 * breath) * k;
                p.open = lerp(p.open, 0.5, k);
                p.curl_a = lerp(p.curl_a, 1.15, k);
                p.curl_k = lerp(p.curl_k, 0.3, k);
                self.gaze = if secs < 1.2 { Gaze::Viewer } else { Gaze::Free };
                return secs > 2.4;
            }
            Part::Huh => {
                let still = 1.0 - smooth(0.4, 0.6, secs);
                p.smile = lerp(-0.1, 0.4, smooth(1.6, 2.0, secs));
                p.eye = 1.16 - 0.1 * smooth(0.5, 1.0, secs);
                p.pupil = 0.8;
                p.tall += 0.08 * still - 0.09 * hump(1.65, 2.3, secs);
                p.curl_a = lerp(0.9 * smooth(1.6, 2.0, secs), -0.1, still);
                p.curl_k = lerp(p.curl_k, 0.08, still);
                let look = if secs < 0.4 { 0.0 } else if secs < 0.95 { -0.42 } else if secs < 1.6 { 0.42 } else { 0.0 };
                self.gaze = Gaze::Dir(look, if secs < 1.6 { 0.35 } else { -0.2 });
                return secs > 2.4;
            }
        }
        false
    }

    /// A foot comes down on this beat of the part.
    fn tread(&mut self, beat: f32, foot: usize) {
        self.step_to(beat, foot, 0.0);
    }

    /// The same, but this far from where it belongs right now.
    fn step_to(&mut self, beat: f32, foot: usize, away: f32) {
        let dur = (self.groove.period * 0.42).clamp(0.14, 0.24);
        if self.groove.at(beat, dur + SCREEN) && self.body.grounded {
            let to = self.body.foot_home(foot) + v(away, 0.0);
            let f = &mut self.body.feet[foot];
            (f.from, f.to, f.t, f.dur) = (f.pos, to, 0.0, dur);
        }
    }

    /// Leaves the floor in time to land on this beat.
    fn leap_onto(&mut self, beat: f32, secs: f32) {
        if self.groove.at(beat, secs + SCREEN) && self.alt <= 0.0 {
            self.jump(GRAVITY * secs * 0.5);
        }
    }

    /// Slides or steps along so that it is this far from where it began.
    fn carry_to(&mut self, shift: f32) {
        let Some(l) = self.ledge else { return };
        let x = l.clamp(self.anchor.x + shift - self.groove.shift, 22.0);
        self.groove.shift += x - self.anchor.x;
        self.anchor.x = x;
    }

    fn nod(&mut self, l: f32, amp: f32, p: &mut Pose) {
        let d = dip(l) * amp;
        p.tall -= 0.085 * d;
        p.wide += 0.05 * d;
        p.face_y -= 3.4 * d;
        p.curl_a += 0.5 * d;
        p.squint = p.squint.max(0.5 * amp);
        p.lean += 0.05 * amp * swing(l * 0.5);
    }

    fn dance_step(&mut self, b: f32, p: &mut Pose) {
        let g = &self.groove;
        let (amp, c, period) = (g.amp, g.side, g.period);
        // Where the beat will be once soft parts have caught up, and once the
        // picture has reached the screen.
        let l = b + SOFT / period;
        let now = b + SCREEN / period;
        let n = b.floor() as i32;
        match g.step {
            Step::Nod => {
                self.nod(l, amp * 1.15, p);
                p.open = 0.66;
                p.squint = 0.35;
                self.gaze = Gaze::Dir(0.38 * c * swing(l * 0.25), 0.0);
                for k in 0..8 {
                    self.tread(k as f32, if c > 0.0 { 0 } else { 1 });
                }
            }
            Step::Sway => {
                let w = swing(l) * c;
                p.lean += 0.17 * w * amp;
                p.bend -= 0.26 * swing(l - 0.22) * c * amp;
                p.tall -= 0.05 * dip(l) * amp;
                p.lift += 1.2 * (1.0 - dip(l)) * amp;
                p.curl_a += 0.55 * swing(l - 0.35) * c * amp;
                self.turn_extra = 0.055 * swing(now) * c * amp;
                p.squint = 0.75;
                self.gaze = Gaze::Dir(0.4 * w, 0.1);
                for k in 0..8 {
                    // Weight on one foot, so the other is the one that taps.
                    let right = (k % 2 == 0) == (c > 0.0);
                    self.tread(k as f32, if right { 0 } else { 1 });
                }
            }
            Step::Bounce => {
                // The last bar goes twice as fast at its end.
                let quick = n % 4 == 3 && period > 0.46;
                let d = if quick { dip(l * 2.0) * 0.8 } else { dip(l) };
                p.tall += lerp(0.09, -0.19, d) * amp;
                p.wide += lerp(-0.05, 0.15, d) * amp;
                p.lift += 1.6 * (1.0 - d) * amp;
                p.squint = 0.7 * d;
                p.curl_k += 0.12 * d;
                self.gaze = Gaze::Dir(0.3 * c * swing(l * 0.5), 0.15);
                for k in 0..8 {
                    if self.groove.at(k as f32, SCREEN) {
                        self.body.flick(if k % 2 == 0 { 190.0 } else { -190.0 } * c * amp);
                    }
                }
            }
            Step::Side => {
                // Out and together, back and together, then the other way.
                const PLACES: [f32; 9] = [0.0, 1.0, 1.0, 0.0, 0.0, -1.0, -1.0, 0.0, 0.0];
                let i = (now.max(0.0) as usize).min(7);
                let k = smooth(0.25, 0.98, now - i as f32);
                let (from, to) = (PLACES[i], PLACES[i + 1]);
                let way = (to - from) * c;
                let far = 19.0 * lerp(0.7, 1.0, amp);
                self.carry_to(lerp(from, to, k) * c * far);
                if way != 0.0 {
                    // One foot reaches out, the body follows, and so does the other.
                    let lead = usize::from(way > 0.0);
                    let away = to * c * far - self.groove.shift;
                    self.step_to(i as f32 + 0.66, lead, away);
                    self.step_to(i as f32 + 1.0, 1 - lead, away);
                }
                let go = hump(0.3, 1.0, now - i as f32) * way.abs();
                p.lift += 3.4 * go;
                p.lean += way * 0.15 * hump(0.15, 0.95, now - i as f32) * amp;
                p.tall += (0.06 * go - 0.14 * dip(l)) * amp;
                p.wide += 0.09 * dip(l) * amp;
                p.curl_a += way * -0.5 * go;
                p.squint = 0.5 * dip(l);
                self.gaze = Gaze::Dir(0.4 * if way == 0.0 { 0.0 } else { way }, 0.1);
                for k in [2, 4, 6, 8] {
                    // Together, with a tap and a flick to finish it.
                    let foot = if (k % 4 == 2) == (c > 0.0) { 0 } else { 1 };
                    self.tread(k as f32, foot);
                    if self.groove.at(k as f32, SCREEN) {
                        self.body.flick(if k % 4 == 2 { 260.0 } else { -260.0 } * c * amp);
                    }
                }
            }
            Step::Twist => {
                let low = 0.5 - 0.5 * (b / 8.0 * TAU).cos();
                self.yaw_extra = 0.72 * swing(now) * c * amp;
                p.tall -= (0.24 * low + 0.05 * dip(l)) * amp;
                p.wide += 0.13 * low * amp;
                p.lean -= 0.07 * swing(l) * c * amp;
                p.curl_a += 0.95 * swing(l - 0.3) * c * amp;
                p.open = 0.85;
                self.gaze = Gaze::Viewer;
                for k in 0..8 {
                    self.tread(k as f32, k % 2);
                }
            }
            Step::Hop => {
                // Fast music gets a hop on every second beat.
                let every = if period < 0.5 { 2 } else { 1 };
                let air = (0.5 * period * every as f32).clamp(0.2, 0.31) * lerp(0.85, 1.0, amp);
                for k in (0..=8).step_by(every) {
                    self.leap_onto(k as f32, air);
                }
                let f = (now / every as f32).rem_euclid(1.0);
                let side = if (now / every as f32).floor() as i32 % 2 == 0 { c } else { -c };
                if self.alt > 0.0 {
                    p.tall += 0.13;
                    p.wide -= 0.08;
                    p.lean += 0.13 * side * amp;
                    p.squint = 0.6;
                } else {
                    // Lands, sinks, gathers and goes again.
                    p.tall -= 0.16 * amp * smooth(0.0, 0.25, f);
                    p.wide += 0.12 * amp * smooth(0.0, 0.25, f);
                }
                self.gaze = Gaze::Dir(0.3 * side, if self.alt > 0.0 { 0.3 } else { 0.0 });
            }
            Step::Shimmy => {
                let fast = if period > 0.6 { 4.0 } else { 2.0 };
                let bar = b.rem_euclid(4.0) / 4.0;
                let rise = smooth(0.0, 0.85, bar);
                let k = amp * (0.65 + 0.5 * rise);
                p.lean += 0.10 * swing(l * fast) * k;
                p.bend -= 0.2 * swing(l * fast - 0.4) * k;
                self.yaw_extra = 0.30 * swing(now * fast) * k;
                p.tall += lerp(-0.2, 0.1, rise) * amp;
                p.wide += lerp(0.14, -0.04, rise) * amp;
                p.curl_a += 0.5 * swing(l * fast - 0.6) * k;
                p.squint = 0.8 * (1.0 - rise);
                p.eye = 1.0 + 0.1 * rise;
                self.gaze = Gaze::Dir(0.0, lerp(-0.2, 0.35, rise));
                for k in [4.0, 8.0] {
                    self.leap_onto(k, 0.2);
                }
            }
            Step::Pump => {
                let w = swing(l);
                let flat = w.max(0.0);
                p.tall += (-0.30 * w + 0.03) * amp;
                p.wide += 0.21 * w * amp;
                p.tip -= 0.3 * flat;
                p.curl_len = 1.0 - 0.2 * w * amp;
                p.curl_a = lerp(p.curl_a, if w > 0.0 { 1.2 } else { -0.05 }, w.abs() * amp);
                p.squint = 0.85 * flat;
                p.eye = 1.0 + 0.13 * (-w).max(0.0);
                p.lean += 0.06 * swing(l * 0.5) * c;
                self.gaze = Gaze::Dir(0.0, -0.4 * w);
            }
            Step::Strike => {
                // Snaps into a pose and holds it, four of them to a phrase.
                let f = l.rem_euclid(2.0);
                let gather = smooth(1.35, 1.7, f) * (1.0 - smooth(1.9, 2.0, f));
                let hit = 1.0 - gather;
                p.brow = 0.35;
                p.open = 0.8;
                p.squint = 0.2;
                let (lean, bend, tall, curl, x, y) = match (l / 2.0).rem_euclid(4.0) as i32 {
                    0 => (0.27 * c, 0.12 * c, 0.08, -0.35, 0.42 * c, 0.2),
                    1 => (-0.27 * c, -0.12 * c, 0.08, 1.0, -0.42 * c, 0.2),
                    2 => (0.10 * c, 0.0, -0.26, 1.3, 0.3 * c, -0.3),
                    _ => (-0.06 * c, 0.0, 0.26, -0.05, 0.0, 0.5),
                };
                self.yaw_extra = x * 1.1 * hit * amp;
                if lean.abs() > 0.2 {
                    // Balances on one foot, as long as it lasts.
                    let foot = usize::from(lean < 0.0);
                    let out = v(-lean.signum() * 5.0, 6.5) * (hit * amp);
                    self.groove.kick[foot] = self.groove.kick[foot].lerp(out, clamp01(self.dt * 34.0));
                }
                p.lean += lean * hit * amp;
                p.bend += bend * hit * amp;
                p.tall += (tall * hit - 0.14 * gather) * amp;
                p.wide += (-0.5 * tall * hit + 0.09 * gather) * amp;
                p.curl_a = lerp(p.curl_a, curl, hit * 0.9);
                self.gaze = Gaze::Dir(x, y);
                for k in [0, 2, 4, 6] {
                    self.tread(k as f32, (k / 2) % 2);
                }
            }
        }
    }

    /// Winds up against the turn, whips round, and lands it on the last beat.
    fn turn_about(&mut self, b: f32, p: &mut Pose) {
        let (c, period, amp) = (self.groove.side, self.groove.period, self.groove.amp);
        let end = PHRASE;
        let now = b + SCREEN / period;
        let air = (0.62 * period).clamp(0.22, 0.34);
        self.leap_onto(end, air);
        self.carry_to(self.groove.shift * (1.0 - clamp01(self.dt * 7.0)));
        let wind = smooth(0.0, 0.7, now) * (1.0 - smooth(0.7, 1.1, now));
        let round = smooth(0.72, 1.95, now);
        self.yaw_extra = c * (round * TAU - 0.55 * wind);
        p.tall += 0.14 * hump(0.9, 2.0, now) - 0.2 * wind * amp;
        p.wide += 0.13 * wind * amp - 0.09 * hump(0.9, 2.0, now);
        p.lean -= 0.08 * c * wind;
        p.curl_a = lerp(p.curl_a, 1.1, hump(0.8, 2.0, now));
        p.curl_k = 0.2;
        p.smile = 1.0;
        self.gaze = Gaze::Viewer;
    }

    fn finish_dance(&mut self, b: f32, p: &mut Pose) {
        let (c, period) = (self.groove.side, self.groove.period);
        let small = lerp(0.72, 1.0, self.groove.amp.min(1.0));
        let air = (1.25 * period).clamp(0.36, 0.52) * small;
        let now = b + SCREEN / period;
        let up = 2.0 - air / period;
        let low = smooth(0.0, up * 0.7, now) * (1.0 - smooth(up, up + 0.1, now));
        self.leap_onto(2.0, air);
        p.tall -= 0.34 * low;
        p.wide += 0.23 * low;
        p.lean += 0.012 * (self.t * 60.0).sin() * low;
        p.squint = 0.8 * low;
        self.yaw_extra = c * TAU * smooth(up, 1.96, now);
        if self.alt > 0.0 {
            p.tall += 0.16;
            p.wide -= 0.1;
        }
        let there = smooth(1.95, 2.25, now);
        p.tall += 0.15 * there;
        p.wide -= 0.05 * there;
        p.lean -= 0.10 * c * there;
        p.curl_a = lerp(p.curl_a, -0.15, there);
        p.curl_k = lerp(p.curl_k, 0.1, there);
        p.curl_len = 1.0 + 0.15 * there;
        p.gape = 0.30 * there * self.groove.amp;
        p.smile = 1.0;
        p.squint = p.squint.max(0.7 * there);
        self.gaze = if low > 0.5 { Gaze::Dir(0.0, 0.6) } else { Gaze::Viewer };
        if self.groove.at(2.0, SCREEN) {
            self.body.flick(420.0 * c);
        }
        if b > 4.0 {
            self.groove.begin(Part::Puff, self.groove.beat);
        }
    }
}
