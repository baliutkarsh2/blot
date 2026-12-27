//! More than one screen, set up in the ways people do.

use blot_core::math::Rng;
use blot_core::*;

/// More of them in a long run, which nobody waits for every time.
const SEEDS: u64 = 2;
const MINUTES: usize = 25;

fn screen(x: f32, y: f32, w: f32, h: f32, bar: f32) -> Screen {
    Screen { full: Rect::new(x, y, x + w, y + h), work: Rect::new(x, y, x + w, y + h - bar) }
}

fn desks() -> Vec<(&'static str, Vec<Screen>)> {
    let first = screen(0.0, 0.0, 1536.0, 960.0, 48.0);
    vec![
        ("right", vec![first, screen(1536.0, 0.0, 1920.0, 1080.0, 48.0)]),
        ("left", vec![first, screen(-1920.0, -120.0, 1920.0, 1080.0, 48.0)]),
        ("right and higher", vec![first, screen(1536.0, -480.0, 2560.0, 1440.0, 1.0)]),
        ("right and lower", vec![first, screen(1536.0, 300.0, 1280.0, 1024.0, 48.0)]),
        ("above", vec![first, screen(-192.0, -1080.0, 1920.0, 1080.0, 48.0)]),
        ("a tall one", vec![first, screen(1536.0, -400.0, 1080.0, 1920.0, 48.0)]),
        ("three", vec![first, screen(-1920.0, 0.0, 1920.0, 1080.0, 48.0), screen(1536.0, 0.0, 1920.0, 1080.0, 48.0)]),
    ]
}

/// A morning at every desk, with windows and a pointer on all of its screens.
#[test]
fn he_stays_where_he_can_be_seen() {
    for (name, all) in desks() {
        let (mut been, mut longest, mut lost) = (vec![0u32; all.len()], 0.0f32, 0.0f32);
        for seed in 1..=SEEDS {
            let mut rng = Rng::new(seed);
            let mut s = Senses { screens: all.clone(), unix: 1.0e9, hour: 11.0, cursor: v(700.0, 400.0), ..Default::default() };
            let mut b = Blot::hatch(seed, &s);
            for n in 0..(MINUTES * 60 * 30) {
                s.unix += 1.0 / 30.0;
                s.idle = if n % 9000 < 6000 { 0.0 } else { s.idle + 1.0 / 30.0 };
                if n % 2700 == 0 {
                    let to = all[rng.range(0.0, all.len() as f32 - 0.01) as usize].work;
                    s.cursor = v(rng.range(to.x0, to.x1), rng.range(to.y0, to.y1));
                }
                if n % 5400 == 0 {
                    s.windows = (1..=3)
                        .map(|id| {
                            let r = all[rng.range(0.0, all.len() as f32 - 0.01) as usize].work;
                            let at = v(rng.range(r.x0, r.x1 - 500.0), rng.range(r.y0 + 60.0, r.y1 - 200.0));
                            Win { id, rect: Rect::new(at.x, at.y, at.x + 480.0, at.y + 360.0), app: "notes".into(), terminal: false }
                        })
                        .collect();
                }
                b.tick(1.0 / 30.0, &s);
                let p = b.position();
                match all.iter().position(|r| r.full.contains(p)) {
                    Some(i) => {
                        been[i] += 1;
                        lost = 0.0;
                    }
                    None => lost += 1.0 / 30.0,
                }
                longest = longest.max(lost);
                assert!(lost < 2.0, "{name}, seed {seed}, after {} s he is at {p:?}", n / 30);
            }
        }
        println!("{name}: {been:?} off for at most {longest:.2} s");
    }
}

/// Whichever screen he is on goes away, and he comes back to the one that is left.
#[test]
fn he_comes_back_when_his_screen_is_unplugged() {
    for (name, all) in desks() {
        for gone in 1..all.len() {
            let mid = all[gone].work.center();
            let mut s = Senses { screens: all.clone(), unix: 1.0e9, hour: 11.0, cursor: mid, ..Default::default() };
            let mut b = Blot::wake(Mind::new(5, 1.0e9), &s);
            (0..240).for_each(|_| b.tick(1.0 / 60.0, &s));
            assert!(all[gone].full.contains(b.position()), "{name}, he starts at {:?}", b.position());
            s.screens = vec![all[0]];
            s.cursor = v(300.0, 300.0);
            (0..480).for_each(|_| b.tick(1.0 / 60.0, &s));
            assert!(all[0].full.contains(b.position()), "{name}, he ends at {:?}", b.position());
        }
    }
}

/// Picks him up, holds him at `to` and lets go. Gives back where he is a little later.
fn dropped(all: &[Screen], to: V2, seed: u64) -> V2 {
    let mut s = Senses { screens: all.to_vec(), unix: 1.0e9, hour: 11.0, cursor: v(300.0, 300.0), ..Default::default() };
    let mut b = Blot::wake(Mind::new(seed, 1.0e9), &s);
    let run = |b: &mut Blot, s: &mut Senses, n: usize| {
        for _ in 0..n {
            s.unix += 1.0 / 60.0;
            b.tick(1.0 / 60.0, s);
            b.events();
        }
    };
    run(&mut b, &mut s, 240);
    s.cursor = b.position();
    run(&mut b, &mut s, 6);
    s.button = true;
    b.button_down(s.cursor);
    let from = s.cursor;
    for n in 1..=60 {
        s.cursor = from + (to - from) * (n as f32 / 60.0);
        run(&mut b, &mut s, 1);
    }
    run(&mut b, &mut s, 60);
    s.button = false;
    b.button_up();
    run(&mut b, &mut s, 110);
    b.position()
}

/// The lower screen goes on right below the floor of the upper one, and a fast fall
/// used to end up down there.
#[test]
fn he_does_not_fall_through_the_floor_of_an_upper_screen() {
    let low = screen(0.0, 0.0, 1920.0, 1080.0, 48.0);
    for bar in [1.0, 48.0] {
        let up = screen(-200.0, -900.0, 1600.0, 900.0, bar);
        for n in 0..36 {
            let to = v(600.0, -800.0 + n as f32 * 21.0);
            let p = dropped(&[low, up], to, 3);
            assert!(up.full.contains(p), "bar {bar}, let go at {to:?} and he is at {p:?}");
        }
    }
}
