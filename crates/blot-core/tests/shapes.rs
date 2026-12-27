//! Every shape goes through everything that can happen to it.

use blot_core::*;

const DT: f32 = 1.0 / 60.0;

fn desk() -> Senses {
    Senses {
        unix: 1.0e9,
        hour: 14.0,
        cursor: v(800.0, 250.0),
        focus: Some(1),
        windows: vec![Win { id: 1, rect: Rect::new(200.0, 400.0, 900.0, 800.0), app: "notes".into(), terminal: false }],
        screens: vec![Screen { full: Rect::new(0.0, 0.0, 1200.0, 960.0), work: Rect::new(0.0, 0.0, 1200.0, 912.0) }],
        ..Default::default()
    }
}

struct Pet {
    s: Senses,
    b: Blot,
    what: String,
}

impl Pet {
    fn new(shape: &'static Shape) -> Pet {
        let s = desk();
        let mut mind = Mind::new(5, s.unix);
        mind.joy = 0.9;
        mind.bed = Some(mind::Bed { app: "notes".into(), along: 0.5, x: 500.0 });
        let mut b = Blot::wake(mind, &s);
        b.wear(shape);
        let mut p = Pet { s, b, what: shape.name.to_string() };
        p.run(3.0);
        p
    }

    fn run(&mut self, secs: f32) {
        for _ in 0..(secs / DT) as usize {
            self.step(DT);
        }
    }

    fn step(&mut self, dt: f32) {
        self.s.unix += dt as f64;
        self.b.tick(dt, &self.s);
        self.b.events();
        self.check();
    }

    fn until(&mut self, secs: f32, done: impl Fn(&Blot) -> bool) {
        let mut t = 0.0;
        while !done(&self.b) {
            self.step(DT);
            t += DT;
            assert!(t < secs, "{}: still doing {:?} after {secs} s", self.what, self.b.act);
        }
    }

    fn check(&self) {
        let shot = self.b.shot();
        let c = shot.frame.c;
        let what = || format!("{} during {:?}", self.what, self.b.act);
        assert!(c.x > -120.0 && c.x < 1320.0 && c.y > -200.0 && c.y < 1000.0, "{} left the screen at {c:?}", what());
        let soft = shot.rim.iter().chain(&shot.curl).chain(&shot.feet).chain([&shot.sway, &shot.tail_root]);
        assert!(soft.clone().all(|p| p.x.is_finite() && p.y.is_finite()), "{} has a broken point", what());
        for p in shot.rim.iter().chain(&shot.curl).chain(&shot.feet) {
            assert!(p.dist(c) < 190.0, "{} is pulled apart, {:.0} away", what(), p.dist(c));
        }
        let numbers = [shot.air, shot.beat, shot.melt, shot.shadow, shot.pose.tall, shot.pose.wide];
        assert!(numbers.iter().all(|x| x.is_finite()), "{} has a broken number", what());
        let room = paint::bounds(&shot);
        assert!(room.w() > 10.0 && room.w() < 900.0 && room.h() > 5.0 && room.h() < 900.0, "{} needs {room:?}", what());
    }

    /// A real pointer cannot leave the screen.
    fn drag(&mut self, by: V2) {
        let c = self.s.cursor + by;
        self.s.cursor = v(c.x.clamp(0.0, 1199.0), c.y.clamp(0.0, 959.0));
        self.step(DT);
    }

    fn grab(&mut self) {
        self.s.cursor = self.b.position();
        self.step(DT);
        self.s.button = true;
        self.b.button_down(self.s.cursor);
        for _ in 0..12 {
            self.drag(v(2.0, -6.0));
        }
        assert_eq!(self.b.act, Act::Held, "{} was not picked up", self.what);
    }

    fn let_go(&mut self) {
        self.s.button = false;
        self.b.button_up();
    }
}

fn everyone(test: impl Fn(&'static Shape) + Sync) {
    let all = shapes::all();
    std::thread::scope(|t| {
        for part in all.chunks(all.len().div_ceil(8)) {
            let test = &test;
            t.spawn(move || part.iter().for_each(test));
        }
    });
}

#[test]
fn every_shape_can_do_every_trick() {
    everyone(|shape| {
        let mut p = Pet::new(shape);
        for t in TRICKS {
            p.b.perform(t);
            p.run(blot::trick_time(t) + 0.6);
        }
    });
}

#[test]
fn every_shape_can_eat_and_give_it_back() {
    everyone(|shape| {
        let mut p = Pet::new(shape);
        for (food, bytes) in [(Food::Pdf, 3_000_000), (Food::Folder, 900_000_000)] {
            p.b.food_near(Some((p.b.position() + v(90.0, -30.0), food)));
            p.run(0.6);
            let at = p.b.position() + v(40.0, -30.0);
            p.b.eat(food, bytes, at);
            p.until(9.0, |b| !matches!(b.act, Act::Eat { .. }));
        }
        assert!(p.b.can_undo(), "{}", p.what);
        let c = p.b.position();
        p.b.button_down(c);
        p.b.button_up();
        assert_eq!(p.b.act, Act::Burp, "{}", p.what);
        p.run(2.0);
        p.b.refuse();
        p.run(1.5);
        p.b.spit();
        p.run(2.0);
    });
}

#[test]
fn every_shape_can_sleep_and_wake() {
    everyone(|shape| {
        let mut p = Pet::new(shape);
        p.s.cursor = v(1150.0, 40.0);
        p.b.nap();
        p.until(6.0, |b| b.asleep());
        p.run(6.0);
        assert!(p.b.asleep(), "{}", p.what);
        // Even flyers lie down to sleep.
        let low = p.b.shot().rim.iter().map(|q| q.y).fold(f32::MIN, f32::max);
        assert!((low - 400.0).abs() < 9.0, "{} sleeps {:.0} above its window", p.what, 400.0 - low);
        let c = p.b.position();
        p.b.button_down(c);
        p.b.button_up();
        p.run(4.0);
        assert!(!p.b.asleep(), "{}", p.what);
    });
}

#[test]
fn every_shape_can_fall_be_thrown_walk_climb_and_peek() {
    everyone(|shape| {
        let mut p = Pet::new(shape);
        p.b.walk_to(780.0);
        p.until(12.0, |b| matches!(b.act, Act::Walk { .. }));
        p.until(12.0, |b| !matches!(b.act, Act::Walk { .. }));
        assert!((p.b.position().x - 780.0).abs() < 24.0, "{} stopped at {:?}", p.what, p.b.position());
        p.b.try_peek();
        p.run(9.5);
        p.s.windows.clear();
        p.until(4.0, |b| b.on == On::Floor);
        p.run(3.0);
        let s = p.s.clone();
        p.b.climb(&s);
        p.run(25.0);
        for throw in [v(30.0, -9.0), v(-34.0, -14.0), v(0.0, -30.0)] {
            p.until(20.0, |b| b.on == On::Floor);
            p.grab();
            for _ in 0..7 {
                p.drag(throw);
            }
            p.let_go();
            p.run(5.0);
        }
        p.s.windows = desk().windows;
        p.step(DT);
        let s = p.s.clone();
        p.b.prank(Prank::Prints, &s);
        p.until(16.0, |b| matches!(b.act, Act::Cross { .. }));
        p.run(12.0);
        // A slow computer takes big steps.
        for _ in 0..200 {
            p.step(0.1);
        }
    });
}

#[test]
fn every_shape_can_turn_into_the_next() {
    let all = shapes::all();
    everyone(|shape| {
        let i = all.iter().position(|s| s == shape).unwrap();
        let next = &all[(i + 1) % all.len()];
        let mut p = Pet::new(shape);
        p.b.turn_into(next);
        assert_eq!(p.b.shape().name, next.name);
        p.run(3.0);
        assert_eq!(p.b.shot().shape.name, next.name);
        assert_ne!(p.b.act, Act::Turn);
    });
}

fn cat_to_tiger() -> (Pet, &'static Shape) {
    (Pet::new(shapes::named("Cat").unwrap()), shapes::named("Tiger").unwrap())
}

fn becomes(p: &mut Pet, shape: &'static Shape, secs: f32) {
    let name = shape.name;
    p.until(secs, |b| b.shot().shape.name == name);
    p.until(3.0, |b| b.act != Act::Turn);
}

#[test]
fn it_can_be_told_to_turn_at_any_moment() {
    let (mut p, tiger) = cat_to_tiger();
    p.what = "asleep".into();
    p.b.nap();
    p.run(5.0);
    p.b.turn_into(tiger);
    becomes(&mut p, tiger, 1.5);

    let (mut p, tiger) = cat_to_tiger();
    p.what = "held".into();
    p.grab();
    p.b.turn_into(tiger);
    p.run(1.0);
    assert_eq!(p.b.act, Act::Held);
    p.let_go();
    becomes(&mut p, tiger, 8.0);

    let (mut p, tiger) = cat_to_tiger();
    p.what = "falling".into();
    p.s.windows.clear();
    p.run(0.6);
    p.b.turn_into(tiger);
    becomes(&mut p, tiger, 8.0);

    let (mut p, tiger) = cat_to_tiger();
    p.what = "behind a window".into();
    p.b.try_peek();
    p.run(2.0);
    p.b.turn_into(tiger);
    becomes(&mut p, tiger, 3.5);

    let (mut p, tiger) = cat_to_tiger();
    p.what = "on a wall".into();
    p.s.windows.clear();
    p.run(5.0);
    let s = p.s.clone();
    p.b.climb(&s);
    p.until(20.0, |b| matches!(b.on, On::Wall(_)));
    p.b.turn_into(tiger);
    becomes(&mut p, tiger, 3.0);
    p.run(8.0);

    // Changing your mind half way ends on the last choice.
    let (mut p, tiger) = cat_to_tiger();
    let bee = shapes::named("Bee").unwrap();
    p.what = "changing its mind".into();
    for wait in [0.2, 0.5, 0.75, 1.2] {
        p.b.turn_into(tiger);
        p.run(wait);
        p.b.turn_into(bee);
        p.run(5.0);
        assert_eq!(p.b.shot().shape.name, "Bee");
    }
    p.b.turn_into(tiger);
    p.b.turn_into(bee);
    p.run(1.0);
    assert_ne!(p.b.act, Act::Turn);
}

#[test]
fn turning_keeps_the_mind_and_the_last_meal() {
    let (mut p, tiger) = cat_to_tiger();
    p.b.mind.lessons = [2.0; TRICKS.len()];
    let at = p.b.position() + v(40.0, -30.0);
    p.b.eat(Food::Sheet, 1000, at);
    p.run(0.5);
    p.b.turn_into(tiger);
    // The gulp is finished first, and the file can still be had back while it melts.
    p.until(6.0, |b| b.act == Act::Turn);
    assert!(p.b.can_undo());
    assert!(p.b.mind.lessons.iter().all(|k| *k > 1.9));
    assert_eq!(p.b.mind.meals, 1);
    p.run(0.3);
    let c = p.b.position();
    p.b.button_down(c);
    p.b.button_up();
    assert_eq!(p.b.act, Act::Burp);
    let mut back = false;
    for _ in 0..80 {
        p.s.unix += DT as f64;
        p.b.tick(DT, &p.s);
        back |= p.b.events().contains(&Event::Restore);
    }
    assert!(back, "the file did not come back");
    becomes(&mut p, tiger, 4.0);
}

#[test]
fn gaits_move_in_their_own_way() {
    let walk = |name: &str| {
        let mut p = Pet::new(shapes::named(name).unwrap());
        p.b.walk_to(860.0);
        p.until(3.0, |b| matches!(b.act, Act::Walk { .. }));
        p.run(0.4);
        let (mut high, mut low, mut roll) = (f32::MAX, f32::MIN, 0.0f32);
        for _ in 0..90 {
            p.step(DT);
            let shot = p.b.shot();
            let foot = shot.rim.iter().map(|q| q.y).fold(f32::MIN, f32::max);
            high = high.min(foot);
            low = low.max(foot);
            roll = roll.max(shot.up.x.abs());
        }
        (400.0 - high, 400.0 - low, roll)
    };
    let (step, waddle, hop, hover) = (walk("Cat"), walk("Penguin"), walk("Bunny"), walk("Bee"));
    assert!(step.0 < 9.0 && step.2 < 0.03, "step {step:?}");
    assert!(waddle.2 > 0.08, "waddle {waddle:?}");
    assert!(hop.0 > 9.0 && hop.1 < 3.0, "hop {hop:?}");
    assert!(hover.1 > 6.0, "hover {hover:?}");
}

impl Pet {
    fn click_belly(&mut self) {
        let c = self.b.position();
        self.b.button_down(c);
        self.b.button_up();
    }

    fn feed(&mut self, food: Food) {
        let at = self.b.position() + v(40.0, -30.0);
        self.b.eat(food, 1000, at);
        self.until(6.0, |b| !matches!(b.act, Act::Eat { .. }));
    }

    /// Lets time pass and counts how many files it asks for.
    fn asks(&mut self, secs: f32) -> usize {
        let mut n = 0;
        for _ in 0..(secs / DT) as usize {
            self.s.unix += DT as f64;
            self.b.tick(DT, &self.s);
            n += self.b.events().iter().filter(|e| **e == Event::Restore).count();
        }
        n
    }
}

#[test]
fn a_belly_click_asks_for_one_file() {
    let (mut p, _) = cat_to_tiger();
    p.feed(Food::Pdf);
    p.feed(Food::Sheet);
    p.click_belly();
    assert_eq!(p.b.act, Act::Burp);
    assert_eq!(p.asks(3.0), 1);
    p.click_belly();
    assert_eq!(p.asks(3.0), 0, "the second click came too late to undo anything");
}

#[test]
fn it_shows_no_tricks_while_a_file_can_come_back() {
    for seed in 0..12 {
        let mut p = Pet::new(shapes::named("Cat").unwrap());
        p.run(seed as f32 * 0.7);
        p.feed(Food::Pdf);
        let near = p.b.position() + v(60.0, 0.0);
        while p.b.can_undo() {
            p.s.cursor = near + v((p.s.unix * 2.0).sin() as f32 * 30.0, 0.0);
            p.step(DT);
            assert!(!matches!(p.b.act, Act::Do { .. } | Act::Walk { .. } | Act::Dance), "{:?}", p.b.act);
        }
    }
}

#[test]
fn a_file_can_be_had_back_from_the_moment_it_is_dropped() {
    everyone(|shape| {
        for wait in [0.0, 0.3, 1.2, 2.0] {
            let mut p = Pet::new(shape);
            let at = p.b.position() + v(40.0, -30.0);
            p.b.eat(Food::Pdf, 3_000_000, at);
            p.run(wait);
            p.click_belly();
            assert_eq!(p.b.act, Act::Burp, "{} after {wait} s", p.what);
            assert_eq!(p.asks(1.0), 1, "{} after {wait} s", p.what);
            assert!(!p.b.can_undo());
        }
    });
}

#[test]
fn nothing_that_interrupts_a_meal_costs_the_ten_seconds() {
    let (_, tiger) = cat_to_tiger();
    let interruptions: [(&str, fn(&mut Pet, &'static Shape)); 7] = [
        ("nothing", |_, _| {}),
        ("a refused drop", |p, _| p.b.refuse()),
        ("a drop that asks twice", |p, _| p.b.hesitate()),
        ("a trick", |p, _| p.b.perform(Trick::Bow)),
        ("being carried", |p, _| {
            p.grab();
            p.s.button = false;
            p.b.button_up();
        }),
        ("a new shape", |p, tiger| p.b.turn_into(tiger)),
        ("a vanished window", |p, _| p.s.windows.clear()),
    ];
    // Drawn in, chewed and swallowed.
    let gulp = 0.95 + (0.7 + 4f32.log10() * 0.7) + 0.24;
    for (what, interrupt) in interruptions {
        for when in [0.2, 1.3] {
            let (mut p, _) = cat_to_tiger();
            p.run(3.0);
            let at = p.b.position() + v(40.0, -30.0);
            p.b.eat(Food::Pdf, 3_000_000, at);
            let start = p.s.unix;
            p.run(when);
            interrupt(&mut p, tiger);
            let mut last = 0.0;
            while p.b.can_undo() {
                p.step(DT);
                last = (p.s.unix - start) as f32;
                assert!(last < 30.0, "{what}: it never ends");
            }
            let end = gulp + blot::UNDO_SECONDS;
            assert!((last - end).abs() < 0.1, "{what} at {when} s: ended after {last:.2} s and not {end:.2} s");
        }
    }
}

#[test]
fn whoever_moves_the_files_can_hold_the_undo_open() {
    let (mut p, _) = cat_to_tiger();
    p.b.allow_undo(5.0);
    p.run(4.0);
    assert!(p.b.can_undo() && (p.b.undo_left() - 1.0).abs() < 0.1);
    p.click_belly();
    assert_eq!(p.asks(2.0), 1);
    p.b.allow_undo(5.0);
    p.b.allow_undo(0.0);
    p.click_belly();
    assert_eq!(p.asks(2.0), 0);
}

#[test]
fn a_meal_from_the_menu_is_only_acted_out() {
    let (mut p, _) = cat_to_tiger();
    p.feed(Food::Pdf);
    p.feed(Food::Sheet);
    p.b.burp(Food::Pdf);
    assert_eq!(p.b.act, Act::Burp);
    assert_eq!(p.asks(3.0), 0);
    p.click_belly();
    assert_eq!(p.asks(3.0), 0);
}

#[test]
fn an_interrupted_burp_never_costs_or_adds_a_file() {
    // The menu, cut short by a fall, then a new meal and a belly click.
    let (mut p, _) = cat_to_tiger();
    p.feed(Food::Pdf);
    p.b.burp(Food::Pdf);
    assert_eq!(p.asks(0.1), 0);
    p.s.windows.clear();
    assert_eq!(p.asks(0.1), 0);
    assert_ne!(p.b.act, Act::Burp);
    p.run(4.0);
    p.feed(Food::Sheet);
    p.click_belly();
    assert_eq!(p.asks(3.0), 1);

    // A belly click, cut short in the same way.
    let (mut p, _) = cat_to_tiger();
    p.feed(Food::Pdf);
    p.click_belly();
    p.s.windows.clear();
    assert_eq!(p.asks(4.0), 1);
}

#[test]
fn clicks_reach_ears_tails_and_wings() {
    everyone(|shape| {
        let mut p = Pet::new(shape);
        p.run(1.0);
        let shot = p.b.shot();
        assert!(p.b.touches(shot.frame.c), "{}", p.what);
        for (i, l) in limb::limbs(&shot).iter().enumerate() {
            for n in 0..l.n {
                assert!(p.b.touches(l.p[n]), "{} part {i} does not feel a click", p.what);
            }
        }
        for a in 0..16 {
            let far = shot.frame.c + v((a as f32 * 0.4).sin(), (a as f32 * 0.4).cos()) * 130.0;
            assert!(!p.b.touches(far), "{} feels a click far away", p.what);
        }
    });
}

#[test]
fn a_peek_is_not_cut_short() {
    for name in ["Blot", "Cat"] {
        let mut p = Pet::new(shapes::named(name).unwrap());
        // Nobody is near enough to scare it.
        p.s.cursor = v(80.0, 100.0);
        p.until(20.0, |b| matches!(b.on, On::Edge(_)) && b.act.is_calm());
        assert!(p.b.try_peek());
        p.until(1.0, |b| b.behind().is_some());
        let mut hidden = 0.0;
        while p.b.behind().is_some() {
            p.step(DT);
            hidden += DT;
            assert!(hidden < 10.0, "{name} never came back");
        }
        assert!(hidden > 6.0, "{name} hid for only {hidden:.1} s");
    }
}
