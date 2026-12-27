//! The ball has two panels of its own. One shows the ball and takes hold of the
//! pointer over it. The other shows its shadow and splashes and lets everything
//! through.

use blot_core::paint::Canvas;
use blot_core::{Blot, V2};
use objc2::MainThreadMarker;

use crate::panel::Panel;

pub struct Toy {
    ball: Panel,
    ground: Panel,
    canvas: Canvas,
    /// The last picture is still right.
    done: bool,
}

impl Toy {
    pub fn new(mtm: MainThreadMarker) -> Toy {
        Toy { ground: Panel::new(mtm, false), ball: Panel::new(mtm, false), canvas: Canvas::default(), done: false }
    }

    pub fn draw(&mut self, blot: &Blot, scale: f32, tall: f64) {
        let (Some(ball), Some(look)) = (blot.ball(), blot.ball_look()) else {
            self.hide();
            return;
        };
        if self.done && !ball.busy() {
            return;
        }
        self.done = !ball.busy();
        if look.draw_ground(scale, &mut self.canvas) {
            self.ground.show(&self.canvas, scale, tall, ball.shown());
        } else {
            self.ground.hide();
        }
        look.draw(scale, &mut self.canvas);
        self.ball.show(&self.canvas, scale, tall, ball.shown());
    }

    /// A file on its way to somewhere never stops at the ball, so a button that
    /// went down elsewhere is left alone.
    pub fn catch(&mut self, blot: &Blot, p: V2, button: bool) {
        self.ball.catch(blot.ball_held() || !button && blot.touches_ball(p));
    }

    pub fn hide(&mut self) {
        self.ball.hide();
        self.ground.hide();
        self.done = false;
    }

    pub fn look_again(&mut self) {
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
