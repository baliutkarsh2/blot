//! The window his words appear in. A click on it counts as a click on him.

use blot_core::paint::Canvas;
use blot_core::talk::{self, Shown, Spot, Words};
use blot_core::{Rect, V2};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::app::{class, pass_wheel, post, Msg};
use crate::sprite::Sprite;

pub struct Bubble {
    sprite: Sprite,
    canvas: Canvas,
    words: Words,
    /// What the words were written from.
    of: (String, f32),
    drawn: Option<(Rect, f32, i32)>,
    spot: Spot,
    through: bool,
}

impl Bubble {
    pub fn new() -> Result<Bubble> {
        class(w!("BlotWords"), Some(on_bubble));
        Ok(Bubble {
            sprite: Sprite::new(w!("BlotWords"), w!("Blot"), false)?,
            canvas: Canvas::default(),
            words: Words::default(),
            of: Default::default(),
            drawn: None,
            spot: Spot::default(),
            through: false,
        })
    }

    pub fn window(&self) -> HWND {
        self.sprite.hwnd
    }

    /// `him` is where he is on the screen, in pixels, and `press` is where the
    /// pointer is while a button is down.
    pub fn draw(&mut self, shown: Option<Shown>, him: Rect, room: Rect, k: f32, press: Option<V2>) {
        let Some(shown) = shown else { return self.hide() };
        self.make_way(press);
        if self.of.0 != shown.text || self.of.1 != k {
            self.words = write(&talk::lines(shown.text), k);
            self.of = (shown.text.into(), k);
            self.drawn = None;
        }
        let him = self.spot.follow(him, k);
        let now = (him, shown.up, shown.time.map_or(-1, |t| (t * 200.0) as i32));
        if self.drawn == Some(now) && self.sprite.visible {
            return;
        }
        self.drawn = Some(now);
        talk::draw(&self.words, &shown, &mut self.spot, him, room, k, &mut self.canvas);
        self.sprite.show(&self.canvas);
    }

    /// A file on its way to somewhere never stops at his words. A press that began
    /// on them is a click, and Windows may only be about to deliver it.
    fn make_way(&mut self, press: Option<V2>) {
        let on = press.is_some_and(|p| self.through || !self.covers(p));
        if on != self.through {
            self.through = on;
            self.sprite.let_through(on);
        }
    }

    fn covers(&self, p: V2) -> bool {
        let c = &self.canvas;
        self.sprite.visible && Rect::new(c.x as f32, c.y as f32, c.x as f32 + c.w as f32, c.y as f32 + c.h as f32).contains(p)
    }

    pub fn hide(&mut self) {
        self.sprite.hide();
        (self.spot, self.drawn) = (Spot::default(), None);
    }

    pub fn visible(&self) -> bool {
        self.sprite.visible
    }

    pub fn look_again(&mut self) {
        self.sprite.look_again();
        self.drawn = None;
    }

    pub fn raise(&self) {
        self.sprite.to_front();
    }
}

/// Lets Windows write the words, in white on black, and keeps how white it got.
fn write(lines: &[&str], k: f32) -> Words {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let font = CreateFontW(
            -(14.5 * k).round() as i32,
            0,
            0,
            0,
            600,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            DEFAULT_PITCH.0 as u32,
            w!("Segoe UI"),
        );
        let old = SelectObject(dc, font.into());
        let wide: Vec<Vec<u16>> = lines.iter().map(|l| l.encode_utf16().collect()).collect();
        let sizes: Vec<SIZE> = wide
            .iter()
            .map(|l| {
                let mut s = SIZE::default();
                let _ = GetTextExtentPoint32W(dc, l, &mut s);
                s
            })
            .collect();
        let (w, row) = (sizes.iter().map(|s| s.cx).max().unwrap_or(1).max(1), sizes.iter().map(|s| s.cy).max().unwrap_or(1).max(1));
        let h = row * lines.len() as i32;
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
        let mut out = Words::default();
        if let Ok(bmp) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            let was = SelectObject(dc, bmp.into());
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0x00ff_ffff));
            for (i, l) in wide.iter().enumerate() {
                let _ = TextOutW(dc, (w - sizes[i].cx) / 2, row * i as i32, l);
            }
            let _ = GdiFlush();
            let px = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize);
            out = Words { w: w as usize, h: h as usize, ink: px.iter().map(|p| (p >> 8) as u8).collect() };
            SelectObject(dc, was);
            let _ = DeleteObject(bmp.into());
        }
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
        let _ = DeleteDC(dc);
        out
    }
}

unsafe extern "system" fn on_bubble(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_SETCURSOR => {
                if let Ok(c) = LoadCursorW(None, IDC_HAND) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => post(Msg::Read),
            WM_RBUTTONUP => post(Msg::Menu),
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => pass_wheel(m, a, b),
            _ => return DefWindowProcW(w, m, a, b),
        }
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_on_his_words_stays_there_and_a_file_goes_past() {
        let mut b = Bubble::new().unwrap();
        // Far off to the side, where nobody sees it.
        let (him, room) = (Rect::new(-9060.0, -9060.0, -9000.0, -9000.0), Rect::new(-9900.0, -9900.0, -8000.0, -8000.0));
        let mut frame = |press| {
            b.draw(Some(Shown { text: talk::UNDO, up: 1.0, time: Some(0.5) }), him, room, 1.0, press);
            let mut r = RECT::default();
            let clear = unsafe {
                let _ = GetWindowRect(b.window(), &mut r);
                WINDOW_EX_STYLE(GetWindowLongW(b.window(), GWL_EXSTYLE) as u32).contains(WS_EX_TRANSPARENT)
            };
            (V2 { x: (r.left + r.right) as f32 / 2.0, y: (r.top + r.bottom) as f32 / 2.0 }, clear)
        };
        let (on, clear) = frame(None);
        assert!(!clear);
        assert!(!frame(Some(on)).1, "the click would fall through");
        assert!(!frame(None).1);
        let off = V2 { x: on.x, y: on.y + 300.0 };
        assert!(frame(Some(off)).1 && frame(Some(on)).1, "the file would get stuck");
        assert!(!frame(None).1);
    }

    #[test]
    fn windows_writes_every_line_he_can_say() {
        for (text, k) in [("burp", 1.0), (talk::TWICE, 1.25), (talk::UNDO, 2.0)] {
            let lines = talk::lines(text);
            let w = write(&lines, k);
            assert_eq!(w.ink.len(), w.w * w.h);
            assert!(w.h as f32 > 15.0 * k * lines.len() as f32, "{text}");
            assert!(w.ink.iter().filter(|i| **i > 200).count() > 40, "{text} is blank");
        }
    }
}
