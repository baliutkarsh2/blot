//! A person who likes one trick pets Blot whenever it does it.

use blot_core::*;

const DT: f32 = 1.0 / 60.0;

/// Seconds until the trick is a habit, up to ten minutes.
fn teach(seed: u64, wish: Trick) -> f32 {
    let mut s = Senses {
        unix: 1.0e9,
        hour: 14.0,
        cursor: v(700.0, 330.0),
        focus: Some(1),
        windows: vec![Win { id: 1, rect: Rect::new(200.0, 400.0, 900.0, 800.0), app: "notes".into(), terminal: false }],
        screens: vec![Screen { full: Rect::new(0.0, 0.0, 1200.0, 960.0), work: Rect::new(0.0, 0.0, 1200.0, 912.0) }],
        ..Default::default()
    };
    let mut b = Blot::wake(Mind::new(seed, s.unix), &s);
    b.ghost = true;
    let (mut t, mut seen, mut stroke, mut bored) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    while !b.mind.knows(wish) && t < 600.0 {
        // They need half a second to notice, then stroke it for a second.
        let doing = matches!(b.act, Act::Do { trick, mini: false } if trick == wish);
        if doing && seen == 0.0 {
            seen = t + blot::trick_time(wish) * 0.6 + 0.5;
        }
        if seen > 0.0 && t > seen {
            stroke = 1.0;
            seen = 0.0;
        }
        // If it wanders off or dozes they click it once to get its attention.
        bored = if matches!(b.act, Act::Do { .. } | Act::Pet | Act::Aha { .. }) { 0.0 } else { bored + DT };
        if bored > 8.0 && stroke <= 0.0 {
            bored = 0.0;
            s.cursor = b.position();
            b.button_down(s.cursor);
            b.button_up();
        }
        s.cursor = if stroke > 0.0 {
            stroke -= DT;
            b.position() + v((t * 14.0).sin() * 18.0, -8.0)
        } else {
            b.position() + v(70.0, -50.0)
        };
        t += DT;
        s.unix += DT as f64;
        b.tick(DT, &s);
        b.events();
    }
    t
}

#[test]
fn a_trick_can_be_taught_in_under_five_minutes() {
    let mut all: Vec<(f32, Trick, u64)> = Vec::new();
    for seed in (2..42).step_by(2) {
        for wish in TRICKS {
            all.push((teach(seed, wish), wish, seed));
        }
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let slow = all.iter().filter(|x| x.0 >= 300.0).count();
    let mid = all[all.len() / 2].0;
    let last = all.last().unwrap();
    println!("{} lessons, middle {mid:.0} s, slowest {last:?}, {slow} over five minutes", all.len());
    assert!(slow == 0, "{slow} took too long, {:?}", &all[all.len() - slow.min(5)..]);
}
