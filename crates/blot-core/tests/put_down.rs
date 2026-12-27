//! Picking him up and putting him somewhere, the way a hand does it.

use blot_core::{shapes, v, Blot, Mind, On, Rect, Screen, Senses, Win, V2};

const DT: f32 = 1.0 / 60.0;
const EDGE: f32 = 500.0;

fn desk(shape: usize) -> (Blot, Senses) {
    let full = Rect::new(0.0, 0.0, 1536.0, 960.0);
    let s = Senses {
        windows: vec![Win { id: 7, rect: Rect::new(400.0, EDGE, 1100.0, 860.0), app: "word".into(), terminal: false }],
        screens: vec![Screen { full, work: Rect::new(0.0, 0.0, 1536.0, 912.0) }],
        cursor: v(200.0, 200.0),
        unix: 1.7e9,
        ..Default::default()
    };
    let mut b = Blot::wake(Mind::new(9, 1.7e9), &s);
    b.wear(&shapes::all()[shape]);
    let mut d = (b, s);
    run(&mut d, 3.0);
    d
}

fn run((b, s): &mut (Blot, Senses), secs: f32) {
    for _ in 0..(secs / DT) as usize {
        s.unix += DT as f64;
        b.tick(DT, s);
        b.events();
    }
}

/// Carries him there, waits a moment and lets go. The last bit may be a throw.
fn put(d: &mut (Blot, Senses), to: V2, throw: V2) {
    d.1.cursor = d.0.position();
    run(d, 0.2);
    d.0.button_down(d.1.cursor);
    d.1.button = true;
    let from = d.1.cursor;
    for i in 1..=60 {
        d.1.cursor = from + (to - from) * (i as f32 / 60.0);
        run(d, DT * 1.5);
    }
    run(d, 0.5);
    for _ in 0..6 {
        d.1.cursor += throw * DT;
        run(d, DT * 1.5);
    }
    d.1.button = false;
    d.0.button_up();
}

#[test]
fn everyone_stands_on_a_window_they_were_put_on() {
    std::thread::scope(|t| {
        for part in 0..8 {
            t.spawn(move || {
                for i in (part..shapes::all().len()).step_by(8) {
                    for above in [70.0, 40.0, 20.0, 6.0] {
                        let mut d = desk(i);
                        put(&mut d, v(700.0, EDGE - above), V2::ZERO);
                        run(&mut d, 1.0);
                        assert_eq!(d.0.on, On::Edge(7), "{} held {above} above the edge, now {:?}", shapes::all()[i].name, d.0.position());
                    }
                }
            });
        }
    });
}

#[test]
fn he_falls_if_he_was_let_go_further_down_or_thrown() {
    let mut d = desk(0);
    put(&mut d, v(700.0, EDGE + 60.0), V2::ZERO);
    run(&mut d, 1.5);
    assert_eq!(d.0.on, On::Floor);
    let mut d = desk(0);
    put(&mut d, v(700.0, EDGE - 10.0), v(0.0, 900.0));
    run(&mut d, 1.5);
    assert_eq!(d.0.on, On::Floor);
}
