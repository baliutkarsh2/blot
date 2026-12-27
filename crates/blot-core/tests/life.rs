//! A pretend person lives with Blot, faster than real time.

use blot_core::math::Rng;
use blot_core::*;
use std::collections::BTreeMap;

const DAY: f64 = 86_400.0;
const DAYS: f64 = 30.0;

struct Life {
    s: Senses,
    b: Blot,
    rng: Rng,
    next_window: f64,
    next_glance: f64,
    typing_until: f64,
    typing_since: f64,
    glancing_until: f64,
    start: f64,
    /// Seconds spent in each act while the person is there.
    spent: BTreeMap<String, f64>,
    present: f64,
    calm: f64,
    pets_per_hour: f64,
    rude: Vec<String>,
}

fn screens() -> Vec<Screen> {
    vec![Screen { full: Rect::new(0.0, 0.0, 1536.0, 960.0), work: Rect::new(0.0, 0.0, 1536.0, 912.0) }]
}

impl Life {
    fn new(seed: u64, pets_per_hour: f64) -> Life {
        let start = 1.0e9 - (1.0e9 % DAY) + 9.0 * 3600.0;
        let s = Senses { unix: start, hour: 9.0, cursor: v(700.0, 400.0), screens: screens(), ..Default::default() };
        let mut b = Blot::hatch(seed, &s);
        b.ghost = true;
        Life {
            s,
            b,
            rng: Rng::new(seed),
            next_window: start,
            next_glance: start + 60.0,
            typing_until: start,
            typing_since: start,
            glancing_until: start,
            start,
            spent: BTreeMap::new(),
            present: 0.0,
            calm: 0.0,
            pets_per_hour,
            rude: Vec::new(),
        }
    }

    fn at_work(&self) -> bool {
        let h = self.s.hour;
        (9.0..12.0).contains(&h) || (13.0..18.0).contains(&h) || (20.0..22.5).contains(&h)
    }

    fn step(&mut self, dt: f32) {
        let s = &mut self.s;
        s.unix += dt as f64;
        s.hour = ((s.unix % DAY) / 3600.0) as f32;
        let now = s.unix;
        let here = self.at_work();
        let s = &mut self.s;
        s.typed = false;
        if here {
            s.idle = if now < self.typing_until { 0.0 } else { s.idle + dt };
            if now > self.next_window {
                self.next_window = now + self.rng.range(90.0, 1500.0) as f64;
                self.typing_since = now;
                self.typing_until = now + self.rng.range(20.0, 400.0) as f64;
                s.idle = 0.0;
                if s.windows.len() > 4 || (s.windows.len() > 1 && self.rng.chance(0.4)) {
                    let i = (self.rng.f() * s.windows.len() as f32) as usize % s.windows.len();
                    s.windows.remove(i);
                } else {
                    let (x, y) = (self.rng.range(0.0, 900.0), self.rng.range(0.0, 500.0));
                    let app = ["code", "browser", "terminal", "notes"][(self.rng.f() * 4.0) as usize % 4];
                    let id = now.to_bits();
                    let rect = Rect::new(x, y, x + self.rng.range(400.0, 900.0), y + self.rng.range(250.0, 420.0));
                    s.windows.insert(0, Win { id, rect, app: app.into(), terminal: app == "terminal" });
                }
                s.focus = s.windows.first().map(|w| w.id);
                s.cursor = v(self.rng.range(0.0, 1536.0), self.rng.range(0.0, 900.0));
                s.mic = self.rng.chance(0.12);
            }
            s.typed = now < self.typing_until && self.rng.chance(dt * 4.0);
            if s.idle > 25.0 && self.rng.chance(dt * 0.05) {
                s.cursor = v(self.rng.range(0.0, 1536.0), self.rng.range(0.0, 900.0));
                s.idle = 0.0;
            }
            if now > self.next_glance {
                self.next_glance = now + 3600.0 / self.pets_per_hour.max(1e-9) * self.rng.range(0.4, 1.6) as f64;
                self.glancing_until = now + 1.4;
            }
            if now < self.glancing_until && self.pets_per_hour > 0.0 {
                let w = (now * 14.0).sin() as f32;
                s.cursor = self.b.position() + v(w * 18.0, -8.0);
                s.idle = 0.0;
            }
        } else {
            // Gone to lunch or to bed, so the typing stops too.
            self.typing_until = self.typing_until.min(now);
            s.idle += dt;
            s.mic = false;
        }
        let (was_prank, typing, mic) = (self.b.act.is_prank(), now < self.typing_until, self.s.mic);
        self.b.tick(dt, &self.s);
        self.b.events();
        let rude = self.b.act.is_prank();
        if rude && !was_prank && (typing || mic) {
            let into = now - self.typing_since;
            self.rude.push(format!("{:?} began {into:.2} s into typing {typing} mic {mic}", self.b.act));
        }
        if rude && (self.s.typed || mic) {
            self.rude.push(format!("{:?} went on, typed {} mic {mic}", self.b.act, self.s.typed));
        }
        if here && now - self.start > 60.0 {
            let name = format!("{:?}", self.b.act);
            let name = name.split([' ', '{', '(']).next().unwrap().to_string();
            *self.spent.entry(name).or_default() += dt as f64;
            self.present += dt as f64;
            if self.b.act.is_calm() {
                self.calm += dt as f64;
            }
        }
        let p = self.b.position();
        assert!(p.x > -200.0 && p.x < 1736.0 && p.y > -400.0 && p.y < 1100.0, "lost at {p:?} doing {:?}", self.b.act);
    }

    fn live(&mut self, days: f64) {
        let end = self.s.unix + days * DAY;
        while self.s.unix < end {
            // Nights go by in bigger steps.
            self.step(if self.at_work() { 0.05 } else { 0.1 });
        }
    }

    fn report(&self, name: &str) {
        println!("\n{name}: here {:.0} h, calm {:.1}%", self.present / 3600.0, 100.0 * self.calm / self.present);
        println!("  pranks {} ({:.2} an hour), tricks {}", self.b.pranks, self.pranks_per_hour(), self.b.tricks_done);
        println!("  joy {:.2} knows {:?}", self.b.mind.joy, TRICKS.iter().filter(|t| self.b.mind.knows(**t)).collect::<Vec<_>>());
        let mut all: Vec<_> = self.spent.iter().collect();
        all.sort_by(|a, b| b.1.total_cmp(a.1));
        let line: Vec<String> = all.iter().map(|(k, t)| format!("{k} {:.1}%", 100.0 * **t / self.present)).collect();
        println!("  {}", line.join(", "));
    }

    fn pranks_per_hour(&self) -> f64 {
        self.b.pranks as f64 / (self.present / 3600.0)
    }
}

/// Several people live a month each, side by side.
fn months(name: &str, seeds: &[u64], pets_per_hour: f64) -> Vec<Life> {
    let lives: Vec<Life> = std::thread::scope(|t| {
        let all: Vec<_> = seeds
            .iter()
            .map(|seed| {
                t.spawn(move || {
                    let mut l = Life::new(*seed, pets_per_hour);
                    l.live(DAYS);
                    l
                })
            })
            .collect();
        all.into_iter().map(|l| l.join().unwrap()).collect()
    });
    for (seed, l) in seeds.iter().zip(&lives) {
        l.report(&format!("{name}, seed {seed}"));
        println!("  rude {} {:?}", l.rude.len(), &l.rude[..l.rude.len().min(3)]);
    }
    for (seed, l) in seeds.iter().zip(&lives) {
        assert!(l.rude.is_empty(), "seed {seed}: {:?}", &l.rude[..l.rude.len().min(5)]);
        assert!(l.calm / l.present > 0.9, "seed {seed} is too busy");
    }
    lives
}

fn check_kind(seeds: &[u64]) {
    for l in months("kind", seeds, 1.5) {
        assert!(l.b.mind.joy > 0.5);
        assert!(l.pranks_per_hour() < 0.6);
    }
}

fn check_ignored(seeds: &[u64]) {
    for l in months("ignored", seeds, 0.0) {
        let p = l.pranks_per_hour();
        assert!(p > 0.3 && p < 4.0, "{p} pranks an hour");
    }
}

#[test]
fn a_month_with_someone_kind() {
    check_kind(&[3, 11]);
}

#[test]
fn a_month_of_being_ignored() {
    check_ignored(&[4, 12]);
}

/// A queued prank must not outlive the moment the person opens something new.
#[test]
fn a_new_window_calls_off_a_prank() {
    let mut l = Life::new(4, 0.0);
    (l.next_window, l.next_glance) = (f64::MAX, f64::MAX);
    let win = |id, x: f32| Win { id, rect: Rect::new(x, 300.0, x + 600.0, 760.0), app: "notes".into(), terminal: false };
    l.s.windows = vec![win(1, 200.0)];
    l.s.focus = Some(1);
    for _ in 0..400 {
        l.step(0.05);
    }
    for wait in 0..60 {
        let s = l.s.clone();
        l.b.prank(Prank::Sit, &s);
        for _ in 0..wait {
            l.step(0.05);
        }
        let id = 100 + wait;
        l.s.windows.insert(0, win(id, 700.0));
        l.s.focus = Some(id);
        for _ in 0..100 {
            l.step(0.05);
            assert!(!l.b.act.is_prank(), "{:?} after a new window, {wait} steps into a prank", l.b.act);
        }
        l.s.windows.remove(0);
        l.s.focus = Some(1);
        for _ in 0..200 {
            l.step(0.05);
        }
    }
}

/// Slow. Run with `cargo test --release -p blot-core --test life -- --ignored`.
#[test]
#[ignore]
fn many_months() {
    // Neighbouring seeds can live the same life, so these are two apart.
    check_kind(&[20, 22, 24, 26, 28, 30]);
    check_ignored(&[30, 32, 34, 36, 38, 40, 42, 44, 46, 48, 50, 52]);
}
