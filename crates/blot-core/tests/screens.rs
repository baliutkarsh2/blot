//! More than one screen, set up in the ways people do.

use blot_core::math::Rng;
use blot_core::*;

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

/// Three hours at every desk, with windows and a pointer on all of its screens.
#[test]
fn he_stays_where_he_can_be_seen() {
    for (name, all) in desks() {
        let (mut been, mut longest, mut lost) = (vec![0u32; all.len()], 0.0f32, 0.0f32);
        for seed in 1..=3 {
            let mut rng = Rng::new(seed);
            let mut s = Senses { screens: all.clone(), unix: 1.0e9, hour: 11.0, cursor: v(700.0, 400.0), ..Default::default() };
            let mut b = Blot::hatch(seed, &s);
            for n in 0..(3 * 3600 * 30) {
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
