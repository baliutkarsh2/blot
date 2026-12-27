//! The window his words appear in. A click on it counts as a click on him.

use blot_core::paint::Canvas;
use blot_core::talk::{self, Shown, Words};
use blot_core::{v, Rect, V2};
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
    drawn: Option<(V2, f32, i32)>,
    at: Option<(V2, f32)>,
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
            at: None,
            through: false,
        })
    }

    pub fn window(&self) -> HWND {
        self.sprite.hwnd
    }

    /// `him` is where he is on the screen, in pixels.
    pub fn draw(&mut self, shown: Option<Shown>, him: Rect, room: Rect, k: f32, dragging: bool) {
        let Some(shown) = shown else { return self.hide() };
        self.let_through(dragging);
        if self.of.0 != shown.text || self.of.1 != k {
            self.words = write(&talk::lines(shown.text), k);
            self.of = (shown.text.into(), k);
            self.drawn = None;
        }
        // He breathes and bobs, and words that did the same could not be read.
        let want = (v(him.center().x, him.y0 - 3.0 * k), him.y1 + 3.0 * k);
        let (tip, low) = match self.at {
            Some((p, low)) if p.dist(want.0) < 5.0 * k => (p, low),
            Some((p, low)) if p.dist(want.0) < 160.0 * k => (p.lerp(want.0, 0.35), low + (want.1 - low) * 0.35),
            _ => want,
        };
        self.at = Some((tip, low));
        let now = (tip, shown.up, shown.time.map_or(-1, |t| (t * 200.0) as i32));
        if self.drawn == Some(now) && self.sprite.visible {
            return;
        }
        self.drawn = Some(now);
        talk::draw(&self.words, &shown, tip, low, room, k, &mut self.canvas);
        self.sprite.show(&self.canvas);
    }

    /// A file on its way to somewhere never stops at his words.
    fn let_through(&mut self, on: bool) {
        if on != self.through {
            self.through = on;
            self.sprite.let_through(on);
        }
    }

    pub fn hide(&mut self) {
        self.sprite.hide();
        (self.at, self.drawn) = (None, None);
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
