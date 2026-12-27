//! Things asked of him at a moment when he cannot do them.

use blot_core::*;

const DT: f32 = 1.0 / 60.0;

fn room() -> Senses {
    let full = Rect::new(0.0, 0.0, 1536.0, 960.0);
    Senses {
        screens: vec![Screen { full, work: Rect::new(0.0, 0.0, 1536.0, 912.0) }],
        cursor: v(300.0, 200.0),
        unix: 1.7e9,
        ..Default::default()
    }
}

/// Everything he does in this time, in order.
fn watch(b: &mut Blot, s: &mut Senses, secs: f32) -> Vec<(Act, On)> {
    let mut seen: Vec<(Act, On)> = Vec::new();
    for _ in 0..(secs / DT) as usize {
        s.unix += DT as f64;
        b.tick(DT, s);
        b.events();
        if seen.last() != Some(&(b.act, b.on)) {
            seen.push((b.act, b.on));
        }
    }
    seen
}

fn trick(seen: &[(Act, On)]) -> bool {
    seen.iter().any(|(a, on)| matches!(a, Act::Do { trick: Trick::Bow, .. }) && *on != On::Air)
}

#[test]
fn he_hatches_first_and_keeps_his_face() {
    for when in [0.1, 0.8, 1.6, 2.6, 4.0, 5.5, 7.0] {
        let mut s = room();
        let mut b = Blot::hatch(4, &s);
        watch(&mut b, &mut s, when);
        b.perform(Trick::Bow);
        assert!(trick(&watch(&mut b, &mut s, 12.0)), "asked after {when} s and never did it");
        assert_eq!((b.shot().face, b.shot().legs), (1.0, 1.0), "asked after {when} s");
    }
}

#[test]
fn whatever_wakes_him_early_he_is_whole() {
    for when in [0.1, 1.6, 2.6, 4.0] {
        let mut s = room();
        let mut b = Blot::hatch(4, &s);
        watch(&mut b, &mut s, when);
        b.strike(Act::Rest { dur: 60.0 });
        watch(&mut b, &mut s, 0.1);
        assert_eq!((b.shot().face, b.shot().legs), (1.0, 1.0), "after {when} s");
    }
}

#[test]
fn he_never_sleeps_in_the_air() {
    let mut s = room();
    let mut b = Blot::wake(Mind::new(9, 1.7e9), &s);
    watch(&mut b, &mut s, 3.0);
    b.drop_in(v(700.0, 200.0));
    watch(&mut b, &mut s, 0.1);
    b.nap();
    let seen = watch(&mut b, &mut s, 9.0);
    assert!(seen.iter().any(|(a, _)| *a == Act::Sleep), "{seen:?}");
    assert!(seen.iter().all(|(a, on)| *a != Act::Sleep || *on == On::Floor), "{seen:?}");
}

#[test]
fn he_comes_off_the_wall_for_a_trick() {
    let mut s = room();
    let mut b = Blot::wake(Mind::new(9, 1.7e9), &s);
    watch(&mut b, &mut s, 3.0);
    b.climb(&s);
    for _ in 0..3000 {
        watch(&mut b, &mut s, DT * 1.5);
        if matches!(b.on, On::Wall(_)) {
            break;
        }
    }
    assert!(matches!(b.on, On::Wall(_)), "he never got up there");
    b.perform(Trick::Bow);
    let seen = watch(&mut b, &mut s, 8.0);
    assert!(seen.iter().any(|(a, on)| matches!(a, Act::Do { trick: Trick::Bow, .. }) && *on == On::Floor), "{seen:?}");
    assert!(!seen.iter().any(|(a, on)| matches!(a, Act::Do { .. }) && *on != On::Floor), "{seen:?}");
}

#[test]
fn he_swallows_first() {
    let mut s = room();
    let mut b = Blot::wake(Mind::new(9, 1.7e9), &s);
    watch(&mut b, &mut s, 3.0);
    b.eat(Food::Pdf, 200_000, b.position());
    let mut seen = watch(&mut b, &mut s, 1.0);
    assert!(seen.iter().any(|(a, _)| matches!(a, Act::Eat { .. })), "{seen:?}");
    b.perform(Trick::Bow);
    seen = watch(&mut b, &mut s, 8.0);
    assert!(matches!(seen[0].0, Act::Eat { .. }), "{seen:?}");
    assert!(trick(&seen), "{seen:?}");
    assert!(b.can_undo());
}
