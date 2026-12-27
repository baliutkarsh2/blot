//! Blot and its ball, and everything that matters more than the ball.

use blot_core::ball::{Ground, Keeper, SIZE};
use blot_core::math::Rng;
use blot_core::*;

const DT: f32 = 1.0 / 30.0;

struct Room {
    s: Senses,
    b: Blot,
}

impl Room {
    fn new(seed: u64, windows: Vec<Win>) -> Room {
        let s = Senses {
            unix: 1.0e9,
            hour: 14.0,
            cursor: v(700.0, 300.0),
            idle: 1.0,
            windows,
            screens: vec![Screen { full: Rect::new(0.0, 0.0, 1536.0, 960.0), work: Rect::new(0.0, 0.0, 1536.0, 912.0) }],
            ..Default::default()
        };
        let mut mind = Mind::new(seed, s.unix);
        // It is awake at this hour every day.
        mind.hours = [1.0; 24];
        let mut b = Blot::wake(mind, &s);
        b.ghost = true;
        let mut r = Room { s, b };
        r.run(3.0);
        r
    }
    fn step(&mut self) {
        self.s.unix += DT as f64;
        self.b.tick(DT, &self.s);
        self.b.events();
    }
    fn run(&mut self, secs: f32) {
        for _ in 0..(secs / DT) as usize {
            self.step();
        }
    }
    /// Runs until something is true and says how long that took.
    fn until(&mut self, most: f32, what: &str, f: impl Fn(&Blot) -> bool) -> f32 {
        let mut t = 0.0;
        while !f(&self.b) {
            self.step();
            t += DT;
            assert!(t < most, "never {what}, doing {:?} with the ball at {:?}", self.b.act, self.b.ball().map(|b| b.pos));
        }
        t
    }
    fn ball(&self) -> &ball::Ball {
        self.b.ball().unwrap()
    }
}

fn plays(b: &Blot) -> bool {
    matches!(b.act, Act::Play(_))
}

fn win(id: WinId, x0: f32, y0: f32, x1: f32, y1: f32) -> Win {
    Win { id, rect: Rect::new(x0, y0, x1, y1), app: "notes".into(), terminal: false }
}

#[test]
fn it_plays_for_a_while_and_not_forever() {
    for seed in 0..12 {
        let mut r = Room::new(seed, vec![]);
        r.b.take_out_ball(&r.s);
        r.until(3.0, "played", plays);
        let (mut with, mut t, mut last) = (0.0, 0.0, 0.0);
        while r.b.ball_out() {
            r.s.cursor.x += if t as i32 % 2 == 0 { 1.0 } else { -1.0 };
            r.step();
            t += DT;
            if plays(&r.b) {
                with += DT;
                last = t;
            }
            assert!(t < 520.0, "the ball stays out for ever");
        }
        assert!(with > 15.0, "seed {seed} played only {with} s");
        assert!(with < t * 0.6, "seed {seed} played {with} s of {t}");
        assert!(last < t + 1.0);
        r.run(2.0);
        assert!(r.b.ball().is_none() && !plays(&r.b));
    }
}

#[test]
fn somebody_who_never_stops_throwing_tires_it_out() {
    for seed in 0..6 {
        let mut r = Room::new(seed, vec![]);
        let mut rng = Rng::new(seed);
        r.b.take_out_ball(&r.s);
        let mut t = 0.0;
        while !r.b.asleep() {
            r.run(4.0);
            t += 4.0;
            if r.ball().keeper == Keeper::Nobody && !r.b.asleep() {
                let up = v(rng.range(-700.0, 700.0), -rng.range(100.0, 700.0));
                r.b.throw_ball(up, &r.s);
            }
            assert!(t < 900.0, "never got tired");
        }
        assert!(t > 100.0, "tired after {t} s");
        // Now it wants to sleep, whatever anybody does with the ball.
        r.b.throw_ball(v(300.0, -200.0), &r.s);
        r.run(30.0);
        assert!(!plays(&r.b));
    }
}

#[test]
fn it_never_plays_on_a_call_or_in_calm_mode() {
    for calm in [false, true] {
        for seed in 0..5 {
            let mut r = Room::new(seed, vec![win(1, 300.0, 500.0, 900.0, 800.0)]);
            r.b.take_out_ball(&r.s);
            r.until(4.0, "played", plays);
            (r.s.mic, r.b.calm) = (!calm, calm);
            r.step();
            for i in 0..2400 {
                if i % 300 == 0 {
                    r.b.throw_ball(v(400.0, -500.0), &r.s);
                }
                r.step();
                assert!(!plays(&r.b), "plays, calm {calm}");
                assert!(r.ball().keeper == Keeper::Nobody);
            }
            (r.s.mic, r.b.calm) = (false, false);
            r.b.throw_ball(v(100.0, -300.0), &r.s);
            r.until(60.0, "played again", plays);
        }
    }
}

#[test]
fn meals_come_before_the_ball() {
    for seed in 0..8 {
        let mut r = Room::new(seed, vec![]);
        r.b.mind.play = [0.0, 0.0, 1.0e4, 0.0];
        r.b.take_out_ball(&r.s);
        r.until(30.0, "carried it", |b| b.ball().is_some_and(|k| k.keeper == Keeper::Pet));
        let at = r.b.position();
        r.b.food_near(Some((at + v(60.0, -20.0), Food::Pdf)));
        r.run(0.5);
        assert!(r.b.act == Act::Smell && r.ball().keeper == Keeper::Nobody, "{:?}", r.b.act);
        r.b.eat(Food::Pdf, 3_000_000, at);
        let mut t = 0.0;
        while matches!(r.b.act, Act::Eat { .. }) {
            r.b.throw_ball(v(-300.0, -400.0), &r.s);
            r.step();
            t += DT;
        }
        assert!(t > 0.9, "the ball cut the meal short after {t} s");
        assert_eq!(r.b.mind.meals, 1);
        r.until(60.0, "played after the meal", plays);
    }
}

#[test]
fn it_falls_asleep_next_to_it() {
    let mut beside = 0;
    for seed in 0..8 {
        let mut r = Room::new(seed, vec![]);
        r.b.take_out_ball(&r.s);
        r.until(5.0, "played", plays);
        r.run(8.0);
        r.b.mind.energy = 0.05;
        r.until(90.0, "slept", Blot::asleep);
        r.run(4.0);
        assert!(r.b.asleep());
        let gap = (r.ball().pos.x - r.b.position().x).abs();
        assert!(gap > 24.0, "lies on the ball, {gap}");
        if gap > 60.0 {
            println!("seed {seed} sleeps {gap} away, on {:?}, ball on {:?}", r.b.on, r.ball().on);
        }
        beside += (gap < 60.0) as i32;
    }
    assert!(beside >= 6, "only {beside} of 8 beside it");
}

#[test]
fn it_brings_the_ball_to_the_pointer() {
    for seed in 0..6 {
        let mut r = Room::new(seed, vec![]);
        r.b.mind.play = [0.0, 0.0, 1.0e4, 0.0];
        r.s.cursor = v(1200.0, 860.0);
        r.b.take_out_ball(&r.s);
        r.until(40.0, "brought it", |b| b.act == Act::Play(Play::Offer));
        r.run(1.0);
        let gap = (r.ball().pos.x - 1200.0).abs();
        assert!(gap < 110.0, "let go {gap} away");
        let before = r.b.mind.play[Game::Fetch as usize];
        let at = r.ball().shown();
        assert!(r.b.grab_ball(at));
        assert!(r.b.mind.play[Game::Fetch as usize] <= 6.0 && before > 6.0);
        assert!(r.b.ball_held());
        r.b.drop_ball(&r.s);
        assert!(!r.b.ball_held());
    }
}

#[test]
fn what_it_likes_grows_from_its_nature() {
    let mut m = Mind::new(4, 0.0);
    let born = m.games();
    for _ in 0..12 {
        m.enjoyed(Game::Juggle);
    }
    let now = m.games();
    assert!(now[3] > born[3] + 3.0 && now[0] == born[0]);
    assert_eq!(Mind::load(&m.save()).unwrap().games().map(|x| (x * 100.0) as i32), now.map(|x| (x * 100.0) as i32));
    // An old save knows nothing about games and stays as it was.
    assert!(!Mind::new(4, 0.0).save().contains("play"));
}

#[test]
fn the_ball_can_be_put_away_from_anywhere() {
    let mut r = Room::new(2, vec![]);
    for i in 0..40 {
        r.b.take_out_ball(&r.s);
        assert!(r.b.ball_out());
        r.run(i as f32 * 0.4);
        r.b.put_away_ball();
        assert!(!r.b.ball_out());
        r.run(1.0);
        assert!(r.b.ball().is_none() && !plays(&r.b), "{:?}", r.b.act);
    }
}

#[test]
fn it_goes_after_a_ball_on_another_window() {
    let mut got = 0;
    for seed in 0..8 {
        let mut r = Room::new(seed, vec![win(1, 200.0, 560.0, 700.0, 860.0), win(2, 800.0, 420.0, 1400.0, 860.0)]);
        r.b.take_out_ball(&r.s);
        r.run(1.0);
        r.b.put_away_ball();
        r.run(1.0);
        r.b.drop_in(v(450.0, 500.0));
        r.run(2.0);
        r.b.take_out_ball(&r.s);
        // Straight onto the other window.
        let up = r.ball().pos;
        r.b.throw_ball(v((1100.0 - up.x) * 1.0, -1150.0), &r.s);
        let mut t = 0.0;
        while t < 25.0 && r.b.on != On::Edge(2) {
            r.step();
            t += DT;
        }
        got += (r.b.on == On::Edge(2) || r.ball().on != Some(Ground::Edge(2))) as i32;
    }
    assert!(got >= 7, "{got} of 8");
}

#[test]
fn nothing_can_upset_it() {
    // Windows come, go and jump about while every shape plays.
    let mut rng = Rng::new(77);
    for (i, shape) in shapes::all().iter().enumerate() {
        let mut r = Room::new(i as u64, vec![]);
        r.b.ghost = i % 8 != 0;
        r.b.wear(shape);
        r.b.take_out_ball(&r.s);
        for k in 0..1500 {
            if rng.chance(0.03) {
                let (x, y) = (rng.range(-100.0, 1200.0), rng.range(0.0, 700.0));
                let w = win(k, x, y, x + rng.range(60.0, 900.0), y + rng.range(40.0, 600.0));
                r.s.windows.insert(0, w);
            }
            if rng.chance(0.02) && !r.s.windows.is_empty() {
                let j = rng.next() as usize % r.s.windows.len();
                r.s.windows.remove(j);
            }
            if let Some(w) = r.s.windows.first_mut().filter(|_| k / 60 % 3 == 0) {
                let d = v(rng.range(-30.0, 30.0), rng.range(-20.0, 20.0));
                w.rect = Rect::new(w.rect.x0 + d.x, w.rect.y0 + d.y, w.rect.x1 + d.x, w.rect.y1 + d.y);
            }
            if rng.chance(0.02) {
                r.b.throw_ball(v(rng.range(-3000.0, 3000.0), rng.range(-3000.0, 3000.0)), &r.s);
            }
            if rng.chance(0.01) && r.b.ball_out() {
                let at = r.ball().shown();
                r.s.cursor = at;
                r.b.grab_ball(at);
            }
            if r.b.ball_held() {
                r.s.cursor += v(rng.range(-60.0, 60.0), rng.range(-60.0, 60.0));
                r.s.cursor = v(r.s.cursor.x.clamp(0.0, 1535.0), r.s.cursor.y.clamp(0.0, 959.0));
                if rng.chance(0.1) {
                    r.b.drop_ball(&r.s);
                }
            }
            r.step();
            if let Some(b) = r.b.ball() {
                let p = b.shown();
                assert!(p.x > -30.0 && p.x < 1566.0 && p.y > -80.0 && p.y < 990.0, "{} lost it at {p:?}", shape.name);
                assert!(b.keeper != Keeper::Pet || plays(&r.b), "{:?} with the ball", r.b.act);
                let look = b.look();
                assert!(look.pos.dist(p) < SIZE * 2.0);
            }
        }
    }
}
