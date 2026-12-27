//! Test strings. Orders come from a text file and the pretend mouse exists only
//! in here. This is not part of the app that people get.

use std::cell::RefCell;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use block2::RcBlock;
use blot_core::{shapes, v, V2};
use objc2_foundation::NSRunLoop;

use crate::app::{post, App, Msg};
use crate::chooser;
use crate::menu::{Item, Pick};
use crate::{book, ears};

#[derive(Default)]
struct Strings {
    mouse: Option<(V2, bool)>,
    idle: Option<f32>,
    mic: bool,
    said: Option<Instant>,
}

thread_local!(static S: RefCell<Strings> = RefCell::default());

fn write(home: &Path, text: &str) {
    let log = std::fs::OpenOptions::new().create(true).append(true).open(home.join("log.txt"));
    let _ = log.and_then(|mut f| writeln!(f, "{text}"));
}

fn say(app: &App, text: &str) {
    write(&app.store.home, text);
}

fn tell(items: &[Item], out: &mut Vec<String>) {
    for i in items {
        match i {
            Item::Note(s) => out.push(format!("note {s}")),
            Item::Do(p, s) => out.push(format!("{} {s}", p.tag())),
            Item::Check(p, s, on) => out.push(format!("{} {s} {on}", p.tag())),
            Item::More(_, inner) => tell(inner, out),
            _ => {}
        }
    }
}

pub(crate) fn act(app: &mut App) {
    let file = app.store.home.join("orders.txt");
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let _ = std::fs::remove_file(&file);
    for line in text.lines() {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let nums: Vec<f32> = rest.split(' ').map_while(|n| n.parse().ok()).collect();
        let me = app.blot.position();
        let set = |m| S.with(|s| s.borrow_mut().mouse = m);
        let mouse = S.with(|s| s.borrow().mouse);
        match word {
            "near" => set(Some((me + v(nums[0], nums[1]), mouse.is_some_and(|m| m.1)))),
            "press" => {
                let p = mouse.map_or(me, |m| m.0);
                set(Some((p, true)));
                post(Msg::Press(p));
            }
            "release" => {
                set(mouse.map(|m| (m.0, false)));
                post(Msg::Release);
            }
            "real" => S.with(|s| *s.borrow_mut() = Strings::default()),
            "idle" => S.with(|s| s.borrow_mut().idle = nums.first().copied()),
            "mic" => S.with(|s| s.borrow_mut().mic = rest == "on"),
            // How far from its middle, and what is let go there.
            "drop" => {
                let p = me + v(nums[0], nums[1]);
                let what = rest.splitn(3, ' ').nth(2).unwrap_or("");
                let paths: Vec<PathBuf> = what.split('|').map(PathBuf::from).collect();
                match app.on_body(p) {
                    true => app.chew(p, paths),
                    false => say(app, "missed"),
                }
            }
            "menu" => {
                let mut out = Vec::new();
                tell(&app.items(), &mut out);
                out.iter().for_each(|l| say(app, &format!("menu {l}")));
            }
            "pick" => post(Msg::Pick(Pick::from_tag(nums[0] as isize).unwrap())),
            "wear" => {
                if let Some(n) = shapes::all().iter().position(|s| s.name == rest) {
                    post(Msg::Pick(Pick::Shape(n)));
                }
            }
            "chooser" => {
                let (home, rest) = (app.store.home.clone(), rest.to_string());
                let block = RcBlock::new(move || chooser::strings::order(&rest, |text| write(&home, text)));
                unsafe { NSRunLoop::mainRunLoop().performBlock(&block) };
            }
            "nap" => app.blot.nap(),
            // He would like to dance, if there is music.
            "mood" => app.blot.dance(),
            "ears" => {
                let t = Instant::now();
                let names = ears::sounding();
                say(app, &format!("ears took {:?} music {:?} sounding {names:?} recording {:?} {:?}", t.elapsed(), app.senses.music, ears::recording(), app.ears.tune));
            }
            "book" => say(app, &format!("book {}", book::tell())),
            // None goes back to what the screen really is.
            "sharp" => book::sharpen(nums.first().copied()),
            "focus" => app.blot.focus(nums[0], &app.senses),
            "name" => post(Msg::Named(rest.into())),
            "screen" => post(Msg::ScreenOff(rest == "off")),
            "away" => post(Msg::Away(rest == "on")),
            "display" => post(Msg::Display),
            _ => say(app, &format!("what is {word}")),
        }
    }
    S.with(|s| {
        let mut s = s.borrow_mut();
        if let Some((p, down)) = s.mouse {
            (app.senses.cursor, app.senses.button) = (p, down);
        }
        if let Some(i) = s.idle {
            app.senses.idle = i;
        }
        app.senses.mic |= s.mic;
        if s.said.is_none_or(|t| t.elapsed() > Duration::from_millis(250)) {
            s.said = Some(Instant::now());
            let p = app.blot.position();
            let (act, on) = (&app.blot.act, &app.blot.on);
            say(app, &format!("now {:.0} {:.0} on {on:?} act {act:?} undo {} ball {:?} note {:?} says {:?} played {:?} music {}", p.x, p.y, app.blot.can_undo(), app.blot.ball().map(|b| b.shown()), app.note, app.talk.shown().map(|l| l.text), app.voice.played, app.senses.music.is_some()));
        }
    });
}
