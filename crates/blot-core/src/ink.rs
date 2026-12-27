use crate::math::*;
use crate::mind::Food;
use crate::shape::Shape;
use crate::world::WinId;

#[derive(Clone, Copy, Debug)]
pub struct Drop {
    pub pos: V2,
    pub vel: V2,
    pub r: f32,
    pub life: f32,
    /// Where it is drawn. Updated twelve times a second for a hand-drawn feel.
    pub shown: V2,
}

#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub pos: V2,
    pub r: f32,
    pub tilt: f32,
    pub age: f32,
    pub life: f32,
    pub win: Option<WinId>,
    /// Nothing for real ink, otherwise the colour of whoever left it.
    pub tint: Option<[f32; 3]>,
}

impl Mark {
    pub fn alpha(&self) -> f32 {
        smooth(0.0, 0.08, self.age) * (1.0 - smooth(self.life * 0.55, self.life, self.age))
    }
    pub fn wet(&self) -> f32 {
        1.0 - smooth(0.0, 6.0, self.age)
    }
}

/// The colour of a footprint. Pale feet leave a darker print, or it would not
/// show on a white page.
pub fn print_tint(shape: &Shape) -> Option<[f32; 3]> {
    if shape.is_ink() {
        return None;
    }
    let c = shape.feet.unwrap_or(shape.coat);
    let bright = c[0] * 0.3 + c[1] * 0.6 + c[2] * 0.1;
    Some(c.map(|x| x * lerp(0.9, 0.55, smooth(0.35, 0.85, bright))))
}

/// A file on its way in or out of the mouth.
#[derive(Clone, Copy, Debug)]
pub struct Noodle {
    pub from: V2,
    pub food: Food,
    /// 0 is a whole page, 1 is swallowed.
    pub t: f32,
}

/// The smaller half after it splits in two.
#[derive(Clone, Copy, Debug)]
pub struct Twin {
    pub pos: V2,
    pub vel: V2,
    pub r: f32,
    pub squash: Spring,
    pub blink: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Ring {
    pub pos: V2,
    pub age: f32,
}
