//! A creature that lives on a sheet of stickers. It is painted with a white cut
//! edge and a soft shadow, on nothing, so it looks right on any background.

use blot_core::paint::{Canvas, Painter};
use blot_core::{v, Act, Blot, Mind, Rect, Screen, Senses, Shape, Shot, Trick, V2};

/// The white edge around it, in points.
pub const EDGE: f32 = 2.6;
const FOREVER: Act = Act::Rest { dur: 1.0e9 };
/// Straight ahead, for whoever has no pointer to look at.
pub const AHEAD: V2 = v(0.0, -30.0);

/// Everything needed to paint one. Kept, since painting happens often.
#[derive(Default)]
pub struct Desk {
    painter: Painter,
    art: Canvas,
    far: Vec<u16>,
    /// The finished sticker. Its place is counted in pixels from the feet.
    pub out: Canvas,
}

pub struct Sticker {
    pub shape: &'static Shape,
    blot: Blot,
    pop: f32,
    pop_v: f32,
    /// How large it is drawn, how tall it is and how far below its feet it reaches.
    zoom: f32,
    tall: f32,
    low: f32,
    fits: bool,
    /// How long nothing about it has changed much.
    calm: f32,
    /// It has not found its balance yet.
    fresh: bool,
    /// The last trick somebody asked for.
    asked: Option<Trick>,
    /// The picture somebody has of it is still right.
    pub made: bool,
}

/// A little stage of its own, with its feet at the origin.
fn stage() -> Senses {
    let room = Rect::new(-400.0, -600.0, 400.0, 0.0);
    Senses { unix: 1.0e9, hour: 14.0, cursor: AHEAD, screens: vec![Screen { full: room, work: room }], ..Default::default() }
}

impl Sticker {
    pub fn new(shape: &'static Shape, seed: u64) -> Sticker {
        let senses = stage();
        let mut blot = Blot::wake(Mind::new(seed, senses.unix), &senses);
        blot.wear(shape);
        blot.act = FOREVER;
        Sticker { shape, blot, pop: 1.0, pop_v: 0.0, zoom: 1.0, tall: 0.0, low: 0.0, fits: false, calm: 0.0, fresh: true, asked: None, made: false }
    }

    fn settle(&mut self) {
        for _ in 0..30 {
            self.live(1.0 / 60.0, 1.0, AHEAD, 1.0e9);
        }
        self.fresh = false;
    }

    pub fn wear(&mut self, shape: &'static Shape) {
        self.shape = shape;
        self.blot.wear(shape);
        (self.pop, self.pop_v, self.calm) = (0.8, 5.0, 0.0);
        self.refit();
    }

    pub fn hop(&mut self) {
        self.blot.perform(Trick::Hop);
        self.blot.act = Act::Do { trick: Trick::Hop, mini: true };
    }

    pub fn perform(&mut self, trick: Trick) {
        self.asked = Some(trick);
        self.blot.perform(trick);
    }

    pub fn push(&mut self, k: f32) {
        self.pop_v += k;
    }

    /// Whoever is stroked thinks of tricks. There is no room to jump, or for a second one.
    fn may(&self) -> bool {
        match self.blot.act {
            Act::Do { trick: Trick::Hop, mini: true } | Act::Pet | Act::Rest { .. } => true,
            Act::Do { trick, .. } => self.asked == Some(trick) || matches!(trick, Trick::Spin | Trick::Wave | Trick::Bow),
            _ => false,
        }
    }

    /// Says whether it moved enough to be worth painting.
    pub fn live(&mut self, dt: f32, goal: f32, cursor: V2, unix: f64) -> bool {
        self.pop_v += ((goal - self.pop) * 420.0 - self.pop_v * 22.0) * dt;
        self.pop += self.pop_v * dt;
        let springy = (goal - self.pop).abs() > 0.003 || self.pop_v.abs() > 0.03;
        self.blot.tick(dt, &Senses { cursor, unix, ..stage() });
        self.blot.events();
        if !self.may() {
            self.blot.act = FOREVER;
        }
        let lively = springy || !matches!(self.blot.act, Act::Rest { .. });
        self.calm = if lively { 0.0 } else { self.calm + dt };
        lively
    }

    /// A good moment to stop. Nobody wants to be remembered in the middle of a blink.
    pub fn can_freeze(&self) -> bool {
        self.calm > 0.6 && self.blot.shot().pose.open > 0.9 || self.calm > 3.0
    }

    fn shot(&self) -> Shot {
        let mut shot = self.blot.shot();
        shot.shadow = 0.0;
        shot.drops.clear();
        shot
    }

    /// The size it should have has to be found again.
    pub fn refit(&mut self) {
        (self.fits, self.made) = (false, false);
    }

    /// Finds the size at which it fills this much room when it stands still.
    pub fn fit(&mut self, desk: &mut Desk, w: f32, h: f32, most: f32) {
        if std::mem::replace(&mut self.fits, true) {
            return;
        }
        let mut still = Sticker::new(self.shape, 1);
        still.settle();
        let c = &mut desk.art;
        desk.painter.draw(&still.shot(), 1.0, c);
        let solid = |i: &usize| c.px[*i] >> 24 > 60;
        let first = (0..c.px.len()).find(solid).map_or(0, |i| i / c.w);
        let last = (0..c.px.len()).rev().find(solid).map_or(1, |i| i / c.w + 1);
        self.low = (c.y + last as i32) as f32;
        self.tall = (last - first) as f32;
        self.zoom = (h / self.tall).min(w / c.w as f32).clamp(0.2, most);
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// How tall it is on the page, and how far its feet are above its lowest part.
    pub fn stands(&self) -> (f32, f32) {
        (self.tall * self.zoom, self.low * self.zoom)
    }

    /// Paints it `zoom` times as large, at `k` pixels to a point, and no wider than
    /// `half` to either side.
    pub fn paint(&mut self, desk: &mut Desk, zoom: f32, k: f32, half: f32, lift: f32, dark: bool) {
        if self.fresh {
            self.settle();
        }
        self.made = true;
        let zoom = (zoom * self.pop.max(0.05) * k).max(0.05);
        desk.painter.draw(&self.shot(), zoom, &mut desk.art);
        // Long tails push the whole sticker over a little instead of being cut.
        let c = &desk.art;
        let (left, right, half) = (c.x as f32, (c.x + c.w as i32) as f32, half * k);
        let push = (-left - half).max(0.0) - (right - half).max(0.0);
        stick(&desk.art, &mut desk.far, &mut desk.out, k, lift, dark);
        desk.out.x += push.round() as i32;
    }

    pub fn paint_small(&mut self, desk: &mut Desk, zoom: f32, k: f32, half: f32, dark: bool) {
        let lift = ((self.pop - 1.0) * 14.0).clamp(0.0, 3.0);
        self.paint(desk, zoom, k, half, lift, dark);
    }
}

/// Adds a white cut edge and a shadow that grows as it lifts off the page.
fn stick(c: &Canvas, far: &mut Vec<u16>, out: &mut Canvas, k: f32, lift: f32, dark: bool) {
    let edge = EDGE * k;
    let pad = (edge + (4.0 + lift * 2.0) * k) as usize + 2;
    let (w, h) = (c.w + pad * 2, c.h + pad * 2);
    // Distance to the drawing in thirds of a pixel, found with two sweeps.
    far.clear();
    far.resize(w * h, 9999);
    for y in 0..c.h {
        for x in 0..c.w {
            let a = (c.px[y * c.w + x] >> 24) as u16;
            if a > 40 {
                far[(y + pad) * w + x + pad] = 3 - (a * 3 / 255).min(3);
            }
        }
    }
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
    out.reset(c.x - pad as i32, c.y - pad as i32, w, h);
    let drop = ((1.2 + lift) * k) as usize;
    let soft = (3.2 + lift) * k;
    let strong = if dark { 0.55 } else { 0.30 };
    for y in 0..h {
        for x in 0..w {
            let d = far[y * w + x] as f32 / 3.0;
            let shade = if y >= drop { far[(y - drop) * w + x] as f32 / 3.0 - edge } else { 99.0 * k };
            if d > edge + 1.0 && shade > soft {
                continue;
            }
            let shadow = (1.0 - (shade / soft).clamp(0.0, 1.0)).powi(2) * strong;
            let white = (edge + 0.5 - d).clamp(0.0, 1.0);
            let top = match (y.checked_sub(pad), x.checked_sub(pad)) {
                (Some(y), Some(x)) if x < c.w && y < c.h => c.px[y * c.w + x],
                _ => 0,
            };
            out.px[y * w + x] = over(shadow, white, top);
        }
    }
}

/// A dark shadow, white paper over it and a finished pixel on top.
fn over(shadow: f32, white: f32, top: u32) -> u32 {
    let left = 1.0 - (top >> 24) as f32 / 255.0;
    let ch = |n: u32, ink: f32, paper: f32| {
        let under = ink * shadow * (1.0 - white) + paper * white;
        (((top >> n & 255) as f32 + under * left * 255.0 + 0.5) as u32).min(255) << n
    };
    ch(24, 1.0, 1.0) | ch(16, 0.06, 1.0) | ch(8, 0.06, 1.0) | ch(0, 0.12, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use blot_core::shapes;

    #[test]
    fn colours_never_shine_through_more_than_they_should() {
        let mut desk = Desk::default();
        for name in ["Blot", "Fox", "Peacock"] {
            let mut s = Sticker::new(shapes::named(name).unwrap(), 3);
            for (k, dark) in [(1.0, false), (2.0, true)] {
                s.paint_small(&mut desk, 0.88, k, 50.0, dark);
                let o = &desk.out;
                assert_eq!(o.px.len(), o.w * o.h);
                assert!(o.px.iter().all(|p| [16, 8, 0].iter().all(|n| p >> n & 255 <= p >> 24)), "{name}");
                assert!(o.px.iter().any(|p| *p == 0xffffffff) && o.px[0] == 0);
            }
        }
    }

    #[test]
    fn everyone_calms_down_and_is_awake_in_the_picture() {
        for shape in shapes::all() {
            let mut s = Sticker::new(shape, 5);
            s.hop();
            let mut n = 0;
            while !s.can_freeze() {
                s.live(1.0 / 60.0, 1.0, AHEAD, 1.0e9);
                n += 1;
                assert!(n < 600, "{} never stops", shape.name);
            }
            assert!(s.shot().pose.open > 0.6, "{}", shape.name);
        }
    }

    #[test]
    fn it_never_thinks_of_a_trick_that_needs_more_room() {
        for (seed, shape) in shapes::all().iter().enumerate().step_by(3) {
            let mut s = Sticker::new(shape, seed as u64 + 1);
            s.hop();
            for n in 0..1800 {
                // A pointer that strokes it now and then.
                let cursor = if n % 400 < 150 { v((n as f32 * 0.2).sin() * 20.0, -30.0) } else { AHEAD };
                s.live(1.0 / 60.0, 1.0, cursor, 1.0e9 + n as f64 / 60.0);
                let shot = s.shot();
                assert!(shot.twin.is_none(), "{} split in two", shape.name);
                assert!(shot.base.y > -40.0, "{} jumped off the page", shape.name);
            }
        }
    }

    #[test]
    fn it_finds_a_size_that_fits() {
        let mut desk = Desk::default();
        for name in ["Giraffe", "Peacock", "Snail"] {
            let mut s = Sticker::new(shapes::named(name).unwrap(), 5);
            s.fit(&mut desk, 300.0, 200.0, 9.0);
            s.paint(&mut desk, s.zoom(), 1.0, 150.0, 2.0, false);
            let white = |i: &usize| desk.out.px[*i] == 0xffffffff;
            let all: Vec<usize> = (0..desk.out.px.len()).filter(white).collect();
            let tall = all[all.len() - 1] / desk.out.w - all[0] / desk.out.w;
            assert!((desk.out.w as f32) < 324.0 && (150..212).contains(&tall), "{name} {} {tall}", desk.out.w);
        }
    }
}
