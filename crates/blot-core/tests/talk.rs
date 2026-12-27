use blot_core::paint::Canvas;
use blot_core::talk::{self, Spot, Words};
use blot_core::{sound, v, Act, Blot, Event, Food, Mind, Rect, Screen, Senses, Sound, Talk};

const DT: f32 = 1.0 / 60.0;

struct Desk {
    b: Blot,
    s: Senses,
    t: Talk,
    back: usize,
}

fn desk() -> Desk {
    let full = Rect::new(0.0, 0.0, 1536.0, 960.0);
    let s = Senses {
        screens: vec![Screen { full, work: Rect::new(0.0, 0.0, 1536.0, 912.0) }],
        cursor: v(300.0, 200.0),
        unix: 1.7e9,
        ..Default::default()
    };
    let mut d = Desk { b: Blot::wake(Mind::new(9, 1.7e9), &s), s, t: Talk::default(), back: 0 };
    d.t.chatty = true;
    d.run(3.0);
    d
}

impl Desk {
    fn run(&mut self, secs: f32) {
        for _ in 0..(secs / DT) as usize {
            self.s.unix += DT as f64;
            self.b.tick(DT, &self.s);
            self.t.tick(DT, &self.b, &self.s);
            self.back += self.b.events().into_iter().filter(|e| matches!(e, Event::Restore)).count();
        }
    }
    fn says(&self) -> String {
        self.t.shown().map(|l| l.text.to_string()).unwrap_or_default()
    }
}

/// Real people hold the button for a while, and their hand moves.
#[test]
fn a_slow_and_shaky_click_gets_the_file_back() {
    for hold in [0.05, 0.3, 0.6, 1.2, 2.5] {
        for shake in [0.0, 4.0, 11.0] {
            let mut d = desk();
            d.b.eat(Food::Pdf, 200_000, d.b.position());
            d.run(4.0);
            d.s.cursor = d.b.position();
            d.run(0.2);
            d.b.press_on(d.s.cursor);
            d.s.button = true;
            d.run(hold * 0.5);
            d.s.cursor += v(shake, 0.0);
            d.run(hold * 0.5);
            d.s.button = false;
            d.b.button_up();
            d.run(0.5);
            assert_eq!(d.back, 1, "held for {hold} s and moved by {shake}");
        }
    }
}

#[test]
fn he_can_still_be_picked_up_on_a_full_belly() {
    let mut d = desk();
    d.b.eat(Food::Pdf, 200_000, d.b.position());
    d.run(4.0);
    d.b.press_on(d.b.position());
    (d.s.cursor, d.s.button) = (d.b.position(), true);
    d.run(0.1);
    d.s.cursor += v(60.0, -60.0);
    d.run(0.1);
    assert_eq!(d.b.act, Act::Held);
    assert_eq!(d.back, 0);
}

#[test]
fn he_says_how_to_get_a_file_back_for_as_long_as_it_works() {
    let mut d = desk();
    d.t.hello();
    d.run(1.0);
    d.b.eat(Food::Pdf, 200_000, d.b.position());
    d.run(4.0);
    assert_eq!(d.says(), talk::UNDO, "even in the middle of saying hello");
    let mut last = 1.1;
    while d.b.can_undo() {
        d.run(0.5);
        if let Some(t) = d.t.shown().and_then(|l| l.time) {
            assert!(t < last);
            last = t;
        }
    }
    assert!(last < 0.1);
    d.run(0.3);
    assert_ne!(d.says(), talk::UNDO);
}

#[test]
fn hello_is_said_in_full_and_can_be_clicked_away() {
    let mut d = desk();
    d.t.hello();
    let mut seen = vec![d.says()];
    for _ in 0..120 {
        d.run(0.25);
        let now = d.says();
        if !now.is_empty() && seen.last() != Some(&now) {
            seen.push(now);
        }
    }
    assert!(seen.len() >= 4, "{seen:?}");
    d.t.hello();
    (0..4).for_each(|_| d.t.skip());
    d.run(0.1);
    assert_eq!(d.says(), "");
}

#[test]
fn he_does_not_chat_while_someone_works() {
    for quiet in ["typing", "mic", "calm", "off"] {
        let mut d = desk();
        d.run(60.0);
        match quiet {
            "typing" => d.s.typed = true,
            "mic" => d.s.mic = true,
            "calm" => d.b.calm = true,
            _ => d.t.chatty = false,
        }
        d.run(6.0);
        d.b.nap();
        d.run(1.0);
        assert_eq!(d.says(), "", "{quiet}");
    }
}

#[test]
fn every_trick_can_be_asked_for_at_any_time() {
    for t in blot_core::TRICKS {
        let mut d = desk();
        d.b.eat(Food::Pdf, 1000, d.b.position());
        d.run(3.0);
        d.b.perform(t);
        let does = |d: &Desk| matches!(d.b.act, Act::Do { trick, .. } if trick == t);
        let waited = (0..240).find(|_| {
            d.run(DT * 1.5);
            does(&d)
        });
        assert!(waited.is_some(), "{t:?} {:?}", d.b.act);
        d.run(3.5);
        d.b.perform(t);
        d.run(0.1);
        assert!(does(&d), "{t:?} at once when his mouth is empty, {:?}", d.b.act);
    }
}

/// A laptop plays almost nothing below 250 Hz, and a purr used to be all below it.
#[test]
fn every_sound_can_be_heard_on_a_laptop() {
    use Sound::*;
    for s in [Plop, Boing, Slurp, Crunch, Gulp, Burp, Tap, Purr, Aha, Pop] {
        for pitch in [0.35, 1.0, 2.4] {
            let x: Vec<f32> = sound::samples_at(s, 5, pitch).iter().map(|v| *v as f32 / 32768.0).collect();
            let db = 20.0 * sound::heard(&x).log10();
            assert!((-30.0..-12.0).contains(&db), "{s:?} at {pitch} is {db:.1} dB");
            assert!(x.iter().all(|v| v.abs() < 0.85), "{s:?} at {pitch} is too loud");
        }
    }
}

#[test]
fn the_bubble_stays_on_the_screen() {
    let words = Words { w: 200, h: 34, ink: vec![255; 200 * 34] };
    let room = Rect::new(0.0, 0.0, 1920.0, 1080.0);
    let shown = talk::Shown { text: "", up: 1.0, time: Some(0.5) };
    for tip in [v(960.0, 700.0), v(3.0, 500.0), v(1918.0, 500.0), v(900.0, 12.0), v(4.0, 3.0)] {
        let him = Rect::new(tip.x - 45.0, tip.y, tip.x + 45.0, tip.y + 90.0);
        let mut c = Canvas::default();
        talk::draw(&words, &shown, &mut Spot::default(), him, room, 1.25, &mut c);
        assert!(c.px.iter().any(|p| p >> 24 == 255));
        let solid = talk::outline(&c).unwrap();
        assert!(solid.y1 <= him.y1 + 1.0, "{tip:?} covers what he stands on");
        assert!(solid.y1 <= him.y0 || solid.x0 >= him.x1 || solid.x1 <= him.x0, "{tip:?} covers him");
        for (i, p) in c.px.iter().enumerate() {
            let (x, y) = (c.x + (i % c.w) as i32, c.y + (i / c.w) as i32);
            let a = p >> 24;
            assert!((p & 255) <= a && (p >> 8 & 255) <= a && (p >> 16 & 255) <= a, "brighter than it is solid");
            assert!(a < 200 || (x >= 0 && y >= 0 && x < 1920 && y < 1080), "{tip:?} puts it at {x} {y}");
        }
    }
}

#[test]
fn long_lines_are_broken_in_the_middle() {
    assert_eq!(talk::lines("burp"), ["burp"]);
    assert_eq!(talk::lines("click me right after and you get it back"), ["click me right after", "and you get it back"]);
}

#[test]
fn he_dances_without_music_when_asked_and_then_stops() {
    let mut d = desk();
    d.b.boogie();
    d.run(4.0);
    assert_eq!(d.b.act, Act::Dance);
    d.run(30.0);
    assert_ne!(d.b.act, Act::Dance);
}

/// In the middle of the screen both sides are as good, and he breathes.
#[test]
fn the_bubble_does_not_jump_from_side_to_side() {
    let words = Words { w: 104, h: 40, ink: vec![255; 104 * 40] };
    let room = Rect::new(0.0, 0.0, 1920.0, 1080.0);
    let shown = talk::Shown { text: "", up: 1.0, time: Some(0.5) };
    let mut c = Canvas::default();
    let mut left = |spot: &mut Spot, x: f32, top: f32| {
        talk::draw(&words, &shown, spot, Rect::new(930.0 + x, top, 990.0 + x, 111.0), room, 1.0, &mut c);
        talk::outline(&c).unwrap()
    };
    let (a, b) = (left(&mut Spot::default(), -1.0, 40.0), left(&mut Spot::default(), 1.0, 40.0));
    assert!(a.x0 > 980.0 && b.x1 < 940.0, "both sides are possible here");
    for top in [40.0, 72.0, 84.0, 90.0] {
        let mut spot = Spot::default();
        let first = left(&mut spot, 0.0, top);
        for n in 0..60 {
            let (x, up) = ((n as f32 * 0.7).sin() * 4.0, (n as f32 * 0.9).sin() * 3.0);
            let now = left(&mut spot, x, top + up);
            assert!(now.center().dist(first.center()) < 12.0, "it went from {first:?} to {now:?}");
        }
    }
    // It still goes to the other side when there is no space left for it.
    let mut spot = Spot::default();
    assert!(left(&mut spot, -100.0, 40.0).x0 > 850.0);
    assert!(left(&mut spot, 860.0, 40.0).x1 < 1800.0);
    assert!(left(&mut spot, 860.0, 200.0).y1 < 200.0);
}
