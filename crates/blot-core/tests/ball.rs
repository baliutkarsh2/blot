//! The ball obeys the same few laws wherever windows happen to be.

use blot_core::ball::{Ball, Ground, SIZE};
use blot_core::math::Rng;
use blot_core::*;

const FLOOR: f32 = 912.0;

fn win(id: WinId, x0: f32, y0: f32, x1: f32, y1: f32) -> Win {
    Win { id, rect: Rect::new(x0, y0, x1, y1), app: "notes".into(), terminal: false }
}

fn desk(windows: Vec<Win>) -> Senses {
    Senses {
        windows,
        screens: vec![Screen { full: Rect::new(0.0, 0.0, 1536.0, 960.0), work: Rect::new(0.0, 0.0, 1536.0, FLOOR) }],
        ..Default::default()
    }
}

fn inside(b: &Ball, s: &Senses) -> bool {
    s.windows.iter().any(|w| w.rect.grow(-1.0).contains(b.pos))
}

fn settle(b: &mut Ball, s: &Senses, dt: f32) -> f32 {
    let mut t = 0.0;
    while !b.asleep {
        b.tick(dt, s, None);
        t += dt;
        assert!(t < 40.0, "never came to rest, at {:?} going {:?}", b.pos, b.vel);
    }
    t
}

#[test]
fn energy_never_grows_and_it_always_comes_to_rest() {
    let mut rng = Rng::new(3);
    for _ in 0..300 {
        let s = desk(vec![win(1, 300.0, 380.0, 760.0, 700.0), win(2, 900.0, 560.0, 1300.0, 860.0)]);
        let mut b = Ball::new(v(rng.range(20.0, 1500.0), rng.range(20.0, 340.0)), rng.next());
        b.strike(v(rng.range(-2600.0, 2600.0), rng.range(-2600.0, 2600.0)), &s);
        let mut most = b.energy(FLOOR);
        let mut was_inside = false;
        let mut t = 0.0;
        while !b.asleep {
            let was = b.pos;
            b.tick(1.0 / 60.0, &s, None);
            let e = b.energy(FLOOR);
            assert!(e <= most + most.abs() * 1e-3 + 60.0, "energy went from {most} to {e} at {:?} {:?}", b.pos, b.vel);
            most = most.min(e);
            // A page is open from below, and never from above or from the side.
            if inside(&b, &s) && !was_inside {
                let r = s.windows.iter().find(|w| w.rect.contains(b.pos)).unwrap().rect;
                assert!(was.y > r.y1 - 2.0, "went in at {:?} from {was:?}", b.pos);
            }
            was_inside = inside(&b, &s);
            assert!(b.pos.y < FLOOR - SIZE + 1.0 && b.pos.x > SIZE - 1.0 && b.pos.x < 1537.0 - SIZE);
            t += 1.0 / 60.0;
            assert!(t < 40.0, "never came to rest, at {:?}", b.pos);
        }
        // It lies on something, and stays exactly there.
        assert!(b.on.is_some(), "rests on nothing at {:?}", b.pos);
        assert!(!inside(&b, &s), "ended up inside a window at {:?}", b.pos);
        let at = b.pos;
        for _ in 0..200 {
            b.tick(1.0 / 60.0, &s, None);
        }
        assert_eq!(at, b.pos);
        assert!(!b.busy());
    }
}

#[test]
fn nothing_is_too_thin_to_stop_it() {
    // Windows that are hardly more than a line, hit at full speed at any angle.
    let mut rng = Rng::new(8);
    for i in 0..400 {
        let s = desk(vec![win(1, 200.0, 500.0, 1300.0, 502.0)]);
        let mut b = Ball::new(v(rng.range(500.0, 1000.0), rng.range(100.0, 470.0)), i);
        b.strike(v(rng.range(-600.0, 600.0), 9000.0), &s);
        let dt = [0.004, 0.016, 0.033, 0.4][i as usize % 4];
        for _ in 0..(0.8 / dt) as usize + 1 {
            b.tick(dt, &s, None);
            assert!(b.pos.y < 501.0 || !(200.0..1300.0).contains(&b.pos.x), "went through at {:?}", b.pos);
        }
    }
    let s = desk(vec![win(1, 700.0, 300.0, 703.0, 905.0)]);
    let mut b = Ball::new(v(200.0, 500.0), 1);
    b.strike(v(9000.0, 0.0), &s);
    for _ in 0..60 {
        b.tick(1.0 / 60.0, &s, None);
        assert!(b.pos.x < 701.0);
    }
}

#[test]
fn rolling_matches_its_speed() {
    let s = desk(vec![]);
    let mut b = Ball::new(v(200.0, FLOOR - SIZE), 1);
    b.strike(v(600.0, 0.0), &s);
    for _ in 0..60 {
        b.tick(1.0 / 60.0, &s, None);
    }
    assert!(b.vel.x > 100.0, "stopped too soon");
    assert!((b.spin * SIZE - b.vel.x).abs() < 3.0, "slides, spin {} speed {}", b.spin * SIZE, b.vel.x);
    let t = settle(&mut b, &s, 1.0 / 60.0);
    assert!(t < 5.0);
    assert!(b.pos.x > 500.0 && b.pos.x < 1100.0, "rolled to {}", b.pos.x);
}

#[test]
fn one_long_frame_is_as_good_as_many_short_ones() {
    let s = desk(vec![win(1, 300.0, 400.0, 900.0, 700.0)]);
    let go = |dt: f32| {
        let mut b = Ball::new(v(600.0, 100.0), 4);
        b.strike(v(300.0, 0.0), &s);
        let mut t = 0.0;
        while t < 3.99 {
            b.tick(dt, &s, None);
            t += dt;
        }
        b.pos
    };
    let (a, b) = (go(1.0 / 60.0), go(0.4));
    assert!(a.dist(b) < 12.0, "{a:?} and {b:?}");
}

#[test]
fn it_falls_when_its_window_closes() {
    let mut s = desk(vec![win(1, 300.0, 400.0, 900.0, 700.0)]);
    let mut b = Ball::new(v(600.0, 300.0), 4);
    settle(&mut b, &s, 1.0 / 60.0);
    assert_eq!(b.on, Some(Ground::Edge(1)));
    assert!((b.pos.y - (400.0 - SIZE)).abs() < 0.1);
    s.windows.clear();
    b.tick(0.4, &s, None);
    assert!(b.pos.y > 400.0);
    settle(&mut b, &s, 1.0 / 60.0);
    assert_eq!(b.on, Some(Ground::Floor));
}

#[test]
fn it_goes_along_when_its_window_moves_a_little_and_rolls_off_when_it_is_pulled_away() {
    let mut s = desk(vec![win(1, 300.0, 400.0, 900.0, 700.0)]);
    let mut b = Ball::new(v(600.0, 300.0), 4);
    settle(&mut b, &s, 1.0 / 60.0);
    for i in 0..90 {
        let up = (i as f32 * 0.07).sin() * 60.0;
        s.windows[0].rect = Rect::new(300.0, 400.0 + up, 900.0, 700.0 + up);
        b.tick(1.0 / 60.0, &s, None);
        assert!((b.pos.y + SIZE - s.windows[0].rect.y0).abs() < 3.0, "left the window at {:?}", b.pos);
    }
    for i in 0..40 {
        let x = 300.0 + i as f32 * 25.0;
        s.windows[0].rect = Rect::new(x, 400.0, x + 600.0, 700.0);
        b.tick(1.0 / 60.0, &s, None);
        assert!(b.vel.len() < 2400.0);
    }
    settle(&mut b, &s, 1.0 / 60.0);
    assert!(!inside(&b, &s) || b.on == Some(Ground::Floor));
}

#[test]
fn a_moving_window_pushes_it() {
    // Pushed along the floor from the side.
    let mut s = desk(vec![win(1, 100.0, 500.0, 500.0, 910.0)]);
    let mut b = Ball::new(v(530.0, FLOOR - SIZE - 1.0), 4);
    settle(&mut b, &s, 1.0 / 60.0);
    for i in 1..=30 {
        let x = 100.0 + i as f32 * 12.0;
        s.windows[0].rect = Rect::new(x, 500.0, x + 400.0, 910.0);
        b.tick(1.0 / 60.0, &s, None);
        assert!(!inside(&b, &s));
    }
    assert!(b.pos.x > 870.0, "stayed at {:?}", b.pos);
    // Squeezed against the side of the screen, it ends up in front instead.
    for i in 1..=60 {
        let x = 460.0 + i as f32 * 12.0;
        s.windows[0].rect = Rect::new(x, 500.0, x + 400.0, 910.0);
        b.tick(1.0 / 60.0, &s, None);
    }
    settle(&mut b, &s, 1.0 / 60.0);
    assert!(b.pos.x < 1536.0 - SIZE + 1.0 && b.on == Some(Ground::Floor), "{:?}", b.pos);
}

#[test]
fn windows_may_appear_right_on_top_of_it() {
    let mut rng = Rng::new(21);
    for i in 0..300 {
        let mut s = desk(vec![win(1, 300.0, 400.0, 900.0, 700.0)]);
        let mut b = Ball::new(v(rng.range(200.0, 1000.0), 300.0), i);
        if i % 2 == 0 {
            settle(&mut b, &s, 1.0 / 60.0);
        } else {
            b.strike(v(rng.range(-900.0, 900.0), rng.range(-900.0, 900.0)), &s);
            b.tick(0.2, &s, None);
        }
        let (x, y) = (b.pos.x - rng.range(0.0, 300.0), b.pos.y - rng.range(0.0, 200.0));
        s.windows.insert(0, win(2, x, y, x + 320.0, y + 260.0));
        let was = b.pos;
        b.tick(1.0 / 60.0, &s, None);
        assert!(b.pos.dist(was) < 30.0, "thrown from {was:?} to {:?}", b.pos);
        settle(&mut b, &s, 1.0 / 60.0);
        let below = b.pos.y + SIZE;
        let on_something = s.windows.iter().any(|w| (w.rect.y0 - below).abs() < 1.0) || (below - FLOOR).abs() < 1.0;
        assert!(on_something || b.on.is_none(), "hangs in the air at {:?}", b.pos);
        assert!(b.pos.y < FLOOR && b.pos.x > 0.0 && b.pos.x < 1536.0);
    }
}

#[test]
fn it_is_in_front_of_a_window_until_it_has_left_it() {
    // Let go inside a page, it falls to the floor. Thrown out of the top, it
    // lands on top.
    let s = desk(vec![win(1, 300.0, 400.0, 900.0, 800.0)]);
    let mut b = Ball::new(v(600.0, 600.0), 1);
    b.let_go(&s);
    settle(&mut b, &s, 1.0 / 60.0);
    assert_eq!(b.on, Some(Ground::Floor));
    let mut b = Ball::new(v(600.0, 600.0), 1);
    b.strike(v(0.0, -1100.0), &s);
    settle(&mut b, &s, 1.0 / 60.0);
    assert_eq!(b.on, Some(Ground::Edge(1)));
}

#[test]
fn windows_side_by_side_and_filling_the_screen_are_not_walls() {
    let halves = vec![win(1, 0.0, 0.0, 768.0, FLOOR), win(2, 768.0, 0.0, 1536.0, FLOOR)];
    for windows in [halves, vec![win(1, 0.0, 0.0, 1536.0, FLOOR)]] {
        let s = desk(windows);
        let mut b = Ball::new(v(500.0, FLOOR - SIZE), 1);
        b.strike(v(900.0, 0.0), &s);
        settle(&mut b, &s, 1.0 / 60.0);
        assert!(b.pos.x > 900.0, "stopped at {:?}", b.pos);
        b.strike(v(-1200.0, 0.0), &s);
        settle(&mut b, &s, 1.0 / 60.0);
        assert!(b.pos.x < 740.0, "stopped at {:?}", b.pos);
    }
}

#[test]
fn it_comes_back_when_its_screen_goes_away() {
    let mut s = desk(vec![]);
    s.screens.push(Screen { full: Rect::new(1536.0, 0.0, 3456.0, 1080.0), work: Rect::new(1536.0, 0.0, 3456.0, 1040.0) });
    let mut b = Ball::new(v(3000.0, 500.0), 1);
    settle(&mut b, &s, 1.0 / 60.0);
    assert!((b.pos.y + SIZE - 1040.0).abs() < 0.1);
    // Lower down than the other screen reaches, so its side is a wall.
    b.strike(v(-2400.0, 0.0), &s);
    for _ in 0..200 {
        b.tick(1.0 / 60.0, &s, None);
        assert!(b.pos.x > 1536.0);
    }
    s.screens.pop();
    b.tick(1.0 / 60.0, &s, None);
    assert!(b.pos.x < 1500.0 && b.pos.y > 0.0, "still at {:?}", b.pos);
    settle(&mut b, &s, 1.0 / 60.0);
    assert_eq!(b.on, Some(Ground::Floor));
}

#[test]
fn a_flick_of_the_hand_throws_it() {
    let mut s = desk(vec![]);
    s.cursor = v(400.0, 500.0);
    let mut b = Ball::new(v(400.0, 500.0), 1);
    b.grab(s.cursor);
    for _ in 0..12 {
        s.cursor += v(14.0, -9.0);
        b.tick(1.0 / 60.0, &s, None);
        assert!(b.pos.dist(s.cursor) < 1.0);
    }
    b.release(&s);
    assert!((b.vel.x - 840.0).abs() < 60.0 && (b.vel.y + 540.0).abs() < 60.0, "{:?}", b.vel);
    // Held still for a moment first, it only drops.
    b.grab(s.cursor);
    for _ in 0..20 {
        b.tick(1.0 / 60.0, &s, None);
    }
    b.release(&s);
    assert!(b.vel.len() < 1.0);
}
