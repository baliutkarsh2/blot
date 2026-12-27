//! The part of the sheet where new creatures are made out of old ones.

use std::time::Instant;

use blot_core::mix::{Recipe, Role, ROLES};
use blot_core::{shapes, v, Rect, Shape, Trick};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

use super::{Page, Sheet, Spot, Sticker, SIDE, TOP};

/// Everything a mixer has to remember.
pub struct Bench {
    pub recipe: Recipe,
    model: Sticker,
    reels: [Sticker; 4],
    note: Option<(&'static str, Instant)>,
    pips: usize,
    turned: f32,
}

pub struct Places {
    pub model: Rect,
    pub words: Rect,
    pub reels: [Rect; 4],
    /// Dice, copy and paste.
    pub buttons: [Rect; 3],
}

const GAP: f32 = 10.0;
const ARROW: f32 = 30.0;

/// Four pickers in a row, or two and two on a narrow sheet.
pub fn places(w: f32, h: f32) -> Places {
    let inner = w - SIDE * 2.0;
    let across = if w >= 540.0 { 4 } else { 2 };
    let button = ((inner - GAP * 2.0) / 3.0).min(136.0);
    let left = (w - button * 3.0 - GAP * 2.0) * 0.5;
    let y = h - 16.0 - 32.0;
    let buttons = [0.0, 1.0, 2.0].map(|n| Rect::new(left + n * (button + GAP), y, left + n * (button + GAP) + button, y + 32.0));
    let wide = (inner - GAP * (across - 1) as f32) / across as f32;
    let tall = (h * 0.24).clamp(96.0, 146.0);
    let rows = 4 / across;
    let first = y - 14.0 - rows as f32 * tall - (rows - 1) as f32 * GAP;
    let reels = [0, 1, 2, 3].map(|n| {
        let (x, y) = (SIDE + (n % across) as f32 * (wide + GAP), first + (n / across) as f32 * (tall + GAP));
        Rect::new(x, y, x + wide, y + tall)
    });
    let words = Rect::new(SIDE, first - if across == 4 { 48.0 } else { 62.0 }, w - SIDE, first - 8.0);
    Places { model: Rect::new(SIDE, TOP + 8.0, w - SIDE, words.y0 - 6.0), words, reels, buttons }
}

fn arrows(r: Rect) -> [Rect; 2] {
    let (y0, y1) = (r.y0 + 20.0, r.y1 - 20.0);
    [Rect::new(r.x0, y0, r.x0 + ARROW, y1), Rect::new(r.x1 - ARROW, y0, r.x1, y1)]
}

impl Bench {
    /// Starts from whoever it is now.
    pub fn new(worn: &'static Shape) -> Bench {
        let recipe = Recipe::parse(worn.name).unwrap_or_else(|| Recipe([shapes::all().iter().position(|s| s == worn).unwrap_or(0); 4]));
        let sticker = |shape, seed| Sticker::new(shape, seed, 0.0, 0.0);
        Bench {
            recipe,
            model: sticker(recipe.shape(), 7),
            reels: ROLES.map(|r| sticker(recipe.of(r), 20 + r as u64)),
            note: None,
            pips: 5,
            turned: 0.0,
        }
    }

    fn words(&self) -> String {
        if let Some((note, _)) = self.note {
            return note.to_string();
        }
        if self.recipe.0.iter().all(|i| *i == self.recipe.0[0]) {
            return format!("{}. Change a part or roll the dice.", self.recipe.describe());
        }
        self.recipe.describe()
    }
}

impl Sheet {
    pub fn places(&self) -> Places {
        places(self.w as f32 / self.k, self.h as f32 / self.k)
    }

    pub fn bench_spot(&self, q: blot_core::V2) -> Spot {
        let at = self.places();
        for (n, r) in at.reels.iter().enumerate() {
            if let Some(way) = arrows(*r).iter().position(|a| a.contains(q)) {
                return Spot::Step(n, way == 1);
            }
            if r.contains(q) {
                return Spot::Reel(n);
            }
        }
        match at.buttons.iter().position(|b| b.contains(q)) {
            Some(n) => [Spot::Dice, Spot::Copy, Spot::Paste][n],
            None if at.model.contains(q) => Spot::Model,
            None => Spot::Nothing,
        }
    }

    fn mix(&mut self, recipe: Recipe) {
        let old = std::mem::replace(&mut self.bench.recipe, recipe);
        let b = &mut self.bench;
        b.note = None;
        for (n, role) in ROLES.into_iter().enumerate() {
            if old.0[n] != recipe.0[n] {
                b.reels[n].wear(recipe.of(role));
            }
        }
        b.model.wear(recipe.shape());
        b.model.hop();
        self.worn = recipe.shape();
        self.wear_at = Some(Instant::now());
        self.stale = true;
    }

    pub fn put(&mut self, role: Role, i: usize) {
        let mut r = self.bench.recipe;
        r.0[role as usize] = i;
        self.mix(r);
    }

    pub fn turn_reel(&mut self, n: usize, on: bool) {
        let all = shapes::all().len();
        self.put(ROLES[n], (self.bench.recipe.0[n] + if on { 1 } else { all - 1 }) % all);
    }

    pub fn wheel(&mut self, turn: f32) {
        self.bench.turned += turn;
        if self.bench.turned.abs() < 1.0 {
            return;
        }
        let on = self.bench.turned < 0.0;
        self.bench.turned = 0.0;
        if let Spot::Reel(n) | Spot::Step(n, _) = self.hot {
            self.turn_reel(n, on);
        }
    }

    pub fn bench_act(&mut self, spot: Spot) {
        match spot {
            Spot::Reel(n) => {
                self.go(Page::Pick(ROLES[n]));
                let i = self.bench.recipe.0[n];
                self.hot = Spot::Tile(self.stickers.iter().position(|t| std::ptr::eq(t.shape, &shapes::all()[i])).unwrap_or(0));
            }
            Spot::Step(n, on) => self.turn_reel(n, on),
            Spot::Dice => {
                let seed = self.opened.elapsed().as_nanos() as u32;
                self.mix(Recipe::random(seed));
                self.bench.pips = (self.bench.pips + (seed / 97 % 5) as usize) % 6 + 1;
            }
            Spot::Copy => {
                let done = copy(self.hwnd, &self.bench.recipe.to_string());
                self.say(if done { "Copied. Send it to a friend." } else { "The clipboard is busy. Try again." });
            }
            Spot::Paste => match paste(self.hwnd).as_deref().and_then(Recipe::find) {
                Some(r) => self.mix(r),
                None => self.say("There is no recipe on the clipboard. One looks like tiger+bunny+dragon+bee."),
            },
            Spot::Model => {
                self.bench.model.blot.perform(if self.frame % 2 == 0 { Trick::Spin } else { Trick::Puddle });
            }
            _ => {}
        }
    }

    fn say(&mut self, note: &'static str) {
        self.bench.note = Some((note, Instant::now()));
        self.stale = true;
    }

    pub fn bench_key(&mut self, key: VIRTUAL_KEY) {
        let held = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        match (key, self.hot) {
            (VK_C, _) if held => self.bench_act(Spot::Copy),
            (VK_V, _) if held => self.bench_act(Spot::Paste),
            (VK_LEFT | VK_RIGHT, Spot::Reel(n) | Spot::Step(n, _)) => {
                self.turn_reel(n, key == VK_RIGHT);
                self.focus(Spot::Reel(n));
            }
            (VK_LEFT | VK_UP, _) => self.move_focus(true),
            (VK_RIGHT | VK_DOWN, _) => self.move_focus(false),
            _ => {}
        }
    }

    /// Moves the five creatures and redraws those that changed.
    pub fn live_bench(&mut self, dt: f32) {
        if self.bench.note.is_some_and(|n| n.1.elapsed().as_secs_f32() > 3.5) {
            self.bench.note = None;
            self.stale = true;
        }
        let at = self.places();
        let unix = 1.0e9 + self.opened.elapsed().as_secs_f64();
        let awake = self.moved.elapsed().as_secs_f32() < 1.2;
        let still = self.keys.then(|| v(0.0, -30.0));
        for n in 0..5 {
            let area = if n == 4 { at.model } else { art(at.reels[n]) };
            let feet = v(area.center().x, area.y1) * self.k;
            let hot = n < 4 && matches!(self.hot, Spot::Reel(m) | Spot::Step(m, _) if m == n);
            let t = if n == 4 { &mut self.bench.model } else { &mut self.bench.reels[n] };
            let cursor = still.unwrap_or((self.pointer - feet) * (1.0 / (self.k * t.zoom.max(0.1))));
            let lively = t.live(dt, if hot { 1.08 } else { 1.0 }, cursor, unix);
            // The large one costs the most, so it moves at half the speed of the rest.
            let every = match (n, lively) {
                (4, true) => 2,
                (4, _) => if awake { 3 } else { 5 },
                (_, true) => 1,
                _ => 8,
            };
            if !self.stale && (self.frame + n) % every == 0 {
                if n == 4 { self.draw_model(at.model) } else { self.draw_reel(n, at.reels[n]) }
                unsafe {
                    let _ = InvalidateRect(Some(self.hwnd), None, false);
                }
            }
        }
    }

    pub fn draw_bench(&mut self) {
        let l = self.look;
        let at = self.places();
        self.draw_model(at.model);
        self.text(&self.bench.words(), at.words, 1, l.text, DT_CENTER | DT_WORDBREAK | DT_END_ELLIPSIS, TOP);
        for n in 0..4 {
            self.draw_reel(n, at.reels[n]);
        }
        let short = at.buttons[0].w() < 110.0;
        let names = if short { ["Dice", "Copy", "Paste"] } else { ["Roll the dice", "Copy recipe", "Paste recipe"] };
        for (n, spot) in [Spot::Dice, Spot::Copy, Spot::Paste].into_iter().enumerate() {
            let mut r = at.buttons[n];
            self.button(r, "", spot);
            if spot == Spot::Dice {
                self.die(v(r.x0 + 20.0, r.center().y));
                r.x0 += 24.0;
            }
            self.text(names[n], r, 1, l.text, DT_CENTER, 0.0);
        }
    }

    /// A little die that shows a new side with every roll.
    fn die(&mut self, c: blot_core::V2) {
        let l = self.look;
        self.pill(Rect::new(c.x - 8.0, c.y - 8.0, c.x + 8.0, c.y + 8.0), 4.0, l.pick);
        let n = self.bench.pips;
        let spots = [(0.0, 0.0, n % 2 == 1), (-1.0, -1.0, n > 1), (1.0, 1.0, n > 1), (1.0, -1.0, n > 3), (-1.0, 1.0, n > 3), (-1.0, 0.0, n == 6), (1.0, 0.0, n == 6)];
        for (x, y, on) in spots {
            if on {
                let p = c + v(x, y) * 4.2;
                self.pill(Rect::new(p.x - 1.5, p.y - 1.5, p.x + 1.5, p.y + 1.5), 1.5, l.on_pick);
            }
        }
    }

    fn draw_model(&mut self, r: Rect) {
        let k = self.k;
        self.fill(0, (TOP * k) as i32, self.w, (r.y1 * k) as i32 + 4, self.look.paper);
        let t = &mut self.bench.model;
        t.fit(&mut self.painter, &mut self.canvas, Rect::new(r.x0 + 8.0, r.y0 + 8.0, r.x1 - 8.0, r.y1 - 8.0), 2.7);
        let (shot, zoom, low) = (t.shot(), t.zoom * t.pop.max(0.0), t.low);
        let feet = v(r.center().x, r.y1 - 8.0 - low * zoom);
        self.portrait(&shot, feet, zoom, r.w() * 0.5, 2.0, [0, (TOP * k) as i32, self.w, (r.y1 * k) as i32 + 4]);
    }

    fn draw_reel(&mut self, n: usize, r: Rect) {
        let (k, l) = (self.k, self.look);
        let hot = matches!(self.hot, Spot::Reel(m) | Spot::Step(m, _) if m == n);
        self.fill(((r.x0 - 3.0) * k) as i32, ((r.y0 - 3.0) * k) as i32, ((r.x1 + 3.0) * k) as i32, ((r.y1 + 3.0) * k) as i32, l.paper);
        if hot && self.keys {
            self.pill(r.grow(2.0), 14.0, l.pick);
        }
        self.pill(r, 12.0, if hot { l.hover } else { l.button });
        self.text(["Body", "Head", "Tail", "Coat"][n], Rect::new(r.x0, r.y0 + 3.0, r.x1, r.y0 + 21.0), 2, l.soft, DT_CENTER, 0.0);
        let area = art(r);
        let t = &mut self.bench.reels[n];
        t.fit(&mut self.painter, &mut self.canvas, area, 0.95);
        let (shot, zoom, low, name) = (t.shot(), t.zoom * t.pop.max(0.0), t.low, t.shape.name);
        let clip = [(area.x0 - 4.0) * k, (r.y0 + 2.0) * k, (area.x1 + 4.0) * k, (r.y1 - 18.0) * k].map(|x| x as i32);
        self.portrait(&shot, v(area.center().x, area.y1 - low * zoom), zoom, area.w() * 0.5, 0.0, clip);
        for (way, a) in arrows(r).into_iter().enumerate() {
            let lit = self.hot == Spot::Step(n, way == 1);
            self.text(["\u{2039}", "\u{203a}"][way], a, 0, if lit { l.text } else { l.soft }, DT_CENTER, 0.0);
        }
        self.text(name, Rect::new(r.x0 + 4.0, r.y1 - 22.0, r.x1 - 4.0, r.y1 - 4.0), 2, l.text, DT_CENTER | DT_END_ELLIPSIS, 0.0);
    }
}

/// Where the creature stands inside a picker.
fn art(r: Rect) -> Rect {
    Rect::new(r.x0 + ARROW, r.y0 + 24.0, r.x1 - ARROW, r.y1 - 28.0)
}

/// Closes the clipboard again when it goes out of scope.
struct Clipboard;

impl Clipboard {
    fn open(w: HWND) -> Option<Clipboard> {
        unsafe { OpenClipboard(Some(w)) }.ok().map(|_| Clipboard)
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

pub fn copy(w: HWND, text: &str) -> bool {
    let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let Some(_open) = Clipboard::open(w) else { return false };
    unsafe {
        let Ok(room) = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2) else { return false };
        let to = GlobalLock(room).cast::<u16>();
        if to.is_null() {
            return false;
        }
        std::ptr::copy_nonoverlapping(text.as_ptr(), to, text.len());
        let _ = GlobalUnlock(room);
        EmptyClipboard().is_ok() && SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(room.0))).is_ok()
    }
}

/// Only looks at the start of long texts.
fn paste(w: HWND) -> Option<String> {
    let _open = Clipboard::open(w)?;
    unsafe {
        let held = HGLOBAL(GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?.0);
        let from = GlobalLock(held).cast::<u16>();
        if from.is_null() {
            return None;
        }
        let len = (GlobalSize(held) / 2).min(1000);
        let text = std::slice::from_raw_parts(from, len);
        let text = String::from_utf16_lossy(text.split(|c| *c == 0).next().unwrap_or_default());
        let _ = GlobalUnlock(held);
        Some(text)
    }
}
