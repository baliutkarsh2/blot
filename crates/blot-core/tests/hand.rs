//! A pointer that rests on him, and what he does under it.

use blot_core::*;

const DT: f32 = 1.0 / 60.0;

fn awake() -> (Blot, Senses) {
    let full = Rect::new(0.0, 0.0, 1536.0, 960.0);
    let mut s = Senses {
        screens: vec![Screen { full, work: Rect::new(0.0, 0.0, 1536.0, 912.0) }],
        cursor: v(300.0, 200.0),
        unix: 1.7e9,
        ..Default::default()
    };
    let mut b = Blot::wake(Mind::new(4, 1.7e9), &s);
    for _ in 0..240 {
        tick(&mut b, &mut s);
    }
    b.strike(Act::Rest { dur: 60.0 });
    s.cursor = b.position();
    for _ in 0..60 {
        tick(&mut b, &mut s);
    }
    assert!(b.touches(s.cursor));
    (b, s)
}

fn tick(b: &mut Blot, s: &mut Senses) {
    s.unix += DT as f64;
    b.tick(DT, s);
    b.events();
}

#[test]
fn a_click_lands_on_him_whatever_trick_he_is_doing() {
    let mut slipped = 0;
    for trick in TRICKS {
        let (mut b, mut s) = awake();
        b.perform(trick);
        tick(&mut b, &mut s);
        for n in 0.. {
            tick(&mut b, &mut s);
            if !matches!(b.act, Act::Do { .. }) {
                assert!(n > 30, "{trick:?} never happened");
                break;
            }
            slipped += !b.touches(s.cursor) as usize;
            assert!(b.catches(s.cursor), "{trick:?} got away after {n} frames");
        }
    }
    assert!(slipped > 20, "nobody left the pointer behind, so this proves nothing");
}

#[test]
fn he_feels_that_click() {
    let (mut b, mut s) = awake();
    b.perform(Trick::Hop);
    while b.touches(s.cursor) {
        tick(&mut b, &mut s);
    }
    s.button = true;
    tick(&mut b, &mut s);
    assert_eq!(b.kept(), Some(s.cursor), "the place is his until the press arrives");
    b.button_down(s.cursor);
    tick(&mut b, &mut s);
    s.button = false;
    b.button_up();
    assert_eq!(b.act, Act::Poke);
}

#[test]
fn the_place_is_free_again_once_he_or_the_hand_has_left() {
    let (mut b, mut s) = awake();
    let at = s.cursor;
    b.strike(Act::Walk { to: at.x + 400.0, speed: 160.0 });
    while b.touches(at) {
        tick(&mut b, &mut s);
    }
    (0..24).for_each(|_| tick(&mut b, &mut s));
    assert!(!b.catches(at), "he is gone and still in the way");

    let (mut b, mut s) = awake();
    let at = s.cursor;
    b.perform(Trick::Hop);
    while b.touches(at) {
        tick(&mut b, &mut s);
    }
    s.cursor = at + v(-70.0, 0.0);
    tick(&mut b, &mut s);
    assert!(!b.catches(s.cursor));
    while matches!(b.act, Act::Do { .. }) {
        tick(&mut b, &mut s);
    }
    b.strike(Act::Walk { to: at.x + 400.0, speed: 160.0 });
    (0..90).for_each(|_| tick(&mut b, &mut s));
    assert!(!b.catches(at));
}

/// The hand sets off while he sits there and arrives while he is up.
#[test]
fn a_hand_that_comes_while_he_is_up_still_gets_him() {
    let hop = |trick| Act::Do { trick, mini: false };
    for act in [hop(Trick::Hop), hop(Trick::Flip), Act::Greet, Act::Aha { learned: true }] {
        let mut late = 0;
        for n in 4..50 {
            let (mut b, mut s) = awake();
            let at = s.cursor;
            s.cursor = at + v(-300.0, -200.0);
            (0..40).for_each(|_| tick(&mut b, &mut s));
            b.strike(act);
            (0..n).for_each(|_| tick(&mut b, &mut s));
            if b.act != act {
                break;
            }
            late += !b.touches(at) as usize;
            s.cursor = at;
            tick(&mut b, &mut s);
            assert!(b.catches(at) && b.kept().is_some(), "{act:?}, frame {n}");
            b.button_down(at);
            s.button = true;
            for _ in 0..12 {
                s.cursor += v(2.0, -3.0);
                tick(&mut b, &mut s);
            }
            assert_eq!(b.act, Act::Held, "{act:?}, frame {n}");
        }
        assert!(late > 4, "{act:?}, he was never up, so this proves nothing");
    }
}

#[test]
fn he_does_not_walk_away_from_his_menu() {
    let (mut b, mut s) = awake();
    for to in [900.0, 80.0] {
        b.strike(Act::Walk { to, speed: 160.0 });
        (0..30).for_each(|_| tick(&mut b, &mut s));
        b.stay();
        (0..20).for_each(|_| tick(&mut b, &mut s));
        let at = b.position();
        (0..600).for_each(|_| tick(&mut b, &mut s));
        assert!((b.position().x - at.x).abs() < 6.0, "{at:?} and then {:?}", b.position());
    }
    for act in [Act::Sleep, Act::Do { trick: Trick::Flip, mini: false }] {
        b.strike(act);
        (0..10).for_each(|_| tick(&mut b, &mut s));
        b.stay();
        assert_eq!(b.act, act, "a menu doesn't stop that");
    }
}

/// Carries something from afar to where he stands and says how far he has gone from there by the time it arrives.
fn bring(b: &mut Blot, s: &mut Senses, seconds: f32) -> f32 {
    let (from, to) = (v(180.0, 190.0), b.position());
    s.cursor = from;
    (0..12).for_each(|_| tick(b, s));
    s.button = true;
    (0..6).for_each(|_| tick(b, s));
    let steps = (seconds / DT) as usize;
    for n in 1..=steps {
        s.cursor = from + (to - from) * (n as f32 / steps as f32);
        tick(b, s);
    }
    (0..18).for_each(|_| tick(b, s));
    let gone = b.position().dist(to);
    s.button = false;
    (0..6).for_each(|_| tick(b, s));
    gone
}

#[test]
fn he_waits_for_what_is_being_brought_to_him() {
    let mut left = 0;
    for n in 0..60 {
        let (mut b, mut s) = awake();
        (0..n * 7).for_each(|_| tick(&mut b, &mut s));
        b.strike(Act::Rest { dur: 0.3 + n as f32 % 10.0 * 0.12 });
        left += (bring(&mut b, &mut s, [0.5, 0.7, 1.2][n % 3]) > 40.0) as u32;
    }
    assert_eq!(left, 0, "of 60 times he walked away from it");
}

#[test]
fn he_stands_quietly_while_somebody_makes_up_their_mind() {
    let (mut b, mut s) = awake();
    let at = b.position();
    b.strike(Act::Rest { dur: 0.3 });
    s.cursor = v(180.0, 190.0);
    (0..6).for_each(|_| tick(&mut b, &mut s));
    s.button = true;
    tick(&mut b, &mut s);
    let (mut rests, mut last) = (0, f32::MAX);
    for n in 0..1200 {
        s.cursor = at + v(-150.0 + (n as f32 * 0.05).sin() * 20.0, 60.0);
        tick(&mut b, &mut s);
        if let Act::Rest { dur } = b.act {
            // The rest he is in only gets longer.
            rests += (dur < last) as u32;
            last = dur;
        }
        assert!(b.position().dist(at) < 40.0, "he left after {n} frames, {:?}", b.act);
    }
    assert!(rests <= 1, "he started to rest {rests} times");
}

#[test]
fn he_stops_for_it_and_walks_on_when_nothing_comes() {
    for to in [1400.0, 80.0] {
        let (mut b, mut s) = awake();
        b.strike(Act::Walk { to, speed: 70.0 });
        (0..40).for_each(|_| tick(&mut b, &mut s));
        assert!(bring(&mut b, &mut s, 0.7) < 60.0, "he went on to {to}");

        let (mut b, mut s) = awake();
        s.cursor = v(700.0, 300.0);
        s.button = true;
        b.strike(Act::Walk { to, speed: 70.0 });
        for _ in 0..60 {
            s.cursor.y -= 4.0;
            tick(&mut b, &mut s);
        }
        assert!(matches!(b.act, Act::Walk { .. }), "that was not for him, and he does {:?}", b.act);
    }
}

#[test]
fn he_stays_with_the_hand_he_says_hello_to() {
    for n in 0..25 {
        let (mut b, mut s) = awake();
        let at = b.position();
        s.cursor = v(20.0, 300.0);
        (0..60).for_each(|_| tick(&mut b, &mut s));
        b.strike(Act::Greet);
        (0..n).for_each(|_| tick(&mut b, &mut s));
        s.cursor = at;
        let mut up = 0;
        for k in 0..150 {
            tick(&mut b, &mut s);
            up += (k > 26 && at.y - b.position().y > 14.0 && b.act == Act::Greet) as u32;
            assert!((b.position().x - at.x).abs() < 20.0, "the hand came after {n} frames and he went to {:?}", b.position());
        }
        assert_eq!(up, 0, "the hand came after {n} frames and he hopped again");
    }
    let (mut b, mut s) = awake();
    let at = b.position();
    s.cursor = v(at.x - 400.0, 300.0);
    b.strike(Act::Greet);
    let came = (0..400).any(|_| {
        tick(&mut b, &mut s);
        (b.position().x - s.cursor.x).abs() < 40.0
    });
    assert!(came, "he comes to whoever is further away, but he is at {:?}", b.position());
}
