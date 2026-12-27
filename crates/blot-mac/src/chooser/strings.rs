//! Lets a test use the window without a hand. Not part of the app that people get.

use std::time::Duration;

use blot_core::{shapes, Rect};
use objc2::AnyThread;
use objc2_app_kit::*;
use objc2_foundation::*;

use super::*;

/// What pictures have cost so far, small ones and large ones.
#[derive(Default)]
pub struct Cost([(u32, Duration); 2]);

impl Cost {
    pub fn add(&mut self, large: bool, t: Duration) {
        let c = &mut self.0[large as usize];
        *c = (c.0 + 1, c.1 + t);
    }
    fn say(&self) -> String {
        self.0.map(|(n, t)| format!("{n} at {:.2} ms", t.as_secs_f32() * 1000.0 / n.max(1) as f32)).join(" and ")
    }
}

fn who(name: &str) -> Option<usize> {
    shapes::all().iter().position(|s| s.name.eq_ignore_ascii_case(name))
}

fn spot(what: &str) -> Option<Spot> {
    let (word, n) = what.split_once(' ').unwrap_or((what, ""));
    let n = n.parse().unwrap_or(0);
    Some(match word {
        "reel" => Spot::Reel(n),
        "less" => Spot::Step(n, false),
        "more" => Spot::Step(n, true),
        "dice" => Spot::Dice,
        "copy" => Spot::Copy,
        "paste" => Spot::Paste,
        "back" => Spot::Back,
        "mix" => Spot::Mix,
        "surprise" => Spot::Surprise,
        "model" => Spot::Model,
        _ => Spot::Tile(who(what)?),
    })
}

/// Where something is on the screen, counted down from its top left corner.
fn place(o: &Open, spot: Spot) -> Option<String> {
    let p = &o.parts;
    let (board, r): (&NSView, NSRect) = match spot {
        Spot::Model => (&p.bench, ns(o.sheet.places().model)),
        Spot::Step(n, more) if n < 4 => (&p.bench, ns(sheet::arrows(o.sheet.places().reels[n])[more as usize])),
        Spot::Back | Spot::Mix | Spot::Surprise => return Some("in the toolbar".into()),
        spot => {
            let (page, r) = o.around(spot)?;
            (if page == Page::Mix { &p.bench } else { &p.grid }, r)
        }
    };
    let r = p.win.convertRectToScreen(board.convertRect_toView(r, None));
    let tall = NSScreen::screens(p.win.mtm()).firstObject()?.frame().size.height;
    Some(format!("{:.0} {:.0}", r.mid().x, tall - r.mid().y))
}

/// Draws the whole window into a file, twice as sharp if the screen is not.
fn photo(p: &Parts, file: &str) -> Option<()> {
    let board = p.win.contentView()?;
    let size = board.bounds().size;
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            size.width as isize * 2,
            size.height as isize * 2,
            8,
            4,
            true,
            false,
            NSCalibratedRGBColorSpace,
            0,
            0,
        )
    }?;
    rep.setSize(size);
    board.cacheDisplayInRect_toBitmapImageRep(board.bounds(), &rep);
    let png = unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
    std::fs::write(file, png.to_vec()).ok()
}

pub fn order(text: &str, say: impl Fn(&str)) {
    let (word, rest) = text.split_once(' ').unwrap_or((text, ""));
    let Some(p) = with(|o| o.parts.clone()) else { return say("chooser is closed") };
    match word {
        "type" => {
            if let Some(f) = field() {
                f.setStringValue(&NSString::from_str(rest));
                typed();
            }
        }
        "hover" => {
            let mid = with(|o| {
                let r: Option<Rect> = match spot(rest)? {
                    Spot::Tile(who) => o.sheet.rect(who),
                    Spot::Reel(n) => Some(o.sheet.places().reels[n]),
                    _ => None,
                };
                r.map(|r| r.center())
            });
            change(|s| s.point(mid.flatten()));
        }
        "press" => match spot(rest) {
            Some(spot) => change(|s| s.act(spot)),
            None => say("chooser has no such thing"),
        },
        "key" => {
            let all = [Key::Left, Key::Right, Key::Up, Key::Down, Key::Home, Key::End, Key::PageUp, Key::PageDown, Key::Enter, Key::Tab, Key::BackTab, Key::Escape];
            if let Some(key) = all.into_iter().find(|k| format!("{k:?}").eq_ignore_ascii_case(rest)) {
                change(|s| s.key(key));
            }
        }
        "show" => {
            change(|s| s.point(None));
            if let Some(Spot::Tile(who)) = spot(rest) {
                change(|s| s.show(who));
            }
        }
        "where" => {
            let at = spot(rest).and_then(|s| with(|o| place(o, s)).flatten());
            say(&format!("chooser where {}", at.unwrap_or("nowhere".into())));
        }
        "sharp" => {
            with(|o| {
                o.k = rest.parse().unwrap_or(1.0);
                o.sheet.forget();
            });
            p.bench.setNeedsDisplay(true);
            p.grid.setNeedsDisplay(true);
            wake();
        }
        "photo" => say(if photo(&p, rest).is_some() { "chooser photo taken" } else { "chooser has no photo" }),
        "size" => {
            let n: Vec<f64> = rest.split(' ').filter_map(|n| n.parse().ok()).collect();
            p.win.setContentSize(NSSize::new(n[0], n[1]));
        }
        _ => {}
    }
    let first = p.win.firstResponder().map(|r| r.class().name().to_string_lossy().into_owned());
    let (key, active, paused) = (p.win.isKeyWindow(), NSApplication::sharedApplication(p.win.mtm()).isActive(), p.link.isPaused());
    if let Some(text) = with(|o| {
        let s = &o.sheet;
        let made = o.pics.iter().flatten().count();
        let (page, hot, worn, shown) = (s.page, s.hot, s.worn.name, s.grid.tiles.len());
        format!("page {page:?} hot {hot:?} worn {worn} recipe {} shown {shown} scroll {:.0} made {made} k {} dark {} paused {paused} key {key} active {active} first {first:?} cost {}", s.recipe, s.scroll, o.k, o.dark, o.cost.say())
    }) {
        say(&format!("chooser {text}"));
    }
}
