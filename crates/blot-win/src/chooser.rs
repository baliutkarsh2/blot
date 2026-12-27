//! A sheet of stickers, one for everything Blot can turn into. All of it is
//! thrown away when it closes, so it costs nothing the rest of the time.

mod bench;

use std::cell::RefCell;
use std::time::Instant;

use bench::Bench;
use blot_core::mix::Role;
use blot_core::paint::{Canvas, Painter};
use blot_core::{shapes, v, Act, Blot, Mind, Rect, Screen, Senses, Shape, Shot, Trick, PACKS, V2};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::app::{post, Msg};

// Sizes in the units of an unscaled screen.
const TILE_W: f32 = 104.0;
const ART_H: f32 = 100.0;
const TILE_H: f32 = 124.0;
const SIDE: f32 = 18.0;
const TOP: f32 = 58.0;
const HEADING: f32 = 34.0;
const FEET: f32 = 89.0;
const ZOOM: f32 = 0.88;
const EDGE: f32 = 2.6;

const FRAME: usize = 1;

thread_local!(static SHEET: RefCell<Option<Sheet>> = const { RefCell::new(None) });

#[derive(Clone, Copy)]
struct Look {
    dark: bool,
    paper: u32,
    line: u32,
    text: u32,
    soft: u32,
    pick: u32,
    on_pick: u32,
    button: u32,
    hover: u32,
}

const LIGHT: Look = Look {
    dark: false,
    paper: 0xe9e6de,
    line: 0xd3cfc4,
    text: 0x24232c,
    soft: 0x6b6875,
    pick: 0x2b3591,
    on_pick: 0xffffff,
    button: 0xfaf9f6,
    hover: 0xffffff,
};
const DARK: Look = Look {
    dark: true,
    paper: 0x24252d,
    line: 0x3b3d49,
    text: 0xf0eff4,
    soft: 0xa7a5b4,
    pick: 0xb9c2ff,
    on_pick: 0x191a22,
    button: 0x363844,
    hover: 0x434656,
};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Spot {
    Nothing,
    Tile(usize),
    Surprise,
    Mix,
    Back,
    Thumb,
    // The mixer.
    Model,
    Reel(usize),
    Step(usize, bool),
    Dice,
    Copy,
    Paste,
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    /// Everyone.
    All,
    Mix,
    /// Everyone again, to pick one for the mixer.
    Pick(Role),
}

/// One sticker, with a creature living on it.
struct Sticker {
    shape: &'static Shape,
    x: f32,
    y: f32,
    blot: Blot,
    pop: f32,
    pop_v: f32,
    /// How large it is drawn and how far below its feet it reaches, once known.
    zoom: f32,
    low: f32,
}

impl Sticker {
    fn new(shape: &'static Shape, seed: u64, x: f32, y: f32) -> Sticker {
        let senses = stage();
        let mut blot = Blot::wake(Mind::new(seed, senses.unix), &senses);
        blot.wear(shape);
        blot.act = FOREVER;
        Sticker { shape, x, y, blot, pop: 0.0, pop_v: 0.0, zoom: 0.0, low: 0.0 }
    }

    fn wear(&mut self, shape: &'static Shape) {
        self.shape = shape;
        self.blot.wear(shape);
        (self.pop, self.pop_v, self.zoom) = (0.8, 5.0, 0.0);
    }

    fn hop(&mut self) {
        self.blot.perform(Trick::Hop);
        self.blot.act = Act::Do { trick: Trick::Hop, mini: true };
    }

    /// Says whether it moved enough to be worth drawing.
    fn live(&mut self, dt: f32, goal: f32, cursor: V2, unix: f64) -> bool {
        self.pop_v += ((goal - self.pop) * 420.0 - self.pop_v * 22.0) * dt;
        self.pop += self.pop_v * dt;
        let springy = (goal - self.pop).abs() > 0.003 || self.pop_v.abs() > 0.03;
        self.blot.tick(dt, &Senses { cursor, unix, ..stage() });
        self.blot.events();
        if !matches!(self.blot.act, Act::Do { .. } | Act::Pet | Act::Rest { .. }) {
            self.blot.act = FOREVER;
        }
        springy || !matches!(self.blot.act, Act::Rest { .. })
    }

    fn shot(&self) -> Shot {
        let mut shot = self.blot.shot();
        shot.shadow = 0.0;
        shot.drops.clear();
        shot
    }

    /// Finds the size at which it fills this much room when it stands still.
    fn fit(&mut self, painter: &mut Painter, c: &mut Canvas, room: Rect, most: f32) {
        if self.zoom > 0.0 {
            return;
        }
        let mut still = Sticker::new(self.shape, 1, 0.0, 0.0);
        for _ in 0..30 {
            still.live(1.0 / 60.0, 1.0, v(0.0, -30.0), 1.0e9);
        }
        painter.draw(&still.shot(), 1.0, c);
        let solid: Vec<usize> = (0..c.px.len()).filter(|i| c.px[*i] >> 24 > 60).collect();
        let (first, last) = (solid.first().map_or(0, |i| i / c.w), solid.last().map_or(1, |i| i / c.w + 1));
        self.low = (c.y + last as i32) as f32;
        self.zoom = (room.h() / (last - first) as f32).min(room.w() / c.w as f32).clamp(0.2, most);
    }
}

struct Sheet {
    hwnd: HWND,
    look: Look,
    k: f32,
    w: i32,
    h: i32,
    dc: HDC,
    bmp: HBITMAP,
    bits: *mut u32,
    fonts: [HFONT; 3],
    stickers: Vec<Sticker>,
    headings: Vec<(&'static str, f32)>,
    cols: usize,
    tall: f32,
    scroll: f32,
    scroll_to: f32,
    hot: Spot,
    down: Spot,
    grab: f32,
    keys: bool,
    worn: &'static Shape,
    painter: Painter,
    canvas: Canvas,
    far: Vec<u16>,
    frame: usize,
    opened: Instant,
    last: Instant,
    stale: bool,
    pointer: V2,
    moved: Instant,
    was_down: bool,
    before: HWND,
    page: Page,
    bench: Bench,
    /// Blot changes a moment after the last change, not at every step.
    wear_at: Option<Instant>,
}

pub fn is_open() -> bool {
    SHEET.with(|s| s.try_borrow().map_or(true, |s| s.is_some()))
}

pub fn close() {
    let taken = SHEET.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.take()));
    if let Some(mut s) = taken {
        s.wear_now();
        unsafe {
            let give_back = GetForegroundWindow() == s.hwnd && IsWindow(Some(s.before)).as_bool();
            let _ = DestroyWindow(s.hwnd);
            if give_back {
                let _ = SetForegroundWindow(s.before);
            }
        }
    }
}

/// Opens the sheet close to `near`, given in real pixels.
pub fn open(near: POINT, worn: &'static Shape) {
    if is_open() {
        close();
    }
    if let Ok(s) = Sheet::new(near, worn) {
        let hwnd = s.hwnd;
        SHEET.with(|c| *c.borrow_mut() = Some(s));
        with(|s| s.draw());
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
            SetTimer(Some(hwnd), FRAME, 16, None);
        }
    }
}

fn with(f: impl FnOnce(&mut Sheet)) {
    SHEET.with(|c| {
        if let Some(s) = c.try_borrow_mut().ok().as_mut().and_then(|s| s.as_mut()) {
            f(s);
        }
    });
}

pub unsafe extern "system" fn on_sheet(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    let at = || v((b.0 & 0xffff) as i16 as f32, (b.0 >> 16 & 0xffff) as i16 as f32);
    match m {
        WM_TIMER => {
            let mut done = false;
            with(|s| done = s.step());
            if done {
                close();
            }
        }
        WM_PAINT => {
            let mut p = PAINTSTRUCT::default();
            unsafe {
                let dc = BeginPaint(w, &mut p);
                with(|s| {
                    let _ = BitBlt(dc, 0, 0, s.w, s.h, Some(s.dc), 0, 0, SRCCOPY);
                });
                let _ = EndPaint(w, &p);
            }
        }
        WM_ERASEBKGND => return LRESULT(1),
        #[cfg(not(feature = "puppet"))]
        WM_ACTIVATE if a.0 & 0xffff == WA_INACTIVE as usize => close(),
        WM_LBUTTONDOWN => {
            unsafe { SetCapture(w) };
            with(|s| s.press(at()));
        }
        WM_LBUTTONUP => {
            with(|s| s.release(at()));
            let _ = unsafe { ReleaseCapture() };
        }
        #[cfg(feature = "puppet")]
        WM_MOUSEMOVE => with(|s| s.pointer = at()),
        WM_MOUSEWHEEL => {
            let turn = (a.0 >> 16 & 0xffff) as i16 as f32 / 120.0;
            with(|s| if s.page == Page::Mix { s.wheel(turn) } else { s.scroll_by(-turn * TILE_H * 0.8) });
        }
        WM_KEYDOWN => {
            let key = VIRTUAL_KEY(a.0 as u16);
            if key == VK_ESCAPE {
                let mut stay = false;
                with(|s| stay = s.back());
                if !stay {
                    close();
                }
            } else {
                with(|s| s.key(key));
            }
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => close(),
        WM_SETTINGCHANGE => with(|s| {
            s.look = theme();
            s.stale = true;
        }),
        WM_CLOSE => close(),
        _ => return unsafe { DefWindowProcW(w, m, a, b) },
    }
    LRESULT(0)
}

pub(crate) fn is_dark() -> bool {
    theme().dark
}

fn theme() -> Look {
    #[cfg(feature = "puppet")]
    if let Some(dark) = crate::puppet::theme() {
        return if dark { DARK } else { LIGHT };
    }
    let (mut light, mut size) = (1u32, 4u32);
    unsafe {
        let _ = RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut light as *mut _ as *mut _),
            Some(&mut size),
        );
    }
    if light == 0 {
        DARK
    } else {
        LIGHT
    }
}

/// How many stickers fit side by side, and how tall the window should be.
fn fit(work_w: f32, work_h: f32) -> (usize, f32) {
    let cols = ((work_w - 60.0 - SIDE * 2.0) / TILE_W).floor().clamp(2.0, 6.0) as usize;
    (cols, (work_h - 40.0).clamp(200.0, 620.0))
}

/// Above if there is room, otherwise beside it, and always fully on screen.
pub(crate) fn beside(near: V2, w: f32, h: f32, work: Rect) -> V2 {
    let mut p = v(near.x - w * 0.5, near.y - 80.0 - h);
    if p.y < work.y0 + 8.0 {
        let right = near.x + 80.0;
        let left = near.x - 80.0 - w;
        p = v(if right + w < work.x1 - 8.0 { right } else { left }, near.y - h * 0.6);
    }
    v(
        p.x.min(work.x1 - w - 12.0).max(work.x0 + 12.0),
        p.y.min(work.y1 - h - 12.0).max(work.y0 + 12.0),
    )
}

/// Where every sticker and heading goes, and how tall that makes the sheet.
fn lay_out(cols: usize) -> (Vec<(&'static Shape, f32, f32)>, Vec<(&'static str, f32)>, f32) {
    let (mut tiles, mut headings, mut y) = (Vec::new(), Vec::new(), 0.0);
    for pack in PACKS {
        let members: Vec<_> = shapes::all().iter().filter(|s| s.pack == pack).collect();
        if members.is_empty() {
            continue;
        }
        headings.push((pack.name(), y));
        y += HEADING;
        for (i, s) in members.iter().enumerate() {
            tiles.push((*s, SIDE + (i % cols) as f32 * TILE_W, y + (i / cols) as f32 * TILE_H));
        }
        y += members.len().div_ceil(cols) as f32 * TILE_H + 6.0;
    }
    (tiles, headings, y + 10.0)
}

/// A little stage of its own, with its feet at the origin.
pub(crate) fn stage() -> Senses {
    let room = Rect::new(-400.0, -600.0, 400.0, 0.0);
    Senses { unix: 1.0e9, hour: 14.0, cursor: v(0.0, -30.0), screens: vec![Screen { full: room, work: room }], ..Default::default() }
}

const FOREVER: Act = Act::Rest { dur: 1.0e9 };

impl Sheet {
    fn new(near: POINT, worn: &'static Shape) -> Result<Sheet> {
        let before = unsafe { GetForegroundWindow() };
        let (k, work) = unsafe {
            let m = MonitorFromPoint(near, MONITOR_DEFAULTTONEAREST);
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(m, &mut i);
            (x as f32 / 96.0, i.rcWork)
        };
        let unit = |n: i32| n as f32 / k;
        let work = Rect::new(unit(work.left), unit(work.top), unit(work.right), unit(work.bottom));
        let (cols, h) = fit(work.w(), work.h());
        let w = SIDE * 2.0 + cols as f32 * TILE_W;
        let at = beside(v(unit(near.x), unit(near.y)), w, h, work) * k;
        let (w, h) = ((w * k) as i32, (h * k) as i32);
        let look = theme();
        let (hwnd, dc, bmp, bits) = unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                w!("BlotSheet"),
                w!("What should Blot be?"),
                WS_POPUP,
                at.x as i32,
                at.y as i32,
                w,
                h,
                None,
                None,
                None,
                None,
            )?;
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as *const _, 4);
            let dark = BOOL::from(look.dark);
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as *const _, 4);
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            SelectObject(dc, bmp.into());
            SetBkMode(dc, TRANSPARENT);
            (hwnd, dc, bmp, bits.cast())
        };
        let font = |size: f32, weight: i32| unsafe {
            CreateFontW(
                -(size * k).round() as i32,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                DEFAULT_PITCH.0 as u32,
                w!("Segoe UI"),
            )
        };
        let (tiles, headings, tall) = lay_out(cols);
        let stickers = tiles.into_iter().enumerate().map(|(i, (shape, x, y))| Sticker::new(shape, i as u64 + 1, x, y)).collect();
        let now = Instant::now();
        let mut s = Sheet {
            hwnd,
            look,
            k,
            w,
            h,
            dc,
            bmp,
            bits,
            fonts: [font(18.0, 600), font(13.0, 600), font(12.0, 400)],
            stickers,
            headings,
            cols,
            tall,
            scroll: 0.0,
            scroll_to: 0.0,
            hot: Spot::Nothing,
            down: Spot::Nothing,
            grab: 0.0,
            keys: false,
            worn,
            painter: Painter::default(),
            canvas: Canvas::default(),
            far: Vec::new(),
            frame: 0,
            opened: now,
            last: now,
            stale: true,
            pointer: v(-1.0, -1.0),
            moved: now,
            was_down: true,
            before,
            page: if worn.name.contains('+') { Page::Mix } else { Page::All },
            bench: Bench::new(worn),
            wear_at: None,
        };
        // Opens with the one it wears now in view.
        if let Some(i) = s.stickers.iter().position(|t| t.shape == worn) {
            s.show_tile(i);
            s.scroll = s.scroll_to;
        }
        Ok(s)
    }

    fn view(&self) -> f32 {
        self.h as f32 / self.k - TOP
    }

    fn scroll_by(&mut self, d: f32) {
        self.scroll_to = (self.scroll_to + d).clamp(0.0, (self.tall - self.view()).max(0.0));
    }

    fn show_tile(&mut self, i: usize) {
        let (y, view) = (self.stickers[i].y, self.view());
        if y - HEADING < self.scroll_to {
            self.scroll_by(y - HEADING - self.scroll_to);
        } else if y + TILE_H + 8.0 > self.scroll_to + view {
            self.scroll_by(y + TILE_H + 8.0 - self.scroll_to - view);
        }
    }

    fn surprise(&self) -> Rect {
        let w = self.w as f32 / self.k;
        Rect::new(w - SIDE - if self.cols > 3 { 118.0 } else { 80.0 }, 14.0, w - SIDE, 44.0)
    }

    /// The button for the mixer, or the one that leads back out of it.
    fn way(&self) -> (Rect, Spot, &'static str) {
        if self.page != Page::All {
            return (Rect::new(SIDE, 14.0, SIDE + 68.0, 44.0), Spot::Back, "Back");
        }
        let (x, wide) = (self.surprise().x0 - 8.0, self.cols > 3);
        (Rect::new(x - if wide { 118.0 } else { 48.0 }, 14.0, x, 44.0), Spot::Mix, if wide { "Mix your own" } else { "Mix" })
    }

    fn go(&mut self, page: Page) {
        self.page = page;
        self.stale = true;
        (self.hot, self.down) = (Spot::Nothing, Spot::Nothing);
        let chosen = self.chosen();
        if let (true, Some(i)) = (page != Page::Mix, self.stickers.iter().position(|t| std::ptr::eq(t.shape, chosen))) {
            self.show_tile(i);
            self.scroll = self.scroll_to;
        }
    }

    /// One page back. Says whether there was one.
    fn back(&mut self) -> bool {
        let to = match self.page {
            Page::All => return false,
            Page::Mix => Page::All,
            Page::Pick(_) => Page::Mix,
        };
        self.go(to);
        true
    }

    /// The one that is marked on this page.
    fn chosen(&self) -> &'static Shape {
        match self.page {
            Page::Pick(role) => self.bench.recipe.of(role),
            _ => self.worn,
        }
    }

    fn wear_now(&mut self) {
        if self.wear_at.take().is_some() {
            post(Msg::Wear(self.worn));
        }
    }

    fn thumb(&self) -> Option<Rect> {
        let (w, view) = (self.w as f32 / self.k, self.view());
        (self.tall > view).then(|| {
            let len = (view * view / self.tall).max(36.0);
            let y = TOP + 4.0 + (view - 8.0 - len) * self.scroll / (self.tall - view);
            Rect::new(w - 11.0, y, w - 5.0, y + len)
        })
    }

    fn spot(&self, p: V2) -> Spot {
        let q = p * (1.0 / self.k);
        if self.page == Page::All && self.surprise().contains(q) {
            return Spot::Surprise;
        }
        let (way, spot, _) = self.way();
        if way.contains(q) {
            return spot;
        }
        if q.y < TOP || q.y * self.k >= self.h as f32 {
            return Spot::Nothing;
        }
        if self.page == Page::Mix {
            return self.bench_spot(q);
        }
        if self.thumb().is_some_and(|t| t.grow(5.0).contains(q)) {
            return Spot::Thumb;
        }
        let q = q + v(0.0, self.scroll - TOP);
        self.stickers
            .iter()
            .position(|t| Rect::new(t.x, t.y, t.x + TILE_W, t.y + TILE_H).contains(q))
            .map_or(Spot::Nothing, Spot::Tile)
    }

    fn press(&mut self, p: V2) {
        self.down = self.spot(p);
        self.grab = p.y;
        self.keys = false;
        self.stale = true;
    }

    fn release(&mut self, p: V2) {
        let down = std::mem::replace(&mut self.down, Spot::Nothing);
        self.stale = true;
        if down == self.spot(p) {
            self.act(down);
        }
    }

    fn act(&mut self, spot: Spot) {
        match spot {
            Spot::Tile(i) => self.choose(i),
            Spot::Surprise => self.anyone(),
            Spot::Mix => {
                self.bench = Bench::new(self.worn);
                self.go(Page::Mix);
            }
            Spot::Back => {
                self.back();
            }
            spot => self.bench_act(spot),
        }
    }

    fn choose(&mut self, i: usize) {
        if let Page::Pick(role) = self.page {
            let shape = self.stickers[i].shape;
            self.go(Page::Mix);
            self.put(role, shapes::all().iter().position(|s| std::ptr::eq(s, shape)).unwrap_or(0));
            self.hot = Spot::Reel(role as usize);
            return;
        }
        self.wear_at = None;
        self.worn = self.stickers[i].shape;
        self.stickers[i].pop_v += 7.0;
        self.stickers[i].blot.perform(Trick::Spin);
        post(Msg::Wear(self.worn));
    }

    fn anyone(&mut self) {
        let n = self.stickers.len();
        let mut i = (self.opened.elapsed().as_nanos() / 97 % n as u128) as usize;
        if self.stickers[i].shape == self.worn {
            i = (i + 1) % n;
        }
        self.choose(i);
        self.show_tile(i);
    }

    /// Lights up something with the keyboard.
    fn focus(&mut self, spot: Spot) {
        self.keys = true;
        self.moved = Instant::now();
        self.heat(spot);
        self.stale = true;
        if let Spot::Tile(i) = spot {
            self.show_tile(i);
        }
    }

    /// The tile that the keys are on, or would start from.
    fn tile_now(&self) -> usize {
        match self.hot {
            Spot::Tile(i) => i,
            _ => self.stickers.iter().position(|t| std::ptr::eq(t.shape, self.chosen())).unwrap_or(0),
        }
    }

    /// Goes round everything that can be pressed on this page.
    fn move_focus(&mut self, back: bool) {
        let tile = Spot::Tile(self.tile_now());
        let stops = match self.page {
            Page::All => vec![tile, Spot::Mix, Spot::Surprise],
            Page::Pick(_) => vec![tile, Spot::Back],
            Page::Mix => {
                let mut all: Vec<Spot> = (0..4).map(Spot::Reel).collect();
                all.extend([Spot::Dice, Spot::Copy, Spot::Paste, Spot::Back]);
                all
            }
        };
        let hot = if let Spot::Step(n, _) = self.hot { Spot::Reel(n) } else { self.hot };
        let n = stops.len();
        let next = match stops.iter().position(|s| *s == hot) {
            Some(i) => (i + if back { n - 1 } else { 1 }) % n,
            None => 0,
        };
        self.focus(stops[next]);
    }

    fn key(&mut self, key: VIRTUAL_KEY) {
        match (key, self.hot) {
            (VK_TAB, _) => return self.move_focus(unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0),
            (VK_RETURN | VK_SPACE, Spot::Mix | Spot::Back | Spot::Surprise | Spot::Reel(_) | Spot::Dice | Spot::Copy | Spot::Paste) => {
                self.keys = true;
                return self.act(self.hot);
            }
            _ if self.page == Page::Mix => return self.bench_key(key),
            _ => {}
        }
        let n = self.stickers.len();
        let i = self.tile_now();
        let next = match key {
            VK_RIGHT => (i + 1).min(n - 1),
            VK_LEFT => i.saturating_sub(1),
            VK_DOWN => self.row(i, 1.0),
            VK_UP => self.row(i, -1.0),
            VK_HOME => 0,
            VK_END => n - 1,
            VK_NEXT => self.row(self.row(self.row(i, 1.0), 1.0), 1.0),
            VK_PRIOR => self.row(self.row(self.row(i, -1.0), -1.0), -1.0),
            VK_RETURN | VK_SPACE => {
                self.choose(i);
                return;
            }
            _ => return,
        };
        self.focus(Spot::Tile(next));
    }

    /// The closest sticker in the next row up or down.
    fn row(&self, i: usize, way: f32) -> usize {
        let t = &self.stickers[i];
        self.stickers
            .iter()
            .enumerate()
            .filter(|(_, o)| (o.y - t.y) * way > 1.0)
            .min_by(|(_, a), (_, b)| {
                let far = |o: &Sticker| (o.y - t.y).abs() * 10.0 + (o.x - t.x).abs();
                far(a).total_cmp(&far(b))
            })
            .map_or(i, |(j, _)| j)
    }

    fn heat(&mut self, spot: Spot) {
        if spot == self.hot {
            return;
        }
        self.hot = spot;
        self.stale = true;
        if let Spot::Tile(i) = spot {
            let t = &mut self.stickers[i];
            t.pop_v += 3.4;
            t.hop();
        }
    }

    /// One frame. Says whether it is time to close.
    fn step(&mut self) -> bool {
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        self.frame += 1;
        let was = self.pointer;
        if self.pressed_elsewhere() {
            return true;
        }
        if self.pointer != was {
            self.moved = Instant::now();
            self.keys = false;
        }
        if let (Spot::Thumb, Some(t)) = (self.down, self.thumb()) {
            let run = self.view() - 8.0 - t.h();
            let d = (self.pointer.y - self.grab) / self.k;
            self.grab = self.pointer.y;
            self.scroll_by(d * (self.tall - self.view()) / run.max(1.0));
            self.scroll = self.scroll_to;
            self.stale = true;
        }
        let gap = self.scroll_to - self.scroll;
        if gap.abs() > 0.2 {
            self.scroll += gap * (1.0 - (-dt * 18.0).exp());
            self.stale = true;
        } else if gap != 0.0 {
            self.scroll = self.scroll_to;
            self.stale = true;
        }
        if !self.keys && self.down != Spot::Thumb {
            let inside = self.pointer.x >= 0.0 && self.pointer.x < self.w as f32 && self.pointer.y >= 0.0;
            self.heat(if inside { self.spot(self.pointer) } else { Spot::Nothing });
        }
        if self.wear_at.is_some_and(|t| t.elapsed().as_secs_f32() > 0.35) {
            self.wear_now();
        }
        self.live_page(dt);
        if self.stale {
            self.draw();
        }
        false
    }

    fn live_page(&mut self, dt: f32) {
        match self.page {
            Page::Mix => self.live_bench(dt),
            _ => self.live(dt),
        }
    }

    /// Reads where the pointer is, and notices a click outside. Losing the focus
    /// closes the sheet as well, but it does not always get the focus.
    #[cfg(not(feature = "puppet"))]
    fn pressed_elsewhere(&mut self) -> bool {
        unsafe {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let under = WindowFromPoint(p);
            let _ = ScreenToClient(self.hwnd, &mut p);
            self.pointer = v(p.x as f32, p.y as f32);
            let down = GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 || GetAsyncKeyState(VK_RBUTTON.0 as i32) < 0;
            let fresh = down && !self.was_down;
            self.was_down = down;
            // Playing with Blot while it is open is fine.
            fresh && GetWindowThreadProcessId(under, None) != windows::Win32::System::Threading::GetCurrentThreadId()
        }
    }
    #[cfg(feature = "puppet")]
    fn pressed_elsewhere(&mut self) -> bool {
        let _ = self.was_down;
        false
    }

    /// Moves everyone in view, and redraws those that changed.
    fn live(&mut self, dt: f32) {
        let (from, to) = (self.scroll - TILE_H, self.scroll + self.view());
        let age = self.opened.elapsed().as_secs_f32();
        let first = self.stickers.iter().position(|t| t.y > from).unwrap_or(0);
        let awake = self.moved.elapsed().as_secs_f32() < 1.2;
        let mut touched = false;
        for i in 0..self.stickers.len() {
            let t = &mut self.stickers[i];
            if t.y < from || t.y > to {
                (t.pop, t.pop_v) = (1.0, 0.0);
                continue;
            }
            let hot = self.hot == Spot::Tile(i);
            let goal = match (age < 0.02 * (i - first) as f32, hot) {
                (true, _) => 0.0,
                (_, true) if self.down == Spot::Tile(i) => 0.97,
                (_, true) => 1.13,
                _ => 1.0,
            };
            let feet = v(t.x + TILE_W * 0.5, t.y + FEET - self.scroll + TOP) * self.k;
            let cursor = if self.keys { v(0.0, -30.0) } else { (self.pointer - feet) * (1.0 / (self.k * ZOOM)) };
            // The quiet ones take turns, which looks the same and costs a third.
            let lively = t.live(dt, goal, cursor, 1.0e9 + age as f64) || hot;
            let turn = (self.frame + i) % if awake { 3 } else { 5 } == 0;
            if !self.stale && (lively || turn) {
                self.tile(i);
                touched = true;
            }
        }
        if touched && !self.stale {
            unsafe {
                let _ = InvalidateRect(Some(self.hwnd), None, false);
            }
        }
    }

    fn draw(&mut self) {
        self.stale = false;
        let k = self.k;
        let l = self.look;
        self.fill(0, 0, self.w, self.h, l.paper);
        if self.page == Page::Mix {
            self.draw_bench();
            self.header();
            unsafe {
                let _ = InvalidateRect(Some(self.hwnd), None, false);
            }
            return;
        }
        for i in 0..self.stickers.len() {
            let y = self.stickers[i].y - self.scroll;
            if y > -TILE_H && y < self.view() {
                self.tile(i);
            }
        }
        for n in 0..self.headings.len() {
            let (name, y) = self.headings[n];
            let y = y - self.scroll + TOP;
            if y > TOP - HEADING && y < TOP + self.view() {
                let r = Rect::new(SIDE + 4.0, y + 8.0, SIDE + 120.0, y + 28.0);
                self.text(name, r, 1, l.soft, DT_LEFT, TOP);
                if n > 0 {
                    let (a, b) = ((SIDE * k) as i32, self.w - (SIDE * k) as i32);
                    let y = (y * k) as i32;
                    if y > (TOP * k) as i32 {
                        self.fill(a, y, b, y + 1, l.line);
                    }
                }
            }
        }
        if let Some(t) = self.thumb() {
            let lit = self.down == Spot::Thumb || self.hot == Spot::Thumb;
            self.pill(t, 3.0, if lit { l.soft } else { l.line });
        }
        self.header();
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn header(&mut self) {
        let l = self.look;
        let w = self.w as f32 / self.k;
        self.fill(0, 0, self.w, (TOP * self.k) as i32, l.paper);
        self.fill(0, (TOP * self.k) as i32 - 1, self.w, (TOP * self.k) as i32, l.line);
        let wide = self.cols > 3;
        let (way, spot, name) = self.way();
        self.button(way, name, spot);
        let title = match self.page {
            Page::All if wide => "What should Blot be?",
            Page::All => "Blot",
            Page::Mix => "Mix your own",
            Page::Pick(Role::Body) => "Whose body?",
            Page::Pick(Role::Head) => "Whose head?",
            Page::Pick(Role::Tail) => "Whose tail?",
            Page::Pick(Role::Coat) => "Whose coat?",
        };
        if self.page == Page::All {
            self.text(title, Rect::new(SIDE + 4.0, 14.0, way.x0 - 6.0, 44.0), 0, l.text, DT_LEFT, 0.0);
            self.button(self.surprise(), if wide { "Surprise me" } else { "Surprise" }, Spot::Surprise);
        } else {
            self.text(title, Rect::new(way.x1 + 14.0, 14.0, w - SIDE, 44.0), 0, l.text, DT_LEFT, 0.0);
        }
    }

    fn button(&mut self, r: Rect, name: &str, spot: Spot) {
        let l = self.look;
        let hot = self.hot == spot;
        if hot && self.keys {
            self.pill(r.grow(2.0), 17.0, l.pick);
        }
        self.pill(r, 15.0, if hot { l.hover } else { l.button });
        self.text(name, r, 1, l.text, DT_CENTER, 0.0);
    }

    /// Draws one sticker and its name, over a clean patch of paper.
    fn tile(&mut self, i: usize) {
        let k = self.k;
        let l = self.look;
        let hot = self.hot == Spot::Tile(i);
        let t = &self.stickers[i];
        let (x, y) = (t.x, t.y - self.scroll + TOP);
        let worn = std::ptr::eq(t.shape, self.chosen());
        let name = t.shape.name;
        let shot = t.shot();
        let pop = t.pop.max(0.0);
        let top = (TOP * k) as i32;
        let (x0, x1) = ((x * k) as i32, ((x + TILE_W) * k) as i32);
        let (y0, y1) = ((y * k) as i32, ((y + TILE_H) * k) as i32);
        self.fill(x0, y0.max(top), x1, y1, l.paper);
        let lift = ((pop - 1.0) * 14.0).clamp(0.0, 3.0);
        let clip = [x0, y0.max(top), x1, ((y + ART_H + 4.0) * k) as i32];
        self.portrait(&shot, v(x + TILE_W * 0.5, y + FEET), ZOOM * pop, TILE_W * 0.5 - EDGE - 1.5, lift, clip);
        let label = Rect::new(x + 2.0, y + ART_H, x + TILE_W - 2.0, y + ART_H + 20.0);
        if worn {
            let wide = (name.len() as f32 * 6.4 + 18.0).min(TILE_W - 4.0);
            let mid = x + TILE_W * 0.5;
            self.pill(Rect::new(mid - wide * 0.5, label.y0, mid + wide * 0.5, label.y1), 10.0, l.pick);
        }
        let colour = if worn { l.on_pick } else if hot { l.text } else { l.soft };
        self.text(name, label, 2, colour, DT_CENTER | DT_END_ELLIPSIS, TOP);
    }

    /// Draws a creature with its feet at a place, given in unscaled units.
    fn portrait(&mut self, shot: &Shot, feet: V2, zoom: f32, half: f32, lift: f32, clip: [i32; 4]) {
        let (zoom, half) = (zoom * self.k, half * self.k);
        if zoom < 0.05 {
            return;
        }
        self.painter.draw(shot, zoom, &mut self.canvas);
        // Long tails push the whole sticker over a little instead of being cut.
        let (left, right) = (self.canvas.x as f32, (self.canvas.x + self.canvas.w as i32) as f32);
        let push = (-left - half).max(0.0) - (right - half).max(0.0);
        self.stick(feet * self.k + v(push, 0.0), lift, clip);
    }

    /// Lays the drawing in `canvas` down as a sticker, with a white cut edge and
    /// a soft shadow that grows as it lifts off the page.
    fn stick(&mut self, at: V2, lift: f32, clip: [i32; 4]) {
        let c = &self.canvas;
        let edge = EDGE * self.k;
        let pad = (edge + (4.0 + lift) * self.k) as usize + 2;
        let (w, h) = (c.w + pad * 2, c.h + pad * 2);
        // Distance to the drawing in thirds of a pixel, found with two sweeps.
        self.far.clear();
        self.far.resize(w * h, 9999);
        for y in 0..c.h {
            for x in 0..c.w {
                let a = (c.px[y * c.w + x] >> 24) as u16;
                if a > 40 {
                    self.far[(y + pad) * w + x + pad] = 3 - (a * 3 / 255).min(3);
                }
            }
        }
        let far = &mut self.far;
        for y in 1..h {
            for x in 1..w - 1 {
                let i = y * w + x;
                far[i] = far[i].min(far[i - 1] + 3).min(far[i - w] + 3).min(far[i - w - 1] + 4).min(far[i - w + 1] + 4);
            }
        }
        for y in (0..h - 1).rev() {
            for x in (1..w - 1).rev() {
                let i = y * w + x;
                far[i] = far[i].min(far[i + 1] + 3).min(far[i + w] + 3).min(far[i + w + 1] + 4).min(far[i + w - 1] + 4);
            }
        }
        let (ox, oy) = (at.x.round() as i32 + c.x - pad as i32, at.y.round() as i32 + c.y - pad as i32);
        let drop = ((1.2 + lift) * self.k) as usize;
        let soft = (3.2 + lift) * self.k;
        let strong = if self.look.dark { 0.55 } else { 0.30 };
        let rows = clip[1].max(oy).max(0)..clip[3].min(oy + h as i32).min(self.h);
        for py in rows {
            let y = (py - oy) as usize;
            for px in clip[0].max(ox).max(0)..clip[2].min(ox + w as i32).min(self.w) {
                let x = (px - ox) as usize;
                let d = self.far[y * w + x] as f32 / 3.0;
                let shade = if y >= drop { self.far[(y - drop) * w + x] as f32 / 3.0 - edge } else { 99.0 };
                if d > edge + 1.0 && shade > soft {
                    continue;
                }
                let slot = unsafe { &mut *self.bits.add(py as usize * self.w as usize + px as usize) };
                let dark = (1.0 - (shade / soft).clamp(0.0, 1.0)).powi(2) * strong;
                let mut out = blend(*slot, 0x101020, dark);
                out = blend(out, 0xffffff, (edge + 0.5 - d).clamp(0.0, 1.0));
                if (pad..pad + c.w).contains(&x) && (pad..pad + c.h).contains(&y) {
                    out = over(out, c.px[(y - pad) * c.w + x - pad]);
                }
                *slot = out;
            }
        }
    }

    fn fill(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, colour: u32) {
        let (x0, x1) = (x0.clamp(0, self.w), x1.clamp(0, self.w));
        for y in y0.max(0)..y1.min(self.h) {
            let row = unsafe { std::slice::from_raw_parts_mut(self.bits.add((y * self.w + x0) as usize), (x1 - x0).max(0) as usize) };
            row.fill(colour);
        }
    }

    fn pill(&mut self, r: Rect, round: f32, colour: u32) {
        let k = self.k;
        let c = r.center() * k;
        let (hx, hy, round) = (r.w() * k * 0.5 - round * k, r.h() * k * 0.5 - round * k, round * k);
        let top = if r.y0 >= TOP { 0 } else { ((TOP * k) as i32).min((r.y0 * k) as i32) };
        for y in ((r.y0 * k) as i32 - 1).max(top)..((r.y1 * k) as i32 + 2).min(self.h) {
            for x in ((r.x0 * k) as i32 - 1).max(0)..((r.x1 * k) as i32 + 2).min(self.w) {
                let q = v((x as f32 + 0.5 - c.x).abs() - hx, (y as f32 + 0.5 - c.y).abs() - hy);
                let d = v(q.x.max(0.0), q.y.max(0.0)).len() + q.x.max(q.y).min(0.0) - round;
                let slot = unsafe { &mut *self.bits.add((y * self.w + x) as usize) };
                *slot = blend(*slot, colour, (0.5 - d).clamp(0.0, 1.0));
            }
        }
    }

    /// Nothing is written above `top`, so names slide away under the header.
    fn text(&self, s: &str, r: Rect, font: usize, colour: u32, how: DRAW_TEXT_FORMAT, top: f32) {
        // Windows reads one letter even when it is told that there are none.
        if s.is_empty() {
            return;
        }
        let px = |n: f32| (n * self.k).round() as i32;
        let mut r = RECT { left: px(r.x0), top: px(r.y0), right: px(r.x1), bottom: px(r.y1) };
        let mut s: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let _ = GdiFlush();
            let state = SaveDC(self.dc);
            IntersectClipRect(self.dc, 0, px(top), self.w, self.h);
            SelectObject(self.dc, self.fonts[font].into());
            SetTextColor(self.dc, COLORREF((colour & 0xff) << 16 | colour & 0xff00 | colour >> 16 & 0xff));
            let how = if how.contains(DT_WORDBREAK) { how } else { how | DT_SINGLELINE | DT_VCENTER };
            DrawTextW(self.dc, &mut s, &mut r, how | DT_NOPREFIX);
            let _ = RestoreDC(self.dc, state);
            let _ = GdiFlush();
        }
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bmp.into());
            for f in self.fonts {
                let _ = DeleteObject(f.into());
            }
        }
    }
}

pub(crate) fn blend(under: u32, colour: u32, a: f32) -> u32 {
    if a <= 0.0 {
        return under;
    }
    let ch = |n: u32| {
        let (u, c) = ((under >> n & 255) as f32, (colour >> n & 255) as f32);
        ((u + (c - u) * a + 0.5) as u32) << n
    };
    ch(16) | ch(8) | ch(0)
}

/// `top` already has its alpha multiplied in.
pub(crate) fn over(under: u32, top: u32) -> u32 {
    let left = 255 - (top >> 24);
    let ch = |n: u32| ((top >> n & 255) + (under >> n & 255) * left / 255).min(255) << n;
    ch(16) | ch(8) | ch(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use blot_core::mix::Recipe;

    #[test]
    fn everyone_has_a_place_of_their_own() {
        for cols in 2..=6 {
            let (tiles, headings, tall) = lay_out(cols);
            assert_eq!(tiles.len(), shapes::all().len());
            assert_eq!(headings.len(), PACKS.len());
            for (i, a) in tiles.iter().enumerate() {
                assert!(a.1 + TILE_W <= SIDE + cols as f32 * TILE_W + 0.1 && a.2 + TILE_H <= tall);
                for b in &tiles[..i] {
                    assert!((a.1 - b.1).abs() >= TILE_W - 0.1 || (a.2 - b.2).abs() >= TILE_H - 0.1, "{} {}", a.0.name, b.0.name);
                }
            }
        }
    }

    /// A sheet that is never shown.
    fn hidden(worn: &'static Shape) -> Sheet {
        unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(on_sheet), lpszClassName: w!("BlotSheet"), ..Default::default() });
        }
        let mut s = Sheet::new(POINT { x: 300, y: 300 }, worn).unwrap();
        s.draw();
        s
    }

    fn wait(s: &mut Sheet, frames: usize) {
        for _ in 0..frames {
            s.live_page(1.0 / 60.0);
            if s.stale {
                s.draw();
            }
        }
        save(s);
    }

    fn save(s: &Sheet) {
        thread_local!(static N: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
        let n = N.with(|n| n.replace(n.get() + 1));
        let Some(to) = std::env::var_os("MIX_PICTURES") else { return };
        let px = unsafe { std::slice::from_raw_parts(s.bits.cast::<u8>(), (s.w * s.h * 4) as usize) };
        std::fs::write(std::path::Path::new(&to).join(format!("sheet{n}_{}_{}.raw", s.w, s.h)), px).unwrap();
    }

    fn click(s: &mut Sheet, r: Rect) {
        let p = r.center() * s.k;
        s.heat(s.spot(p));
        s.press(p);
        s.release(p);
        wait(s, 40);
    }

    #[test]
    fn mixing_works_with_mouse_and_keys() {
        let mut s = hidden(shapes::named("Fox").unwrap());
        let r = s.way().0;
        click(&mut s, r);
        assert!(s.page == Page::Mix);
        assert_eq!(s.bench.recipe.to_string(), "fox+fox+fox+fox");
        let at = s.places();
        click(&mut s, at.buttons[0]);
        let rolled = s.bench.recipe;
        assert!(std::ptr::eq(s.worn, rolled.shape()) && s.wear_at.is_some());

        // Someone else's head, picked from the sheet.
        click(&mut s, at.reels[1]);
        assert!(s.page == Page::Pick(Role::Head));
        s.key(VK_HOME);
        s.key(VK_RETURN);
        assert!(s.page == Page::Mix && s.bench.recipe.0[1] == 0 && s.hot == Spot::Reel(1));
        s.key(VK_LEFT);
        assert_eq!(s.bench.recipe.0[1], shapes::all().len() - 1);
        s.key(VK_RIGHT);
        s.key(VK_TAB);
        assert!(s.hot == Spot::Reel(2));
        wait(&mut s, 30);
        assert_eq!((s.bench.recipe.0[0], s.bench.recipe.0[2]), (rolled.0[0], rolled.0[2]));
        assert!(s.back() && s.page == Page::All && !s.back());

        // It opens again with the mixed one still in its pickers.
        let mut s = hidden(Recipe::parse("bear+unicorn+bee+toucan").unwrap().shape());
        assert!(s.page == Page::Mix);
        assert_eq!(s.bench.recipe.to_string(), "bear+unicorn+bee+toucan");
        s.look = DARK;
        s.draw();
        wait(&mut s, 60);
    }

    #[test]
    #[ignore = "replaces what is on the clipboard"]
    fn a_recipe_travels_over_the_clipboard() {
        let mut s = hidden(Recipe::parse("bear+unicorn+bee+toucan").unwrap().shape());
        s.bench_act(Spot::Copy);
        let mut other = hidden(shapes::named("Fox").unwrap());
        other.act(Spot::Mix);
        other.bench_act(Spot::Paste);
        assert_eq!(other.bench.recipe, s.bench.recipe);
        assert!(bench::copy(s.hwnd, "https://example.com/#Midnight Cat+cow+fox+BEE"));
        other.bench_act(Spot::Paste);
        assert_eq!(other.bench.recipe.to_string(), "midnight-cat+cow+fox+bee");
        for text in ["", "hello", &"tiger+".repeat(90_000)] {
            assert!(bench::copy(s.hwnd, text));
            other.bench_act(Spot::Paste);
            assert_eq!(other.bench.recipe.to_string(), "midnight-cat+cow+fox+bee");
        }
        other.draw();
        save(&other);
    }

    #[test]
    fn the_mixer_fits_on_every_sheet() {
        for (w, h) in [(1536.0, 912.0), (1280.0, 680.0), (853.0, 432.0), (600.0, 900.0), (300.0, 900.0)] {
            let (cols, h) = fit(w, h);
            let w = SIDE * 2.0 + cols as f32 * TILE_W;
            let p = bench::places(w, h);
            assert!(p.model.h() > 70.0 && p.model.y0 >= TOP, "{w} {h}");
            let mut all = vec![p.model, p.words];
            all.extend(p.reels);
            all.extend(p.buttons);
            for (i, a) in all.iter().enumerate() {
                assert!(a.x0 >= 0.0 && a.x1 <= w && a.y1 <= h && a.w() > 40.0 && a.h() > 30.0, "{w} {h} {a:?}");
                for b in &all[..i] {
                    assert!(a.x1 <= b.x0 || b.x1 <= a.x0 || a.y1 <= b.y0 || b.y1 <= a.y0, "{w} {h} {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn it_fits_on_any_screen_and_never_covers_blot() {
        for (w, h) in [(1536.0, 912.0), (1280.0, 680.0), (960.0, 500.0), (3840.0, 2080.0), (800.0, 1240.0)] {
            let work = Rect::new(-w, 0.0, 0.0, h);
            let (cols, tall) = fit(w, h);
            let wide = SIDE * 2.0 + cols as f32 * TILE_W;
            for (x, y) in [(0.02, 1.0), (0.5, 1.0), (0.98, 1.0), (0.5, 0.4), (0.1, 0.1), (0.95, 0.2)] {
                let near = v(-w + w * x, h * y - 25.0);
                let p = beside(near, wide, tall, work);
                assert!(p.x >= work.x0 && p.x + wide <= work.x1 && p.y >= work.y0 && p.y + tall <= work.y1, "{w} {h} {near:?} {p:?}");
            }
        }
    }
}
