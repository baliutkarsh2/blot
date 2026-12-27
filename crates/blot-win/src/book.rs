//! The diary as a small notebook, a page a day. Real buttons lie under the
//! drawing, so the keyboard and screen readers work the way they do elsewhere.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::Instant;

use blot_core::diary::date_words;
use blot_core::paint::{Canvas, Painter};
use blot_core::{blot::trick_time, shapes, v, Act, Blot, Diary, Food, Mind, Page, Rect, Scene, Trick, V2};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::app::{post, Msg};
use crate::chooser::{beside, blend, is_dark, over, stage};
use crate::menu;

// Sizes in the units of an unscaled screen.
const PAGE_W: f32 = 404.0;
const PAGE_H: f32 = 536.0;
const EDGE: f32 = 16.0;
const BAR: f32 = 62.0;
const WIDE: f32 = PAGE_W + EDGE * 2.0;
const HIGH: f32 = PAGE_H + EDGE + BAR;
const LEFT: f32 = 36.0;
const RIGHT: f32 = 24.0;
const FIRST_RULE: f32 = 120.0;
const RULE: f32 = 31.0;
const LINES: usize = 9;
/// Where the blotting paper begins, and where Blot stands on it.
const PAD_TOP: f32 = 398.0;
const FEET: V2 = V2 { x: 276.0, y: 514.0 };
const ZOOM: f32 = 1.45;
/// Nothing above this moves.
const STILL: f32 = 200.0;
/// How much larger the saved picture is.
const PRINT: f32 = 3.0;

const FRAME: usize = 1;
const PAGE: usize = 10;
const EARLIER: usize = 11;
const LATER: usize = 12;
const NAME: usize = 13;
const SAVE: usize = 14;
const ASK: usize = 15;
const TYPED: usize = 16;
const KEEP: usize = 17;

const SAVED: u32 = WM_APP + 1;

#[derive(Clone, Copy)]
struct Look {
    dark: bool,
    cover: u32,
    under: u32,
    paper: u32,
    ink: u32,
    soft: u32,
    rule: u32,
    margin: u32,
    pad: u32,
    button: u32,
    hover: u32,
    on_cover: u32,
    faint: u32,
}

const LIGHT: Look = Look {
    dark: false,
    cover: 0xf6c5c1,
    under: 0xf3e4e0,
    paper: 0xfffdfc,
    ink: 0x151a4b,
    soft: 0x4a4d78,
    rule: 0xdbe3fb,
    margin: 0xf3bfbb,
    pad: 0xf6c5c1,
    button: 0xfffdfc,
    hover: 0xffffff,
    on_cover: 0x151a4b,
    faint: 0xa98a9b,
};
const DARK: Look = Look {
    dark: true,
    cover: 0x151a4b,
    under: 0x2f356c,
    paper: 0x20265c,
    ink: 0xf3f1fb,
    soft: 0xb4b9e2,
    rule: 0x343b78,
    margin: 0x7d5273,
    pad: 0xe0a5a4,
    button: 0x2b3170,
    hover: 0x3a4186,
    on_cover: 0xf3f1fb,
    faint: 0x7077ab,
};

thread_local!(static BOOK: RefCell<Option<Book>> = const { RefCell::new(None) });

/// Something to draw on, with the fonts in the right size for it.
struct Sheet {
    dc: HDC,
    bmp: HBITMAP,
    bits: *mut u32,
    w: i32,
    h: i32,
    k: f32,
    fonts: [HFONT; 5],
}

const DAY: usize = 0;
const HAND: usize = 1;
/// For the longest days.
const SMALL_HAND: usize = 2;
const TINY_HAND: usize = 3;
const LABEL: usize = 4;

struct Book {
    hwnd: HWND,
    look: Look,
    sheet: Sheet,
    /// The page without Blot on it.
    still: Vec<u32>,
    /// What the page looked like before it was turned, and when that was.
    turned: Option<(Vec<u32>, Instant)>,
    kids: [HWND; 8],
    brush: HBRUSH,
    pages: Vec<Page>,
    at: usize,
    name: String,
    asking: bool,
    saved: Option<PathBuf>,
    hot: usize,
    blot: Blot,
    turn: usize,
    since: Instant,
    last: Instant,
    /// Whether Windows may use effects. Blot moves either way, that is its job.
    effects: bool,
    frame: usize,
    painter: Painter,
    canvas: Canvas,
    folder: PathBuf,
    before: HWND,
}

fn with<T>(f: impl FnOnce(&mut Book) -> T) -> Option<T> {
    BOOK.with(|c| c.try_borrow_mut().ok().as_mut().and_then(|b| b.as_mut()).map(f))
}

pub fn close() {
    let taken = BOOK.with(|b| b.try_borrow_mut().ok().and_then(|mut b| b.take()));
    if let Some(b) = taken {
        unsafe {
            let give_back = GetForegroundWindow() == b.hwnd && IsWindow(Some(b.before)).as_bool();
            let _ = DestroyWindow(b.hwnd);
            if give_back {
                let _ = SetForegroundWindow(b.before);
            }
        }
    }
}

/// Opens at today. `near` is in real pixels.
pub fn open(near: POINT, diary: &Diary, folder: PathBuf, naming: bool) {
    close();
    let Ok(b) = Book::new(near, diary, folder) else { return };
    let hwnd = b.hwnd;
    BOOK.with(|c| *c.borrow_mut() = Some(b));
    with(|b| {
        b.show_page();
        b.ask(naming);
    });
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        SetTimer(Some(hwnd), FRAME, 33, None);
    }
    with(|b| b.focus(if naming { TYPED } else { PAGE }));
}

/// The name changed, so today's page may say something about it.
pub fn renamed(diary: &Diary) {
    with(|b| {
        b.name = diary.who().into();
        if let Some(p) = b.pages.last_mut() {
            *p = diary.today_page();
        }
        b.at = b.pages.len() - 1;
        b.show_page();
        b.focus(PAGE);
    });
}

/// Takes the messages that belong to the book before anybody else sees them.
pub fn heard(m: &MSG) -> bool {
    let Some(hwnd) = BOOK.with(|b| b.try_borrow().ok().and_then(|b| b.as_ref().map(|b| b.hwnd))) else { return false };
    unsafe {
        if m.hwnd != hwnd && !IsChild(hwnd, m.hwnd).as_bool() {
            return false;
        }
        let key = VIRTUAL_KEY(m.wParam.0 as u16);
        let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
        m.message == WM_KEYDOWN && on_key(key, ctrl) || IsDialogMessageW(hwnd, m).as_bool()
    }
}

fn on_key(key: VIRTUAL_KEY, ctrl: bool) -> bool {
    let Some((asking, last, at)) = with(|b| (b.asking, b.pages.len() - 1, b.at)) else { return false };
    let to = |n: usize| {
        with(|b| b.go(n));
    };
    match key {
        VK_ESCAPE if asking => drop(with(|b| {
            b.ask(false);
            b.focus(NAME);
        })),
        VK_ESCAPE => close(),
        VK_RETURN if asking => press(KEEP),
        _ if asking => return false,
        VK_RETURN => {
            let id = unsafe { GetDlgCtrlID(GetFocus()) } as usize;
            press(id);
        }
        VK_LEFT | VK_PRIOR => to(at.saturating_sub(1)),
        VK_RIGHT | VK_NEXT => to((at + 1).min(last)),
        VK_HOME => to(0),
        VK_END => to(last),
        VK_F2 => press(NAME),
        VK_S if ctrl => press(SAVE),
        _ => return false,
    }
    true
}

fn press(id: usize) {
    match id {
        EARLIER => drop(with(|b| b.go(b.at.saturating_sub(1)))),
        LATER => drop(with(|b| b.go((b.at + 1).min(b.pages.len() - 1)))),
        NAME => drop(with(|b| {
            b.ask(true);
            b.focus(TYPED);
        })),
        KEEP => {
            let name = with(|b| {
                let name = b.typed();
                b.ask(false);
                b.focus(PAGE);
                name
            });
            post(Msg::Named(name.unwrap_or_default()));
        }
        SAVE => match with(|b| b.saved.clone()).flatten() {
            Some(path) => show_in_folder(&path),
            None => drop(with(|b| b.save())),
        },
        _ => {}
    }
}

pub unsafe extern "system" fn on_book(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_TIMER => drop(with(|b| b.step())),
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(w, &mut p);
                with(|b| b.show(dc, 0, 0, b.sheet.w, b.sheet.h));
                let _ = EndPaint(w, &p);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_SETFOCUS => drop(with(|b| b.focus(if b.asking { TYPED } else { PAGE }))),
            WM_COMMAND if a.0 >> 16 == BN_CLICKED as usize => press(a.0 & 0xffff),
            WM_DRAWITEM => {
                let d = &*(b.0 as *const DRAWITEMSTRUCT);
                with(|b| b.button(d));
                return LRESULT(1);
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
                let dc = HDC(a.0 as *mut _);
                if let Some((l, brush)) = with(|b| (b.look, b.brush)) {
                    let edit = m == WM_CTLCOLOREDIT;
                    SetTextColor(dc, bgr(if edit { l.ink } else { l.on_cover }));
                    SetBkColor(dc, bgr(if edit { l.paper } else { l.cover }));
                    if !edit {
                        SetDCBrushColor(dc, bgr(l.cover));
                        return LRESULT(GetStockObject(DC_BRUSH).0 as isize);
                    }
                    return LRESULT(brush.0 as isize);
                }
            }
            WM_DPICHANGED => {
                let r = &*(b.0 as *const RECT);
                let _ = SetWindowPos(w, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                with(|b| b.fit());
            }
            WM_SETTINGCHANGE => drop(with(|b| {
                b.look = if is_dark() { DARK } else { LIGHT };
                b.fit();
            })),
            SAVED => drop(with(|b| {
                let path = *Box::from_raw(b_path(a));
                b.saved = path;
                b.labels();
                b.focus(SAVE);
            })),
            WM_CLOSE => close(),
            _ => return DefWindowProcW(w, m, a, b),
        }
    }
    LRESULT(0)
}

fn b_path(a: WPARAM) -> *mut Option<PathBuf> {
    a.0 as *mut _
}

/// The page is a child of its own, so that a screen reader can go to it.
pub unsafe extern "system" fn on_page(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(w, &mut p);
                with(|b| {
                    let r = b.sheet.px(Rect::new(EDGE, EDGE, EDGE + PAGE_W, EDGE + PAGE_H));
                    b.show(dc, r.left, r.top, r.right - r.left, r.bottom - r.top);
                });
                let _ = EndPaint(w, &p);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_LBUTTONDOWN => {
                let at = v((b.0 & 0xffff) as i16 as f32, (b.0 >> 16 & 0xffff) as i16 as f32);
                with(|b| {
                    b.focus(PAGE);
                    b.poke(at * (1.0 / b.sheet.k));
                });
            }
            WM_SETFOCUS => NotifyWinEvent(EVENT_OBJECT_FOCUS, w, OBJID_CLIENT.0, CHILDID_SELF as i32),
            _ => return DefWindowProcW(w, m, a, b),
        }
    }
    LRESULT(0)
}

fn bgr(c: u32) -> COLORREF {
    COLORREF((c & 0xff) << 16 | c & 0xff00 | c >> 16 & 0xff)
}

/// A number between 0 and 1 that is always the same for the same place.
fn grain(x: i32, y: i32, seed: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    n = (n ^ n >> 15).wrapping_mul(0x2C1B_3C6D);
    n = (n ^ n >> 12).wrapping_mul(0x297A_2D39);
    (n ^ n >> 15) as f32 / u32::MAX as f32
}

/// The same, but it changes smoothly from one whole number to the next.
fn wave(x: f32, seed: u32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let (a, b) = (grain(i as i32, 0, seed), grain(i as i32 + 1, 0, seed));
    a + (b - a) * f * f * (3.0 - 2.0 * f)
}

/// How high the torn edge of the blotting paper is here.
fn torn(x: f32, seed: u32) -> f32 {
    PAD_TOP + wave(x / 34.0, seed) * 9.0 + wave(x / 7.0, seed + 1) * 3.2 + wave(x / 1.9, seed + 2) * 1.2
}

/// What the numbers of the day say, as one short line each.
fn tally(p: &Page) -> Vec<String> {
    [(p.meals, "meal"), (p.strokes, "stroke"), (p.falls, "fall"), (p.naps, "nap")]
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, what)| format!("{n} {what}{}", if *n == 1 { "" } else { "s" }))
        .collect()
}

fn owner(name: &str) -> String {
    format!("{name}'s diary")
}

/// Everything on the page in words, for whoever cannot see it.
fn aloud(p: &Page) -> String {
    let (day, date) = date_words(p.date);
    let mut s = format!("{day}, {date}. {}", p.text);
    let t = tally(p);
    if !t.is_empty() {
        s += &format!(" {}.", t.join(", "));
    }
    s
}

impl Sheet {
    fn new(w: f32, h: f32, k: f32) -> Result<Sheet> {
        let (w, h) = ((w * k).round() as i32, (h * k).round() as i32);
        unsafe {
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
            let font = |size: f32, weight: i32, face: PCWSTR| {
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
                    ANTIALIASED_QUALITY,
                    DEFAULT_PITCH.0 as u32,
                    face,
                )
            };
            let hand = w!("Segoe Print");
            let fonts = [font(25.0, 700, hand), font(18.0, 400, hand), font(15.0, 400, hand), font(13.0, 400, hand), font(13.0, 600, w!("Segoe UI"))];
            Ok(Sheet { dc, bmp, bits: bits.cast(), w, h, k, fonts })
        }
    }

    fn pixels(&mut self) -> &mut [u32] {
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize)
        }
    }

    fn px(&self, r: Rect) -> RECT {
        let n = |x: f32| (x * self.k).round() as i32;
        RECT { left: n(r.x0), top: n(r.y0), right: n(r.x1), bottom: n(r.y1) }
    }

    fn fill(&mut self, r: Rect, colour: u32) {
        let (r, w, h) = (self.px(r), self.w, self.h);
        let px = self.pixels();
        for y in r.top.max(0)..r.bottom.min(h) {
            px[(y * w + r.left.clamp(0, w)) as usize..(y * w + r.right.clamp(0, w)) as usize].fill(colour);
        }
    }

    /// A box with round corners. `soft` blurs its edge, for shadows.
    fn card(&mut self, r: Rect, round: f32, colour: u32, soft: f32, alpha: f32) {
        let (k, w, h) = (self.k, self.w, self.h);
        let c = r.center() * k;
        let (hx, hy, round) = (r.w() * k * 0.5 - round * k, r.h() * k * 0.5 - round * k, round * k);
        let soft = (soft * k).max(1.0);
        let out = soft as i32 + 1;
        let px = self.pixels();
        for y in ((r.y0 * k) as i32 - out).max(0)..((r.y1 * k) as i32 + out + 1).min(h) {
            for x in ((r.x0 * k) as i32 - out).max(0)..((r.x1 * k) as i32 + out + 1).min(w) {
                let q = v((x as f32 + 0.5 - c.x).abs() - hx, (y as f32 + 0.5 - c.y).abs() - hy);
                let d = v(q.x.max(0.0), q.y.max(0.0)).len() + q.x.max(q.y).min(0.0) - round;
                let slot = &mut px[(y * w + x) as usize];
                *slot = blend(*slot, colour, (0.5 - d / soft).clamp(0.0, 1.0) * alpha);
            }
        }
    }

    fn wide(&self, s: &str, font: usize) -> f32 {
        let s: Vec<u16> = s.encode_utf16().collect();
        let mut size = SIZE::default();
        unsafe {
            SelectObject(self.dc, self.fonts[font].into());
            let _ = GetTextExtentPoint32W(self.dc, &s, &mut size);
        }
        size.cx as f32 / self.k
    }

    /// Writes with the feet of the letters on `y`.
    fn write(&self, s: &str, x: f32, y: f32, font: usize, colour: u32) {
        let s: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let _ = GdiFlush();
            SelectObject(self.dc, self.fonts[font].into());
            SetTextAlign(self.dc, TA_BASELINE | TA_LEFT);
            SetTextColor(self.dc, bgr(colour));
            let _ = TextOutW(self.dc, (x * self.k).round() as i32, (y * self.k).round() as i32, &s);
            let _ = GdiFlush();
        }
    }

    fn wrap(&self, text: &str, font: usize, room: f32) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for word in text.split(' ') {
            match lines.last_mut() {
                Some(l) if self.wide(&format!("{l} {word}"), font) <= room => *l += &format!(" {word}"),
                _ => lines.push(word.into()),
            }
        }
        lines
    }

    /// Draws everything on the page that keeps still, with its corner at `o`.
    fn page(&mut self, o: V2, p: &Page, so_far: bool, name: &str, l: Look) {
        self.fill(Rect::new(o.x, o.y, o.x + PAGE_W, o.y + PAGE_H), l.paper);
        for i in 0..LINES {
            let y = o.y + FIRST_RULE + i as f32 * RULE + 5.0;
            self.fill(Rect::new(o.x, y, o.x + PAGE_W, y + 1.0), l.rule);
        }
        self.fill(Rect::new(o.x + 25.0, o.y, o.x + 26.0, o.y + PAGE_H), l.margin);

        let (day, date) = date_words(p.date);
        self.write(day, o.x + LEFT, o.y + 52.0, DAY, l.ink);
        self.write(&if so_far { format!("{date}, so far") } else { date }, o.x + LEFT, o.y + 78.0, TINY_HAND, l.soft);
        // A long name moves up out of the way of a long day.
        let whose = owner(name);
        let x = PAGE_W - RIGHT - self.wide(&whose, TINY_HAND);
        let tight = x < LEFT + self.wide(day, DAY) + 10.0;
        self.write(&whose, o.x + x, o.y + if tight { 22.0 } else { 48.0 }, TINY_HAND, l.soft);

        let room = PAGE_W - LEFT - RIGHT;
        let mut font = HAND;
        let mut lines = self.wrap(&p.text, font, room);
        if lines.len() > LINES {
            font = SMALL_HAND;
            lines = self.wrap(&p.text, font, room);
        }
        for (i, line) in lines.iter().take(LINES).enumerate() {
            self.write(line, o.x + LEFT, o.y + FIRST_RULE + i as f32 * RULE, font, l.ink);
        }
        self.blotting(o, p, l);
        let t = tally(p);
        for (i, line) in t.iter().enumerate() {
            let y = PAGE_H - 24.0 - (t.len() - 1 - i) as f32 * 21.0;
            self.write(line, o.x + LEFT, o.y + y, TINY_HAND, LIGHT.ink);
        }
    }

    /// A torn piece of blotting paper across the foot of the page. It has soaked
    /// up a little of what was written, back to front, as it does.
    fn blotting(&mut self, o: V2, p: &Page, l: Look) {
        let (k, w) = (self.k, self.w);
        let r = self.px(Rect::new(o.x, o.y + PAD_TOP - 6.0, o.x + PAGE_W, o.y + PAGE_H));
        let seed = p.date as u32;
        let blobs: Vec<(V2, f32)> = (0..5)
            .map(|i| {
                let at = v(20.0 + grain(i, 1, seed) * (PAGE_W - 40.0), PAD_TOP + 26.0 + grain(i, 2, seed) * 100.0);
                (at, 1.5 + grain(i, 3, seed).powi(3) * 8.0)
            })
            .collect();
        let edges: Vec<f32> = (r.left..r.right).map(|x| torn((x - r.left) as f32 / k, seed)).collect();
        let (dx, dy) = ((o.x * k).round() as i32, (o.y * k).round() as i32);
        let page_w = r.right - r.left;
        let lift = ((PAD_TOP - 88.0) * k) as i32;
        let px = self.pixels();
        for y in r.top..r.bottom {
            for x in r.left..r.right {
                let u = v((x - dx) as f32 / k, (y - dy) as f32 / k);
                let d = (u.y - edges[(x - r.left) as usize]) * k;
                let i = (y * w + x) as usize;
                if d < 0.0 {
                    let shade = (1.0 + d / (4.0 * k)).clamp(0.0, 1.0);
                    px[i] = blend(px[i], 0x151a4b, shade * shade * if l.dark { 0.35 } else { 0.12 });
                    continue;
                }
                let mut c = l.pad;
                // Fibres, a little longer than they are high.
                let g = grain((u.x * 0.9) as i32, (u.y * 2.0) as i32, 7) + grain((u.x * 2.4) as i32, (u.y * 2.4) as i32, 9);
                c = blend(c, if g > 1.0 { 0xffffff } else { 0xd98f8c }, (g - 1.0).abs() * 0.10);
                let mirrored = ((y - lift) * w + dx + page_w - 1 - (x - dx)) as usize;
                let from = px[mirrored];
                let gap = (0..3).map(|n| ((from >> (n * 8) & 255) as i32 - (l.paper >> (n * 8) & 255) as i32).abs()).max().unwrap_or(0) as f32;
                let fade = (1.0 - (u.y - PAD_TOP) / 115.0).clamp(0.0, 1.0);
                c = blend(c, 0x151a4b, ((gap - 60.0) / 160.0).clamp(0.0, 1.0) * 0.13 * fade);
                for (at, size) in &blobs {
                    let far = (u - *at).len() - size;
                    c = blend(c, 0x151a4b, (0.5 - far * 0.45).clamp(0.0, 1.0) * 0.16);
                }
                // The torn edge is lighter where the fibres show.
                c = blend(c, 0xffffff, (1.0 - d / (2.2 * k)).clamp(0.0, 1.0) * 0.55);
                px[i] = blend(px[i], c, d.clamp(0.0, 1.0));
            }
        }
        if p.scene == Scene::Party {
            for i in 0..34 {
                let at = v(150.0 + grain(i, 4, seed) * 240.0, PAD_TOP + 14.0 + grain(i, 5, seed) * 122.0);
                let size = 2.0 + grain(i, 6, seed) * 2.4;
                let colour = [0x151a4b, 0xfffdfc, 0xd5dfff, 0xe07f86][(grain(i, 7, seed) * 3.99) as usize];
                self.card(Rect::new(o.x + at.x - size, o.y + at.y - size * 0.7, o.x + at.x + size, o.y + at.y + size * 0.7), size * 0.5, colour, 0.0, 1.0);
            }
        }
    }

    /// Lays a drawing over the page, and nothing outside `clip`.
    fn lay(&mut self, c: &Canvas, at: V2, clip: RECT) {
        let (ox, oy) = (at.x.round() as i32 + c.x, at.y.round() as i32 + c.y);
        let w = self.w;
        let px = self.pixels();
        for y in clip.top.max(oy)..clip.bottom.min(oy + c.h as i32) {
            for x in clip.left.max(ox)..clip.right.min(ox + c.w as i32) {
                let top = c.px[(y - oy) as usize * c.w + (x - ox) as usize];
                if top != 0 {
                    let slot = &mut px[(y * w + x) as usize];
                    *slot = over(*slot, top);
                }
            }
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

const FOREVER: Act = Act::Rest { dur: 1.0e9 };

/// What it does on the page, one after the other, and for how long.
fn part(scene: Scene) -> Vec<(Act, f32)> {
    let show = |trick| Act::Do { trick, mini: false };
    match scene {
        Scene::Calm => vec![(FOREVER, 60.0)],
        Scene::Full => vec![(FOREVER, 7.0), (Act::Yawn, 2.0)],
        Scene::Party => {
            vec![(show(Trick::Juggle), 2.4), (FOREVER, 1.6), (show(Trick::Hop), 1.0), (show(Trick::Bow), 1.3), (FOREVER, 2.4)]
        }
        Scene::Proud => vec![(Act::Aha { learned: true }, 1.3), (FOREVER, 2.0), (show(Trick::Bow), 1.3), (FOREVER, 3.5)],
        Scene::Cross => vec![(Act::Glare, 1.7), (FOREVER, 3.0)],
        Scene::Loved => vec![(Act::Pet, 2.6), (FOREVER, 2.2)],
        Scene::Asleep => vec![(Act::Sleep, 600.0)],
        Scene::Sly => vec![(Act::Innocent, 2.3), (FOREVER, 2.6)],
        Scene::Lively => vec![(show(Trick::Wave), 1.5), (FOREVER, 2.6), (show(Trick::Spin), 1.3), (FOREVER, 3.4)],
    }
}

/// A small one of its own for this page, in the shape and the mood of the day.
fn actor(p: &Page) -> Blot {
    let senses = stage();
    let mut mind = Mind::new(p.date as u64 + 1, senses.unix);
    mind.joy = p.joy;
    let mut b = Blot::wake(mind, &senses);
    if p.scene == Scene::Full || p.meals > 4 {
        b.eat(Food::Other, 1 << 30, v(0.0, -30.0));
    }
    b.wear(shapes::named(&p.shape).unwrap_or(shapes::blot()));
    b.strike(part(p.scene)[0].0);
    b
}

/// The moment that says the most, for a page that does not move.
fn pose(p: &Page) -> Blot {
    let mut b = actor(p);
    let secs = match part(p.scene)[0].0 {
        Act::Do { trick, .. } => trick_time(trick) * 0.45,
        Act::Aha { .. } => 0.45,
        Act::Sleep => 5.5,
        _ => 0.8,
    };
    let senses = stage();
    for _ in 0..(secs * 60.0) as u32 {
        b.tick(1.0 / 60.0, &senses);
        b.events();
    }
    b
}

impl Book {
    fn new(near: POINT, diary: &Diary, folder: PathBuf) -> Result<Book> {
        unsafe {
            let before = GetForegroundWindow();
            let m = MonitorFromPoint(near, MONITOR_DEFAULTTONEAREST);
            let (mut dpi, mut same) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
            #[cfg(feature = "puppet")]
            let dpi = crate::puppet::dpi().unwrap_or(dpi);
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(m, &mut i);
            let look = if is_dark() { DARK } else { LIGHT };
            let style = WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
            let mut r = RECT::default();
            let _ = AdjustWindowRectExForDpi(&mut r, style, false, WINDOW_EX_STYLE(0), dpi);
            let frame = (r.bottom - r.top) as f32;
            let k = roomy(dpi as f32 / 96.0, (i.rcWork.bottom - i.rcWork.top) as f32 - frame);
            let (w, h) = ((WIDE * k).round() + (r.right - r.left) as f32, (HIGH * k).round() + frame);
            let unit = |n: i32| n as f32 / k;
            let work = Rect::new(unit(i.rcWork.left), unit(i.rcWork.top), unit(i.rcWork.right), unit(i.rcWork.bottom));
            let at = beside(v(unit(near.x), unit(near.y)), w / k, h / k, work) * k;
            let title = HSTRING::from(owner(diary.who()));
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BlotBook"),
                &title,
                style,
                at.x as i32,
                at.y as i32,
                w as i32,
                h as i32,
                None,
                None,
                None,
                None,
            )?;
            let kid = |class: PCWSTR, text: PCWSTR, style: u32, id: usize| {
                let style = WS_CHILD | WINDOW_STYLE(style);
                CreateWindowExW(WINDOW_EX_STYLE(0), class, text, style, 0, 0, 0, 0, Some(hwnd), Some(HMENU(id as *mut _)), None, None)
            };
            let tab = WS_TABSTOP.0;
            let own = BS_OWNERDRAW as u32 | tab;
            let kids = [
                kid(w!("BlotPage"), w!(""), tab | WS_VISIBLE.0, PAGE)?,
                kid(w!("BUTTON"), w!("Earlier"), own | WS_VISIBLE.0, EARLIER)?,
                kid(w!("BUTTON"), w!("Later"), own | WS_VISIBLE.0, LATER)?,
                kid(w!("BUTTON"), w!("Name me"), own | WS_VISIBLE.0, NAME)?,
                kid(w!("BUTTON"), w!("Save as picture"), own | WS_VISIBLE.0, SAVE)?,
                kid(w!("STATIC"), w!("My name is"), 0x200, ASK)?,
                kid(w!("EDIT"), w!(""), tab | ES_AUTOHSCROLL as u32, TYPED)?,
                kid(w!("BUTTON"), w!("That is me"), own, KEEP)?,
            ];
            tell_readers(kids[0]);
            let icon = menu::small_icon(GetModuleHandleW(None).unwrap_or_default().into());
            SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(icon.0 as isize)));
            let mut effects = BOOL(1);
            let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut effects as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
            let mut pages = diary.pages.clone();
            pages.push(diary.today_page());
            let now = Instant::now();
            let blot = actor(&pages[pages.len() - 1]);
            let mut b = Book {
                hwnd,
                look,
                sheet: Sheet::new(WIDE, HIGH, k)?,
                still: Vec::new(),
                turned: None,
                kids,
                brush: HBRUSH::default(),
                at: pages.len() - 1,
                pages,
                name: diary.who().into(),
                asking: false,
                saved: None,
                hot: 0,
                blot,
                turn: 0,
                since: now,
                last: now,
                effects: effects.as_bool(),
                frame: 0,
                painter: Painter::default(),
                canvas: Canvas::default(),
                folder,
                before,
            };
            b.fit();
            Ok(b)
        }
    }

    fn kid(&self, id: usize) -> HWND {
        self.kids[id - PAGE]
    }

    fn focus(&self, id: usize) {
        unsafe {
            let _ = SetFocus(Some(self.kid(id)));
        }
    }

    /// Fits the drawing and everything on it to the window as it is now.
    fn fit(&mut self) {
        unsafe {
            let mut r = RECT::default();
            let _ = GetClientRect(self.hwnd, &mut r);
            let k = (r.bottom as f32 / HIGH).min(r.right as f32 / WIDE).max(0.4);
            if let Ok(s) = Sheet::new(r.right as f32 / k, r.bottom as f32 / k, k) {
                self.sheet = s;
            }
            let l = self.look;
            let set = |what, value: u32| {
                let _ = DwmSetWindowAttribute(self.hwnd, what, &value as *const _ as *const _, 4);
            };
            set(DWMWA_USE_IMMERSIVE_DARK_MODE, l.dark as u32);
            set(DWMWA_CAPTION_COLOR, bgr(l.cover).0);
            set(DWMWA_BORDER_COLOR, bgr(l.cover).0);
            set(DWMWA_TEXT_COLOR, bgr(l.on_cover).0);
            let _ = DeleteObject(self.brush.into());
            self.brush = CreateSolidBrush(bgr(l.paper));
            for (id, r) in PLACES {
                let r = self.sheet.px(r);
                let _ = MoveWindow(self.kid(id), r.left, r.top, r.right - r.left, r.bottom - r.top, false);
                let font = self.sheet.fonts[if id == TYPED { SMALL_HAND } else { LABEL }];
                SendMessageW(self.kid(id), WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(0)));
            }
            SendMessageW(self.kid(TYPED), EM_LIMITTEXT, Some(WPARAM(20)), None);
        }
        self.draw();
    }

    fn page(&self) -> &Page {
        &self.pages[self.at]
    }

    fn go(&mut self, to: usize) {
        if to == self.at {
            return;
        }
        if self.effects {
            self.turned = Some((self.sheet.pixels().to_vec(), Instant::now()));
        }
        self.at = to;
        self.show_page();
    }

    fn show_page(&mut self) {
        self.saved = None;
        self.blot = actor(self.page());
        (self.turn, self.since) = (0, Instant::now());
        unsafe {
            let _ = SetWindowTextW(self.hwnd, &HSTRING::from(owner(&self.name)));
            let page = self.kid(PAGE);
            let _ = SetWindowTextW(page, &HSTRING::from(aloud(self.page())));
            NotifyWinEvent(EVENT_OBJECT_LIVEREGIONCHANGED, page, OBJID_CLIENT.0, CHILDID_SELF as i32);
            let focus = GetFocus();
            for (id, there) in [(EARLIER, self.at > 0), (LATER, self.at + 1 < self.pages.len())] {
                // Whoever holds on to a button that goes away is put back on the page.
                if !there && focus == self.kid(id) {
                    self.focus(PAGE);
                }
                let _ = EnableWindow(self.kid(id), there);
            }
        }
        self.labels();
        self.draw();
    }

    fn labels(&self) {
        let set = |id: usize, s: PCWSTR| unsafe {
            let _ = SetWindowTextW(self.kid(id), s);
            let _ = InvalidateRect(Some(self.kid(id)), None, false);
        };
        set(NAME, if self.name == "Blot" { w!("Name me") } else { w!("Rename me") });
        set(SAVE, if self.saved.is_some() { w!("Saved, show me") } else { w!("Save as picture") });
    }

    /// Swaps the buttons for a line to write a name on, or back.
    fn ask(&mut self, asking: bool) {
        self.asking = asking;
        for id in PAGE + 1..=KEEP {
            let show = (id >= ASK) == asking;
            unsafe {
                let _ = ShowWindow(self.kid(id), if show { SW_SHOWNA } else { SW_HIDE });
            }
        }
        if asking {
            let name = if self.name == "Blot" { "" } else { &self.name };
            unsafe {
                let _ = SetWindowTextW(self.kid(TYPED), &HSTRING::from(name));
                SendMessageW(self.kid(TYPED), EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
            }
        }
        self.draw();
    }

    fn typed(&self) -> String {
        let mut text = [0u16; 64];
        let n = unsafe { GetWindowTextW(self.kid(TYPED), &mut text) };
        String::from_utf16_lossy(&text[..n as usize])
    }

    fn draw(&mut self) {
        let l = self.look;
        let s = &mut self.sheet;
        s.pixels().fill(l.cover);
        let leaf = |i: f32| Rect::new(EDGE + i, EDGE + i, EDGE + PAGE_W + i, EDGE + PAGE_H + i);
        s.card(leaf(2.0), 3.0, 0x151a4b, 14.0, if l.dark { 0.6 } else { 0.22 });
        for i in [4.0, 2.0] {
            s.card(leaf(i), 2.0, blend(l.under, 0x151a4b, 0.10), 0.0, 1.0);
            s.card(leaf(i - 0.8), 2.0, l.under, 0.0, 1.0);
        }
        let so_far = self.at + 1 == self.pages.len();
        s.page(v(EDGE, EDGE), &self.pages[self.at], so_far, &self.name, l);
        if self.asking {
            let r = PLACES[6].1;
            s.card(Rect::new(r.x0 - 8.0, r.y0 - 4.0, r.x1 + 8.0, r.y1 + 4.0), 9.0, l.paper, 0.0, 1.0);
        }
        self.still = self.sheet.pixels().to_vec();
        self.put_blot();
        unsafe {
            let _ = RedrawWindow(Some(self.hwnd), None, None, RDW_INVALIDATE | RDW_ALLCHILDREN);
        }
    }

    /// Wipes the lower half of the page clean and draws Blot on it again.
    fn put_blot(&mut self) {
        let clip = self.sheet.px(Rect::new(EDGE, EDGE + STILL, EDGE + PAGE_W, EDGE + PAGE_H));
        let (w, k) = (self.sheet.w, self.sheet.k);
        let px = self.sheet.pixels();
        for y in clip.top..clip.bottom {
            let row = (y * w + clip.left) as usize..(y * w + clip.right) as usize;
            px[row.clone()].copy_from_slice(&self.still[row]);
        }
        self.painter.draw(&self.blot.shot(), k * ZOOM, &mut self.canvas);
        self.sheet.lay(&self.canvas, (v(EDGE, EDGE) + FEET) * k, clip);
    }

    fn step(&mut self) {
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
            let under = WindowFromPoint(p);
            let hot = self.kids.iter().position(|k| *k == under).map_or(0, |i| i + PAGE);
            if hot != self.hot {
                for id in [hot, self.hot].into_iter().filter(|i| *i > PAGE) {
                    let _ = InvalidateRect(Some(self.kid(id)), None, false);
                }
                self.hot = hot;
            }
            let _ = ScreenToClient(self.hwnd, &mut p);
            // Behind other windows it takes things slowly.
            self.frame += 1;
            let slow = GetForegroundWindow() != self.hwnd && self.frame % 3 != 0;
            if IsIconic(self.hwnd).as_bool() || slow {
                return;
            }
        }
        let dt = self.last.elapsed().as_secs_f32().min(0.1);
        self.last = Instant::now();
        let k = self.sheet.k;
        let mut senses = stage();
        senses.unix += self.since.elapsed().as_secs_f64();
        senses.cursor = (v(p.x as f32, p.y as f32) * (1.0 / k) - v(EDGE, EDGE) - FEET) * (1.0 / ZOOM);
        let acts = part(self.page().scene);
        let (_, secs) = acts[self.turn % acts.len()];
        if self.since.elapsed().as_secs_f32() > secs {
            self.turn += 1;
            self.since = Instant::now();
            self.blot.strike(acts[self.turn % acts.len()].0);
        }
        for part in [dt.min(0.034), (dt - 0.034).min(0.034), dt - 0.068] {
            if part > 0.0 {
                self.blot.tick(part, &senses);
                self.blot.events();
            }
            // It stays where it was drawn.
            if self.blot.act.is_idle() {
                self.blot.act = FOREVER;
            }
        }
        self.put_blot();
        let fresh = self.turned.as_ref().map(|(_, t)| t.elapsed().as_secs_f32() / 0.16);
        if let (Some(t), Some((old, _))) = (fresh, &self.turned) {
            if t < 1.0 {
                let px = self.sheet.pixels();
                px.iter_mut().zip(old).for_each(|(p, o)| *p = blend(*o, *p, t));
            } else {
                self.turned = None;
                self.sheet.pixels().copy_from_slice(&self.still);
                self.put_blot();
            }
        }
        // Only the part that moves, unless a page is being turned.
        let r = self.sheet.px(Rect::new(0.0, STILL, PAGE_W, PAGE_H));
        let part = if fresh.is_some() { None } else { Some(&r as *const _) };
        unsafe {
            let _ = InvalidateRect(Some(self.kid(PAGE)), part, false);
        }
    }

    fn poke(&mut self, at: V2) {
        let d = at - (FEET - v(0.0, 32.0));
        if d.len() < 50.0 {
            self.blot.strike(Act::Do { trick: Trick::Hop, mini: false });
            self.turn = part(self.page().scene).len() - 1;
            self.since = Instant::now();
        }
    }

    fn show(&self, dc: HDC, x: i32, y: i32, w: i32, h: i32) {
        unsafe {
            let _ = BitBlt(dc, 0, 0, w, h, Some(self.sheet.dc), x, y, SRCCOPY);
        }
    }

    fn button(&mut self, d: &DRAWITEMSTRUCT) {
        let id = d.CtlID as usize;
        let Some((_, r)) = PLACES.iter().find(|p| p.0 == id) else { return };
        let (l, r) = (self.look, *r);
        let mut text = [0u16; 32];
        let n = unsafe { GetWindowTextW(d.hwndItem, &mut text) } as usize;
        let label = String::from_utf16_lossy(&text[..n]);
        let is = |state: ODS_FLAGS| d.itemState.0 & state.0 != 0;
        let (off, down, ring) = (is(ODS_DISABLED), is(ODS_SELECTED), is(ODS_FOCUS) && !is(ODS_NOFOCUSRECT));
        self.sheet.fill(r, l.cover);
        if !off {
            let face = r.grow(-2.0);
            if ring {
                self.sheet.card(r, 12.0, l.on_cover, 0.0, 1.0);
                self.sheet.card(r.grow(-2.0), 10.0, l.cover, 0.0, 1.0);
            }
            let face = if ring { face.grow(-1.5) } else { face };
            let colour = if down { l.margin } else if self.hot == id { l.hover } else { l.button };
            self.sheet.card(face, 10.0, colour, 0.0, if self.hot == id || l.dark || down { 1.0 } else { 0.82 });
        }
        let x = r.center().x - self.sheet.wide(&label, LABEL) * 0.5;
        self.sheet.write(&label, x, r.center().y + 4.6, LABEL, if off { l.faint } else { l.on_cover });
        let p = self.sheet.px(r);
        self.show(d.hDC, p.left, p.top, p.right - p.left, p.bottom - p.top);
    }

    /// Draws the page once more, larger and with nothing around it, and hands it
    /// to another thread to be written down.
    fn save(&mut self) {
        let page = self.page();
        let Ok((w, h, px)) = print(page, &self.name, self.look, PRINT) else { return };
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let (day, date) = date_words(page.date);
        let name = format!("Diary, {day} {date} ({:02}.{:02}.{:02}).png", t.wHour, t.wMinute, t.wSecond);
        let (folder, hwnd) = (self.folder.clone(), self.hwnd.0 as usize);
        std::thread::spawn(move || {
            let _ = std::fs::create_dir_all(&folder);
            let (part, path) = (folder.join(format!("{name}.part")), folder.join(name));
            let done = write_png(&part, w, h, &px).is_ok() && std::fs::rename(&part, &path).is_ok();
            let word = Box::into_raw(Box::new(done.then_some(path)));
            unsafe {
                if PostMessageW(Some(HWND(hwnd as *mut _)), SAVED, WPARAM(word as usize), LPARAM(0)).is_err() {
                    drop(Box::from_raw(word));
                }
            }
        });
    }
}

impl Drop for Book {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.brush.into());
        }
    }
}

/// One page and nothing else, as blue, green and red bytes.
fn print(page: &Page, name: &str, l: Look, k: f32) -> Result<(u32, u32, Vec<u8>)> {
    let mut s = Sheet::new(PAGE_W, PAGE_H, k)?;
    s.page(V2::ZERO, page, false, name, l);
    let mut canvas = Canvas::default();
    Painter::default().draw(&pose(page).shot(), k * ZOOM, &mut canvas);
    let all = RECT { left: 0, top: 0, right: s.w, bottom: s.h };
    s.lay(&canvas, FEET * k, all);
    let px = s.pixels().iter().flat_map(|p| [*p as u8, (*p >> 8) as u8, (*p >> 16) as u8]).collect();
    Ok((s.w as u32, s.h as u32, px))
}

/// Where everything is that can be clicked or typed into.
const PLACES: [(usize, Rect); 8] = {
    const fn at(x0: f32, x1: f32) -> Rect {
        Rect { x0, y0: HIGH - 48.0, x1, y1: HIGH - 12.0 }
    }
    let typed = Rect { x0: 116.0, y0: HIGH - 44.0, x1: 298.0, y1: HIGH - 15.0 };
    [
        (PAGE, Rect { x0: EDGE, y0: EDGE, x1: EDGE + PAGE_W, y1: EDGE + PAGE_H }),
        (EARLIER, at(EDGE - 2.0, 94.0)),
        (LATER, at(98.0, 164.0)),
        (NAME, at(188.0, 286.0)),
        (SAVE, at(290.0, WIDE - EDGE + 2.0)),
        (ASK, at(EDGE + 4.0, 104.0)),
        (TYPED, typed),
        (KEEP, at(316.0, WIDE - EDGE + 2.0)),
    ]
};

/// How large it can be drawn without running off a small screen.
fn roomy(k: f32, high: f32) -> f32 {
    k.min((high - 16.0) / HIGH).max(0.5)
}

/// Says that the page is text, and that a new page is worth reading out.
fn tell_readers(page: HWND) {
    unsafe {
        let Ok(a) = CoCreateInstance::<_, IAccPropServices>(&CLSID_AccPropServices, None, CLSCTX_INPROC_SERVER) else { return };
        let me = OBJID_CLIENT.0 as u32;
        let _ = a.SetHwndProp(page, me, CHILDID_SELF, PROPID_ACC_ROLE, &VARIANT::from(ROLE_SYSTEM_STATICTEXT as i32));
        let _ = a.SetHwndProp(page, me, CHILDID_SELF, LiveSetting_Property_GUID, &VARIANT::from(1i32));
    }
}

/// Windows has a PNG writer, so there is no need to bring one.
fn write_png(path: &Path, w: u32, h: u32, bgr: &[u8]) -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let made: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let out = made.CreateStream()?;
        out.InitializeFromFilename(&HSTRING::from(path.as_os_str()), GENERIC_WRITE.0)?;
        let png = made.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        png.Initialize(&out, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        png.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or(Error::from(E_FAIL))?;
        frame.Initialize(None)?;
        frame.SetSize(w, h)?;
        let mut format = GUID_WICPixelFormat24bppBGR;
        frame.SetPixelFormat(&mut format)?;
        frame.WritePixels(h, w * 3, bgr)?;
        frame.Commit()?;
        png.Commit()
    }
}

fn show_in_folder(path: &Path) {
    unsafe {
        let id = ILCreateFromPathW(&HSTRING::from(path.as_os_str()));
        if !id.is_null() {
            let _ = SHOpenFolderAndSelectItems(id, None, 0);
            ILFree(Some(id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_fits_on_a_small_screen() {
        assert_eq!(roomy(1.5, 1000.0), 1.5);
        for (k, high) in [(1.0, 560.0), (1.25, 500.0), (2.0, 980.0)] {
            assert!(roomy(k, high) * HIGH <= high && roomy(k, high) >= 0.5);
        }
    }

    #[test]
    fn nothing_overlaps_and_everything_is_inside() {
        let room = Rect::new(0.0, 0.0, WIDE, HIGH);
        for group in [&PLACES[0..5], &PLACES[5..8]] {
            for (i, (_, a)) in group.iter().enumerate() {
                assert!(a.x0 >= room.x0 && a.x1 <= room.x1 && a.y1 <= room.y1);
                assert!(group[..i].iter().all(|(_, b)| a.x0 >= b.x1 || a.y0 >= b.y1));
            }
        }
    }

    /// Every entry has to fit on the lines at every size, however long the name.
    #[test]
    fn every_page_fits_its_lines() {
        for k in [1.0, 1.25, 1.5, 2.0, PRINT] {
            let s = Sheet::new(10.0, 10.0, k).unwrap();
            for seed in 0..300 {
                let p = Diary::sample(seed);
                let font = if s.wrap(&p.text, HAND, PAGE_W - LEFT - RIGHT).len() > LINES { SMALL_HAND } else { HAND };
                let lines = s.wrap(&p.text, font, PAGE_W - LEFT - RIGHT);
                assert!(lines.len() <= LINES, "{k} {} {}", lines.len(), p.text);
            }
        }
    }

    #[test]
    fn a_saved_page_is_a_real_picture() {
        let dir = std::env::temp_dir().join("BlotTestPage");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("page.png");
        write_png(&path, 3, 2, &[7; 18]).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"\x89PNG") && bytes[16..24] == [0, 0, 0, 3, 0, 0, 0, 2]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Not a test but a way to look at pages without opening a window.
    /// `BLOT_PAGES` says where they go.
    #[test]
    #[ignore]
    fn look_at_pages() {
        let out = PathBuf::from(std::env::var("BLOT_PAGES").unwrap());
        let shapes = ["Blot", "Tiger", "Giraffe", "Peacock", "Crab", "Owl", "Ghost", "Dragon"];
        let scenes = [Scene::Party, Scene::Cross, Scene::Loved, Scene::Asleep, Scene::Full, Scene::Sly, Scene::Proud, Scene::Calm];
        for (i, (shape, scene)) in shapes.iter().zip(scenes).enumerate() {
            let mut p = Diary::sample(i as u64 * 7 + 1);
            (p.shape, p.scene) = (shape.to_string(), scene);
            for (look, l) in [("light", LIGHT), ("dark", DARK)] {
                let name = if i % 2 == 0 { "Blot" } else { "Sir Pudding the Thir" };
                let (w, h, px) = print(&p, name, l, 1.5).unwrap();
                write_png(&out.join(format!("{i}-{look}.png")), w, h, &px).unwrap();
            }
        }
    }

    #[test]
    fn a_page_can_be_read_out() {
        let mut p = Page::default();
        (p.date, p.text, p.falls, p.meals) = (20_813, "I fell.".into(), 1, 2);
        assert_eq!(aloud(&p), "Saturday, 26 December 2026. I fell. 2 meals, 1 fall.");
    }
}
