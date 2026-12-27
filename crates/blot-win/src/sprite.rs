//! A borderless window with real transparency. Where a pixel is empty, clicks
//! pass straight through to whatever is underneath.

use blot_core::paint::Canvas;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Sprite {
    pub hwnd: HWND,
    dc: HDC,
    bmp: HBITMAP,
    bits: *mut u32,
    room: (i32, i32),
    pub visible: bool,
    /// Pictures in a row that Windows would not take.
    refused: u32,
}

impl Sprite {
    pub fn new(class: PCWSTR, name: PCWSTR, through: bool) -> Result<Sprite> {
        let mut ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        if through {
            ex |= WS_EX_TRANSPARENT;
        }
        unsafe {
            let hwnd = CreateWindowExW(ex, class, name, WS_POPUP, 0, 0, 1, 1, None, None, None, None)?;
            let dc = CreateCompatibleDC(None);
            let mut s = Sprite { hwnd, dc, bmp: HBITMAP::default(), bits: std::ptr::null_mut(), room: (0, 0), visible: false, refused: 0 };
            s.grow(256, 256)?;
            Ok(s)
        }
    }

    fn grow(&mut self, w: i32, h: i32) -> Result<()> {
        let room = (w.max(self.room.0), h.max(self.room.1));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: room.0,
                biHeight: -room.1,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(self.dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            SelectObject(self.dc, bmp.into());
            if !self.bmp.is_invalid() {
                let _ = DeleteObject(self.bmp.into());
            }
            (self.bmp, self.bits, self.room) = (bmp, bits.cast(), room);
        }
        Ok(())
    }

    pub fn show(&mut self, c: &Canvas) {
        let (w, h) = (c.w as i32, c.h as i32);
        if (w > self.room.0 || h > self.room.1) && self.grow((w + 63) & !63, (h + 63) & !63).is_err() {
            return;
        }
        unsafe {
            for y in 0..c.h {
                let row = self.bits.add(y * self.room.0 as usize);
                std::ptr::copy_nonoverlapping(c.px.as_ptr().add(y * c.w), row, c.w);
            }
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let shown = UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&POINT { x: c.x, y: c.y }),
                Some(&SIZE { cx: w, cy: h }),
                Some(self.dc),
                Some(&POINT { x: 0, y: 0 }),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            self.refused = if shown.is_ok() { 0 } else { self.refused + 1 };
            if !self.visible {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.visible = true;
            }
        }
    }

    /// True when the window is gone or has stopped taking pictures.
    pub fn is_lost(&self) -> bool {
        self.refused > 600 || !unsafe { IsWindow(Some(self.hwnd)) }.as_bool()
    }

    /// Believes what Windows says about whether it can be seen.
    pub fn look_again(&mut self) {
        self.visible = unsafe { IsWindowVisible(self.hwnd) }.as_bool();
    }

    pub fn hide(&mut self) {
        if self.visible {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.visible = false;
        }
    }

    const KEEP: SET_WINDOW_POS_FLAGS =
        SET_WINDOW_POS_FLAGS(SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOACTIVATE.0 | SWP_NOOWNERZORDER.0 | SWP_NOSENDCHANGING.0);

    /// Lets the mouse go to whatever is underneath, or stops it here again.
    pub fn let_through(&self, on: bool) {
        unsafe {
            let style = GetWindowLongW(self.hwnd, GWL_EXSTYLE);
            let bit = WS_EX_TRANSPARENT.0 as i32;
            SetWindowLongW(self.hwnd, GWL_EXSTYLE, if on { style | bit } else { style & !bit });
        }
    }

    pub fn to_front(&self) {
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, Self::KEEP);
        }
    }

    pub fn just_behind(&self, win: HWND) {
        unsafe {
            let top = WINDOW_EX_STYLE(GetWindowLongW(win, GWL_EXSTYLE) as u32).contains(WS_EX_TOPMOST);
            if !top {
                let _ = SetWindowPos(self.hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, Self::KEEP);
            }
            let _ = SetWindowPos(self.hwnd, Some(win), 0, 0, 0, 0, Self::KEEP);
        }
    }
}

impl Drop for Sprite {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bmp.into());
        }
    }
}
