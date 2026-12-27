//! Dancing, tapping along and focusing together, and above all when not to.

use blot_core::*;

const DT: f32 = 1.0 / 60.0;

struct Pet {
    s: Senses,
    b: Blot,
    playing: Option<Music>,
}

impl Pet {
    fn new(seed: u64) -> Pet {
        let r = Rect::new(0.0, 0.0, 1200.0, 960.0);
        let s = Senses {
            unix: 1.8e9,
            up: 5000.0,
            hour: 14.0,
            cursor: v(900.0, 250.0),
            screens: vec![Screen { full: r, work: Rect::new(0.0, 0.0, 1200.0, 912.0) }],
            ..Default::default()
        };
        let mut mind = Mind::new(seed, s.unix);
        (mind.joy, mind.energy) = (0.8, 0.9);
        let mut p = Pet { b: Blot::wake(mind, &s), s, playing: None };
        p.run(4.0);
        p
    }

    fn step(&mut self) {
        self.s.unix += DT as f64;
        self.s.up += DT as f64;
        self.playing = self.playing.map(|m| m.later(DT));
        self.s.music = self.playing;
        self.b.tick(DT, &self.s);
        self.b.events();
        self.s.typed = false;
        let shot = self.b.shot();
        let points = shot.rim.iter().chain(&shot.curl).chain(&shot.feet);
        assert!(points.clone().all(|p| p.dist(shot.frame.c) < 190.0), "{} is pulled apart during {:?}", self.b.shape().name, self.b.act);
        let room = paint::bounds(&shot);
        assert!(room.w() < 900.0 && room.h() < 900.0, "{} needs {room:?}", self.b.shape().name);
    }

    fn run(&mut self, secs: f32) {
        for _ in 0..(secs / DT) as usize {
            self.step();
        }
    }

    /// Seconds spent on something out of so many.
    fn spent(&mut self, secs: f32, what: impl Fn(&Blot) -> bool) -> f32 {
        let mut n = 0;
        for _ in 0..(secs / DT) as usize {
            self.step();
            n += what(&self.b) as usize;
        }
        n as f32 * DT
    }

    fn rest(&mut self) {
        self.b.act = Act::Rest { dur: 60.0 };
    }

    fn play(&mut self, a_minute: f32) {
        self.playing = Some(Music { beats: 0.0, period: 60.0 / a_minute, power: 0.7 });
    }
}

fn dancing(b: &Blot) -> bool {
    b.act == Act::Dance
}

#[test]
fn every_shape_can_dance_to_any_tempo() {
    let tempi = [66.0, 84.0, 104.0, 122.0, 143.0, 174.0];
    for (i, shape) in shapes::all().iter().enumerate() {
        let mut p = Pet::new(i as u64);
        p.b.wear(shape);
        p.rest();
        p.play(tempi[i % tempi.len()]);
        p.b.dance();
        p.run(0.5);
        assert!(dancing(&p.b), "{} does {:?}", shape.name, p.b.act);
        p.run(12.0);
        // Half of them lose the music in the middle.
        if i % 2 == 0 {
            p.playing = None;
        }
        let secs = p.spent(90.0, dancing);
        assert!(secs < 85.0, "{} never stops", shape.name);
    }
}

#[test]
fn dancing_stays_a_treat() {
    for seed in 0..3 {
        let mut p = Pet::new(seed);
        p.play(118.0);
        let secs = p.spent(1800.0, dancing);
        assert!(secs > 8.0 && secs < 240.0, "danced {secs:.0} s in half an hour of music");
    }
}

#[test]
fn it_knows_when_not_to_dance() {
    for case in 0..4 {
        let mut p = Pet::new(3);
        p.rest();
        p.play(118.0);
        match case {
            0 => p.s.mic = true,
            1 => p.b.calm = true,
            2 => p.b.focus(1500.0, &p.s.clone()),
            _ => p.s.idle = 900.0,
        }
        p.b.dance();
        assert_eq!(p.spent(60.0, dancing), 0.0, "case {case}");
    }
    let mut p = Pet::new(3);
    p.b.calm = true;
    assert!(!p.b.listening());
}

#[test]
fn a_call_ends_the_dance() {
    let mut p = Pet::new(4);
    p.rest();
    p.play(120.0);
    p.b.dance();
    p.run(5.0);
    assert!(dancing(&p.b));
    p.s.mic = true;
    p.run(0.1);
    assert!(!dancing(&p.b));
}

#[test]
fn feet_follow_the_keys_and_stop_with_them() {
    let mut most = 0.0f32;
    for seed in 0..5 {
        let mut p = Pet::new(seed);
        p.rest();
        p.run(3.0);
        let lift = |p: &Pet| {
            let feet = p.b.shot().feet;
            (feet[0].y - feet[1].y).abs()
        };
        for i in 0..60 * 60 {
            if i % 12 == 0 {
                p.s.typed = true;
            }
            p.rest();
            p.step();
            most = most.max(lift(&p));
        }
        for _ in 0..60 {
            p.rest();
            p.step();
        }
        assert!(lift(&p) < 0.3, "still tapping, {}", lift(&p));
    }
    assert!(most > 2.0, "nobody taps, {most}");
}

#[test]
fn focus_is_quiet_from_start_to_end() {
    let mut p = Pet::new(8);
    p.play(120.0);
    p.b.focus(1500.0, &p.s.clone());
    p.run(4.0);
    assert_eq!(p.b.act, Act::Focus);
    let at = p.b.position();
    let (mut rings, mut cheers) = (0, 0);
    for _ in 0..(1490.0 / DT) as usize {
        p.step();
        assert_eq!(p.b.act, Act::Focus);
        assert!((p.b.position().x - at.x).abs() < 30.0);
        rings += p.b.rings(&p.s) as u32;
    }
    assert_eq!(rings, 0);
    let mut was = false;
    for _ in 0..(40.0 / DT) as usize {
        p.step();
        rings += p.b.rings(&p.s) as u32;
        let now = p.b.act == Act::Cheer;
        cheers += (now && !was) as u32;
        was = now;
    }
    assert_eq!((rings, cheers, p.b.focusing()), (1, 1, false));
}

#[test]
fn stopping_early_is_free() {
    let mut p = Pet::new(8);
    p.b.focus(1500.0, &p.s.clone());
    p.run(20.0);
    let joy = p.b.mind.joy;
    p.b.stop_focus();
    assert!(p.b.focus_left(p.s.unix).is_none() && p.b.mind.joy == joy);
    let cheers = p.spent(10.0, |b| matches!(b.act, Act::Focus | Act::Cheer));
    assert_eq!((cheers, p.b.rings(&p.s)), (0.0, false));
}

#[test]
fn focus_survives_a_restart_and_a_night() {
    let mut p = Pet::new(8);
    p.b.focus(1500.0, &p.s.clone());
    p.run(60.0);
    let text = p.b.mind.save();
    // Started again two minutes later, on a computer that was started again too.
    p.s.unix += 120.0;
    p.s.up = 30.0;
    p.b = Blot::wake(Mind::load(&text).unwrap(), &p.s);
    p.run(6.0);
    assert_eq!(p.b.act, Act::Focus);
    let left = p.b.focus_left(p.s.unix).unwrap();
    assert!((left - 1314.0).abs() < 1.0, "{left}");
    // The lid was closed and only opened in the morning.
    p.s.unix += 30_000.0;
    p.s.up += 30_000.0;
    assert!(!p.b.rings(&p.s));
    let cheers = p.spent(20.0, |b| b.act == Act::Cheer);
    assert!(cheers == 0.0 && !p.b.focusing() && !p.b.rings(&p.s));
}

#[test]
fn the_end_is_told_even_when_nobody_sees_it() {
    let mut p = Pet::new(8);
    p.b.focus(600.0, &p.s.clone());
    p.run(5.0);
    // Full screen, so it is hidden and does not live on.
    let mut rings = 0;
    for _ in 0..700 {
        p.s.unix += 1.0;
        p.s.up += 1.0;
        rings += p.b.rings(&p.s) as u32;
    }
    assert_eq!(rings, 1);
    let cheers = p.spent(20.0, |b| b.act == Act::Cheer);
    assert!(cheers > 3.0 && !p.b.rings(&p.s), "{cheers}");
}
