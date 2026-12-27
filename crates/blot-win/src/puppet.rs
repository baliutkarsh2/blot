//! Test strings. Orders come from a text file, and the pretend mouse exists only
//! in here, so the real one is never touched.

use std::cell::RefCell;
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use blot_core::{shapes, v, Music, Prank, TRICKS, V2};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;

use crate::app::{post, with_app, App, Msg, BALL, SHAPES};
use crate::menu;

#[derive(Default)]
struct Strings {
    mouse: Option<(V2, bool)>,
    /// Strokes across the body until this moment.
    petting: Option<Instant>,
    idle: Option<f32>,
    typed: bool,
    /// Pretend music.
    beat: Option<Music>,
    /// Types this many keys a second.
    keys: f32,
    key: f32,
    cpu: Option<(Instant, u64, u64)>,
    said: Option<Instant>,
    log: Option<std::fs::File>,
    load: f32,
    rate: f32,
    laps: String,
    dark: Option<bool>,
    /// Files to drag over it next, and how far from its middle.
    drags: Vec<(String, V2, Vec<PathBuf>)>,
    dpi: Option<u32>,
}

thread_local!(static S: RefCell<Strings> = RefCell::default());
thread_local!(static LAPS: RefCell<([f32; 6], Option<Instant>)> = RefCell::default());

/// Adds the time since the last lap to one slot, or just restarts the watch.
pub fn lap(slot: Option<usize>) {
    LAPS.with(|l| {
        let (sums, since) = &mut *l.borrow_mut();
        let now = Instant::now();
        if let (Some(i), Some(t)) = (slot, *since) {
            sums[i] += (now - t).as_secs_f32() * 1000.0;
        }
        *since = Some(now);
    });
}

/// The theme a test asked for, if any. The real setting is left alone.
pub fn theme() -> Option<bool> {
    S.with(|s| s.borrow().dark)
}

/// Pretends that the screen has another scale, for the diary only.
pub fn dpi() -> Option<u32> {
    S.with(|s| s.borrow().dpi)
}

fn data_object(paths: &[PathBuf]) -> Result<IDataObject> {
    unsafe {
        let ids: Vec<_> = paths.iter().map(|p| ILCreateFromPathW(&HSTRING::from(p.as_os_str())) as *const _).collect();
        let all = SHCreateShellItemArrayFromIDLists(&ids)?;
        all.BindToHandler(None, &BHID_DataObject)
    }
}

pub fn orders(app: &mut App) {
    let file = app.store.home.join("orders.txt");
    let Ok(text) = std::fs::read_to_string(&file) else { return };
    let _ = std::fs::remove_file(&file);
    let scale = app.eyes.scale;
    for line in text.lines() {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let nums: Vec<f32> = rest.split(' ').filter_map(|n| n.parse().ok()).collect();
        let me = app.blot.position();
        S.with(|s| {
            let mut s = s.borrow_mut();
            match word {
                "mouse" => s.mouse = Some((v(nums[0], nums[1]) * (1.0 / scale), s.mouse.is_some_and(|m| m.1))),
                "near" => s.mouse = Some((me + v(nums[0], nums[1]), s.mouse.is_some_and(|m| m.1))),
                "press" => {
                    let p = s.mouse.map_or(me, |m| m.0);
                    s.mouse = Some((p, true));
                    post(Msg::Press((p.x * scale) as i32, (p.y * scale) as i32));
                }
                "release" => {
                    s.mouse = s.mouse.map(|m| (m.0, false));
                    post(Msg::Release);
                }
                "pet" => s.petting = Some(Instant::now() + std::time::Duration::from_secs_f32(nums[0])),
                "idle" => s.idle = Some(nums[0]),
                "type" => s.typed = true,
                "dpi" => s.dpi = Some(nums[0] as u32),
                "keys" => s.keys = nums[0],
                "beat" => s.beat = (nums[0] > 0.0).then(|| Music { beats: 0.0, period: 60.0 / nums[0], power: 0.7 }),
                "real" => *s = Strings { log: s.log.take(), ..Default::default() },
                _ => {}
            }
        });
        match word {
            "list" => {
                for w in &app.senses.windows {
                    say(app, &format!("win {} {:?} focus {}", w.app, w.rect, app.senses.focus == Some(w.id)));
                }
                for l in app.senses.ledges() {
                    say(app, &format!("ledge {l:?}"));
                }
            }
            "nap" => app.blot.nap(),
            "ball" => post(Msg::Pick(BALL)),
            "throw" => app.blot.throw_ball(v(nums[0], nums[1]), &app.senses),
            "grab" => {
                if let Some(p) = app.blot.ball().map(|b| b.shown()) {
                    S.with(|s| s.borrow_mut().mouse = Some((p, true)));
                    post(Msg::GrabBall((p.x * scale) as i32, (p.y * scale) as i32));
                }
            }
            "letgo" => {
                S.with(|s| s.borrow_mut().mouse.as_mut().map(|m| m.1 = false));
                post(Msg::DropBall);
            }
            "dance" => app.blot.dance(),
            "focus" => app.blot.focus(nums[0], &app.senses),
            "unfocus" => app.blot.stop_focus(),
            "peek" => {
                app.blot.try_peek();
            }
            "climb" => app.blot.climb(&app.senses),
            "walk" => app.blot.walk_to(nums[0]),
            "trick" => {
                if let Some(t) = TRICKS.iter().find(|t| format!("{t:?}").eq_ignore_ascii_case(rest)) {
                    app.blot.perform(*t);
                }
            }
            "prank" => {
                let p = match rest {
                    "tap" => Prank::Tap,
                    "sit" => Prank::Sit,
                    "prints" => Prank::Prints,
                    _ => Prank::Stare,
                };
                app.blot.prank(p, &app.senses);
            }
            "pick" => {
                // Only what a menu has offered can be picked.
                app.menu();
                post(Msg::Pick(nums[0] as u32));
            }
            "menu" => post(Msg::Menu),
            "choose" => post(Msg::Pick(SHAPES)),
            "wear" => {
                if let Some(k) = shapes::named(rest) {
                    post(Msg::Wear(k));
                }
            }
            "theme" => {
                let dark = rest == "dark";
                S.with(|s| s.borrow_mut().dark = Some(dark));
                menu::theme(if dark { 2 } else { 3 });
            }
            "locked" => post(Msg::Locked(rest == "on")),
            "screen" => post(Msg::ScreenOff(rest == "off")),
            "clip" => post(Msg::Clip),
            "quit" => post(Msg::Quit),
            "hover" | "feed" | "beside" => {
                // "beside 60 0 path" lets go that far from its middle.
                let (by, files) = match word {
                    "beside" => (v(nums[0], nums[1]), rest.splitn(3, ' ').nth(2).unwrap_or("")),
                    _ => (V2::ZERO, rest),
                };
                let paths = files.split('|').map(PathBuf::from).collect();
                S.with(|s| s.borrow_mut().drags.push((word.into(), by, paths)));
            }
            "unhover" => unsafe {
                let _ = app.mouth.DragLeave();
            },
            _ => {}
        }
    }
}

/// Drags files over it the way Windows does, which is never during a frame.
pub fn drag() {
    for (word, by, paths) in S.with(|s| std::mem::take(&mut s.borrow_mut().drags)) {
        let Some((mouth, at)) = with_app(|a| (a.mouth.clone(), (a.blot.position() + by) * a.eyes.scale)) else { return };
        let pt = POINTL { x: at.x as i32, y: at.y as i32 };
        let keys = MODIFIERKEYS_FLAGS(1);
        let mut e = DROPEFFECT_COPY | DROPEFFECT_MOVE;
        let mut said = format!("{word} posted");
        unsafe {
            if let Ok(d) = data_object(&paths) {
                let _ = mouth.DragEnter(&d, keys, pt, &mut e);
                let _ = mouth.DragOver(keys, pt, &mut e);
                said = format!("{word} effect {}", e.0);
                if word != "hover" && e == DROPEFFECT_NONE {
                    let _ = mouth.DragLeave();
                } else if word != "hover" {
                    let _ = mouth.Drop(&d, keys, pt, &mut e);
                }
            } else {
                // What a dragged path looks like when Windows cannot open it.
                post(Msg::Dropped(pt.x, pt.y, paths));
            }
        }
        with_app(|a| say(a, &said));
    }
}

pub fn senses(app: &mut App) {
    let me = app.blot.position();
    S.with(|s| {
        let mut s = s.borrow_mut();
        if let Some(t) = s.petting {
            if Instant::now() < t {
                let w = (app.senses.unix * 14.0).sin() as f32;
                s.mouse = Some((me + v(w * 17.0, -10.0), false));
            } else {
                s.petting = None;
                s.mouse = Some((me + v(260.0, -120.0), false));
            }
        }
        if let Some((p, b)) = s.mouse {
            app.senses.cursor = p;
            app.senses.button = b;
            app.senses.idle = 0.0;
            app.senses.typed = false;
            // Pranks go for the window in use, which in a test is the one being pointed at.
            if let Some(w) = app.senses.window_at(p) {
                app.senses.focus = Some(w.id);
            }
        }
        if let Some(i) = s.idle {
            app.senses.idle = i;
        }
        app.senses.typed |= std::mem::take(&mut s.typed);
        if s.keys > 0.0 {
            s.key += s.keys * app.last.elapsed().as_secs_f32().min(0.4);
            app.senses.typed |= s.key >= 1.0;
            app.senses.idle = 0.0;
            s.key = s.key.fract();
        }
    });
}

/// Pretend music plays along with the real clock.
pub fn music(app: &mut App) {
    S.with(|s| {
        if let Some(m) = &mut s.borrow_mut().beat {
            *m = m.later(app.last.elapsed().as_secs_f32().min(0.4));
            app.senses.music = Some(*m);
        }
    });
}

fn cpu() -> u64 {
    let mut t = [FILETIME::default(); 4];
    let [a, b, c, d] = &mut t;
    unsafe {
        let _ = GetProcessTimes(GetCurrentProcess(), a, b, c, d);
    }
    let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    n(t[2]) + n(t[3])
}

fn say(app: &App, text: &str) {
    S.with(|s| {
        let mut s = s.borrow_mut();
        let home = &app.store.home;
        let log = s.log.get_or_insert_with(|| std::fs::File::create(home.join("log.txt")).unwrap());
        let _ = writeln!(log, "{:.2} {text}", app.senses.unix % 100_000.0);
    });
}

pub fn report(app: &App) {
    let due = S.with(|s| {
        let mut s = s.borrow_mut();
        let now = Instant::now();
        match s.cpu {
            Some((t, c, f)) if now - t > std::time::Duration::from_secs(1) => {
                let secs = (now - t).as_secs_f32();
                let used = cpu();
                let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
                s.load = (used - c) as f32 / 1.0e7 / secs / cores * 100.0;
                s.rate = (app.frames - f) as f32 / secs;
                let frames = (app.frames - f).max(1) as f32;
                LAPS.with(|l| {
                    s.laps = l.borrow().0.iter().map(|t| format!("{:.2} ", t / frames)).collect();
                    l.borrow_mut().0 = [0.0; 6];
                });
                s.cpu = Some((now, used, app.frames));
            }
            None => s.cpu = Some((now, cpu(), app.frames)),
            _ => {}
        }
        let due = s.said.is_none_or(|t| now - t > std::time::Duration::from_millis(100));
        if due {
            s.said = Some(now);
        }
        due
    });
    if due {
        let p = app.blot.position() * app.eyes.scale;
        let ball = app.blot.ball().map_or("none".into(), |b| {
            let q = b.shown() * app.eyes.scale;
            format!("{:.0} {:.0} on {:?} keeper {:?} asleep {}", q.x, q.y, b.on, b.keeper, b.asleep)
        });
        let (load, rate, laps) = S.with(|s| (s.borrow().load, s.borrow().rate, s.borrow().laps.clone()));
        say(
            app,
            &format!(
                "at {:.0} {:.0} as {} act {:?} on {:?} cpu {load:.2} fps {rate:.0} wins {} mic {} meals {} laps {laps} ball {ball}",
                p.x,
                p.y,
                app.blot.shape().name,
                app.blot.act,
                app.blot.on,
                app.senses.windows.len(),
                app.senses.mic,
                app.blot.mind.meals
            ),
        );
    }
}
