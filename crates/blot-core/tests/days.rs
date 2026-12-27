//! Whole days of a living Blot, as its diary sees them.

use blot_core::*;

const DAY: f64 = 86_400.0;
const DT: f32 = 1.0 / 30.0;

fn desk(unix: f64) -> Senses {
    Senses {
        unix,
        hour: (unix.rem_euclid(DAY) / 3600.0) as f32,
        cursor: v(700.0, 330.0),
        focus: Some(1),
        windows: vec![Win { id: 1, rect: Rect::new(200.0, 400.0, 900.0, 800.0), app: "secret project".into(), terminal: true }],
        screens: vec![Screen { full: Rect::new(0.0, 0.0, 1200.0, 960.0), work: Rect::new(0.0, 0.0, 1200.0, 912.0) }],
        ..Default::default()
    }
}

/// Runs for a while and says which tricks it did.
fn run(b: &mut Blot, s: &mut Senses, secs: f32) -> Vec<Trick> {
    let mut did = Vec::new();
    for _ in 0..(secs / DT) as u32 {
        s.unix += DT as f64;
        s.hour = (s.unix.rem_euclid(DAY) / 3600.0) as f32;
        let before = b.act;
        b.tick(DT, s);
        b.events();
        if let (Act::Do { trick, mini: false }, true) = (b.act, b.act != before) {
            did.push(trick);
        }
    }
    did
}

#[test]
fn a_birthday_has_a_party_and_an_ordinary_day_has_none() {
    let born = 20_600.0 * DAY + 10.0 * 3600.0;
    for (day, party) in [(6.0, false), (7.0, true), (8.0, true), (40.0, true), (365.0, true), (380.0, false)] {
        let mut s = desk(born + day * DAY);
        let mut b = Blot::wake(Mind::new(5, born), &s);
        b.ghost = true;
        s.idle = 60.0;
        let did = run(&mut b, &mut s, 30.0);
        assert!(!did.contains(&Trick::Juggle), "nobody was there to see it on day {day}");
        s.idle = 0.0;
        let did = run(&mut b, &mut s, 60.0);
        assert_eq!(did.contains(&Trick::Juggle) && did.contains(&Trick::Bow), party, "day {day} {did:?}");
        let again = run(&mut b, &mut s, 60.0);
        assert!(!again.windows(2).any(|w| w == [Trick::Hop, Trick::Juggle]), "it had the same party twice");
        assert_eq!(b.mind.diary.today_page().scene == Scene::Party, party);
    }
}

#[test]
fn what_happens_ends_up_on_the_page() {
    let mut s = desk(20_610.0 * DAY + 12.0 * 3600.0);
    let mut b = Blot::hatch(4, &s);
    run(&mut b, &mut s, 15.0);
    let text = b.mind.diary.today_page().text;
    assert!(text.starts_with("I hatched today."), "{text}");
    b.eat(Food::Pdf, 1000, s.cursor);
    run(&mut b, &mut s, 6.0);
    b.eat(Food::Archive, 1000, s.cursor);
    b.spit();
    run(&mut b, &mut s, 3.0);
    s.windows.clear();
    s.focus = None;
    run(&mut b, &mut s, 6.0);
    let page = b.mind.diary.today_page();
    assert_eq!((page.meals, page.falls), (1, 1));
    assert!(page.text.contains("It was a PDF."), "{}", page.text);
    // The day after, the page is written and nothing on it gives anybody away.
    s.unix += DAY;
    run(&mut b, &mut s, 1.0);
    let d = &b.mind.diary;
    assert_eq!((d.pages.len(), d.pages[0].meals, d.today_page().meals), (1, 1, 0));
    assert!(!(d.save() + &d.pages[0].text).contains("secret"));
}

#[test]
fn a_name_is_kept_and_mentioned_once() {
    let mut s = desk(20_610.0 * DAY + 12.0 * 3600.0);
    let mut b = Blot::wake(Mind::new(4, s.unix - 3.0 * DAY), &s);
    run(&mut b, &mut s, 1.0);
    assert_eq!(b.mind.diary.who(), "Blot");
    b.mind.diary.call_it(" Inky ");
    assert!(b.mind.diary.today_page().text.contains("Inky"));
    let mut back = Diary::default();
    back.load(&b.mind.diary.save()).unwrap();
    assert_eq!(back.who(), "Inky");
    b.mind.diary.call_it("");
    assert_eq!(b.mind.diary.who(), "Blot");
}
