//! The ball has windows of its own. One shows the ball and nothing else, so only
//! the ball catches clicks. Its shadow and splashes are in another that lets
//! everything through.

use blot_core::ball::SIZE;
use blot_core::paint::Canvas;
use blot_core::{Blot, Senses};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::app::{class, pass_wheel, post, Msg};
use crate::sprite::Sprite;

pub struct Toy {
    ball: Sprite,
    ground: Sprite,
    canvas: Canvas,
    /// The last picture is still right.
    done: bool,
    /// A button went down somewhere else, so the hand may be dragging a file.
    busy_hand: Option<bool>,
    through: bool,
}

impl Toy {
    pub fn new() -> Result<Toy> {
        class(w!("BlotBall"), Some(on_ball));
        Ok(Toy {
            ground: Sprite::new(w!("BlotPrints"), w!("Blot"), true)?,
            ball: Sprite::new(w!("BlotBall"), w!("Blot"), false)?,
            canvas: Canvas::default(),
            done: false,
            busy_hand: None,
            through: false,
        })
    }

    pub fn windows(&self) -> [HWND; 2] {
        [self.ball.hwnd, self.ground.hwnd]
    }

    pub fn draw(&mut self, blot: &Blot, s: &Senses, scale: f32) {
        let Some(ball) = blot.ball() else {
            self.hide();
            return;
        };
        if !s.button {
            self.busy_hand = None;
        } else if self.busy_hand.is_none() {
            self.busy_hand = Some(s.cursor.dist(ball.shown()) > SIZE * 4.0);
        }
        self.let_through(self.busy_hand == Some(true) && !blot.ball_held());
        if self.done && !ball.busy() {
            return;
        }
        let Some(look) = blot.ball_look() else { return };
        self.done = !ball.busy();
        if look.draw_ground(scale, &mut self.canvas) {
            self.ground.show(&self.canvas);
        } else {
            self.ground.hide();
        }
        look.draw(scale, &mut self.canvas);
        self.ball.show(&self.canvas);
    }

    /// A file on its way to somewhere never stops at the ball.
    fn let_through(&mut self, on: bool) {
        if on == self.through {
            return;
        }
        self.through = on;
        unsafe {
            let style = GetWindowLongW(self.ball.hwnd, GWL_EXSTYLE);
            let bit = WS_EX_TRANSPARENT.0 as i32;
            SetWindowLongW(self.ball.hwnd, GWL_EXSTYLE, if on { style | bit } else { style & !bit });
        }
    }

    pub fn hide(&mut self) {
        self.ball.hide();
        self.ground.hide();
        self.done = false;
    }

    pub fn look_again(&mut self) {
        self.ball.look_again();
        self.ground.look_again();
        self.done = false;
    }

    /// The shadow belongs behind Blot and the ball in front of it.
    pub fn raise_shadow(&self) {
        self.ground.to_front();
    }
    pub fn raise_ball(&self) {
        self.ball.to_front();
    }
}

unsafe extern "system" fn on_ball(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_SETCURSOR => {
                if let Ok(c) = LoadCursorW(None, IDC_HAND) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                SetCapture(w);
                let mut p = POINT { x: (b.0 & 0xffff) as i16 as i32, y: (b.0 >> 16 & 0xffff) as i16 as i32 };
                let _ = ClientToScreen(w, &mut p);
                post(Msg::GrabBall(p.x, p.y));
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
            }
            WM_CAPTURECHANGED => post(Msg::DropBall),
            WM_RBUTTONUP => post(Msg::Menu),
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => pass_wheel(m, a, b),
            _ => return DefWindowProcW(w, m, a, b),
        }
    }
    LRESULT(0)
}
