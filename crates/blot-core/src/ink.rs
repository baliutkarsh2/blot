use crate::math::*;
use crate::mind::Food;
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
}

impl Mark {
    pub fn alpha(&self) -> f32 {
        smooth(0.0, 0.08, self.age) * (1.0 - smooth(self.life * 0.55, self.life, self.age))
    }
    pub fn wet(&self) -> f32 {
        1.0 - smooth(0.0, 6.0, self.age)
    }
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
