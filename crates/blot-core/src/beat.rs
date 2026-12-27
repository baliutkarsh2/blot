//! Finds the beat of music in nothing but how loud it is. Words, tunes and
//! recordings never get this far. It is given one number at a time and keeps
//! only how sharply the last few seconds got louder.

use crate::math::*;

/// Steps a second. Loudness that comes in at another pace is spread over these.
const RATE: f32 = 50.0;
/// How many steps it remembers, about eight seconds.
const SPAN: usize = 400;
/// Beats this far apart or closer count, in seconds.
const SLOWEST: f32 = 60.0 / 66.0;
const FASTEST: f32 = 60.0 / 176.0;
/// Every tempo is judged by how well this many beats in a row line up.
const ROW: usize = 4;
const LAGS: usize = (SLOWEST * RATE) as usize * ROW + 4;
/// Steps between two attempts to work out the tempo.
const THINK: usize = 12;
const THINK_SECS: f32 = THINK as f32 / RATE;
/// Steps to either side that a rise is compared with.
const SWELL: usize = 30;
/// Below this it is as good as silent.
const FAINT: f32 = 0.01;
/// A pause this long means the music is over.
const HUSH: f32 = 1.3;
/// How even the beat must be to begin with, and to go on.
const EVEN: f32 = 0.34;
const STILL_EVEN: f32 = 0.19;
/// How much more even when it has only just begun to listen.
const HASTE: f32 = 0.44;
/// How many of the beats must have been heard, and not just a loud few.
const SHARED: f32 = 0.6;
/// Seconds it listens before it believes anything.
const PATIENCE: f32 = 5.0;

/// Music, as far as a dancer needs to know it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Music {
    /// Counts up by one on every beat.
    pub beats: f32,
    /// Seconds from one beat to the next.
    pub period: f32,
    /// 0 for something slow and soft, 1 for something fast that hits hard.
    pub power: f32,
}

impl Music {
    pub fn later(self, secs: f32) -> Music {
        Music { beats: self.beats + secs / self.period, ..self }
    }
}

#[derive(Clone, Debug)]
pub struct Ear {
    /// How much louder each step was than the moment before it.
    rises: [f32; SPAN],
    at: usize,
    steps: usize,
    owed: f32,
    before: f32,
    trail: f32,
    /// Loudness over about a second, and over half a minute.
    loud: f32,
    usual: f32,
    hush: f32,
    period: f32,
    beats: f32,
    even: f32,
    sure: f32,
    rival: (f32, u32),
    dancing: bool,
}

impl Default for Ear {
    fn default() -> Ear {
        Ear {
            rises: [0.0; SPAN],
            at: 0,
            steps: 0,
            owed: 0.0,
            before: 0.0,
            trail: 0.0,
            loud: 0.0,
            usual: 0.0,
            hush: 9.0,
            period: 0.0,
            beats: 0.0,
            even: 0.0,
            sure: 0.0,
            rival: (0.0, 0),
            dancing: false,
        }
    }
}

impl Ear {
    /// Takes the loudness now, from 0 to 1, and the time since the last one.
    pub fn hear(&mut self, dt: f32, level: f32) {
        let level = if level.is_finite() { clamp01(level) } else { 0.0 };
        if !(0.0..1.0).contains(&dt) {
            // Nobody listened for a while, so whatever was playing is old news.
            *self = Ear::default();
            self.step(level);
            self.before = level;
            return;
        }
        self.owed += dt * RATE;
        let n = self.owed as usize;
        for i in 1..=n {
            self.step(lerp(self.before, level, i as f32 / n as f32));
        }
        self.owed -= n as f32;
        if n > 0 {
            self.before = level;
        }
    }

    pub fn music(&self) -> Option<Music> {
        if !self.dancing {
            return None;
        }
        let tempo = smooth(0.80, 0.38, self.period);
        let n = self.steps.min(SPAN);
        let punch = smooth(0.4, 2.6, self.rises.iter().sum::<f32>() / n.max(1) as f32 * RATE);
        let swell = (self.loud / self.usual.max(1e-4)).clamp(0.5, 1.2);
        Some(Music { beats: self.beats, period: self.period, power: clamp01((tempo * 0.5 + punch * 0.5) * swell) })
    }

    /// Whether anything at all can be heard.
    pub fn sound(&self) -> bool {
        self.hush < HUSH
    }

    /// Seconds since this sound began.
    pub fn listened(&self) -> f32 {
        self.steps as f32 / RATE
    }

    fn step(&mut self, level: f32) {
        const DT: f32 = 1.0 / RATE;
        self.hush = if level < FAINT { self.hush + DT } else { 0.0 };
        if !self.sound() {
            if self.steps > 0 {
                *self = Ear::default();
            }
            return;
        }
        if self.steps == 0 {
            (self.loud, self.usual) = (level, level);
            self.trail = self.heard_as(level);
        }
        self.loud = lerp(self.loud, level, DT * 1.2);
        self.usual = lerp(self.usual, level, DT * 0.06);
        let now = self.heard_as(level);
        let rise = (now - self.trail).max(0.0);
        self.trail = lerp(self.trail, now, if now > self.trail { 0.75 } else { 0.32 });
        // One bang must not drown out everything around it.
        self.rises[self.at] = rise.min(1.0);
        self.at = (self.at + 1) % SPAN;
        self.steps += 1;
        if self.period > 0.0 {
            self.beats = (self.beats + DT / self.period) % 65536.0;
        }
        if self.steps.is_multiple_of(THINK) && self.steps as f32 > 2.5 * RATE {
            self.think();
        }
    }

    /// Ears hear steps in loudness, not amounts, so quiet music counts as much.
    fn heard_as(&self, level: f32) -> f32 {
        (level + 0.004 + self.loud * 0.08).ln()
    }

    /// A step some time ago, between two steps if need be.
    fn ago(&self, x: f32) -> f32 {
        let i = x as usize;
        let get = |k: usize| if k < SPAN { self.rises[(self.at + 2 * SPAN - 1 - k) % SPAN] } else { 0.0 };
        lerp(get(i), get(i + 1), x - i as f32)
    }

    fn think(&mut self) {
        let n = self.steps.min(SPAN);
        // How alike the sound is to itself a while earlier, for every while.
        let mut past = [0.0f32; SPAN];
        for (k, p) in past.iter_mut().enumerate().take(n) {
            *p = self.rises[(self.at + 2 * SPAN - 1 - k) % SPAN];
        }
        // Something that swells slowly has no beat, so only what sticks out counts.
        let mut sums = [0.0f32; SPAN + 1];
        for k in 0..n {
            sums[k + 1] = sums[k] + past[k];
        }
        for (k, p) in past.iter_mut().enumerate().take(n) {
            let (a, b) = (k.saturating_sub(SWELL), (k + SWELL + 1).min(n));
            *p -= (sums[b] - sums[a]) / (b - a) as f32;
        }
        let past = &past[..n];
        let mean = past.iter().sum::<f32>() / n as f32;
        let own = past.iter().map(|x| (x - mean) * (x - mean)).sum::<f32>() / n as f32;
        if own < 4e-6 {
            self.doubt();
            return;
        }
        let mut alike = [0.0f32; LAGS];
        let first = (FASTEST * RATE) as usize - 2;
        for (lag, a) in alike.iter_mut().enumerate().skip(first) {
            // With less than two rounds to compare, a match says nothing.
            if lag + 50 < n {
                let sum: f32 = past[lag..].iter().zip(past).map(|(x, y)| (x - mean) * (y - mean)).sum();
                *a = sum / (n - lag) as f32 / own;
            }
        }
        // Beats rarely fall right on a step, so the steps on either side count too.
        let near = |x: f32| {
            let i = x as usize;
            if i + 2 >= LAGS {
                return 0.0;
            }
            let t = x - i as f32;
            lerp(alike[i - 1], alike[i], t) * 0.5 + lerp(alike[i], alike[i + 1], t) + lerp(alike[i + 1], alike[i + 2], t) * 0.5
        };
        let row = ((n as f32 - 50.0) / (SLOWEST * RATE)).clamp(2.0, ROW as f32) as usize;
        let judge = |p: f32| (1..=row).map(|m| near(p * m as f32)).sum::<f32>() / row as f32;

        let steps = ((SLOWEST - FASTEST) * RATE / 0.1) as usize;
        let tries = (0..=steps).map(|i| FASTEST * RATE + i as f32 * 0.1);
        let all: Vec<(f32, f32)> = tries.map(|p| (p, judge(p))).collect();
        // Two beats or three fit as well as one does. Feet like a middling pace.
        let liked = |p: f32| 1.0 - 0.45 * (p / RATE / 0.5).ln().powi(2);
        let (p, even) = all.iter().copied().max_by(|a, b| (a.1 * liked(a.0)).total_cmp(&(b.1 * liked(b.0)))).unwrap();

        let same = |a: f32, b: f32| (a / b - 1.0).abs() < 0.045;
        let old = self.period * RATE;
        let kept = all.iter().copied().filter(|a| old > 0.0 && same(a.0, old)).max_by(|a, b| a.1.total_cmp(&b.1));
        match kept {
            // Stays with the tempo it has while that still fits well.
            Some((k, still)) if still > even * 0.72 => {
                self.period = lerp(self.period, k / RATE, 0.4);
                self.even = still;
                self.rival.1 = 0;
            }
            _ => {
                self.rival = (p, if same(p, self.rival.0) { self.rival.1 + 1 } else { 1 });
                self.even = even;
                if old <= 0.0 || self.rival.1 >= 4 {
                    self.period = p / RATE;
                    self.rival.1 = 0;
                }
                self.sure = (self.sure - THINK_SECS).max(0.0);
            }
        }
        let shared = self.find_beat(n);

        let enough = if self.dancing { STILL_EVEN } else { EVEN + HASTE * (1.0 - n as f32 / SPAN as f32) };
        if self.even < enough || !self.dancing && shared < SHARED {
            self.doubt();
            return;
        }
        self.sure = (self.sure + THINK_SECS).min(4.0);
        if self.sure > 2.8 && self.listened() > PATIENCE {
            self.dancing = true;
        }
    }

    fn doubt(&mut self) {
        self.sure = (self.sure - THINK_SECS * 1.5).max(0.0);
        if self.sure <= 0.0 {
            self.dancing = false;
        }
    }

    /// Finds where in the beat it is now, and moves the count gently towards it.
    /// Says what share of the last beats could be heard.
    fn find_beat(&mut self, n: usize) -> f32 {
        let p = self.period * RATE;
        let hit = |phase: f32, k: i32| {
            let x = (phase + k as f32) * p;
            self.ago(x) + 0.5 * (self.ago(x + 1.0) + self.ago((x - 1.0).max(0.0)))
        };
        let score = |phase: f32| (0..8).map(|k| hit(phase, k) * 0.88f32.powi(k)).sum::<f32>();
        let tries = p as usize * 2;
        let all: Vec<(f32, f32)> = (0..tries).map(|i| i as f32 / tries as f32).map(|f| (f, score(f))).collect();
        let higher = |a: &(f32, f32), b: &(f32, f32)| a.1.total_cmp(&b.1);
        let mut best = all.iter().copied().max_by(higher).unwrap_or_default();
        if self.dancing {
            // Another beat may be louder for a while. Changing feet for that looks odd.
            let away = |f: f32| wrap_angle((f + 1.0 / p - self.beats.fract()) * TAU).abs() / TAU;
            let close = all.iter().copied().filter(|a| away(a.0) < 0.17).max_by(higher);
            best = close.filter(|c| c.1 > best.1 * 0.55).unwrap_or(best);
        }
        let phase = best.0;
        let row = (n as f32 / p - 1.0) as i32;
        let (sum, square) = (0..row).map(|k| hit(phase, k)).fold((0.0, 1e-6), |a, h| (a.0 + h, a.1 + h * h));
        let shared = sum * sum / (square * row as f32);
        // The rise shows up a step after the hit itself.
        let phase = phase + 1.0 / p;
        let off = wrap_angle((phase - self.beats.fract()) * TAU) / TAU;
        self.beats += if self.dancing && off.abs() < 0.2 { off * 0.3 } else { off };
        self.beats = self.beats.rem_euclid(65536.0);
        shared
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays a made up sound into an ear, looking at it as often as a real one would.
    struct Room {
        ear: Ear,
        rng: Rng,
        t: f32,
    }

    impl Room {
        fn new(seed: u64) -> Room {
            Room { ear: Ear::default(), rng: Rng::new(seed), t: 0.0 }
        }
        fn play(&mut self, secs: f32, sound: &mut dyn FnMut(f32, &mut Rng) -> f32, mut each: impl FnMut(f32, &Ear)) {
            let end = self.t + secs;
            while self.t < end {
                let dt = self.rng.range(0.016, 0.024);
                self.t += dt;
                let x = sound(self.t, &mut self.rng);
                self.ear.hear(dt, x);
                each(self.t, &self.ear);
            }
        }
    }

    fn hit(t: f32, at: f32, fade: f32) -> f32 {
        if t < at { 0.0 } else { (-(t - at) / fade).exp() }
    }

    /// Drums, hats and a chord behind them, squeezed the way records are.
    fn band(bpm: f32, chord: f32, volume: f32) -> impl FnMut(f32, &mut Rng) -> f32 {
        move |t, rng| {
            let p = 60.0 / bpm;
            let n = (t / p).floor();
            let drum = if n as i32 % 2 == 0 { 1.0 } else { 0.86 } * hit(t, n * p, 0.09);
            let half = (t / p * 2.0).floor() * p * 0.5;
            let hat = 0.35 * hit(t, half, 0.03);
            let hold = chord * (1.0 + 0.12 * (t * 1.7).sin()) + rng.range(0.0, 0.06);
            volume * (drum * drum + hat * hat + hold * hold).sqrt().min(1.0)
        }
    }

    /// Syllables of all lengths, with breaths and stops between sentences.
    fn talk() -> impl FnMut(f32, &mut Rng) -> f32 {
        let (mut from, mut long, mut loud) = (0.0f32, 0.0f32, 0.0f32);
        move |t, rng| {
            if t > from + long {
                from = t;
                let stop = rng.chance(0.14);
                long = if stop { rng.range(0.25, 0.9) } else { rng.range(0.09, 0.34) };
                loud = if stop { 0.0 } else { rng.range(0.12, 0.6) };
            }
            let k = (t - from) / long;
            loud * (k * PI).sin().max(0.0).sqrt() + rng.range(0.0, 0.01)
        }
    }

    #[test]
    fn finds_a_steady_beat_at_every_pace() {
        for bpm in (70..=170).step_by(5) {
            for (chord, volume) in [(0.0, 0.8), (0.3, 0.9), (0.45, 0.12)] {
                let mut r = Room::new(bpm as u64);
                let mut began = None;
                let mut worst = 0.0f32;
                let p = 60.0 / bpm as f32;
                r.play(24.0, &mut band(bpm as f32, chord, volume), |t, ear| {
                    let Some(m) = ear.music() else { return };
                    let began = *began.get_or_insert(t);
                    if t > began + 4.0 {
                        // Every beat it counts has to fall on a drum or half way.
                        let each = if m.period < p * 0.75 { p * 0.5 } else { p };
                        let off = m.beats * (m.period / each).round() - t / each;
                        worst = worst.max((off - off.round()).abs() * each);
                    }
                });
                let what = format!("{bpm} a minute, chord {chord}, volume {volume}");
                let began = began.unwrap_or_else(|| panic!("nothing heard at {what}, even {:.2}", r.ear.even));
                assert!((4.5..13.0).contains(&began), "{what} took {began:.1} s");
                let m = r.ear.music().unwrap_or_else(|| panic!("lost {what}"));
                let times = m.period / p;
                let fits = [0.5, 1.0, 2.0].iter().any(|k| (times / k - 1.0).abs() < 0.03);
                println!("{what}: {times:.3} of a beat, after {began:.1} s, off by {:.0} ms, power {:.2}", worst * 1000.0, m.power);
                assert!(fits, "{what} was taken for {:.0}", 60.0 / m.period);
                if (times - 1.0).abs() < 0.05 {
                    assert!(worst < 0.055, "{what} is {:.0} ms off", worst * 1000.0);
                }
            }
        }
    }

    /// How many of so many rooms ever took this for music.
    fn fooled(rooms: u64, secs: f32, make: impl Fn() -> Box<dyn FnMut(f32, &mut Rng) -> f32>) -> usize {
        let fooled = |seed: &u64| {
            let mut music = false;
            Room::new(*seed).play(secs, &mut *make(), |_, ear| music |= ear.music().is_some());
            music
        };
        (1..=rooms).filter(fooled).count()
    }

    fn never(name: &str, secs: f32, make: impl Fn() -> Box<dyn FnMut(f32, &mut Rng) -> f32>) {
        assert_eq!(fooled(30, secs, make), 0, "{name} was taken for music");
    }

    #[test]
    fn talking_is_not_music() {
        // Two hours of people talking. Now and then someone speaks in verse.
        let n = fooled(60, 120.0, || Box::new(talk()));
        assert!(n <= 1, "{n} speeches were taken for music");
    }

    #[test]
    fn silence_and_hum_are_not_music() {
        never("silence", 20.0, || Box::new(|_, _| 0.0));
        never("hum", 40.0, || Box::new(|_, rng| 0.2 + rng.range(0.0, 0.01)));
        never("wind", 90.0, || Box::new(|t, _| 0.3 + 0.1 * (t * 0.37).sin()));
        never("waves", 90.0, || Box::new(|t, rng| 0.3 + 0.2 * (t * 0.9).sin() + rng.range(0.0, 0.01)));
        never("rain", 60.0, || Box::new(|_, rng| 0.2 + rng.range(0.0, 0.2)));
    }

    #[test]
    fn a_film_is_not_music() {
        never("film", 150.0, || {
            let mut voice = talk();
            let mut bangs: Vec<f32> = Vec::new();
            Box::new(move |t, rng| {
                if rng.chance(0.012) {
                    bangs.push(t);
                }
                bangs.retain(|b| t - b < 2.0);
                let wind = 0.08 + 0.05 * (t * 0.7).sin();
                let bang: f32 = bangs.iter().map(|b| 0.8 * hit(t, *b, 0.25)).sum();
                let speaks = (t * 0.13).sin() > -0.2;
                (wind + bang + if speaks { voice(t, rng) } else { 0.0 }).min(1.0)
            })
        });
    }

    #[test]
    fn one_notification_is_not_music() {
        never("ding", 12.0, || Box::new(|t, _| 0.7 * hit(t, 2.0, 0.3) + 0.5 * hit(t, 2.25, 0.4)));
        // A phone that rings four times is over before it could be danced to.
        never("ring", 12.0, || Box::new(|t, _| if t < 4.0 { 0.6 * hit(t, t.floor(), 0.12) } else { 0.0 }));
    }

    #[test]
    fn stops_soon_after_the_music_does() {
        let mut r = Room::new(3);
        r.play(12.0, &mut band(120.0, 0.3, 0.8), |_, _| {});
        assert!(r.ear.music().is_some());
        r.play(1.6, &mut |_, _| 0.0, |_, _| {});
        assert!(r.ear.music().is_none());
        r.play(12.0, &mut band(96.0, 0.3, 0.8), |_, _| {});
        assert!((r.ear.music().unwrap().period - 0.625).abs() < 0.02);
    }

    #[test]
    fn follows_a_change_of_song() {
        let mut r = Room::new(5);
        r.play(14.0, &mut band(100.0, 0.3, 0.8), |_, _| {});
        r.play(20.0, &mut band(134.0, 0.3, 0.8), |_, _| {});
        let m = r.ear.music().expect("lost it");
        assert!((60.0 / m.period - 134.0).abs() < 4.0, "{}", 60.0 / m.period);
    }

    #[test]
    fn nonsense_does_no_harm() {
        let mut ear = Ear::default();
        for (dt, x) in [(0.02, f32::NAN), (f32::NAN, 0.5), (-1.0, 0.5), (900.0, 0.5), (0.0, 2.0), (0.02, -3.0), (0.9, 1.0)] {
            ear.hear(dt, x);
        }
        assert!(ear.music().is_none());
    }
}
