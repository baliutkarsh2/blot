//! One page of the diary, drawn into plain memory. Only the letters come from
//! somewhere else, so all of this can be tried on any computer.

use blot_core::diary::date_words;
use blot_core::paint::{Canvas, Painter};
use blot_core::{blot::trick_time, shapes, v, Act, Blot, Food, Mind, Page, Rect, Scene, Screen, Senses, Trick, V2};

// Sizes in points, counted from the top left of the window.
pub const PAGE_W: f32 = 404.0;
pub const PAGE_H: f32 = 536.0;
pub const EDGE: f32 = 16.0;
const BAR: f32 = 62.0;
pub const WIDE: f32 = PAGE_W + EDGE * 2.0;
pub const HIGH: f32 = PAGE_H + EDGE + BAR;
const LEFT: f32 = 36.0;
const RIGHT: f32 = 24.0;
const FIRST_RULE: f32 = 120.0;
const RULE: f32 = 31.0;
pub const LINES: usize = 9;
/// Where the blotting paper begins, and where Blot stands on it.
const PAD_TOP: f32 = 398.0;
pub const FEET: V2 = V2 { x: 276.0, y: 514.0 };
pub const ZOOM: f32 = 1.45;
/// Nothing above this moves.
pub const STILL: f32 = 200.0;
/// How much larger the saved picture is.
pub const PRINT: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub dark: bool,
    pub cover: u32,
    under: u32,
    pub paper: u32,
    pub ink: u32,
    soft: u32,
    rule: u32,
    pub margin: u32,
    pad: u32,
    pub button: u32,
    pub hover: u32,
    pub on_cover: u32,
    pub faint: u32,
}

pub const LIGHT: Look = Look {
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
pub const DARK: Look = Look {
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

pub const EARLIER: isize = 1;
pub const LATER: isize = 2;
pub const NAME: isize = 3;
pub const SAVE: isize = 4;
pub const KEEP: isize = 5;

const fn low(x0: f32, x1: f32) -> Rect {
    Rect { x0, y0: HIGH - 48.0, x1, y1: HIGH - 12.0 }
}
/// Where everything is that can be clicked. The last one takes the place of the
/// others while he waits for a name.
pub const KNOBS: [(isize, Rect); 5] = [
    (EARLIER, low(EDGE - 2.0, 94.0)),
    (LATER, low(98.0, 164.0)),
    (NAME, low(188.0, 286.0)),
    (SAVE, low(290.0, WIDE - EDGE + 2.0)),
    (KEEP, low(316.0, WIDE - EDGE + 2.0)),
];
pub const ASK: Rect = Rect { x0: EDGE + 4.0, y0: HIGH - 39.0, x1: 108.0, y1: HIGH - 19.0 };
pub const TYPED: Rect = Rect { x0: 118.0, y0: HIGH - 45.0, x1: 298.0, y1: HIGH - 15.0 };

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hand {
    Day,
    Text,
    /// For the longest days.
    Small,
    Tiny,
}

/// Whoever can write.
pub trait Pen {
    fn wide(&self, s: &str, hand: Hand) -> f32;
    /// Puts the feet of the letters on `y`.
    fn write(&self, on: &mut Sheet, s: &str, x: f32, y: f32, hand: Hand, colour: u32);
}

/// Something to draw on, with `k` pixels to a point.
pub struct Sheet {
    pub c: Canvas,
    pub k: f32,
}

/// What a key does while a page is open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Turn(i32),
    First,
    Last,
    Rename,
    Press,
    Close,
}

/// macOS gives the keys without letters a place among the private characters.
pub fn key(c: char) -> Option<Key> {
    Some(match c {
        '\u{f702}' | '\u{f72c}' => Key::Turn(-1),
        '\u{f703}' | '\u{f72d}' => Key::Turn(1),
        '\u{f729}' => Key::First,
        '\u{f72b}' => Key::Last,
        '\u{f705}' => Key::Rename,
        '\r' | '\u{3}' => Key::Press,
        '\u{1b}' => Key::Close,
        _ => return None,
    })
}

/// Turns two fingers on a trackpad, or a wheel, into whole pages.
#[derive(Default)]
pub struct Swipe {
    far: f32,
    done: bool,
}

impl Swipe {
    /// The page follows the fingers, and one swipe is one page. Gives -1 for a
    /// page back and 1 for a page on.
    pub fn moved(&mut self, began: bool, dx: f32, dy: f32) -> i32 {
        if began {
            *self = Swipe::default();
        }
        if self.done || dy.abs() > dx.abs() {
            return 0;
        }
        self.far += dx;
        self.done = self.far.abs() > 40.0;
        if self.done { -self.far.signum() as i32 } else { 0 }
    }

    /// A wheel sends a burst of these, so it has to rest for a moment in between.
    pub fn notch(secs: f32, dx: f32, dy: f32) -> i32 {
        let most = if dx.abs() > dy.abs() { dx } else { dy };
        if secs < 0.25 || most == 0.0 { 0 } else { -most.signum() as i32 }
    }
}

/// How large it can be drawn without running off a small screen.
pub fn roomy(high: f32) -> f32 {
    ((high - 16.0) / HIGH).clamp(0.5, 1.0)
}

/// A place next to Blot where it can still be seen. Everything counts down from
/// the top.
pub fn beside(near: V2, w: f32, h: f32, work: Rect) -> V2 {
    let mut p = v(near.x - w * 0.5, near.y - 80.0 - h);
    if p.y < work.y0 + 8.0 {
        let right = near.x + 80.0;
        let left = near.x - 80.0 - w;
        p = v(if right + w < work.x1 - 8.0 { right } else { left }, near.y - h * 0.6);
    }
    v(p.x.min(work.x1 - w - 12.0).max(work.x0 + 12.0), p.y.min(work.y1 - h - 8.0).max(work.y0 + 8.0))
}

pub fn blend(under: u32, colour: u32, a: f32) -> u32 {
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
fn over(under: u32, top: u32) -> u32 {
    let left = 255 - (top >> 24);
    let ch = |n: u32| ((top >> n & 255) + (under >> n & 255) * left / 255).min(255) << n;
    ch(16) | ch(8) | ch(0)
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

pub fn owner(name: &str) -> String {
    format!("{name}'s diary")
}

/// Everything on the page in words, for whoever cannot see it.
pub fn aloud(p: &Page) -> String {
    let (day, date) = date_words(p.date);
    let mut s = format!("{day}, {date}. {}", p.text);
    let t = tally(p);
    if !t.is_empty() {
        s += &format!(" {}.", t.join(", "));
    }
    s
}

pub fn wrap(pen: &dyn Pen, text: &str, hand: Hand, room: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split(' ') {
        match lines.last_mut() {
            Some(l) if pen.wide(&format!("{l} {word}"), hand) <= room => *l += &format!(" {word}"),
            _ => lines.push(word.into()),
        }
    }
    lines
}

/// The text of the day in lines, written smaller if there is a lot of it.
pub fn written(pen: &dyn Pen, text: &str) -> (Hand, Vec<String>) {
    let room = PAGE_W - LEFT - RIGHT;
    let lines = wrap(pen, text, Hand::Text, room);
    if lines.len() > LINES { (Hand::Small, wrap(pen, text, Hand::Small, room)) } else { (Hand::Text, lines) }
}

impl Sheet {
    fn new(w: f32, h: f32, k: f32) -> Sheet {
        let mut c = Canvas::default();
        c.reset(0, 0, (w * k).round() as usize, (h * k).round() as usize);
        Sheet { c, k }
    }

    /// The edges in whole pixels, left, top, right and bottom.
    fn px(&self, r: Rect) -> [i32; 4] {
        [r.x0, r.y0, r.x1, r.y1].map(|x| (x * self.k).round() as i32)
    }

    fn fill(&mut self, r: Rect, colour: u32) {
        let ([x0, y0, x1, y1], w, h) = (self.px(r), self.c.w as i32, self.c.h as i32);
        for y in y0.max(0)..y1.min(h) {
            self.c.px[(y * w + x0.clamp(0, w)) as usize..(y * w + x1.clamp(0, w)) as usize].fill(colour);
        }
    }

    /// A box with round corners. `soft` blurs its edge, for shadows.
    fn card(&mut self, r: Rect, round: f32, colour: u32, soft: f32, alpha: f32) {
        let (k, w, h) = (self.k, self.c.w as i32, self.c.h as i32);
        let c = r.center() * k;
        let (hx, hy, round) = (r.w() * k * 0.5 - round * k, r.h() * k * 0.5 - round * k, round * k);
        let soft = (soft * k).max(1.0);
        let out = soft as i32 + 1;
        for y in ((r.y0 * k) as i32 - out).max(0)..((r.y1 * k) as i32 + out + 1).min(h) {
            for x in ((r.x0 * k) as i32 - out).max(0)..((r.x1 * k) as i32 + out + 1).min(w) {
                let q = v((x as f32 + 0.5 - c.x).abs() - hx, (y as f32 + 0.5 - c.y).abs() - hy);
                let d = v(q.x.max(0.0), q.y.max(0.0)).len() + q.x.max(q.y).min(0.0) - round;
                let slot = &mut self.c.px[(y * w + x) as usize];
                *slot = blend(*slot, colour, (0.5 - d / soft).clamp(0.0, 1.0) * alpha);
            }
        }
    }

    /// Draws everything on the page that keeps still, with its corner at `o`.
    fn page(&mut self, pen: &dyn Pen, o: V2, p: &Page, so_far: bool, name: &str, l: Look) {
        self.fill(Rect::new(o.x, o.y, o.x + PAGE_W, o.y + PAGE_H), l.paper);
        for i in 0..LINES {
            let y = o.y + FIRST_RULE + i as f32 * RULE + 5.0;
            self.fill(Rect::new(o.x, y, o.x + PAGE_W, y + 1.0), l.rule);
        }
        self.fill(Rect::new(o.x + 25.0, o.y, o.x + 26.0, o.y + PAGE_H), l.margin);

        let (day, date) = date_words(p.date);
        pen.write(self, day, o.x + LEFT, o.y + 52.0, Hand::Day, l.ink);
        pen.write(self, &if so_far { format!("{date}, so far") } else { date }, o.x + LEFT, o.y + 78.0, Hand::Tiny, l.soft);
        // A long name moves up out of the way of a long day.
        let whose = owner(name);
        let x = PAGE_W - RIGHT - pen.wide(&whose, Hand::Tiny);
        let tight = x < LEFT + pen.wide(day, Hand::Day) + 10.0;
        pen.write(self, &whose, o.x + x, o.y + if tight { 22.0 } else { 48.0 }, Hand::Tiny, l.soft);

        let (hand, lines) = written(pen, &p.text);
        for (i, line) in lines.iter().take(LINES).enumerate() {
            pen.write(self, line, o.x + LEFT, o.y + FIRST_RULE + i as f32 * RULE, hand, l.ink);
        }
        self.blotting(o, p, l);
        let t = tally(p);
        for (i, line) in t.iter().enumerate() {
            let y = PAGE_H - 24.0 - (t.len() - 1 - i) as f32 * 21.0;
            pen.write(self, line, o.x + LEFT, o.y + y, Hand::Tiny, LIGHT.ink);
        }
    }

    /// A torn piece of blotting paper across the foot of the page. It has soaked
    /// up a little of what was written, back to front, as it does.
    fn blotting(&mut self, o: V2, p: &Page, l: Look) {
        let (k, w) = (self.k, self.c.w as i32);
        let [left, top, right, bottom] = self.px(Rect::new(o.x, o.y + PAD_TOP - 6.0, o.x + PAGE_W, o.y + PAGE_H));
        let seed = p.date as u32;
        let blobs: Vec<(V2, f32)> = (0..5)
            .map(|i| {
                let at = v(20.0 + grain(i, 1, seed) * (PAGE_W - 40.0), PAD_TOP + 26.0 + grain(i, 2, seed) * 100.0);
                (at, 1.5 + grain(i, 3, seed).powi(3) * 8.0)
            })
            .collect();
        let edges: Vec<f32> = (left..right).map(|x| torn((x - left) as f32 / k, seed)).collect();
        let (dx, dy) = ((o.x * k).round() as i32, (o.y * k).round() as i32);
        let page_w = right - left;
        let lift = ((PAD_TOP - 88.0) * k) as i32;
        let px = &mut self.c.px;
        for y in top..bottom {
            for x in left..right {
                let u = v((x - dx) as f32 / k, (y - dy) as f32 / k);
                let d = (u.y - edges[(x - left) as usize]) * k;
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

    /// Lays a drawing over the page.
    fn lay(&mut self, c: &Canvas, at: V2) {
        let (ox, oy) = (at.x.round() as i32 + c.x, at.y.round() as i32 + c.y);
        let (w, h) = (self.c.w as i32, self.c.h as i32);
        for y in oy.max(0)..h.min(oy + c.h as i32) {
            for x in ox.max(0)..w.min(ox + c.w as i32) {
                let top = c.px[(y - oy) as usize * c.w + (x - ox) as usize];
                if top != 0 {
                    let slot = &mut self.c.px[(y * w + x) as usize];
                    *slot = over(*slot, top);
                }
            }
        }
    }

    /// Nothing on it can be seen through any more.
    fn solid(mut self) -> Sheet {
        self.c.px.iter_mut().for_each(|p| *p |= 0xff00_0000);
        self
    }
}

/// What the page belongs to, and how to draw it.
pub struct Paper<'a> {
    pub page: &'a Page,
    pub name: &'a str,
    /// Today is not over yet.
    pub so_far: bool,
    pub look: Look,
}

/// Everything in the window that keeps still.
pub fn spread(pen: &dyn Pen, p: &Paper, asking: bool, k: f32) -> Sheet {
    let l = p.look;
    let mut s = Sheet::new(WIDE, HIGH, k);
    s.c.px.fill(l.cover);
    let leaf = |i: f32| Rect::new(EDGE + i, EDGE + i, EDGE + PAGE_W + i, EDGE + PAGE_H + i);
    s.card(leaf(2.0), 3.0, 0x151a4b, 14.0, if l.dark { 0.6 } else { 0.22 });
    for i in [4.0, 2.0] {
        s.card(leaf(i), 2.0, blend(l.under, 0x151a4b, 0.10), 0.0, 1.0);
        s.card(leaf(i - 0.8), 2.0, l.under, 0.0, 1.0);
    }
    s.page(pen, v(EDGE, EDGE), p.page, p.so_far, p.name, l);
    if asking {
        let r = TYPED;
        s.card(Rect::new(r.x0 - 10.0, r.y0 - 2.0, r.x1 + 8.0, r.y1 + 2.0), 9.0, l.paper, 0.0, 1.0);
    }
    s.solid()
}

/// One page and nothing around it, with Blot on it, for keeping.
pub fn print(pen: &dyn Pen, p: &Paper, k: f32) -> Sheet {
    let mut s = Sheet::new(PAGE_W, PAGE_H, k);
    s.page(pen, V2::ZERO, p.page, p.so_far, p.name, p.look);
    let mut c = Canvas::default();
    Painter::default().draw(&pose(p.page).shot(), k * ZOOM, &mut c);
    s.lay(&c, FEET * k);
    s.solid()
}

/// An empty room with one floor to act on.
pub fn stage() -> Senses {
    let room = Rect::new(-400.0, -600.0, 400.0, 0.0);
    Senses { unix: 1.0e9, hour: 14.0, cursor: v(0.0, -30.0), screens: vec![Screen { full: room, work: room }], ..Default::default() }
}

pub const FOREVER: Act = Act::Rest { dur: 1.0e9 };

/// What it does on the page, one after the other, and for how long.
pub fn part(scene: Scene) -> Vec<(Act, f32)> {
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
pub fn actor(p: &Page) -> Blot {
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

#[cfg(test)]
mod tests {
    use super::*;
    use blot_core::Diary;

    /// Writes every letter as a small box.
    struct Boxes;
    impl Pen for Boxes {
        fn wide(&self, s: &str, hand: Hand) -> f32 {
            let one = match hand {
                Hand::Day => 14.0,
                Hand::Text => 8.6,
                Hand::Small => 7.2,
                Hand::Tiny => 6.2,
            };
            s.chars().count() as f32 * one
        }
        fn write(&self, on: &mut Sheet, s: &str, x: f32, y: f32, hand: Hand, colour: u32) {
            let one = self.wide("a", hand);
            for (i, _) in s.chars().enumerate().filter(|(_, c)| *c != ' ') {
                let x = x + i as f32 * one;
                on.fill(Rect::new(x, y - one, x + one * 0.7, y), colour);
            }
        }
    }

    fn paper<'a>(page: &'a Page, look: Look) -> Paper<'a> {
        Paper { page, name: "Pip", so_far: false, look }
    }

    #[test]
    fn it_fits_on_a_small_screen() {
        assert_eq!(roomy(900.0), 1.0);
        for high in [400.0, 560.0, 620.0] {
            assert!(roomy(high) * HIGH <= high && roomy(high) >= 0.5);
        }
    }

    #[test]
    fn it_opens_beside_him_and_on_the_screen() {
        let work = Rect::new(0.0, 25.0, 1440.0, 830.0);
        for near in [v(700.0, 830.0), v(5.0, 830.0), v(1435.0, 830.0), v(700.0, 40.0)] {
            let (w, h) = (WIDE, HIGH + 28.0);
            let p = beside(near, w, h, work);
            assert!(p.x >= work.x0 && p.x + w <= work.x1 && p.y >= work.y0 && p.y + h <= work.y1, "{near:?} {p:?}");
        }
    }

    #[test]
    fn nothing_overlaps_and_everything_is_inside() {
        let (all, asking) = (KNOBS.map(|k| k.1), [ASK, TYPED, KNOBS[4].1]);
        for group in [&all[..4], &asking[..]] {
            for (i, a) in group.iter().enumerate() {
                assert!(a.x0 >= 0.0 && a.x1 <= WIDE && a.y0 >= EDGE + PAGE_H && a.y1 <= HIGH);
                assert!(group[..i].iter().all(|b| a.x0 >= b.x1), "{i}");
            }
        }
    }

    #[test]
    fn a_page_can_be_read_out() {
        let mut p = Page::default();
        (p.date, p.text, p.falls, p.meals) = (20_813, "I fell.".into(), 1, 2);
        assert_eq!(aloud(&p), "Saturday, 26 December 2026. I fell. 2 meals, 1 fall.");
    }

    #[test]
    fn one_swipe_is_one_page() {
        let mut s = Swipe::default();
        let turns = |s: &mut Swipe, dx: f32| (0..30).map(|i| s.moved(i == 0, dx, 1.0)).sum::<i32>();
        assert_eq!((turns(&mut s, -9.0), turns(&mut s, 9.0), turns(&mut s, 1.0)), (1, -1, 0));
        // Scrolling down does nothing, even when it wobbles.
        assert_eq!((0..30).map(|i| s.moved(i == 0, 3.0, -20.0)).sum::<i32>(), 0);
        assert_eq!((Swipe::notch(1.0, 0.0, -1.0), Swipe::notch(1.0, 0.0, 2.0), Swipe::notch(0.1, 0.0, 2.0)), (1, -1, 0));
    }

    #[test]
    fn keys_do_what_they_say() {
        assert_eq!((key('\u{f702}'), key('\u{f703}')), (Some(Key::Turn(-1)), Some(Key::Turn(1))));
        assert_eq!((key('\u{1b}'), key('a')), (Some(Key::Close), None));
    }

    /// Every shape and every mood, in light and in dark.
    #[test]
    fn every_kind_of_page_can_be_drawn() {
        let scenes = [Scene::Calm, Scene::Party, Scene::Proud, Scene::Full, Scene::Cross, Scene::Loved, Scene::Asleep, Scene::Sly, Scene::Lively];
        for (i, scene) in scenes.into_iter().enumerate() {
            let mut p = Diary::sample(i as u64);
            (p.scene, p.shape) = (scene, shapes::all()[i * 3 % shapes::all().len()].name.into());
            for look in [LIGHT, DARK] {
                let s = print(&Boxes, &paper(&p, look), 1.0);
                assert_eq!((s.c.w, s.c.h), (PAGE_W as usize, PAGE_H as usize));
                assert!(s.c.px.iter().all(|p| p >> 24 == 255));
                let mut bare = Sheet::new(PAGE_W, PAGE_H, 1.0);
                bare.page(&Boxes, V2::ZERO, &p, false, "Pip", look);
                let bare = bare.solid();
                let him = s.c.px.iter().zip(&bare.c.px).filter(|(a, b)| a != b).count();
                assert!(him > 1500, "{scene:?} {him}");
                // He stays on the part of the page that is drawn again and again.
                let top = s.c.px.iter().zip(&bare.c.px).position(|(a, b)| a != b).unwrap() / s.c.w;
                assert!(top as f32 > STILL, "{scene:?} {top}");
            }
        }
    }

    #[test]
    fn the_window_and_the_saved_page_show_the_same() {
        let p = Diary::sample(3);
        let (all, one) = (spread(&Boxes, &paper(&p, LIGHT), false, 2.0), print(&Boxes, &paper(&p, LIGHT), 2.0));
        let (dx, dy) = ((EDGE * 2.0) as usize, (EDGE * 2.0) as usize);
        for y in 0..(STILL * 2.0) as usize {
            let a = &all.c.px[(y + dy) * all.c.w + dx..][..one.c.w];
            assert!(a == &one.c.px[y * one.c.w..][..one.c.w], "row {y}");
        }
    }
}
