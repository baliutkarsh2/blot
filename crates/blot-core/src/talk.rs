//! What he says out loud, and the little bubble it is written in.

use std::collections::VecDeque;

use crate::blot::{Act, Blot, UNDO_SECONDS};
use crate::math::*;
use crate::paint::Canvas;
use crate::world::Senses;

/// Seconds of quiet between two things he says just for fun.
const HUSH: f32 = 40.0;
const FADE: f32 = 0.16;

pub const NOT_A_FILE: &str = "i only eat files";
pub const MISSED: &str = "so close. let go right on me";
pub const TWICE: &str = "that’s a lot. drop it again if you mean it";
pub const BACK: &str = "here you go";
pub const WAIT: &str = "one sec, i’m still getting your other file back";
pub const UNDO: &str = "yum. click me to get it back";
pub const TIME_IS_UP: &str = "time’s up. go stretch";
pub const CLIP: &str = "saved. it’s with your pictures";
pub const LOUD: &str = "ok i can make noise now";
pub const MIC: &str = "i stay quiet while your mic is on";

const HELLO: [&str; 4] = [
    "hi. i live here now",
    "drop a file on me and i’ll eat it",
    "click me right after and you get it back",
    "right click me for tricks and other stuff",
];
const NEWS: [&str; 3] = ["hey i can talk now", "right click me, i do tricks too", "i make noise now too. you can turn that off"];

#[derive(Clone, Debug, PartialEq)]
struct Line {
    text: String,
    left: f32,
}

/// What should be on the screen right now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown<'a> {
    pub text: &'a str,
    /// From 0 to 1 while it comes up.
    pub up: f32,
    /// How much of the time to get a file back is left.
    pub time: Option<f32>,
}

#[derive(Default)]
pub struct Talk {
    /// Whether he chats, or only speaks when it is about a file.
    pub chatty: bool,
    line: Option<Line>,
    next: VecDeque<Line>,
    up: f32,
    quiet: f32,
    typed: f32,
    turn: usize,
    last: Option<Act>,
    fed: bool,
    undo: Option<f32>,
}

impl Talk {
    /// Says it now, over anything else.
    pub fn tell(&mut self, text: impl Into<String>) {
        let text = text.into();
        let left = 2.2 + text.chars().count() as f32 * 0.055;
        self.next.clear();
        self.line = Some(Line { text, left });
        self.up = self.up.min(0.4);
    }

    fn list(&mut self, all: &[&str]) {
        self.tell(all[0]);
        self.next = all[1..].iter().map(|t| Line { text: t.to_string(), left: 5.0 }).collect();
    }

    /// The first words to someone who has just met him.
    pub fn hello(&mut self) {
        self.list(&HELLO);
    }

    /// For someone who knew him before he could talk.
    pub fn news(&mut self, loud: bool) {
        self.list(&NEWS[..if loud { 3 } else { 2 }]);
    }

    /// The bubble was clicked, so that has been read.
    pub fn skip(&mut self) {
        self.line = self.next.pop_front();
        self.up = 0.0;
    }

    /// Whether the bubble is the one that gives the file back. A click on any
    /// other only means that it has been read.
    pub fn offers(&self) -> bool {
        self.shown().is_some_and(|s| s.time.is_some())
    }

    pub fn tick(&mut self, dt: f32, blot: &Blot, s: &Senses) {
        self.quiet += dt;
        self.typed = if s.typed { 0.0 } else { self.typed + dt };
        let act = blot.act;
        let new = self.last.is_none_or(|l| std::mem::discriminant(&l) != std::mem::discriminant(&act));
        self.last = Some(act);
        let free = self.chatty && !blot.calm && !blot.focusing() && !s.mic && self.typed > 3.0 && !blot.can_undo();
        if new && free && self.line.is_none() && self.quiet > HUSH {
            if let Some(some) = remark(&act) {
                self.turn += 1;
                self.tell(some[self.turn % some.len()]);
                self.quiet = 0.0;
            }
        }
        if let Some(l) = &mut self.line {
            l.left -= dt;
            if l.left <= 0.0 {
                self.skip();
            }
        }
        let busy = matches!(act, Act::Smell | Act::Eat { .. });
        if blot.can_undo() && !self.fed {
            // The way back matters more than whatever he was saying.
            (self.line, self.up) = (None, 0.0);
            self.next.clear();
        }
        self.fed = blot.can_undo();
        self.undo = (blot.can_undo() && !busy).then(|| clamp01(blot.undo_left() / UNDO_SECONDS));
        self.up = if self.line.is_some() || self.undo.is_some() { (self.up + dt / FADE).min(1.0) } else { 0.0 };
    }

    pub fn shown(&self) -> Option<Shown<'_>> {
        match (&self.line, self.undo) {
            (Some(l), _) => Some(Shown { text: &l.text, up: self.up.min(clamp01(l.left / FADE)), time: None }),
            (None, Some(t)) => Some(Shown { text: UNDO, up: self.up, time: Some(t) }),
            _ => None,
        }
    }
}

fn remark(act: &Act) -> Option<&'static [&'static str]> {
    Some(match act {
        Act::Held => &["whoa", "ok where are we going", "careful"],
        Act::Hang { blame: true } => &["hey i was sitting there", "oh no"],
        Act::Splat { .. } => &["ow", "i’m fine"],
        Act::Glare => &["rude", "i saw that"],
        Act::Flinch { .. } => &["you scared me"],
        Act::Pet => &["ok that’s nice", "keep going"],
        Act::Yawn => &["so tired", "nap time"],
        Act::Wake => &["huh", "i’m up"],
        Act::Greet => &["oh hey", "you’re back"],
        _ => return None,
    })
}

/// Why he leaves something alone.
pub fn nope(why: &str) -> String {
    let thing = ["a ", "part ", "already ", "program ", "not "].iter().any(|w| why.starts_with(w));
    format!("nope, {}{why}", if thing { "that’s " } else { "" })
}

/// Breaks a line where the two halves come out most alike.
pub fn lines(text: &str) -> Vec<&str> {
    if text.chars().count() <= 26 {
        return vec![text];
    }
    let wide = |s: &str| s.chars().count();
    let cut = text.match_indices(' ').map(|(i, _)| i).min_by_key(|&i| wide(&text[..i]).max(wide(&text[i + 1..])));
    match cut {
        Some(i) => vec![&text[..i], &text[i + 1..]],
        None => vec![text],
    }
}

/// Where the solid part of a picture is, in pixels.
pub fn outline(c: &Canvas) -> Option<Rect> {
    let mut r: Option<Rect> = None;
    for (i, _) in c.px.iter().enumerate().filter(|(_, p)| **p >> 24 > 150) {
        let (x, y) = ((c.x + (i % c.w) as i32) as f32, (c.y + (i / c.w) as i32) as f32);
        r = Some(r.map_or(Rect::new(x, y, x + 1.0, y + 1.0), |r| Rect::new(r.x0.min(x), r.y0, r.x1.max(x + 1.0), y + 1.0)));
    }
    r
}

/// Where he is, for the bubble. He breathes and bobs, and words that did the
/// same could not be read.
#[derive(Default)]
pub struct Spot {
    him: Option<Rect>,
    side: Option<Side>,
}

/// Which side of him the bubble is on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Above,
    Left,
    Right,
}

impl Spot {
    pub fn follow(&mut self, him: Rect, k: f32) -> Rect {
        let top = |r: Rect| v(r.center().x, r.y0);
        let now = match self.him {
            Some(r) if top(r).dist(top(him)) < 5.0 * k => r,
            Some(r) if top(r).dist(top(him)) < 160.0 * k => {
                let to = |a: f32, b: f32| lerp(a, b, 0.35);
                Rect::new(to(r.x0, him.x0), to(r.y0, him.y0), to(r.x1, him.x1), to(r.y1, him.y1))
            }
            _ => him,
        };
        self.him = Some(now);
        now
    }

    /// `over` is how much space is left above it, and `wide` how much it takes up
    /// beside him. It stays where it is while it fits there. In the middle of the
    /// screen every breath makes the other side a little better, and nobody can
    /// click on something that jumps to and fro.
    fn side(&mut self, him: Rect, room: Rect, over: f32, wide: f32, k: f32) -> Side {
        let (left, right) = (him.x0 - room.x0, room.x1 - him.x1);
        let now = match self.side {
            Some(Side::Above) if over > -6.0 * k => Side::Above,
            Some(Side::Left) if over < 24.0 * k && left >= wide => Side::Left,
            Some(Side::Right) if over < 24.0 * k && right >= wide => Side::Right,
            _ if over >= 0.0 => Side::Above,
            _ if right >= left => Side::Right,
            _ => Side::Left,
        };
        self.side = Some(now);
        now
    }
}

/// Written words, as how much ink is on each pixel.
#[derive(Clone, Default)]
pub struct Words {
    pub w: usize,
    pub h: usize,
    pub ink: Vec<u8>,
}

const PAPER: V3 = (255.0, 253.0, 247.0);
const INK: V3 = (24.0, 24.0, 36.0);
const EDGE: V3 = (24.0, 24.0, 36.0);
const TIME: V3 = (58.0, 134.0, 255.0);
type V3 = (f32, f32, f32);

/// Draws the bubble above `him`, inside `room`. All in pixels. With no space
/// above it goes beside him, because below him is somebody's title bar.
pub fn draw(words: &Words, shown: &Shown, spot: &mut Spot, him: Rect, room: Rect, k: f32, out: &mut Canvas) {
    let (pad, tail, soft, gap) = (v(13.0, 8.0) * k, 8.0 * k, 5.0 * k, 3.0 * k);
    let bar = if shown.time.is_some() { 7.0 * k } else { 0.0 };
    let (w, h) = (words.w as f32 + pad.x * 2.0, words.h as f32 + pad.y * 2.0 + bar);
    let rise = (1.0 - shown.up) * 6.0 * k;
    let side = spot.side(him, room, him.y0 - gap - tail - h - soft - room.y0, gap + tail + w + soft, k);
    let (beside, way) = (side != Side::Above, if side == Side::Left { -1.0 } else { 1.0 });
    let point = match side {
        Side::Above => v(him.center().x, him.y0 - gap + rise),
        Side::Right => v(him.x1 + gap - rise, him.center().y),
        Side::Left => v(him.x0 - gap + rise, him.center().y),
    };
    let (x0, y0) = match side {
        Side::Above => (point.x - w * 0.5, point.y - tail - h),
        Side::Right => (point.x + tail, him.y1 - gap - h),
        Side::Left => (point.x - tail - w, him.y1 - gap - h),
    };
    let (x0, y0) = (x0.min(room.x1 - w - soft).max(room.x0 + soft), y0.min(room.y1 - h - soft).max(room.y0 + soft));
    let (left, top) = ((x0 - tail - soft).floor(), (y0 - tail - soft).floor());
    out.reset(left as i32, top as i32, (w + (tail + soft) * 2.0) as usize + 2, (h + (tail + soft) * 2.0) as usize + 2);

    let round = (h * 0.5).min(14.0 * k);
    let mid = v(x0 + w * 0.5, y0 + h * 0.5);
    let half = v(w * 0.5 - round, h * 0.5 - round);
    let (aim, middle, slack) = if beside { (point.y, mid.y, half.y) } else { (point.x, mid.x, half.x) };
    let slack = (slack - if beside { 0.0 } else { tail }).max(0.0);
    let base = aim.clamp(middle - slack, middle + slack);
    let line = 1.4 * k;
    let (tx, ty) = ((x0 + pad.x).round(), (y0 + pad.y).round());
    let track = Rect::new(x0 + pad.x, y0 + h - pad.y - 1.0 * k, x0 + w - pad.x, y0 + h - pad.y + 2.0 * k);
    for y in 0..out.h {
        for x in 0..out.w {
            let p = v(left + x as f32 + 0.5, top + y as f32 + 0.5);
            let q = v((p.x - mid.x).abs() - half.x, (p.y - mid.y).abs() - half.y);
            let card = v(q.x.max(0.0), q.y.max(0.0)).len() + q.x.max(q.y).min(0.0) - round;
            // The point narrows towards him and starts a little inside the card.
            let (along, across) = if beside { ((p.x - point.x) * way, p.y) } else { (point.y - p.y, p.x) };
            let lean = lerp(aim, base, clamp01(along / tail));
            let beak = ((across - lean).abs() - along * 0.8).max(-along).max(along - tail - 6.0 * k);
            let d = card.min(beak);
            let body = clamp01(0.5 - d);
            let shade = clamp01(1.0 - (d - 1.0 * k).max(0.0) / soft).powi(2) * 0.16;
            let mut c = mix(EDGE, PAPER, clamp01(0.5 - (d + line)));
            if let Some(t) = shown.time {
                let on = cover(p, track);
                let full = cover(p, Rect { x1: lerp(track.x0, track.x1, t), ..track });
                c = mix(c, (222.0, 220.0, 212.0), on);
                c = mix(c, TIME, full);
            }
            let (ix, iy) = (p.x - 0.5 - tx, p.y - 0.5 - ty);
            if ix >= 0.0 && iy >= 0.0 && (ix as usize) < words.w && (iy as usize) < words.h {
                c = mix(c, INK, words.ink[iy as usize * words.w + ix as usize] as f32 / 255.0);
            }
            let a = (body + shade * (1.0 - body)) * shown.up;
            let ink = |c: f32| ((c * body * shown.up).round() as u32).min(255);
            out.px[y * out.w + x] = ((a * 255.0).round() as u32) << 24 | ink(c.0) << 16 | ink(c.1) << 8 | ink(c.2);
        }
    }
}

fn mix(a: V3, b: V3, t: f32) -> V3 {
    (lerp(a.0, b.0, t), lerp(a.1, b.1, t), lerp(a.2, b.2, t))
}

fn cover(p: V2, r: Rect) -> f32 {
    let one = |a: f32, b: f32, x: f32| clamp01((x + 0.5).min(b) - (x - 0.5).max(a));
    one(r.x0, r.x1, p.x) * one(r.y0, r.y1, p.y)
}
