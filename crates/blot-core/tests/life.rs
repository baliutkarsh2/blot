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
            s.idle += dt;
            s.mic = false;
        }
        let (was_prank, typing, mic) = (self.b.act.is_prank(), now < self.typing_until, self.s.mic);
        self.b.tick(dt, &self.s);
        self.b.events();
        if self.b.act.is_prank() && !was_prank && (typing || mic) {
            self.rude.push(format!("{:?} while typing {typing} mic {mic}", self.b.act));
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

#[test]
fn a_month_with_someone_kind() {
    let mut l = Life::new(3, 1.5);
    l.live(DAYS);
    l.report("kind");
    assert!(l.rude.is_empty(), "{:?}", &l.rude[..l.rude.len().min(5)]);
    assert!(l.calm / l.present > 0.9);
    assert!(l.b.mind.joy > 0.5);
    assert!(l.pranks_per_hour() < 0.6);
}

#[test]
fn a_month_of_being_ignored() {
    let mut l = Life::new(4, 0.0);
    l.live(DAYS);
    l.report("ignored");
    assert!(l.rude.is_empty(), "{:?}", &l.rude[..l.rude.len().min(5)]);
    assert!(l.calm / l.present > 0.9);
    let p = l.pranks_per_hour();
    assert!(p > 0.3 && p < 4.0, "{p} pranks an hour");
}
