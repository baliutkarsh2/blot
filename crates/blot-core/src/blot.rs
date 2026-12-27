use crate::body::*;
use crate::diary::{Note, Party};
use crate::ink::*;
use crate::limb::limbs;
use crate::math::*;
use crate::mind::*;
use crate::pose::*;
use crate::pot::Pot;
use crate::sail::touches_sail;
use crate::shape::{Gait, Shape};
use crate::shapes;
use crate::world::*;
use std::collections::VecDeque;

mod play;
pub use play::Play;
pub mod dance;
mod focus;
mod keys;

const GRAVITY: f32 = 1900.0;
const MID: f32 = 24.0;
const REACH: f32 = 560.0;
/// Blot may spend this share of its waking time on adventures.
const LIVELY: f32 = 0.095;
const MAX_MARKS: usize = 80;
/// How long the person must have left the keyboard and windows alone before
/// it dares to misbehave.
const UNDISTURBED: f32 = 25.0;
pub const UNDO_SECONDS: f32 = 20.0;
/// A press this short is a click. While a file can come back any press is one.
const CLICK: f32 = 0.7;
/// A pointer that moves less than this is still in the same place.
pub const SLIP: f32 = 8.0;
/// How long a meal takes to be drawn in, and to go down once it is chewed.
const SLURP: f32 = 0.95;
const GULP: f32 = 0.24;
/// When it is flattest, and when it starts to rise as the new shape.
const TURN_FLAT: f32 = 0.62;
const TURN_RISE: f32 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sound {
    Plop,
    Boing,
    Slurp,
    Crunch,
    Gulp,
    Burp,
    Tap,
    Purr,
    Aha,
    Pop,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Sound(Sound),
    /// Its belly was clicked in time, so bring the last eaten file back.
    Restore,
    /// Something worth writing to disk happened.
    Save,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum On {
    Air,
    Floor,
    Edge(WinId),
    Behind(WinId),
    /// 1 is the right side of the screen, -1 the left.
    Wall(f32),
    Roof,
    Glass(Option<WinId>),
}

/// What he does when he is asked to misbehave.
pub const PRANKS: [(Prank, &str); 4] =
    [(Prank::Stare, "Stare at me"), (Prank::Tap, "Tap the glass"), (Prank::Prints, "Leave footprints"), (Prank::Sit, "Sit on the window")];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Prank {
    Stare,
    Tap,
    Prints,
    Sit,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Hatch,
    Rest { dur: f32 },
    Look { at: V2, dur: f32 },
    Lean { dir: f32 },
    Walk { to: f32, speed: f32 },
    Mount { side: f32 },
    ToRoof,
    LetGo,
    Leap { to: V2, on: On },
    Fly { to: V2, on: On, time: f32 },
    Hang { blame: bool },
    Fall { spin: f32, blame: bool },
    Land { hard: f32, blame: bool },
    Splat { side: f32 },
    Glare,
    Do { trick: Trick, mini: bool },
    Aha { learned: bool },
    Pet,
    Poke,
    Held,
    Yawn,
    Sleep,
    Wake,
    Plot,
    Stare,
    Tap,
    Cross { to: f32 },
    Sit { dur: f32 },
    Caught,
    Innocent,
    Flinch { from: f32 },
    Peek { shift: f32 },
    Smell,
    Eat { food: Food, chew: f32 },
    Spit,
    Refuse,
    Hesitate,
    Burp,
    Greet,
    Turn,
    Play(Play),
    Dance,
    /// Drinking its ink while someone concentrates.
    Focus,
    /// The ink is finished and so is the time.
    Cheer,
}

impl Act {
    pub fn is_prank(self) -> bool {
        matches!(self, Act::Stare | Act::Tap | Act::Cross { .. } | Act::Sit { .. } | Act::Plot)
    }
    pub fn is_calm(self) -> bool {
        matches!(self, Act::Rest { .. } | Act::Sleep | Act::Sit { .. } | Act::Yawn | Act::Wake | Act::Focus)
    }
    /// It has finished what it was asked to do and found something else.
    pub fn is_idle(self) -> bool {
        matches!(self, Act::Look { .. } | Act::Lean { .. } | Act::Walk { .. } | Act::Leap { .. } | Act::Smell | Act::Turn | Act::Rest { .. })
    }
    /// Going somewhere on its feet.
    fn on_foot(self) -> bool {
        matches!(self, Act::Walk { .. } | Act::Cross { .. }) || matches!(self, Act::Play(p) if p.on_foot())
    }
    /// Nothing may cut these short.
    fn is_firm(self) -> bool {
        matches!(
            self,
            Act::Hatch
                | Act::Held
                | Act::Eat { .. }
                | Act::Burp
                | Act::Spit
                | Act::Fly { .. }
                | Act::Fall { .. }
                | Act::Hang { .. }
                | Act::Mount { .. }
                | Act::ToRoof
                | Act::LetGo
                | Act::Splat { .. }
                | Act::Peek { .. }
                | Act::Turn
        )
    }
}

/// Something he was asked for when he could not do it yet.
#[derive(Clone, Copy, Debug)]
enum Wish {
    Trick(Trick),
    Prank(Prank),
    Nap,
    Climb,
    Dance,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Gaze {
    Free,
    Cursor,
    Viewer,
    At(V2),
    Dir(f32, f32),
}

/// Everything needed to draw one moment, detached from the living thing.
#[derive(Clone, Debug)]
pub struct Shot {
    pub rim: [V2; RIM],
    pub curl: [V2; CURL],
    pub feet: [V2; 2],
    pub frame: Frame,
    pub pose: Pose,
    pub yaw: f32,
    pub size: f32,
    pub base: V2,
    pub normal: V2,
    pub up: V2,
    pub shadow: f32,
    pub face: f32,
    pub legs: f32,
    pub time: f32,
    pub stains: [([f32; 3], f32); 3],
    pub slosh: V2,
    pub drops: Vec<Drop>,
    pub twin: Option<Twin>,
    pub noodle: Option<Noodle>,
    pub rings: Vec<Ring>,
    pub bubble: f32,
    pub glow: f32,
    pub ledge: Option<Ledge>,
    pub shape: &'static Shape,
    pub sway: V2,
    pub tail_root: V2,
    /// Which side the tail is on.
    pub side: f32,
    /// 1 in the air, 0 on its feet.
    pub air: f32,
    /// Turns once for every beat of the wings, faster when it works harder.
    pub beat: f32,
    /// 1 while it is nothing but ink, on its way from one shape to another.
    pub melt: f32,
    pub pot: Option<Pot>,
}

pub struct Blot {
    pub mind: Mind,
    pub body: Body,
    pub act: Act,
    pub on: On,
    pub marks: Vec<Mark>,
    pub calm: bool,
    /// Skips the soft body when months are being simulated.
    pub ghost: bool,
    rng: Rng,
    quirks: Quirks,
    plan: VecDeque<Act>,
    events: Vec<Event>,
    t: f32,
    dt: f32,
    time: f32,

    anchor: V2,
    alt: f32,
    alt_v: f32,
    vel: V2,
    turn_extra: f32,
    turn_was: f32,
    yaw: f32,
    yaw_extra: f32,
    pace: f32,
    dir: f32,
    held_v: f32,

    gaze: Gaze,
    look_at: V2,
    glance: V2,
    glance_t: f32,
    blink_in: f32,
    blink_t: f32,

    cursor: V2,
    cursor_v: V2,
    cursor_still: f32,
    /// Where the button went down, unless that was on him.
    pressed: Option<Option<V2>>,
    /// For how long he still waits for somebody who comes his way with the button down.
    wait: f32,
    /// Where the pointer was when it was last on him, and for how long he has been gone from there.
    hand: Option<(V2, f32)>,
    stroke: f32,
    stroke_dir: V2,
    turns: f32,
    petting: f32,
    pet_open: bool,
    press: Option<(V2, f32)>,
    was_away: bool,

    support_rect: Rect,
    support_v: V2,
    fling: f32,
    seen: Vec<(WinId, Rect)>,
    startle: f32,

    last_trick: Option<(Trick, f32, Option<Trick>)>,
    /// How often it has shown each trick lately, so that all of them get a turn.
    shown: [f32; T],
    attention: f32,
    credit: f32,
    next_prank: f32,
    since_typed: f32,
    pub pranks: u32,
    pub tricks_done: u32,
    food_at: Option<(V2, Food)>,
    undo: f32,
    /// Let go of gently, so he may still climb onto what he was held against.
    set_down: bool,
    last_food: Food,
    full: f32,
    fade: f32,

    drops: Vec<Drop>,
    drop_clock: f32,
    twin: Option<Twin>,
    noodle: Option<Noodle>,
    rings: Vec<Ring>,
    bubble: f32,
    glow: f32,
    hatched: bool,
    ledge: Option<Ledge>,
    air: f32,
    beat: f32,
    /// How far a flyer floats above what it stands on.
    float: f32,
    /// Distance covered on foot, for gaits that move in waves.
    paced: f32,
    roll: f32,
    gather: f32,
    melt: f32,
    to_be: Option<&'static Shape>,
    since_change: f32,
    focus: Option<WinId>,
    ball: Option<crate::ball::Ball>,
    fun: play::Fun,
    wish: Option<Wish>,
    groove: dance::Groove,
    keys: keys::Keys,
    table: focus::Table,
}

impl Blot {
    pub fn hatch(seed: u64, s: &Senses) -> Blot {
        let screen = s.screen_at(s.cursor);
        let x = lerp(screen.work.x0, screen.work.x1, 0.5);
        let mut b = Blot::build(Mind::new(seed, s.unix), v(x, screen.full.y0 - 40.0));
        b.set(Act::Hatch);
        b.hatched = false;
        b.on = On::Air;
        b.credit = 60.0;
        b.attention = 45.0;
        b
    }

    /// Wakes up where it fell asleep.
    pub fn wake(mind: Mind, s: &Senses) -> Blot {
        let bed = mind.bed.clone();
        let screen = s.screen_at(s.cursor);
        let mut b = Blot::build(mind, screen.work.center());
        let ledges = s.ledges();
        let spot = bed.as_ref().and_then(|bed| {
            ledges.iter().find(|l| {
                !bed.app.is_empty() && l.win.and_then(|w| s.win(w)).is_some_and(|w| w.app == bed.app)
            })
        });
        let (ledge, x) = match (spot, &bed) {
            (Some(l), Some(bed)) => (*l, lerp(l.x0, l.x1, bed.along)),
            (None, Some(bed)) => (s.floor(v(bed.x, screen.work.y1)), bed.x),
            _ => (s.floor(screen.work.center()), screen.work.center().x),
        };
        b.stand_on(ledge, x, s);
        b.set(Act::Wake);
        b.body.snap();
        b
    }

    fn build(mind: Mind, at: V2) -> Blot {
        let quirks = mind.quirks();
        Blot {
            rng: Rng::new(mind.seed ^ mind.last_seen.to_bits()),
            quirks,
            mind,
            body: Body::new(at, shapes::blot()),
            act: Act::Rest { dur: 1.0 },
            on: On::Floor,
            marks: Vec::new(),
            calm: false,
            ghost: false,
            plan: VecDeque::new(),
            events: Vec::new(),
            t: 0.0,
            dt: 0.0,
            time: 0.0,
            anchor: at,
            alt: 0.0,
            alt_v: 0.0,
            vel: V2::ZERO,
            turn_extra: 0.0,
            turn_was: 0.0,
            yaw: 0.0,
            yaw_extra: 0.0,
            pace: 0.0,
            dir: 1.0,
            held_v: 0.0,
            gaze: Gaze::Free,
            look_at: at,
            glance: at,
            glance_t: 0.0,
            blink_in: 2.0,
            blink_t: 0.0,
            cursor: V2::ZERO,
            cursor_v: V2::ZERO,
            cursor_still: 9.0,
            pressed: None,
            wait: 0.0,
            hand: None,
            stroke: 0.0,
            stroke_dir: V2::ZERO,
            turns: 0.0,
            petting: 0.0,
            pet_open: false,
            press: None,
            was_away: false,
            support_rect: Rect::default(),
            support_v: V2::ZERO,
            fling: 0.0,
            seen: Vec::new(),
            startle: 0.0,
            last_trick: None,
            shown: [0.0; T],
            attention: 0.0,
            credit: 12.0,
            next_prank: 0.0,
            since_typed: 99.0,
            pranks: 0,
            tricks_done: 0,
            food_at: None,
            undo: 0.0,
            set_down: false,
            last_food: Food::Other,
            full: 0.0,
            fade: 1.0,
            drops: Vec::new(),
            drop_clock: 0.0,
            twin: None,
            noodle: None,
            rings: Vec::new(),
            bubble: 0.0,
            glow: 0.0,
            hatched: true,
            ledge: None,
            air: 0.0,
            beat: 0.0,
            float: 0.0,
            paced: 0.0,
            roll: 0.0,
            gather: 0.0,
            melt: 0.0,
            to_be: None,
            since_change: 99.0,
            focus: None,
            ball: None,
            fun: play::Fun::default(),
            groove: Default::default(),
            wish: None,
            keys: Default::default(),
            table: Default::default(),
        }
    }

    // What the app around it can do and ask.

    pub fn events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn asleep(&self) -> bool {
        self.act == Act::Sleep
    }

    pub fn behind(&self) -> Option<WinId> {
        match self.on {
            On::Behind(w) => Some(w),
            _ => None,
        }
    }

    pub fn position(&self) -> V2 {
        self.body.center()
    }

    /// How often it needs drawing right now.
    pub fn fps(&self) -> f32 {
        if self.ball.as_ref().is_some_and(|b| b.busy()) {
            return 60.0;
        }
        if self.act == Act::Sleep {
            return if self.t < 3.0 || self.body_speed() > 30.0 { 30.0 } else { 8.0 };
        }
        let busy = !matches!(self.act, Act::Rest { .. } | Act::Sit { .. } | Act::Focus)
            || self.act == Act::Focus && (self.sipping() || self.t < 2.5)
            || self.blink_t > 0.0
            || self.cursor_still < 0.4
            || !self.drops.is_empty()
            || self.body_speed() > 22.0;
        if busy {
            60.0
        } else if self.float > 2.0 || self.keys.tapping() {
            30.0
        } else {
            20.0
        }
    }

    fn body_speed(&self) -> f32 {
        let p = &self.body.springs;
        self.body.vel.len()
            + (p.tall.v.abs() + p.wide.v.abs() + p.lean.v.abs()) * 30.0
            + p.curl_a.v.abs() * 8.0
            + (p.look_x.v.abs() + p.look_y.v.abs()) * 6.0
    }

    /// Whether a point is on it, ears, wings, tail and all.
    pub fn touches(&self, p: V2) -> bool {
        let shape = self.body.shape;
        let q = self.body.frame().to_local(p);
        if q.len() > 95.0 {
            return false;
        }
        let round = |x: f32, y: f32, wide: f32, tall: f32| ((q.x - x) / wide).powi(2) + ((q.y - y) / tall).powi(2) < 1.0;
        if round(0.0, 0.0, 30.0 * shape.build.wide, 28.0 * shape.build.tall) {
            return true;
        }
        if shape.is_ink() {
            return self.body.curl.iter().any(|c| c.dist(p) < 9.0 * self.body.size);
        }
        // Small things are hard to hit, so they reach a little past their edge.
        let grip = 2.5;
        let feet = shape.feet.is_some() && self.body.feet.iter().any(|f| f.pos.dist(p) < 6.0 * shape.feet_size + grip);
        let ruff = shape.ruff.as_ref().is_some_and(|r| {
            let r1 = r.r + r.deep * 0.85;
            round(r.back * self.body.curl_side * 15.0, r.y, r1, r1)
        });
        let shot = self.shot();
        let limbs = limbs(&shot);
        feet || ruff || limbs.iter().any(|l| l.distance(p) < grip) || touches_sail(&shot, &limbs, p, grip)
    }

    /// Whether a click there is meant for him. He hops and leans out from under a
    /// pointer that rests on him, and for a moment that place still counts as his.
    pub fn catches(&self, p: V2) -> bool {
        self.touches(p) || self.stands_at(p) || self.hand.is_some_and(|(q, _)| q.dist(p) < SLIP)
    }

    /// The spot he does a trick or hops on. A hand on its way to him gets there after
    /// he has jumped, so it stays his until he is down again.
    fn stands_at(&self, p: V2) -> bool {
        let busy = matches!(self.act, Act::Do { .. }) || self.alt > 0.0 && !self.act.on_foot();
        if !busy || !matches!(self.on, On::Floor | On::Edge(_)) {
            return false;
        }
        let (k, build) = (self.body.size, &self.body.shape.build);
        let d = p - self.anchor + v(0.0, MID * k);
        (d.x / (30.0 * build.wide * k)).powi(2) + (d.y / (28.0 * build.tall * k)).powi(2) < 1.0
    }

    /// The place under the pointer that is his, whether he is painted there right now or not.
    pub fn kept(&self) -> Option<V2> {
        self.hand.map(|h| h.0)
    }

    fn keep_hand(&mut self, over: bool, dt: f32) {
        if over {
            self.hand = Some((self.cursor, 0.0));
            return;
        }
        let leaving = self.act.on_foot() || self.on == On::Air || matches!(self.act, Act::Mount { .. } | Act::Leap { .. } | Act::Peek { .. });
        let stay = if leaving { 0.35 } else { 2.5 };
        let at = self.cursor;
        self.hand = self.hand.map(|(p, gone)| (p, gone + dt)).filter(|(p, gone)| *gone < stay && p.dist(at) < SLIP);
    }

    pub fn button_down(&mut self, p: V2) {
        if self.catches(p) {
            self.press_on(p);
        }
    }

    /// For when the window has already said that he was hit. He may have moved on
    /// a little since then, and it still counts.
    pub fn press_on(&mut self, p: V2) {
        if self.act != Act::Hatch {
            self.press = Some((p, self.time));
        }
    }

    pub fn button_up(&mut self) {
        let Some((_, since)) = self.press.take() else { return };
        if self.act == Act::Held {
            let throw = self.cursor_v.clamp_len(2600.0);
            if throw.len() > 500.0 {
                self.mind.diary.note(Note::Thrown);
            }
            self.vel = throw;
            self.set_down = throw.len() < 260.0;
            self.on = On::Air;
            self.plan.clear();
            self.set(Act::Fall { spin: (throw.x * 0.0042).clamp(-11.0, 11.0), blame: false });
            self.attend();
        } else if self.undo > 0.0 || self.time - since < CLICK {
            self.tapped();
        }
    }

    /// A click on him.
    pub fn tapped(&mut self) {
        self.attend();
        if self.undo > 0.0 {
            self.undo = 0.0;
            // Asked for at once, so nothing that cuts the burp short can lose it.
            self.events.push(Event::Restore);
            self.mind.diary.note(Note::GaveBack);
            self.interrupt(Act::Burp);
            return;
        }
        if self.act == Act::Sleep {
            self.interrupt(Act::Wake);
            return;
        }
        if self.act.is_firm() {
            self.body.kick(v(0.0, 120.0));
            return;
        }
        let routine = self.mind.routine();
        self.interrupt(Act::Poke);
        for t in &routine {
            self.plan.push_back(Act::Do { trick: *t, mini: false });
        }
        if let Some(last) = routine.last() {
            // Now and then it adds something new, which a pet can make permanent.
            if routine.len() < 5 && self.rng.chance(0.55) {
                let i = self.rng.pick_weighted(&self.mind.trick_after(*last));
                if !routine.contains(&TRICKS[i]) {
                    self.plan.push_back(Act::Do { trick: TRICKS[i], mini: false });
                }
            }
        }
    }

    /// A file is being dragged over it, or has left.
    pub fn food_near(&mut self, food: Option<(V2, Food)>) {
        let had = self.food_at.is_some();
        self.food_at = food;
        if food.is_some() && !had && !self.act.is_firm() {
            self.attend();
            self.interrupt(Act::Smell);
        }
    }

    /// The file is safely in the Recycle Bin or about to be.
    pub fn eat(&mut self, food: Food, bytes: u64, at: V2) {
        self.food_at = None;
        self.last_food = food;
        self.noodle = Some(Noodle { from: at, food, t: 0.0 });
        self.mind.fed(food, bytes);
        let mb = bytes as f32 / 1.0e6;
        self.full = (self.full + 0.16 + (mb + 1.0).log10() * 0.22).min(1.0);
        let chew = (0.7 + (mb + 1.0).log10() * 0.7).min(3.4);
        // Counted from here, so nothing that cuts the meal short can cost it.
        self.undo = SLURP + chew + GULP + UNDO_SECONDS;
        self.attend();
        if self.on == On::Air {
            self.vel = V2::ZERO;
        }
        self.interrupt(Act::Eat { food, chew });
        self.events.push(Event::Save);
    }

    /// The file could not be taken after all.
    pub fn spit(&mut self) {
        self.undo = 0.0;
        self.mind.diary.note(Note::Spat(self.last_food));
        self.interrupt(Act::Spit);
    }

    pub fn refuse(&mut self) {
        self.food_at = None;
        self.mind.diary.note(Note::Refused);
        self.interrupt(Act::Refuse);
    }

    /// His menu is open, so he doesn't stroll away from it.
    pub fn stay(&mut self) {
        self.attend();
        let strolling = self.act.on_foot() || matches!(self.act, Act::Rest { .. } | Act::Look { .. } | Act::Lean { .. });
        if strolling && matches!(self.on, On::Floor | On::Edge(_)) {
            self.plan.clear();
            self.set(Act::Rest { dur: 12.0 });
        }
    }

    /// Whether a noise may come any moment, so that a speaker can be woken for it.
    pub fn may_speak(&self) -> bool {
        let near = self.cursor.dist(self.position()) < 260.0 && self.cursor_still < 1.5;
        let up_to_something = matches!(self.act, Act::Smell | Act::Eat { .. } | Act::Do { .. } | Act::Turn | Act::Hatch);
        near || up_to_something || self.on == On::Air || self.food_at.is_some()
    }

    /// Asks for the same thing to be dropped again before eating it.
    pub fn hesitate(&mut self) {
        self.food_at = None;
        self.interrupt(Act::Hesitate);
    }

    /// Acts out bringing up an older meal. Whoever calls this has already put the
    /// file back, so nothing more is asked for.
    pub fn burp(&mut self, food: Food) {
        self.last_food = food;
        self.undo = 0.0;
        self.mind.diary.note(Note::GaveBack);
        self.interrupt(Act::Burp);
    }

    pub fn can_undo(&self) -> bool {
        self.undo > 0.0
    }

    /// How many seconds are left in which a click on the belly brings a file back.
    pub fn undo_left(&self) -> f32 {
        self.undo
    }

    /// For a meal that has been dropped but not shown yet, and for one that
    /// something else must not cut short.
    pub fn allow_undo(&mut self, secs: f32) {
        self.undo = secs;
    }

    /// How he is doing, in a few words.
    pub fn feeling(&self) -> &'static str {
        match (self.mind.joy, self.mind.energy) {
            _ if self.asleep() => "He’s asleep",
            (_, e) if e < 0.15 => "He needs a nap",
            (j, _) if j > 0.8 => "He loves you",
            (j, _) if j > 0.5 => "He’s in a good mood",
            (j, _) if j > 0.22 => "He wants attention",
            _ => "He’s a bit sad, go pet him",
        }
    }

    pub fn perform(&mut self, trick: Trick) {
        if self.free_for(Wish::Trick(trick)) {
            self.interrupt(Act::Do { trick, mini: false });
        }
    }

    /// Nobody can start something in the air, on a wall, with a full mouth or
    /// before he has hatched. It is remembered and done as soon as he can.
    fn free_for(&mut self, wish: Wish) -> bool {
        let busy = matches!(self.act, Act::Hatch | Act::Held | Act::Eat { .. } | Act::Burp | Act::Spit);
        let hanging = matches!(self.on, On::Wall(_) | On::Roof) && !matches!(wish, Wish::Climb);
        self.wish = (busy || hanging || self.on == On::Air).then_some(wish);
        self.wish.is_none()
    }

    fn grant(&mut self, s: &Senses) {
        if self.wish.is_none() || self.act.is_firm() || self.on == On::Air {
            return;
        }
        if let On::Wall(_) | On::Roof = self.on {
            self.plan.clear();
            self.set(Act::LetGo);
        } else if self.steady() {
            match self.wish.take() {
                Some(Wish::Trick(t)) => self.perform(t),
                Some(Wish::Prank(p)) => self.prank(p, s),
                Some(Wish::Nap) => self.nap(),
                Some(Wish::Climb) => self.climb(s),
                Some(Wish::Dance) => self.boogie(),
                None => {}
            }
        }
    }

    /// For a drawing of it, which does as it is told.
    pub fn strike(&mut self, act: Act) {
        self.interrupt(act);
        self.petting = if act == Act::Pet { 2.4 } else { 0.0 };
    }

    pub fn prank(&mut self, p: Prank, s: &Senses) {
        if self.free_for(Wish::Prank(p)) {
            self.interrupt(Act::Plot);
            self.plan_prank(p, s);
        }
    }

    /// Takes on a shape at once.
    pub fn wear(&mut self, shape: &'static Shape) {
        self.to_be = None;
        self.body.shape = shape;
        self.float = self.hover_height();
        if self.steady() {
            self.place();
        }
        self.body.snap();
    }

    /// The shape it has, or the one it is about to have.
    pub fn shape(&self) -> &'static Shape {
        self.to_be.unwrap_or(self.body.shape)
    }

    /// Melts into a puddle and rises as somebody else. It finishes what cannot
    /// be cut short first, such as a fall or a meal.
    pub fn turn_into(&mut self, shape: &'static Shape) {
        self.to_be = (shape != self.body.shape).then_some(shape);
    }

    fn start_turning(&mut self) {
        if self.to_be.is_none() {
            return;
        }
        if let (Act::Peek { .. }, On::Behind(_)) = (self.act, self.on) {
            // Comes out from behind the window to be seen.
            self.t = self.t.max(6.5);
        }
        let busy = self.act.is_firm() || self.on == On::Air || self.food_at.is_some() || self.alt > 0.0;
        if !busy {
            self.interrupt(Act::Turn);
        }
    }

    pub fn nap(&mut self) {
        if self.free_for(Wish::Nap) {
            self.interrupt(Act::Yawn);
            self.plan.push_back(Act::Sleep);
        }
    }

    /// Whatever is making it fall right now is nobody's fault.
    pub fn forgive(&mut self) {
        if let Act::Hang { blame } | Act::Fall { blame, .. } | Act::Land { blame, .. } = &mut self.act {
            *blame = false;
        }
    }

    /// Lets go of it here, wherever it was.
    pub fn drop_in(&mut self, at: V2) {
        self.press = None;
        self.plan.clear();
        self.body.shift(at - self.anchor);
        self.anchor = at;
        self.vel = V2::ZERO;
        self.alt = 0.0;
        self.ledge = None;
        self.on = On::Air;
        self.set(Act::Fall { spin: 0.0, blame: false });
    }

    pub fn try_peek(&mut self) -> bool {
        let long = self.ledge.is_some_and(|l| l.len() > 130.0);
        if long && matches!(self.on, On::Edge(_)) && self.act != Act::Hatch {
            let shift = self.rng.range(40.0, 160.0) * self.rng.sign();
            self.interrupt(Act::Peek { shift });
        }
        long
    }

    pub fn climb(&mut self, s: &Senses) {
        if self.free_for(Wish::Climb) {
            self.plan.clear();
            self.plan_climb(s);
            self.next(s);
        }
    }

    pub fn walk_to(&mut self, x: f32) {
        self.interrupt(Act::Look { at: v(x, self.anchor.y - 20.0), dur: 0.35 });
        self.plan.push_back(Act::Lean { dir: (x - self.anchor.x).signum() });
        self.plan.push_back(Act::Walk { to: x, speed: 52.0 });
    }

    pub fn remember_bed(&mut self, s: &Senses) {
        let mut bed = Bed { app: String::new(), along: 0.5, x: self.anchor.x };
        if let (On::Edge(w), Some(l)) = (self.on, self.ledge) {
            if let Some(win) = s.win(w) {
                bed.app = win.app.clone();
                bed.along = clamp01((self.anchor.x - l.x0) / l.len().max(1.0));
            }
        }
        self.mind.bed = Some(bed);
    }

    fn attend(&mut self) {
        self.attention = 40.0;
        self.mind.neglect = 0.0;
        self.credit = self.credit.max(15.0);
    }

    // Plumbing for actions.

    fn set(&mut self, act: Act) {
        if self.act == Act::Hatch && act != Act::Hatch && !self.hatched {
            // He was not left alone until the end, so the rest of him comes now.
            (self.hatched, self.fade, self.body.size) = (true, 1.0, 1.0);
            self.events.push(Event::Save);
        }
        if let Act::Do { .. } = act {
            self.pet_open = true;
        }
        self.act = act;
        self.t = 0.0;
        self.turn_extra = 0.0;
        self.yaw_extra = 0.0;
        self.pace = if act.on_foot() { self.pace } else { 0.0 };
        if !matches!(act, Act::Do { trick: Trick::Split, .. }) {
            self.twin = None;
        }
    }

    fn interrupt(&mut self, act: Act) {
        self.plan.clear();
        self.leave_hiding();
        if !matches!(act, Act::Eat { .. } | Act::Burp | Act::Spit) {
            self.noodle = None;
        }
        self.set(act);
    }

    fn leave_hiding(&mut self) {
        if let On::Behind(w) = self.on {
            self.on = On::Edge(w);
            self.alt = self.alt.max(0.0);
            self.alt_v = 0.0;
        }
    }

    fn at(&self, moment: f32) -> bool {
        self.t >= moment && self.t - self.dt < moment
    }

    fn start(&self) -> bool {
        self.t - self.dt <= 1e-6
    }

    fn say(&mut self, s: Sound) {
        self.events.push(Event::Sound(s));
    }

    fn normal(&self) -> V2 {
        match self.on {
            On::Wall(side) => v(-side, 0.0),
            On::Roof => v(0.0, 1.0),
            _ => v(0.0, -1.0),
        }
    }

    fn upright(&self) -> f32 {
        match self.on {
            On::Wall(side) => -side * PI * 0.5,
            On::Roof => PI,
            _ => 0.0,
        }
    }

    fn stand_on(&mut self, l: Ledge, x: f32, s: &Senses) {
        self.on = l.win.map_or(On::Floor, On::Edge);
        self.anchor = v(l.clamp(x, 14.0), l.y);
        self.alt = 0.0;
        self.alt_v = 0.0;
        self.vel = V2::ZERO;
        self.fling = 0.0;
        self.support_v = V2::ZERO;
        self.support_rect = l.win.and_then(|w| s.win(w)).map(|w| w.rect).unwrap_or_default();
        self.ledge = Some(l);
        self.turn_was = 0.0;
        self.turn_extra = 0.0;
        self.body.right_itself(0.0);
        self.place();
    }

    /// Puts the body where the anchor, height and rotation say it is.
    fn place(&mut self) {
        let mid = MID * self.body.size;
        let c = self.anchor + self.normal() * (self.alt + self.float + mid);
        self.body.base = c - self.body.up() * mid;
        self.body.normal = self.normal();
        self.body.grounded = self.steady() && self.float < 1.5;
    }

    /// Settled where it is, on its feet or on its wings.
    fn steady(&self) -> bool {
        self.alt <= 0.01 && !matches!(self.on, On::Air | On::Behind(_)) && self.act != Act::Held
    }

    /// Flyers come down to sleep, to sit, and for anything that needs a floor.
    fn hover_height(&self) -> f32 {
        let down = matches!(
            self.act,
            Act::Hatch
                | Act::Sleep
                | Act::Yawn
                | Act::Sit { .. }
                | Act::Cross { .. }
                | Act::Peek { .. }
                | Act::Splat { .. }
                | Act::Focus
                | Act::Cheer
                | Act::Do { trick: Trick::Puddle | Trick::Split | Trick::Stomp, .. }
        ) || matches!(self.act, Act::Play(p) if p.is_low());
        let puddle = self.act == Act::Turn && self.t < TURN_RISE;
        if down || puddle || matches!(self.on, On::Behind(_)) {
            return 0.0;
        }
        let h = self.body.shape.hover;
        let going = if self.pace.abs() > 6.0 { 0.35 } else { 0.0 };
        h * (1.0 + going + 0.14 * (self.time * 2.3).sin())
    }

    fn fly_on(&mut self, dt: f32) {
        let want = if self.on == On::Air { 0.0 } else { self.hover_height() };
        self.float = lerp(self.float, want, clamp01(dt * 5.0));
        let up = if self.on == On::Air || self.alt + self.float > 3.0 { 1.0 } else { 0.0 };
        self.air = lerp(self.air, up, clamp01(dt * 9.0));
        let hard = if self.on == On::Air || self.pace.abs() > 6.0 { 25.0 } else { 14.0 };
        let small = 0.65 + 0.35 * self.body.shape.pitch;
        self.beat = (self.beat + dt * lerp(3.0, hard, self.air) * small) % (TAU * 1000.0);
        if self.act != Act::Turn {
            self.melt = (self.melt - dt * 5.0).max(0.0);
        }
    }

    fn jump(&mut self, speed: f32) {
        self.alt_v = speed;
        self.alt = self.alt.max(0.02);
        self.body.kick(self.normal() * (speed * 0.5));
    }

    fn splash(&mut self, n: usize, power: f32) {
        let at = self.anchor;
        let normal = self.normal();
        let side = v(-normal.y, normal.x);
        for _ in 0..n {
            let s = self.rng.sign();
            let vel = side * (s * self.rng.range(60.0, 220.0) * power) + normal * (self.rng.range(90.0, 330.0) * power);
            let pos = at + side * (s * self.rng.range(10.0, 26.0)) + normal * 4.0;
            let r = self.rng.range(1.4, 3.8);
            self.drops.push(Drop { pos, vel, r, life: self.rng.range(0.5, 1.0), shown: pos });
        }
    }

    // One moment of life.

    pub fn tick(&mut self, dt: f32, s: &Senses) {
        let dt = dt.clamp(0.0, 0.1);
        self.dt = dt;
        self.t += dt;
        self.time += dt;
        self.keep_vigil(s);
        self.feel(dt, s);
        self.feel_music(dt, s);
        self.keep_footing(dt, s);
        self.tend_pot(dt);
        self.start_turning();
        self.fly_on(dt);

        let mut pose = self.mood(s);
        self.gaze = Gaze::Free;
        if self.run(s, &mut pose) {
            self.next(s);
        }
        self.mind_ball(dt, s);
        self.settle(dt, s);
        self.watch(dt, s, &mut pose);
        self.age_ink(dt, s);
        if self.ghost {
            self.body.vel = self.vel;
            self.body.follow();
            self.move_ball(dt, s);
            return;
        }
        self.body.curl_side = lerp(self.body.curl_side, -self.dir, clamp01(dt * 7.0));
        self.body.step(&pose, dt);
        self.move_ball(dt, s);
    }

    fn feel(&mut self, dt: f32, s: &Senses) {
        let d = s.cursor - self.cursor;
        let first = self.time <= dt * 1.5;
        self.cursor = s.cursor;
        let vel = if first || dt <= 0.0 { V2::ZERO } else { d * (1.0 / dt) };
        self.cursor_v = self.cursor_v.lerp(vel, clamp01(dt * 18.0));
        self.cursor_still = if d.len() > 0.5 && !first { 0.0 } else { self.cursor_still + dt };

        self.expect(dt, s);

        self.since_typed = if s.typed { 0.0 } else { self.since_typed + dt };
        // Someone who has just opened a window or gone to another is about to use it.
        let changed = self.focus != s.focus || self.seen.len() != s.windows.len();
        self.focus = s.focus;
        self.since_change = if changed { 0.0 } else { self.since_change + dt };
        let mischief = self.act.is_prank() || self.plan.iter().any(|a| a.is_prank());
        if mischief && (s.typed || s.mic || changed) {
            // Work comes first, so it slips away without a scene.
            self.plan.clear();
            if matches!(self.on, On::Glass(_)) {
                self.hop_off_glass(s);
            } else if self.act.is_prank() {
                self.set(Act::Rest { dur: 8.0 });
            }
        }

        let present = s.idle < 120.0;
        let asleep = self.asleep();
        self.mind.live(dt, present, asleep, s.hour, s.unix);
        self.mind.diary.looks_like(self.body.shape.name);
        if s.idle < 20.0 && self.time > 12.0 && self.since_typed > 4.0 && !s.mic && self.hatched && self.act.is_calm() && self.steady() {
            self.celebrate();
        }
        self.attention = (self.attention - dt).max(0.0);
        self.undo = (self.undo - dt).max(0.0);
        self.full = (self.full - dt / 150.0).max(0.0);
        self.glow = (self.glow - dt * 1.6).max(0.0);
        self.startle = (self.startle - dt).max(0.0);
        if let On::Edge(w) = self.on {
            if let Some(w) = s.win(w) {
                let app = w.app.clone();
                self.mind.like_place(&app, dt / 3600.0);
            }
        }
        if !asleep && present && self.credit < 45.0 {
            self.credit += dt * LIVELY;
        }
        if !self.act.is_calm() && self.petting <= 0.0 {
            self.credit = (self.credit - dt).max(-20.0);
        }

        self.feel_keys(dt, s);
        let back = self.was_away && s.idle < 3.0;
        if s.idle > 300.0 {
            self.was_away = true;
        }
        if back {
            self.was_away = false;
            if !self.act.is_firm() && !self.focusing() {
                self.interrupt(if asleep { Act::Wake } else { Act::Greet });
                if asleep {
                    self.plan.push_back(Act::Greet);
                }
            }
        }

        if let (Some((p, _)), true) = (self.press, self.act != Act::Held) {
            // A hand is never quite still, least of all on a touchpad.
            let slack = if self.undo > 0.0 { 16.0 } else { 7.0 };
            if s.button && p.dist(self.cursor) > slack {
                self.interrupt(Act::Held);
                self.held_v = 0.0;
                self.on = On::Air;
                self.attend();
                self.say(Sound::Pop);
            }
        }

        self.feel_stroke(d, dt, s);
        self.feel_windows(dt, s);
        self.grant(s);

        if self.act.is_prank() && !matches!(self.act, Act::Plot) {
            let near = self.cursor.dist(self.position()) < 92.0;
            let sudden = self.cursor_still < 0.1;
            if near && sudden && self.t > 0.5 && self.petting <= 0.0 && self.alt <= 0.0 {
                self.mind.diary.note(Note::Caught);
                self.interrupt(Act::Caught);
            }
        }
    }

    /// Whoever comes his way with the button down may be bringing him something, so
    /// he doesn't walk off just before it arrives.
    fn expect(&mut self, dt: f32, s: &Senses) {
        self.wait = (self.wait - dt).max(0.0);
        if !s.button {
            self.pressed = None;
            return;
        }
        let from = *self.pressed.get_or_insert((!self.touches(self.cursor)).then_some(self.cursor));
        if from.is_none_or(|f| f.dist(self.cursor) < 24.0) || self.act == Act::Held || self.ball_held() {
            return;
        }
        let to = self.position() - self.cursor;
        let dir = self.cursor_v.norm();
        let coming = self.cursor_v.len() > 120.0 && dir.dot(to) > 0.0 && (to - dir * dir.dot(to)).len() < 140.0;
        let beside = to.len() < 260.0 && self.cursor_still < 2.0;
        if !coming && !beside {
            return;
        }
        self.wait = 0.8;
        if self.act.on_foot() && !self.act.is_prank() && self.grounded() {
            self.plan.clear();
            self.set(Act::Rest { dur: self.wait });
        }
    }

    fn grounded(&self) -> bool {
        matches!(self.on, On::Floor | On::Edge(_)) && self.alt <= 0.0
    }

    /// On days that matter it throws itself a small party, once.
    fn celebrate(&mut self) {
        let Some(party) = self.mind.diary.party() else { return };
        let acts: &[Trick] = match party {
            Party::Small => &[Trick::Hop, Trick::Wave],
            Party::NewYear => &[Trick::Hop, Trick::Spin, Trick::Wave],
            Party::Birthday => &[Trick::Hop, Trick::Juggle, Trick::Flip, Trick::Bow],
            _ => &[Trick::Hop, Trick::Juggle, Trick::Bow],
        };
        self.interrupt(Act::Aha { learned: true });
        self.plan.extend(acts.iter().map(|t| Act::Do { trick: *t, mini: false }));
        self.splash(if party == Party::Small { 6 } else { 16 }, 1.1);
        self.attend();
        self.events.push(Event::Save);
    }

    fn feel_stroke(&mut self, d: V2, dt: f32, s: &Senses) {
        let over = !s.button && self.touches(self.cursor);
        self.keep_hand(over || !s.button && self.stands_at(self.cursor), dt);
        let len = d.len();
        if over && len > 0.2 && len < 160.0 {
            let dir = d.norm();
            if dir.dot(self.stroke_dir) < -0.2 {
                self.turns += 1.0;
            }
            self.stroke_dir = dir;
            self.stroke += len;
        }
        self.stroke *= 0.5f32.powf(dt / 0.35);
        self.turns *= 0.5f32.powf(dt / 0.6);
        let stroking = over && (self.stroke > 70.0 || (self.stroke > 26.0 && self.turns > 0.8));
        let may = !matches!(
            self.act,
            Act::Hatch
                | Act::Held
                | Act::Eat { .. }
                | Act::Burp
                | Act::Spit
                | Act::Fall { .. }
                | Act::Fly { .. }
                | Act::Hang { .. }
                | Act::Turn
        );
        if stroking && may {
            if self.petting <= 0.0 {
                self.begin_pet(s);
            }
            self.petting = 0.55;
            self.attend();
        } else {
            self.petting = (self.petting - dt).max(0.0);
        }
    }

    fn begin_pet(&mut self, s: &Senses) {
        let place = match self.on {
            On::Edge(w) => s.win(w).map(|w| w.app.clone()),
            _ => None,
        };
        self.mind.petted(place.as_deref());
        let running = match self.act {
            Act::Do { trick, mini: false } if self.t > trick_time(trick) * 0.45 => {
                Some((trick, self.time, self.last_trick.filter(|l| self.time - l.1 < 3.2).map(|l| l.0)))
            }
            _ => None,
        };
        let earned = running.or(self.last_trick.filter(|l| self.time - l.1 < 2.0)).filter(|_| self.pet_open);
        self.interrupt(Act::Pet);
        self.events.push(Event::Save);
        if let Some((trick, _, before)) = earned {
            self.pet_open = false;
            let lesson = self.mind.reward(trick, before);
            self.body.flick(if lesson.learned { 900.0 } else { 520.0 });
            self.glow = 1.0;
            self.say(Sound::Aha);
            self.plan.push_back(Act::Aha { learned: lesson.learned });
            if let Some(a) = lesson.after {
                self.plan.push_back(Act::Do { trick: a, mini: true });
            }
            self.plan.push_back(Act::Do { trick, mini: true });
        } else {
            self.say(Sound::Purr);
        }
    }

    fn feel_windows(&mut self, dt: f32, s: &Senses) {
        let me = self.position();
        let own = match self.on {
            On::Edge(w) | On::Behind(w) | On::Glass(Some(w)) => Some(w),
            _ => None,
        };
        let mut hit: Option<(f32, bool)> = None;
        for w in &s.windows {
            if Some(w.id) == own {
                continue;
            }
            let Some((_, old)) = self.seen.iter().find(|k| k.0 == w.id) else { continue };
            let d = w.rect.center() - old.center();
            let speed = d.len() / dt.max(0.004);
            if speed < 1300.0 || (w.rect.w() - old.w()).abs() > 200.0 {
                continue;
            }
            let near = w.rect.grow(50.0).contains(me);
            let swept = w.rect.contains(me) && !old.contains(me);
            if near {
                hit = Some((d.x.signum(), swept && speed > 1900.0));
            }
        }
        self.seen.clear();
        self.seen.extend(s.windows.iter().map(|w| (w.id, w.rect)));
        if let Some((from, slam)) = hit {
            if self.startle <= 0.0 && !self.act.is_firm() && self.steady() {
                self.startle = 3.0;
                if slam && !matches!(self.on, On::Glass(_)) {
                    self.interrupt(Act::Do { trick: Trick::Split, mini: false });
                    self.pet_open = false;
                    self.plan.push_back(Act::Glare);
                } else {
                    self.interrupt(Act::Flinch { from: -from });
                }
            }
        }
    }

    fn keep_footing(&mut self, dt: f32, s: &Senses) {
        match self.on {
            On::Edge(id) | On::Behind(id) | On::Glass(Some(id)) => {
                let Some(win) = s.win(id) else {
                    self.lose_footing();
                    return;
                };
                let (new, old) = (win.rect, self.support_rect);
                let (l, r, top) = (new.x0 - old.x0, new.x1 - old.x1, new.y0 - old.y0);
                let dx = if (l - r).abs() < 1.5 { l } else { 0.0 };
                let d = v(dx, top);
                self.support_rect = new;
                if d.len() > 0.01 {
                    if d.len() > 260.0 {
                        self.lose_footing();
                        return;
                    }
                    self.anchor += d;
                    self.body.carry(d);
                    for m in self.marks.iter_mut().filter(|m| m.win == Some(id)) {
                        m.pos += d;
                    }
                }
                let vel = d * (1.0 / dt.max(0.004));
                self.support_v = self.support_v.lerp(vel, clamp01(dt * 14.0));
                self.fling = if self.support_v.len() > 1500.0 { self.fling + dt } else { 0.0 };
                if self.fling > 0.09 && !matches!(self.on, On::Glass(_)) {
                    let throw = self.support_v * 0.55 + v(0.0, -220.0);
                    self.mind.diary.note(Note::Flung);
                    self.plan.clear();
                    self.leave_hiding();
                    self.on = On::Air;
                    self.vel = throw.clamp_len(1500.0);
                    self.set(Act::Fall { spin: (throw.x * 0.005).clamp(-9.0, 9.0), blame: true });
                    return;
                }
                if matches!(self.on, On::Edge(_) | On::Behind(_)) {
                    match s.ledge_under(id, self.anchor.x) {
                        Some(ledge) => {
                            self.anchor.x = self.anchor.x.clamp(ledge.x0, ledge.x1);
                            self.anchor.y = ledge.y;
                            self.ledge = Some(ledge);
                        }
                        None => self.lose_footing(),
                    }
                }
            }
            On::Floor => {
                let f = s.floor(self.anchor);
                self.ledge = Some(f);
                self.anchor = v(self.anchor.x.clamp(f.x0 + 10.0, f.x1 - 10.0), f.y);
            }
            On::Wall(side) => {
                let screen = s.screen_at(self.anchor);
                self.ledge = None;
                self.anchor.x = if side > 0.0 { screen.full.x1 } else { screen.full.x0 };
            }
            On::Roof => {
                self.ledge = None;
                self.anchor.y = s.screen_at(self.anchor).full.y0;
            }
            On::Glass(None) | On::Air => {}
        }
    }

    fn lose_footing(&mut self) {
        self.plan.clear();
        self.on = On::Air;
        self.noodle = None;
        self.anchor = self.body.base + v(0.0, 0.0);
        self.alt = 0.0;
        self.alt_v = 0.0;
        self.vel = V2::ZERO;
        self.ledge = None;
        self.mind.diary.note(Note::Fell);
        self.set(Act::Hang { blame: true });
    }

    /// Height above the surface, rotation, and where that puts the body.
    fn settle(&mut self, dt: f32, s: &Senses) {
        if self.act == Act::Held || self.on == On::Air {
            self.body.grounded = false;
            return;
        }
        let was = self.body.base;
        if self.alt > 0.0 && !matches!(self.on, On::Behind(_)) {
            self.alt_v -= GRAVITY * dt;
            self.alt += self.alt_v * dt;
            if self.alt <= 0.0 {
                let hard = clamp01(-self.alt_v / 1100.0);
                self.alt = 0.0;
                self.alt_v = 0.0;
                self.thud(hard);
                if let (Act::Cross { .. }, On::Glass(win)) = (self.act, self.on) {
                    self.print(0, win);
                    self.print(1, win);
                }
            }
        }
        let goal = self.upright();
        let base_rot = wrap_angle(self.body.rot - self.turn_was);
        self.turn_was = self.turn_extra;
        let fixed = base_rot + wrap_angle(goal - base_rot) * clamp01(dt * 11.0);
        self.body.rot = fixed + self.turn_extra;
        self.place();
        if self.body.grounded && self.alt <= 0.0 && !(self.act == Act::Dance && self.groove.treading()) {
            let hops = self.body.shape.gait == Gait::Hop;
            let walking = !hops && self.act.on_foot();
            let speed = if walking { self.pace } else { 0.0 };
            if let Some(j) = self.body.walk_feet(speed) {
                if let (Act::Cross { .. }, On::Glass(win)) = (self.act, self.on) {
                    self.print(j, win);
                }
            }
        }
        let moved = (self.body.base - was) * (1.0 / dt.max(0.001));
        self.body.vel = self.body.vel.lerp(moved.clamp_len(2500.0), clamp01(dt * 30.0));
        let _ = s;
    }

    fn thud(&mut self, hard: f32) {
        let p = &mut self.body.springs;
        p.tall.v -= hard * 17.0;
        p.wide.v += hard * 13.0;
        self.body.plant_feet();
        if hard > 0.3 && self.float < 4.0 {
            self.splash((hard * 7.0) as usize, 0.5 + hard * 0.6);
        }
        let hopping = self.act.on_foot() || matches!(self.act, Act::Dance | Act::Focus);
        if hard > 0.12 && !hopping {
            self.say(Sound::Plop);
        }
    }

    fn print(&mut self, foot: usize, win: Option<WinId>) {
        if self.marks.len() >= MAX_MARKS {
            self.marks.remove(0);
        }
        let life = self.rng.range(38.0, 60.0);
        let pos = self.body.feet[foot].to + v(0.0, self.rng.range(-1.5, 1.5) + if foot == 0 { -3.0 } else { 3.0 });
        let (r, tilt) = (self.rng.range(6.0, 7.2), self.rng.range(-0.22, 0.22));
        self.marks.push(Mark { pos, r, tilt, age: 0.0, life, win, tint: print_tint(self.body.shape) });
    }

    fn age_ink(&mut self, dt: f32, s: &Senses) {
        self.drop_clock += dt;
        let redraw = self.drop_clock > 1.0 / 12.0;
        if redraw {
            self.drop_clock = 0.0;
        }
        let floor = self.anchor.y + 60.0;
        for d in &mut self.drops {
            d.vel.y += GRAVITY * 0.55 * dt;
            d.pos += d.vel * dt;
            d.life -= dt;
            if redraw {
                d.shown = d.pos;
            }
        }
        self.drops.retain(|d| d.life > 0.0 && d.pos.y < floor + 200.0);
        for r in &mut self.rings {
            r.age += dt;
        }
        self.rings.retain(|r| r.age < 0.6);
        let wiping = self.cursor_still < 0.1;
        let c = self.cursor;
        for m in &mut self.marks {
            m.age += dt;
            if wiping && m.pos.dist(c) < 20.0 {
                m.age = m.age.max(m.life * 0.82);
            }
        }
        self.marks.retain(|m| m.age < m.life && m.win.map_or(true, |w| s.win(w).is_some()));
        if self.act != Act::Sleep {
            self.bubble = 0.0;
        }
    }

    /// How it holds itself when nothing in particular is happening.
    fn mood(&mut self, s: &Senses) -> Pose {
        let j = smooth(0.0, 0.75, self.mind.joy);
        let tired = smooth(0.35, 0.05, self.mind.energy);
        let breath = (self.time * 1.9).sin();
        let mut p = Pose {
            tall: lerp(0.92, 1.0, j) + breath * 0.012 - tired * 0.04,
            wide: lerp(1.04, 1.0, j) - breath * 0.008,
            curl_a: lerp(1.0, 0.12, j) + tired * 0.35,
            curl_k: lerp(0.34, 0.46, j),
            open: lerp(0.8, 1.0, j) * (1.0 - tired * 0.4),
            brow: -0.35 * (1.0 - j),
            smile: lerp(-0.4, 0.7, j),
            ..Pose::default()
        };
        p.belly += self.full * 0.34;
        p.wide += self.full * 0.36;
        p.tall += self.full * 0.05;
        p.tip -= self.full * 0.12;
        if self.act.is_prank() {
            p.curl_a = -0.15;
            p.curl_k = 0.78;
        }
        let near = self.cursor.dist(self.position()) < 150.0;
        if near && j > 0.4 {
            p.pupil = 1.14;
        }
        let _ = s;
        p
    }

    fn watch(&mut self, dt: f32, s: &Senses, p: &mut Pose) {
        let eyes = self.body.local(v(0.0, 32.0));
        self.glance_t -= dt;
        let mut fixed = None;
        match self.gaze {
            Gaze::Free => {
                let d = self.cursor.dist(eyes);
                if self.cursor_still < 1.2 && d < 900.0 || self.attention > 25.0 {
                    fixed = Some(self.cursor);
                } else if self.glance_t <= 0.0 {
                    self.glance_t = self.rng.range(1.2, 4.6);
                    let k = self.rng.f();
                    self.glance = if k < 0.3 {
                        self.cursor
                    } else if k < 0.42 {
                        eyes
                    } else {
                        eyes + v(self.rng.range(-260.0, 260.0), self.rng.range(-120.0, 70.0))
                    };
                }
                let at = fixed.unwrap_or(self.glance);
                self.aim(at, eyes, p);
            }
            Gaze::Cursor => self.aim(self.cursor, eyes, p),
            Gaze::At(a) => self.aim(a, eyes, p),
            Gaze::Viewer => {
                p.look_x = 0.0;
                p.look_y = 0.0;
            }
            Gaze::Dir(x, y) => {
                p.look_x = x;
                p.look_y = y;
            }
        }
        let walking = self.pace.abs() > 6.0;
        p.turn += if walking { self.dir * 0.62 } else { p.look_x * 0.5 };
        if !walking && p.look_x.abs() > 0.45 && self.steady() && !matches!(self.act, Act::Focus | Act::Cheer) {
            self.dir = p.look_x.signum();
        }
        self.yaw = self.yaw_extra;

        let jump = (v(p.look_x, p.look_y) - v(self.body.springs.look_x.x, self.body.springs.look_y.x)).len();
        self.blink_in -= dt * if jump > 1.0 { 6.0 } else { 1.0 };
        if self.blink_in <= 0.0 && self.act != Act::Stare {
            self.blink_t = 0.12;
            self.blink_in = if self.rng.chance(0.16) { 0.26 } else { self.rng.range(2.2, 6.0) };
        }
        if self.blink_t > 0.0 {
            self.blink_t -= dt;
            p.open = 0.0;
        }
        let _ = s;
    }

    fn aim(&mut self, at: V2, eyes: V2, p: &mut Pose) {
        self.look_at = at;
        let d = at - eyes;
        let k = 1.0 / (d.len() + 70.0);
        p.look_x = (d.dot(self.body.right()) * k * 1.12).clamp(-1.0, 1.0);
        p.look_y = (d.dot(self.body.up()) * k * 1.12).clamp(-1.0, 1.0);
    }

    // Deciding what to want next.

    fn next(&mut self, s: &Senses) {
        let leaves = |a: &Act| a.on_foot() || matches!(a, Act::Leap { .. } | Act::Mount { .. } | Act::Peek { .. });
        if self.wait > 0.0 && self.grounded() && self.plan.front().is_none_or(leaves) {
            if let Act::Rest { dur } = &mut self.act {
                // One long rest, because a new one may start with a wiggle.
                *dur = self.t + self.wait;
            } else {
                self.set(Act::Rest { dur: self.wait });
            }
            return;
        }
        if let Some(a) = self.plan.pop_front() {
            self.set(a);
            return;
        }
        if self.on == On::Air {
            self.set(Act::Fall { spin: 0.0, blame: false });
            return;
        }
        if let On::Glass(_) = self.on {
            self.hop_off_glass(s);
            return;
        }
        if let On::Wall(_) | On::Roof = self.on {
            self.set(Act::LetGo);
            return;
        }
        self.think(s);
    }

    fn think(&mut self, s: &Senses) {
        if self.focusing() {
            self.sit_down(s);
            return;
        }
        // Someone may want their file back, so the belly stays where it can be clicked.
        if self.undo > 0.0 {
            self.set(Act::Rest { dur: self.undo + 0.4 });
            return;
        }
        let e = self.mind.energy;
        let away = s.idle > 600.0;
        let quiet = s.idle > 75.0;
        let late = !self.mind.usual_hour(s.hour) && self.attention <= 0.0;
        let drowsy = e < 0.12 || (e < 0.5 + self.quirks.lazy * 0.3 && quiet) || (late && s.idle > 30.0);
        if away || drowsy || self.worn_out() {
            self.go_to_bed(s);
            return;
        }
        if self.wants_ball(s) {
            self.plan_play(s);
            return;
        }
        if self.attention > 0.0 && !s.mic {
            self.audition();
            return;
        }
        if self.plan_mischief(s) {
            return;
        }
        if self.credit < 3.0 || s.mic || self.calm && self.rng.chance(0.75) {
            let dur = self.rng.range(14.0, 50.0);
            self.set(Act::Rest { dur });
            return;
        }
        let has_ledges = s.ledges().iter().any(|l| l.win != self.ledge.and_then(|k| k.win));
        let on_edge = matches!(self.on, On::Edge(_)) && self.ledge.is_some_and(|l| l.len() > 130.0);
        let q = self.quirks;
        let round = self.full > 0.6;
        let w = [
            2.4,
            1.6 + q.silly * 2.2,
            if has_ledges && !round { 2.2 + q.bold } else { 0.0 },
            if on_edge && !round { 1.1 + q.nosy * 1.6 } else { 0.0 },
            if round { 0.0 } else if has_ledges { 0.35 + q.bold * 0.5 } else { 1.5 + q.bold },
            0.7,
        ];
        match self.rng.pick_weighted(&w) {
            0 => self.plan_stroll(),
            1 => {
                let i = self.pick_trick();
                self.plan.push_back(Act::Do { trick: TRICKS[i], mini: false });
                if let Some(n) = self.mind.follows(TRICKS[i]) {
                    self.plan.push_back(Act::Do { trick: n, mini: false });
                }
            }
            2 => self.plan_visit(s),
            3 => {
                let shift = self.rng.range(40.0, 180.0) * self.rng.sign();
                self.plan.push_back(Act::Look { at: self.anchor + v(0.0, 60.0), dur: 0.5 });
                self.plan.push_back(Act::Peek { shift });
            }
            4 => self.plan_climb(s),
            _ => self.plan.push_back(Act::Yawn),
        }
        let rest = self.rng.range(9.0, 34.0);
        self.plan.push_back(Act::Rest { dur: rest });
        if let Some(a) = self.plan.pop_front() {
            self.set(a);
        }
    }

    /// Rewarded tricks come up more. The others take turns, so whatever someone
    /// is waiting for is never long in coming.
    fn pick_trick(&mut self) -> usize {
        let mut w = self.mind.trick_weights(self.last_trick.map(|t| t.0));
        let least = self.shown.iter().copied().fold(f32::MAX, f32::min);
        for i in 0..T {
            if self.mind.lessons[i] < 0.5 {
                w[i] *= 0.12f32.powf((self.shown[i] - least).min(6.0));
            }
        }
        let i = self.rng.pick_weighted(&w);
        self.shown[i] += 1.0;
        i
    }

    /// Someone is paying attention, so it shows what it can do.
    fn audition(&mut self) {
        let pause = self.rng.range(1.9, 3.0);
        let i = self.pick_trick();
        self.set(Act::Rest { dur: pause });
        self.plan.push_back(Act::Do { trick: TRICKS[i], mini: false });
        if self.mind.knows(TRICKS[i]) {
            let next = self.mind.follows(TRICKS[i]).or_else(|| {
                let j = self.rng.pick_weighted(&self.mind.trick_after(TRICKS[i]));
                self.rng.chance(0.6).then_some(TRICKS[j])
            });
            if let Some(n) = next {
                self.plan.push_back(Act::Do { trick: n, mini: false });
            }
        }
        self.plan.push_back(Act::Rest { dur: 2.1 });
    }

    fn plan_mischief(&mut self, s: &Senses) -> bool {
        let n = self.mind.neglect / 60.0 * lerp(0.85, 1.2, self.quirks.bold);
        let working = s.mic || self.since_typed.min(self.since_change) < UNDISTURBED;
        let blocked = self.calm || working || s.idle > 60.0 || self.time < self.next_prank;
        if n < 40.0 || blocked || !(self.cursor_still < 40.0) {
            return false;
        }
        let p = if n < 65.0 {
            Prank::Stare
        } else if n < 95.0 {
            Prank::Tap
        } else if n < 130.0 {
            Prank::Prints
        } else {
            Prank::Sit
        };
        self.next_prank = self.time + self.rng.range(9.0, 17.0) * 60.0;
        self.pranks += 1;
        self.mind.diary.note(Note::Prank);
        self.set(Act::Plot);
        self.plan_prank(p, s);
        true
    }

    fn plan_prank(&mut self, p: Prank, s: &Senses) {
        let target = s.focus.and_then(|f| s.win(f)).or_else(|| s.window_at(s.cursor)).cloned();
        match (p, target) {
            (Prank::Prints, Some(w)) if w.rect.w() > 300.0 && w.rect.h() > 200.0 => {
                let y = lerp(w.rect.y0, w.rect.y1, self.rng.range(0.4, 0.7));
                let (a, b) = (w.rect.x0 + w.rect.w() * 0.2, w.rect.x1 - w.rect.w() * 0.2);
                let (from, to) = if (self.anchor.x - a).abs() < (self.anchor.x - b).abs() { (a, b) } else { (b, a) };
                let to = from + (to - from).clamp(-420.0, 420.0);
                self.approach(v(from, y), s);
                self.plan.push_back(Act::Leap { to: v(from, y), on: On::Glass(Some(w.id)) });
                self.plan.push_back(Act::Cross { to });
                self.plan.push_back(Act::Innocent);
            }
            (Prank::Sit, Some(w)) if w.rect.w() > 200.0 && w.rect.h() > 200.0 => {
                let c = w.rect.center();
                let to = c.lerp(s.cursor, if w.rect.contains(s.cursor) { 0.5 } else { 0.0 });
                self.approach(to, s);
                self.plan.push_back(Act::Leap { to, on: On::Glass(Some(w.id)) });
                self.plan.push_back(Act::Sit { dur: 40.0 });
            }
            (Prank::Tap, _) => self.plan.push_back(Act::Tap),
            _ => self.plan.push_back(Act::Stare),
        }
    }

    /// Walks close enough to leap at a point.
    fn approach(&mut self, to: V2, _s: &Senses) {
        let Some(l) = self.ledge else { return };
        let x = l.clamp(to.x + (self.anchor.x - to.x).clamp(-190.0, 190.0), 18.0);
        if (x - self.anchor.x).abs() > 12.0 {
            let far = (x - self.anchor.x).abs() > 320.0;
            self.plan.push_back(Act::Walk { to: x, speed: if far { 170.0 } else { 58.0 } });
        }
    }

    fn plan_stroll(&mut self) {
        let Some(l) = self.ledge else { return };
        let far = self.rng.range(70.0, 300.0);
        let mut dir = self.rng.sign();
        if !l.holds(self.anchor.x + dir * far) {
            dir = -dir;
        }
        let x = l.clamp(self.anchor.x + dir * far, 18.0);
        self.plan.push_back(Act::Look { at: v(x, self.anchor.y - 26.0), dur: 0.5 });
        self.plan.push_back(Act::Lean { dir });
        self.plan.push_back(Act::Walk { to: x, speed: self.rng.range(40.0, 62.0) });
        if (x - l.x0).min(l.x1 - x) < 26.0 && l.win.is_some() {
            self.plan.push_back(Act::Look { at: v(x + dir * 60.0, self.anchor.y + 200.0), dur: 1.4 });
        }
    }

    fn plan_visit(&mut self, s: &Senses) {
        let here = self.ledge.and_then(|l| l.win);
        let mut options: Vec<(Ledge, f32)> = Vec::new();
        for l in s.ledges() {
            let Some(w) = l.win.filter(|w| Some(*w) != here).and_then(|w| s.win(w)) else { continue };
            if self.anchor.y - l.y < REACH {
                options.push((l, 1.0 + self.mind.liking(&w.app).min(8.0) * 0.7 + if w.terminal { 0.8 } else { 0.0 }));
            }
        }
        if here.is_some() {
            options.push((s.floor(self.anchor), 0.8));
        }
        if options.is_empty() {
            return;
        }
        let w: Vec<f32> = options.iter().map(|o| o.1).collect();
        let l = options[self.rng.pick_weighted(&w)].0;
        self.travel(l, None);
    }

    fn travel(&mut self, l: Ledge, to: Option<f32>) {
        let Some(here) = self.ledge else { return };
        let near = l.clamp(self.anchor.x, 30.0);
        let x = l.clamp(to.unwrap_or(near + self.rng.range(-90.0, 90.0)), 24.0);
        let start = here.clamp(x + (self.anchor.x - x).clamp(-230.0, 230.0), 18.0);
        let target = v(x, l.y);
        self.plan.push_back(Act::Look { at: target - v(0.0, 24.0), dur: 0.6 });
        if (start - self.anchor.x).abs() > 10.0 {
            let far = (start - self.anchor.x).abs() > 360.0;
            self.plan.push_back(Act::Lean { dir: (start - self.anchor.x).signum() });
            self.plan.push_back(Act::Walk { to: start, speed: if far { 165.0 } else { 56.0 } });
        }
        self.plan.push_back(Act::Leap { to: target, on: l.win.map_or(On::Floor, On::Edge) });
    }

    fn plan_climb(&mut self, s: &Senses) {
        if self.on != On::Floor {
            self.plan_visit(s);
            return;
        }
        let screen = s.screen_at(self.anchor);
        let mut side = if self.anchor.x > screen.full.center().x { 1.0 } else { -1.0 };
        if !s.is_wall(&screen, side, self.anchor.y - 100.0) {
            side = -side;
            if !s.is_wall(&screen, side, self.anchor.y - 100.0) {
                self.plan_stroll();
                return;
            }
        }
        let x = if side > 0.0 { screen.full.x1 - 26.0 } else { screen.full.x0 + 26.0 };
        let top = self.rng.chance(0.4);
        let y = if top {
            screen.full.y0 + 40.0
        } else {
            lerp(screen.full.y0, screen.work.y1, self.rng.range(0.25, 0.75))
        };
        let far = (x - self.anchor.x).abs() > 260.0;
        self.plan.push_back(Act::Look { at: v(x, y), dur: 0.7 });
        self.plan.push_back(Act::Walk { to: x, speed: if far { 175.0 } else { 62.0 } });
        self.plan.push_back(Act::Mount { side });
        self.plan.push_back(Act::Walk { to: y, speed: 74.0 });
        if top {
            self.plan.push_back(Act::ToRoof);
            let along = x - side * self.rng.range(140.0, 380.0);
            self.plan.push_back(Act::Walk { to: along, speed: 62.0 });
        }
        self.plan.push_back(Act::Look { at: screen.full.center(), dur: 1.3 });
        self.plan.push_back(Act::LetGo);
    }

    fn go_to_bed(&mut self, s: &Senses) {
        if self.bed_by_ball() {
            return;
        }
        let here = self.ledge.and_then(|l| l.win);
        let reachable = |l: &Ledge| self.anchor.y - l.y < REACH;
        let bed = s
            .ledges()
            .into_iter()
            .filter(|l| l.len() > 90.0 && reachable(l))
            .filter_map(|l| s.win(l.win?).map(|w| (l, w)))
            .map(|(l, w)| (l, if w.terminal { 6.0 } else { 0.0 } + self.mind.liking(&w.app)))
            .filter(|(_, k)| *k > 1.0)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(l, _)| l);
        if let Some(l) = bed.filter(|l| l.win != here) {
            let x = lerp(l.x0, l.x1, 0.5 + 0.3 * self.rng.sign());
            self.travel(l, Some(x));
        }
        self.plan.push_back(Act::Yawn);
        self.plan.push_back(Act::Sleep);
        let a = self.plan.pop_front().unwrap();
        self.set(a);
    }

    fn hop_off_glass(&mut self, s: &Senses) {
        let win = match self.on {
            On::Glass(Some(w)) => Some(w),
            _ => None,
        };
        let x = self.anchor.x;
        let ledge = win.and_then(|w| s.ledge_under(w, x)).unwrap_or_else(|| s.floor(self.anchor));
        self.set(Act::Leap { to: v(ledge.clamp(x, 24.0), ledge.y), on: ledge.win.map_or(On::Floor, On::Edge) });
    }

    // Acting. Each returns true when it has finished.

    fn run(&mut self, s: &Senses, p: &mut Pose) -> bool {
        let t = self.t;
        match self.act {
            Act::Hatch => return self.run_hatch(s, p),
            Act::Rest { dur } => {
                if self.at(dur * 0.4) && self.rng.chance(0.5) {
                    self.body.flick(self.rng.sign() * 90.0);
                }
                p.lean += (self.time * 0.23).sin() * 0.025;
                self.tap_along(p);
                return t > dur;
            }
            Act::Look { at, dur } => {
                self.gaze = Gaze::At(at);
                p.curl_a -= 0.2;
                p.curl_k *= 0.6;
                p.tall += 0.035;
                p.eye = 1.05;
                return t > dur;
            }
            Act::Lean { dir } => {
                self.gaze = Gaze::Dir(dir, 0.0);
                self.dir = dir;
                p.lean = -dir * 0.07 + dir * 0.2 * smooth(0.08, 0.24, t);
                p.tall -= 0.05;
                return t > 0.24;
            }
            Act::Walk { to, speed } => return self.run_walk(to, speed, s, p),
            Act::Play(play) => return self.run_play(play, s, p),
            Act::Mount { side } => {
                self.dir = side;
                let k = smooth(0.0, 0.34, t);
                if self.at(0.02) || self.on == On::Floor {
                    self.anchor = v(self.anchor.x + side * 26.0, self.anchor.y - 34.0);
                    self.on = On::Wall(side);
                    self.mind.diary.note(Note::Wall);
                    self.jump(150.0);
                    self.body.plant_feet();
                }
                p.tall = lerp(1.15, 1.0, k);
                self.gaze = Gaze::Dir(1.0, 0.2);
                return t > 0.4;
            }
            Act::ToRoof => {
                if let On::Wall(side) = self.on {
                    let top = s.screen_at(self.anchor).full.y0;
                    self.on = On::Roof;
                    self.mind.diary.note(Note::Roof);
                    self.anchor = v(self.anchor.x - side * 36.0, top);
                    self.dir = side;
                    self.jump(120.0);
                    self.body.plant_feet();
                }
                return t > 0.45;
            }
            Act::LetGo => {
                p.eye = 1.08;
                p.curl_a = -0.1;
                self.gaze = Gaze::Dir(0.0, if self.on == On::Roof { 0.9 } else { 0.0 });
                p.tall += 0.25 * smooth(0.0, 0.5, t);
                p.wide -= 0.12 * smooth(0.0, 0.5, t);
                if t > 0.55 {
                    self.vel = self.normal() * 170.0;
                    self.on = On::Air;
                    let spin = -wrap_angle(self.body.rot) * 2.4;
                    self.set(Act::Fall { spin, blame: false });
                }
            }
            Act::Leap { to, on } => {
                let wind = 0.3 + (to - self.anchor).len().min(700.0) * 0.00022;
                self.gaze = Gaze::At(to);
                let d = (to.x - self.anchor.x).signum();
                self.dir = d;
                let k = smooth(0.0, wind * 0.7, t);
                p.tall = lerp(p.tall, 0.66, k);
                p.wide = lerp(p.wide, 1.22, k);
                p.lean = -d * 0.12 * k;
                p.curl_a = 1.0 * k;
                if t > wind {
                    self.launch(to, on, s);
                }
            }
            Act::Fly { to, on, time } => return self.run_fly(to, on, time, s, p),
            Act::Hang { blame } => {
                p.tall = 1.1;
                p.curl_a = 0.0;
                p.curl_k = 0.06;
                p.curl_len = 1.15;
                p.eye = 1.22;
                p.pupil = 0.62;
                self.gaze = if t < 0.2 { Gaze::Dir(0.0, -1.0) } else { Gaze::Viewer };
                let w = t * 46.0;
                self.body.feet[0].pos += v(w.sin() * 0.9, w.cos() * 0.7);
                self.body.feet[1].pos += v((w + PI).sin() * 0.9, (w + PI).cos() * 0.7);
                self.body.vel = V2::ZERO;
                if t > 0.42 {
                    self.set(Act::Fall { spin: 0.0, blame });
                }
            }
            Act::Fall { spin, blame } => return self.run_fall(spin, blame, s, p),
            Act::Land { hard, blame } => {
                let hold = 0.1 + hard * 0.42;
                let k = 1.0 - smooth(hold, hold + 0.16, t);
                p.tall = lerp(p.tall, 1.0 - 0.66 * hard, k);
                p.wide = lerp(p.wide, 1.0 + 0.62 * hard, k);
                p.tip = lerp(p.tip, 0.55 - 0.4 * hard, k);
                p.curl_a = lerp(p.curl_a, 1.3, k * hard);
                if hard > 0.55 && k > 0.5 {
                    p.open = 0.12;
                }
                if t > hold + 0.32 {
                    if blame {
                        self.set(Act::Glare);
                        return false;
                    }
                    return true;
                }
            }
            Act::Splat { side } => return self.run_splat(side, p),
            Act::Glare => {
                self.gaze = Gaze::Cursor;
                p.brow = 1.0;
                p.open = 0.74;
                p.pupil = 0.82;
                p.mouth = 1.0;
                p.smile = -0.75;
                p.tall += 0.03;
                p.lean = -p.look_x * 0.05;
                p.curl_a = -0.1;
                p.curl_k = 0.62;
                if self.at(0.75) {
                    self.body.kick(v(0.0, 260.0));
                }
                return t > 1.7;
            }
            Act::Do { trick, mini } => {
                let done = self.run_trick(trick, mini, p);
                if done && !mini {
                    let before = self.last_trick.filter(|l| self.time - l.1 < 3.4).map(|l| l.0);
                    self.last_trick = Some((trick, self.time, before));
                    self.tricks_done += 1;
                }
                return done;
            }
            Act::Aha { learned } => {
                self.gaze = Gaze::Cursor;
                p.eye = 1.16;
                p.pupil = 1.2;
                p.curl_a = -0.1;
                p.curl_k = 0.1;
                p.curl_len = 1.15;
                p.tall += 0.1;
                p.mouth = 1.0;
                p.smile = 1.0;
                if learned && (self.at(0.12) || self.at(0.62)) {
                    self.glow = 1.0;
                    self.jump(330.0);
                    self.body.flick(700.0);
                }
                return t > if learned { 1.25 } else { 0.4 };
            }
            Act::Pet => {
                self.gaze = Gaze::Cursor;
                let d = (self.cursor.x - self.position().x).clamp(-30.0, 30.0) / 30.0;
                p.squint = 1.0;
                p.mouth = 1.0;
                p.smile = 1.0;
                p.tall = p.tall * 0.95 + (t * 11.0).sin() * 0.012;
                p.wide *= 1.05;
                p.lean = d * 0.13;
                p.curl_a = 0.1 + (t * 5.0).sin() * 0.35;
                return self.petting <= 0.0 && t > 0.6;
            }
            Act::Poke => {
                self.gaze = Gaze::Cursor;
                if self.start() {
                    self.body.kick(v(0.0, 330.0));
                    self.body.flick(260.0);
                    self.say(Sound::Boing);
                }
                p.eye = 1.12;
                p.mouth = 1.0;
                p.smile = 0.9;
                return t > 0.5;
            }
            Act::Held => self.run_held(s, p),
            Act::Yawn => {
                let k = hump(0.1, 1.5, t);
                p.gape = k * 0.36;
                p.open = 1.0 - smooth(0.1, 0.4, t) * (1.0 - smooth(1.4, 1.7, t));
                p.tall += k * 0.14;
                p.curl_a += k * 0.5;
                p.lean = -self.dir * 0.05 * k;
                self.gaze = Gaze::Dir(0.0, 0.3);
                return t > 1.8;
            }
            Act::Sleep => return self.run_sleep(s, p),
            Act::Wake => {
                let k = smooth(0.0, 0.8, t);
                p.tall = lerp(0.74, 1.0, k) + hump(1.0, 1.9, t) * 0.32;
                p.wide = lerp(1.17, 1.0, k) - hump(1.0, 1.9, t) * 0.14;
                p.open = if t < 0.5 { 0.0 } else { 0.45 + 0.55 * smooth(1.7, 2.3, t) };
                p.curl_a = lerp(1.3, 0.1, k);
                p.gape = hump(1.0, 1.8, t) * 0.25;
                self.gaze = if t < 1.9 { Gaze::Viewer } else { Gaze::Free };
                return t > 2.6;
            }
            Act::Turn => return self.run_turn(p),
            Act::Dance => return self.run_dance(p),
            Act::Focus => return self.run_focus(s, p),
            Act::Cheer => return self.run_cheer(p),
            Act::Plot => {
                p.brow = 0.55;
                p.open = 0.7;
                p.tall = 0.9;
                p.curl_k = 0.85;
                self.gaze = Gaze::Dir(if t < 0.55 { -0.95 } else { 0.95 }, 0.0);
                return t > 1.2;
            }
            Act::Stare => {
                self.gaze = Gaze::Viewer;
                p.pupil = lerp(1.0, 0.6, smooth(0.0, 5.0, t));
                p.eye = 1.0 + 0.16 * smooth(0.5, 6.0, t);
                p.tall = 1.0 + 0.1 * smooth(1.0, 6.0, t);
                p.brow = 0.0;
                p.open = 1.0;
                p.curl_k = 0.7;
                return t > 7.5;
            }
            Act::Tap => {
                self.gaze = Gaze::Viewer;
                let beat = t % 1.6;
                let k = hump(0.1, 0.34, beat) + hump(0.36, 0.6, beat) + hump(0.62, 0.86, beat);
                p.curl_a = -0.7 + 1.5 * k;
                p.curl_k = 0.25;
                p.curl_len = 1.25;
                p.lean = self.dir * 0.05;
                p.brow = 0.25;
                for m in [0.22, 0.48, 0.74] {
                    for r in 0..3 {
                        if self.at(m + r as f32 * 1.6) {
                            let pos = self.body.curl[CURL - 1];
                            self.rings.push(Ring { pos, age: 0.0 });
                            self.say(Sound::Tap);
                        }
                    }
                }
                return t > 4.8;
            }
            Act::Cross { to } => {
                self.gaze = if (t * 0.7) as i32 % 3 == 2 { Gaze::Viewer } else { Gaze::Dir(self.dir, -0.2) };
                p.tall += (t * 13.0).sin() * 0.03;
                p.mouth = 1.0;
                p.smile = 0.9;
                return self.step_along(to, 72.0, p);
            }
            Act::Sit { dur } => {
                self.gaze = if self.cursor_still < 2.0 { Gaze::Cursor } else { Gaze::Viewer };
                p.tall = 0.88;
                p.wide = 1.1;
                p.open = 0.62;
                p.mouth = 1.0;
                p.smile = 0.8;
                p.curl_a = 0.2 + (t * 1.7).sin() * 0.25;
                return t > dur;
            }
            Act::Caught => {
                self.gaze = Gaze::Cursor;
                p.eye = 1.26;
                p.pupil = 0.5;
                p.open = 1.0;
                p.brow = -0.2;
                p.tall = 1.06;
                p.wide = 0.95;
                p.curl_a = 0.0;
                p.curl_k = 0.03;
                self.blink_in = 1.0;
                if t > 0.95 {
                    self.set(Act::Innocent);
                }
            }
            Act::Innocent => {
                let sway = (t * 3.4).sin();
                self.gaze = Gaze::Dir(0.8 * -(self.cursor.x - self.position().x).signum(), 0.75);
                p.gape = 0.075 + (t * 9.0).sin().max(0.0) * 0.02;
                p.open = 0.72;
                p.lean = sway * 0.05;
                p.curl_a = 0.25 + sway * 0.4;
                p.curl_k = 0.5;
                if t > 2.4 {
                    if self.plan.is_empty() && matches!(self.on, On::Edge(_) | On::Floor) {
                        let away = -(self.cursor.x - self.anchor.x).signum();
                        let l = self.ledge.map_or(self.anchor.x, |l| l.clamp(self.anchor.x + away * 130.0, 18.0));
                        self.plan.push_back(Act::Walk { to: l, speed: 38.0 });
                    }
                    return true;
                }
            }
            Act::Flinch { from } => {
                let k = 1.0 - smooth(0.25, 0.5, t);
                p.tall = lerp(p.tall, 0.7, k);
                p.wide = lerp(p.wide, 1.16, k);
                p.lean = -from * 0.2 * k;
                p.open = if t < 0.3 { 0.05 } else { 1.0 };
                p.curl_a = 1.1 * k;
                if self.start() {
                    self.body.kick(v(-from * 200.0, 90.0));
                }
                return t > 0.9;
            }
            Act::Peek { shift } => return self.run_peek(shift, p),
            Act::Smell => {
                let Some((at, _)) = self.food_at else {
                    p.curl_a = 0.8;
                    p.smile = -0.3;
                    p.mouth = 1.0;
                    return t > 0.3;
                };
                self.gaze = Gaze::At(at);
                let d = at.dist(self.position());
                let near = 1.0 - smooth(30.0, 130.0, d);
                self.dir = (at.x - self.position().x).signum();
                p.gape = 0.16 + 0.72 * near;
                p.lean = ((at.x - self.position().x) / 160.0).clamp(-0.3, 0.3);
                p.eye = 1.14;
                p.pupil = 1.25;
                p.curl_a = -0.2;
                p.curl_k = 0.2;
                p.tall += (t * 9.0).sin() * 0.02;
            }
            Act::Eat { food, chew } => return self.run_eat(food, chew, p),
            Act::Spit => {
                let k = smooth(0.18, 0.55, t);
                p.gape = hump(0.05, 0.75, t) * 0.85;
                p.squint = 0.5;
                p.brow = -0.3;
                if let Some(n) = &mut self.noodle {
                    n.t = n.t.min(1.0 - k);
                }
                if self.at(0.3) {
                    self.say(Sound::Pop);
                    self.body.kick(v(0.0, -200.0));
                }
                p.smile = -0.8;
                p.mouth = smooth(0.7, 0.8, t);
                p.lean = (t * 26.0).sin() * 0.05 * smooth(0.7, 0.8, t);
                if t > 1.5 {
                    self.noodle = None;
                    return true;
                }
            }
            Act::Refuse => {
                self.gaze = Gaze::Viewer;
                self.yaw_extra = (t * 15.0).sin() * 0.65 * (1.0 - smooth(0.7, 1.1, t));
                p.squint = 0.35;
                p.brow = 0.35;
                p.mouth = 1.0;
                p.smile = -0.6;
                return t > 1.3;
            }
            Act::Hesitate => {
                self.gaze = if t < 0.7 { Gaze::Cursor } else { Gaze::Viewer };
                let k = smooth(0.1, 0.4, t);
                p.lean = 0.2 * k;
                p.bend = 0.14 * k;
                p.brow = -0.45;
                p.eye = 1.12;
                p.curl_a = -0.2;
                p.curl_k = 0.5;
                return t > 1.8;
            }
            Act::Burp => {
                let k = smooth(0.32, 0.85, t);
                p.belly += 0.3 * hump(0.0, 0.35, t);
                p.tall += 0.14 * hump(0.28, 0.9, t);
                p.gape = hump(0.26, 0.95, t) * 0.9;
                p.open = if t < 0.9 { 0.35 } else { 1.0 };
                self.gaze = Gaze::Viewer;
                if self.at(0.34) {
                    let at = self.position() + v(self.dir * 46.0, -74.0);
                    self.noodle = Some(Noodle { from: at, food: self.last_food, t: 1.0 });
                    self.say(Sound::Burp);
                    self.body.kick(v(0.0, -260.0));
                    self.full = (self.full - 0.3).max(0.0);
                }
                if let Some(n) = &mut self.noodle {
                    n.t = 1.0 - k;
                }
                p.mouth = smooth(1.0, 1.1, t);
                p.smile = 0.8;
                if t > 1.55 {
                    self.noodle = None;
                    return true;
                }
            }
            Act::Greet => {
                self.gaze = Gaze::Cursor;
                p.eye = 1.12;
                p.pupil = 1.2;
                p.mouth = 1.0;
                p.smile = 1.0;
                p.curl_a = (t * 13.0).sin() * 0.7;
                p.curl_k = 0.25;
                // Once the hand is on him he stays there for it.
                if self.at(0.1) || self.at(0.65) && self.cursor.dist(self.position()) > 90.0 {
                    self.jump(360.0);
                }
                if self.at(1.15) {
                    if let Some(l) = self.ledge {
                        let x = l.clamp(self.cursor.x, 24.0);
                        if (x - self.anchor.x).abs() > 60.0 {
                            self.plan.push_back(Act::Walk { to: x, speed: 185.0 });
                        }
                    }
                    self.plan.push_back(Act::Do { trick: Trick::Wave, mini: false });
                }
                return t > 1.2;
            }
        }
        false
    }

    fn step_along(&mut self, to: f32, speed: f32, p: &mut Pose) -> bool {
        let along = match self.on {
            On::Wall(_) => v(0.0, 1.0),
            _ => v(1.0, 0.0),
        };
        let here = self.anchor.dot(along);
        let left = to - here;
        if left.abs() < 2.0 {
            self.pace = 0.0;
            return self.alt <= 0.0;
        }
        let gait = self.body.shape.gait;
        let quick = if gait == Gait::Waddle { 0.8 } else { 1.0 };
        let slow = if self.full > 0.6 { 0.5 } else { quick };
        let want = (left.abs() * 4.5 + 10.0).min(speed * slow);
        let now = self.pace.abs();
        let now = now + (want - now) * clamp01(self.dt * 9.0);
        let sign = left.signum();
        let r = self.body.right().dot(along);
        let r = if r.abs() < 0.3 { 1.0 } else { r.signum() };
        self.pace = now * sign * r;
        self.dir = sign * r;
        let run = smooth(80.0, 170.0, now);
        let mut go = now;
        match gait {
            Gait::Step | Gait::Waddle => {
                let [a, b] = [0, 1].map(|j| (self.body.feet[j].t * PI).sin().max(0.0));
                let step = a + b;
                p.tall += step * 0.04 - 0.02;
                p.lean += self.dir * (now * 0.0013).min(0.24);
                p.curl_a += 0.25 + run * 0.5;
                if gait == Gait::Waddle {
                    // The whole body rocks over whichever foot is down.
                    self.roll = lerp(self.roll, a - b, clamp01(self.dt * 16.0));
                    self.turn_extra = self.roll * 0.2;
                    p.lean += self.roll * 0.1;
                    p.lift += step * 1.2;
                } else {
                    p.lift += step * lerp(2.0, 4.5, run);
                    if self.full > 0.5 {
                        p.lean += (a - b) * 0.09;
                    }
                }
            }
            Gait::Hop => {
                const CROUCH: f32 = 0.12;
                let jump = 180.0 + now * 0.7;
                if self.alt <= 0.0 {
                    // Gathers itself, then goes.
                    go = 0.0;
                    self.gather += self.dt;
                    p.tall -= 0.24;
                    p.wide += 0.16;
                    p.lean += self.dir * 0.1;
                    if self.gather > CROUCH {
                        self.gather = 0.0;
                        self.jump(jump);
                    }
                } else {
                    let flight = 2.0 * jump / GRAVITY;
                    go = now * (flight + CROUCH) / flight;
                    let rising = clamp01(self.alt_v / jump);
                    p.tall += 0.16 * rising;
                    p.wide -= 0.1 * rising;
                    p.lean += self.dir * lerp(-0.06, 0.16, rising);
                    p.curl_a += 0.4;
                }
            }
            Gait::Glide => {
                self.paced = (self.paced + now * self.dt / 30.0).fract();
                if self.float > 2.0 {
                    p.lean += self.dir * (0.08 + now * 0.0022).min(0.34);
                    p.curl_a += 0.3;
                } else {
                    // Reaches forward, then draws the rest of itself along.
                    let (wave, pull) = (self.paced * TAU).sin_cos();
                    go = now * (1.0 + 0.55 * pull);
                    p.wide += 0.11 * wave;
                    p.tall -= 0.08 * wave;
                    p.lean += self.dir * (0.05 + 0.07 * pull);
                    p.curl_a += 0.15 * wave;
                }
            }
        }
        self.anchor += along * (sign * go * self.dt).clamp(-left.abs(), left.abs());
        false
    }

    fn run_turn(&mut self, p: &mut Pose) -> bool {
        let t = self.t;
        let swell = hump(0.0, 0.3, t);
        let flat = smooth(0.2, 0.46, t) * (1.0 - smooth(TURN_RISE, TURN_RISE + 0.12, t));
        let proud = smooth(0.95, 1.15, t);
        self.melt = smooth(0.12, 0.42, t) * (1.0 - smooth(TURN_RISE, TURN_RISE + 0.34, t));
        self.gaze = Gaze::Viewer;
        self.blink_in = self.blink_in.max(0.4);
        p.tall += 0.2 * swell + 0.09 * proud;
        p.wide -= 0.08 * swell;
        p.belly += 0.12 * proud;
        p.eye = 1.0 + 0.14 * swell + 0.08 * proud;
        p.tall = lerp(p.tall, 0.17, flat);
        p.wide = lerp(p.wide, 1.85, flat);
        p.tip = lerp(p.tip, 0.0, flat);
        p.lean = 0.0;
        p.curl_a = lerp(-0.1, 1.3, flat);
        p.curl_len = lerp(1.0 + 0.12 * proud, 0.12, flat);
        p.open = 1.0 - 0.95 * smooth(0.36, 0.5, t) * (1.0 - smooth(0.84, 0.94, t));
        p.mouth = proud;
        p.smile = 1.0;
        if self.at(0.3) {
            self.say(Sound::Plop);
        }
        if t >= TURN_FLAT {
            if let Some(shape) = self.to_be.take() {
                self.body.become_shape(shape);
                self.events.push(Event::Save);
            }
        }
        if self.at(TURN_RISE + 0.02) {
            self.splash(8, 0.85);
        }
        if self.at(TURN_RISE + 0.13) {
            self.jump(270.0);
            self.body.flick(500.0);
            self.say(Sound::Boing);
        }
        if self.at(1.0) {
            self.glow = 0.8;
            self.body.flick(-420.0);
        }
        t > 1.65
    }

    fn run_walk(&mut self, to: f32, speed: f32, s: &Senses, p: &mut Pose) -> bool {
        if self.t < 1.6 || (self.t * 0.8) as i32 % 3 != 1 {
            self.gaze = Gaze::Dir(self.dir * 0.8, -0.05);
        }
        let to = match (self.on, self.ledge) {
            (On::Edge(_) | On::Floor, Some(l)) => {
                let to = to.clamp(l.x0 + 8.0, l.x1 - 8.0);
                if !l.holds(self.anchor.x) {
                    return true;
                }
                to
            }
            (On::Wall(_), _) => {
                let sc = s.screen_at(self.anchor);
                to.clamp(sc.full.y0 + 30.0, sc.work.y1 - 20.0)
            }
            (On::Roof, _) => {
                let sc = s.screen_at(self.anchor);
                to.clamp(sc.full.x0 + 30.0, sc.full.x1 - 30.0)
            }
            _ => to,
        };
        self.t > 25.0 || self.step_along(to, speed, p)
    }

    fn launch(&mut self, to: V2, on: On, s: &Senses) {
        let from = self.anchor;
        let d = to - from;
        let top = s.screen_at(from).full.y0 + 30.0;
        let rise = (-d.y).max(0.0) + 46.0;
        let rise = rise.min((from.y - top).max(24.0)).max(-d.y + 6.0);
        let up = (2.0 * GRAVITY * rise).sqrt();
        let time = up / GRAVITY + (2.0 * (rise + d.y).max(1.0) / GRAVITY).sqrt();
        self.vel = v(d.x / time, -up);
        self.on = On::Air;
        self.ledge = None;
        self.body.kick(self.vel * 0.25);
        self.say(Sound::Boing);
        self.set(Act::Fly { to, on, time });
    }

    fn fly_step(&mut self) {
        let dt = self.dt;
        self.vel.y += GRAVITY * dt;
        self.anchor += self.vel * dt - v(0.0, 0.5 * GRAVITY * dt * dt);
        self.body.vel = self.vel;
    }

    fn stretch(&mut self, p: &mut Pose) {
        let k = clamp01(self.vel.len() / 1500.0);
        p.tall = 1.0 + 0.34 * k;
        p.wide = 1.0 - 0.2 * k;
        p.tip = 0.62;
        p.curl_len = 1.0 + 0.3 * k;
    }

    fn run_fly(&mut self, to: V2, on: On, time: f32, s: &Senses, p: &mut Pose) -> bool {
        self.fly_step();
        self.stretch(p);
        self.gaze = Gaze::At(to);
        p.eye = 1.08;
        let tilt = (self.vel.x * 0.0004).clamp(-0.4, 0.4);
        self.body.rot += wrap_angle(tilt - self.body.rot) * clamp01(self.dt * 9.0);
        self.body.base = self.anchor;
        if self.t < time {
            return false;
        }
        let speed = self.vel.y;
        match on {
            On::Glass(win) => {
                let still = win.map_or(true, |w| s.win(w).is_some_and(|w| w.rect.contains(to)));
                if still {
                    self.on = on;
                    self.anchor = to;
                    self.support_rect = win.and_then(|w| s.win(w)).map(|w| w.rect).unwrap_or_default();
                    self.vel = V2::ZERO;
                    self.place();
                    self.thud(0.55);
                    self.set(Act::Land { hard: 0.4, blame: false });
                    return false;
                }
            }
            On::Edge(w) => {
                if let Some(l) = s.ledge_under(w, self.anchor.x).filter(|l| (l.y - self.anchor.y).abs() < 60.0) {
                    let x = self.anchor.x;
                    self.stand_on(l, x, s);
                    self.touch_down(speed, false);
                    return false;
                }
            }
            _ => {}
        }
        self.set(Act::Fall { spin: 0.0, blame: false });
        false
    }

    fn touch_down(&mut self, speed: f32, blame: bool) {
        let hard = clamp01(speed / 1500.0);
        self.thud(hard);
        self.set(Act::Land { hard, blame });
    }

    fn run_fall(&mut self, spin: f32, blame: bool, s: &Senses, p: &mut Pose) -> bool {
        if std::mem::take(&mut self.set_down) {
            // He hangs from the pointer, so his feet are often past the edge he was meant to stand on.
            let long = (TALL * self.body.shape.build.tall + 20.0) * self.body.size;
            if let Some(l) = s.edge_across(self.anchor, long) {
                self.vel = v(0.0, -(2.0 * GRAVITY * (self.anchor.y - l.y + 10.0)).sqrt());
            }
        }
        let mid = MID * self.body.size;
        let old = self.anchor;
        self.fly_step();
        self.stretch(p);
        p.eye = 1.16;
        p.pupil = 0.75;
        self.gaze = Gaze::Dir(clamp01(self.vel.x.abs() / 400.0) * self.vel.x.signum(), -0.8);
        self.vel.x *= 1.0 - 0.25 * self.dt;

        let screen = s.screen_at(old);
        for side in [-1.0f32, 1.0] {
            let wall = if side > 0.0 { screen.full.x1 } else { screen.full.x0 };
            let past = (self.anchor.x + side * 22.0 - wall) * side;
            if past > 0.0 && self.vel.x * side > 0.0 && s.is_wall(&screen, side, self.anchor.y - mid) {
                if self.vel.x.abs() > 760.0 {
                    let y = self.anchor.y - mid;
                    self.on = On::Wall(side);
                    self.anchor = v(wall, y);
                    self.vel = V2::ZERO;
                    self.body.right_itself(self.upright());
                    self.turn_was = 0.0;
                    self.place();
                    self.thud(0.95);
                    self.mind.diary.note(Note::Splat);
                    self.set(Act::Splat { side });
                    return false;
                }
                self.anchor.x = wall - side * 22.0;
                self.vel.x *= -0.45;
                self.body.kick(v(-side * 200.0, 0.0));
                self.say(Sound::Plop);
            }
        }
        let head = screen.full.y0 + 6.0;
        if self.vel.y < 0.0 && self.anchor.y - TALL < head && s.is_wall(&screen, 0.0, head) == false {
            let above = s.screens.iter().any(|k| k.full.contains(v(self.anchor.x, screen.full.y0 - 8.0)));
            if !above {
                self.vel.y = -self.vel.y * 0.25;
                self.body.kick(v(0.0, 240.0));
            }
        }

        self.body.rot += spin * self.dt;
        if spin.abs() < 0.2 {
            self.body.rot += wrap_angle(-self.body.rot) * clamp01(self.dt * 6.0);
        }
        let c = self.anchor - v(0.0, mid);
        self.body.base = c - self.body.up() * mid;
        if self.vel.y > 0.0 {
            if let Some(l) = s.landing(old, self.anchor) {
                let (x, speed) = (self.anchor.x, self.vel.y);
                self.stand_on(l, x, s);
                self.touch_down(speed, blame);
            }
        }
        false
    }

    fn run_splat(&mut self, side: f32, p: &mut Pose) -> bool {
        p.tall = 0.34;
        p.wide = 1.5;
        p.tip = 0.1;
        p.eye = 1.1;
        p.pupil = 0.5;
        p.open = if self.t < 0.25 { 0.1 } else { 0.9 };
        p.curl_a = 1.4;
        self.gaze = Gaze::Viewer;
        if self.t > 0.55 {
            let slide = smooth(0.55, 1.5, self.t) * 85.0;
            self.anchor.y += slide * self.dt;
        }
        if self.t > 1.55 {
            self.vel = v(-side * 90.0, 40.0);
            self.on = On::Air;
            let spin = side * PI * 0.5 / 0.5;
            self.set(Act::Fall { spin, blame: false });
        }
        false
    }

    fn run_held(&mut self, s: &Senses, p: &mut Pose) {
        if !s.button {
            self.button_up();
            return;
        }
        let long = (TALL * self.body.shape.build.tall + 20.0) * self.body.size;
        let pull = (self.cursor_v.x * 0.00055).clamp(-1.1, 1.1);
        self.held_v += (-52.0 * (self.body.rot - 0.0) + pull * 62.0 - 4.4 * self.held_v) * self.dt;
        self.body.rot = wrap_angle(self.body.rot + self.held_v * self.dt).clamp(-1.4, 1.4);
        let was = self.body.base;
        self.body.base = self.cursor - self.body.up() * long;
        self.anchor = self.body.base;
        self.body.vel = self.body.vel.lerp((self.body.base - was) * (1.0 / self.dt.max(0.001)), 0.4);
        self.body.grounded = false;
        let fast = clamp01(self.cursor_v.len() / 1800.0);
        p.tall = 1.12 + fast * 0.26;
        p.wide = 0.88 - fast * 0.1;
        p.belly = 0.42;
        p.tip = 0.8;
        p.curl_a = 0.0;
        p.curl_k = 0.0;
        p.curl_len = 1.35;
        p.eye = 1.12;
        p.pupil = lerp(1.0, 0.6, fast);
        self.gaze = if fast > 0.25 { Gaze::Dir(self.cursor_v.x.signum(), -0.4) } else { Gaze::Cursor };
        let w = self.time * 9.0;
        self.body.feet[0].pos.x += w.sin() * 0.25;
        self.body.feet[1].pos.x += (w + 2.0).sin() * 0.25;
    }

    fn run_sleep(&mut self, s: &Senses, p: &mut Pose) -> bool {
        let t = self.t;
        let breath = (t * 1.15).sin();
        let k = smooth(0.0, 1.4, t);
        p.tall = lerp(1.0, 0.74, k) + breath * 0.03;
        p.wide = lerp(1.0, 1.17, k) - breath * 0.018;
        p.belly = 0.3;
        p.open = 0.0;
        p.tip = 0.4;
        p.curl_a = 0.95 + breath * 0.12;
        p.curl_k = 0.34;
        self.gaze = Gaze::Dir(0.0, -0.3);
        self.bubble = if t > 4.0 { 0.5 + 0.5 * breath } else { 0.0 };
        if self.at(1.5) {
            self.remember_bed(s);
            let bed = if let On::Edge(w) = self.on { s.win(w) } else { None };
            self.mind.diary.note(Note::Nap { terminal: bed.is_some_and(|w| w.terminal), window: bed.is_some() });
            self.events.push(Event::Save);
        }
        let near = self.cursor.dist(self.position()) < 46.0 && self.cursor_still < 0.05;
        if near && t > 2.0 {
            self.startle += self.dt * 2.0;
        }
        let rested = self.mind.energy > 0.97 && t > 240.0 + self.quirks.lazy * 600.0;
        let night = !self.mind.usual_hour(s.hour);
        if self.startle > 0.5 || (rested && s.idle < 60.0 && !night) {
            self.startle = 0.0;
            self.say(Sound::Pop);
            self.set(Act::Wake);
        }
        false
    }

    fn run_peek(&mut self, shift: f32, p: &mut Pose) -> bool {
        let t = self.t;
        const HIDE: f32 = -92.0;
        const EYES: f32 = -31.0;
        if let On::Edge(w) = self.on {
            if t < 0.2 {
                p.tall = 0.7;
                p.wide = 1.18;
                self.gaze = Gaze::Dir(0.0, -0.9);
                return false;
            }
            if t < 3.0 {
                self.on = On::Behind(w);
                self.mind.diary.note(Note::Hid);
                self.alt = 0.0;
            } else {
                return t > 9.0;
            }
        }
        p.eye = 1.1;
        let scared = self.cursor.dist(self.anchor) < 70.0 && self.cursor_still < 0.1;
        let up = |a: f32, b: f32| smooth(a, a + 0.22, t) * (1.0 - smooth(b, b + 0.12, t));
        let mut want = if t < 0.34 {
            lerp(0.0, 22.0, smooth(0.2, 0.34, t))
        } else if t < 0.62 {
            lerp(22.0, HIDE, smooth(0.34, 0.62, t))
        } else {
            lerp(HIDE, EYES, up(1.3, 3.6) + up(4.5, 6.4))
        };
        if scared && t > 1.0 && t < 6.6 {
            self.t = 6.5;
            want = HIDE;
        }
        if self.at(4.1) {
            if let Some(l) = self.ledge {
                let x = l.clamp(self.anchor.x + shift, 34.0);
                let d = v(x - self.anchor.x, 0.0);
                self.anchor += d;
                self.body.shift(d);
            }
        }
        if t > 0.62 && t < 7.0 {
            self.gaze = if t < 2.2 || t > 5.2 { Gaze::Cursor } else { Gaze::Dir((t * 2.0).sin(), 0.1) };
            p.curl_a = -0.1;
            p.curl_k = 0.32;
            p.tall = 1.08;
        }
        if t > 7.0 {
            let k = (t - 7.0) / 0.34;
            want = lerp(HIDE, 40.0, smooth(0.0, 1.0, k));
            p.tall = 1.25;
            p.wide = 0.86;
            if k >= 1.0 {
                if let On::Behind(w) = self.on {
                    self.on = On::Edge(w);
                    self.alt = 40.0;
                    self.alt_v = 60.0;
                }
                return true;
            }
        }
        self.alt = lerp(self.alt, want, clamp01(self.dt * 30.0));
        false
    }

    fn run_eat(&mut self, food: Food, chew: f32, p: &mut Pose) -> bool {
        let t = self.t;
        let c = self.position();
        if let Some(n) = &mut self.noodle {
            n.t = clamp01((t - 0.12) / (SLURP - 0.12));
            if t < SLURP {
                self.gaze = Gaze::At(n.from);
                self.dir = if n.from.x > c.x { 1.0 } else { -1.0 };
                p.lean = ((n.from.x - c.x) / 200.0).clamp(-0.2, 0.2);
            } else {
                self.noodle = None;
            }
        }
        if t < SLURP {
            let shut = smooth(SLURP - 0.13, SLURP, t);
            p.gape = 1.0 - shut;
            p.eye = 1.1;
            p.pupil = 1.2;
            p.curl_a = -0.3;
            p.curl_k = 0.2;
            if self.at(0.15) {
                self.say(Sound::Slurp);
            }
            return false;
        }
        let end = SLURP + chew;
        if t < end {
            let w = (t - SLURP) * 15.0;
            p.gape = 0.09 * (w.sin() * 0.5 + 0.5) * if food.crunchy() { 1.5 } else { 1.0 };
            p.wide = p.wide + 0.1 + w.sin() * 0.05;
            p.tall = p.tall - 0.05 + w.cos() * 0.05;
            p.squint = 0.55;
            p.lean = (w * 0.5).sin() * 0.05;
            self.gaze = Gaze::Viewer;
            if food.crunchy() && (w / TAU).fract() < self.dt * 15.0 / TAU {
                self.say(Sound::Crunch);
                self.body.kick(v(0.0, 80.0));
            }
            return false;
        }
        let g = t - end;
        p.tall += hump(0.0, 0.3, g) * 0.24 - hump(0.3, 0.55, g) * 0.16;
        p.wide += hump(0.25, 0.55, g) * 0.2;
        p.open = if g < 0.5 { 0.0 } else { 1.0 };
        if self.at(end + GULP) {
            self.say(Sound::Gulp);
            self.glow = 0.7;
        }
        if g > 0.55 {
            p.squint = 0.8;
            p.mouth = 1.0;
            p.smile = 1.0;
            p.curl_a = (g * 9.0).sin() * 0.3;
        }
        g > 1.5
    }

    fn run_hatch(&mut self, s: &Senses, p: &mut Pose) -> bool {
        let t = self.t;
        p.curl_len = 0.05;
        self.fade = 0.0;
        self.blink_in = 3.0;
        if self.on == On::Air {
            // A drop of ink, not yet a creature.
            self.body.size = 0.62;
            let old = self.anchor;
            if t > 0.35 {
                self.fly_step();
            }
            p.tall = 1.12;
            p.wide = 0.8;
            p.tip = 1.25;
            p.lift = -3.0;
            self.body.base = self.anchor;
            self.body.vel = self.vel;
            if let Some(l) = s.landing(old, self.anchor).filter(|_| self.vel.y > 0.0) {
                let x = self.anchor.x;
                self.stand_on(l, x, s);
                self.body.size = 1.0;
                self.thud(1.0);
                self.splash(9, 1.25);
                self.set(Act::Hatch);
            }
            return false;
        }
        let rise = smooth(1.5, 2.3, t);
        let quiver = hump(0.9, 1.6, t) * (t * 42.0).sin() * 0.05;
        p.tall = lerp(0.2, 1.0, rise) + quiver;
        p.wide = lerp(1.95, 1.0, rise) - quiver;
        p.tip = lerp(0.0, 0.5, rise);
        self.fade = smooth(2.2, 2.35, t);
        p.eye = lerp(0.7, 1.12, smooth(2.2, 4.2, t));
        p.open = smooth(2.3, 2.6, t) * 0.55 + smooth(3.1, 3.3, t) * 0.45;
        if (2.85..2.95).contains(&t) || (3.0..3.08).contains(&t) {
            p.open = 0.0;
        }
        self.gaze = if t < 3.2 {
            Gaze::Viewer
        } else if t < 3.7 {
            Gaze::Dir(-0.9, 0.1)
        } else if t < 4.2 {
            Gaze::Dir(0.9, 0.1)
        } else {
            Gaze::Cursor
        };
        if t > 4.45 {
            p.pupil = 1.32;
            p.curl_len = 1.0;
            p.curl_a = -0.05;
            p.curl_k = lerp(0.0, 0.44, smooth(4.9, 5.4, t));
            p.tall = 1.08;
        }
        if self.at(4.45) {
            self.body.flick(900.0);
            self.say(Sound::Boing);
        }
        if self.at(5.3) || self.at(5.9) {
            self.jump(400.0);
        }
        if t > 5.2 {
            p.mouth = 1.0;
            p.smile = 1.0;
        }
        if t > 6.6 {
            self.hatched = true;
            self.fade = 1.0;
            self.events.push(Event::Save);
            return true;
        }
        false
    }

    fn run_trick(&mut self, trick: Trick, mini: bool, p: &mut Pose) -> bool {
        let speed = if mini { 1.7 } else { 1.0 };
        let amp = if mini { 0.45 } else { 1.0 };
        let long = trick_time(trick);
        let t = self.t * speed;
        let step = self.dt * speed;
        let at = |m: f32| t >= m && t - step < m;
        let c = self.dir;
        self.gaze = Gaze::Viewer;
        match trick {
            Trick::Hop => {
                if t < 0.22 {
                    p.tall -= 0.3 * amp;
                    p.wide += 0.2 * amp;
                } else if self.alt > 0.0 {
                    p.tall += 0.18;
                    p.wide -= 0.1;
                }
                if at(0.22) {
                    self.jump(430.0 * amp.sqrt());
                }
                p.mouth = 1.0;
                p.smile = 0.9;
            }
            Trick::Spin => {
                let k = smooth(0.18, 1.0, t);
                p.wide += if t < 0.18 { 0.12 } else { -0.13 * amp };
                p.tall += if t < 0.18 { -0.12 } else { 0.14 * amp };
                self.yaw_extra = k * TAU * if mini { 1.0 } else { 2.0 } * c;
                p.curl_a = 0.9 * hump(0.15, 1.1, t);
                p.curl_k = 0.2;
            }
            Trick::Flip => {
                let up = 610.0 * amp.sqrt();
                let air = 2.0 * up / GRAVITY * speed;
                if t < 0.26 {
                    p.tall -= 0.36 * amp;
                    p.wide += 0.24 * amp;
                    self.gaze = Gaze::Dir(0.0, 0.8);
                }
                if at(0.26) {
                    self.jump(up);
                    self.say(Sound::Boing);
                }
                let k = smooth(0.26, 0.26 + air * 0.94, t);
                self.turn_extra = if self.alt > 0.0 && k < 1.0 { k * TAU * c } else { 0.0 };
                if self.alt > 0.0 {
                    p.squint = 0.6;
                }
            }
            Trick::Puddle => {
                let k = smooth(0.0, 0.25, t) * (1.0 - smooth(1.15, 1.3, t)) * lerp(0.75, 1.0, amp);
                p.tall = lerp(p.tall, 0.24, k);
                p.wide = lerp(p.wide, 1.75, k);
                p.tip = lerp(p.tip, 0.0, k);
                p.curl_a = lerp(p.curl_a, 1.5, k);
                p.curl_len = lerp(1.0, 0.5, k);
                self.gaze = Gaze::Dir((t * 6.0).sin() * 0.9, 0.2);
                if at(1.2) {
                    self.body.kick(self.normal() * 240.0);
                    self.say(Sound::Pop);
                }
            }
            Trick::Tall => {
                let k = smooth(0.12, 0.45, t) * (1.0 - smooth(1.05, 1.2, t)) * lerp(0.6, 1.0, amp);
                p.tall += 0.62 * k - 0.15 * hump(0.0, 0.2, t);
                p.wide -= 0.27 * k;
                p.curl_a = lerp(p.curl_a, 0.0, k);
                p.curl_k = lerp(p.curl_k, 0.05, k);
                p.eye = 1.0 + 0.1 * k;
                self.gaze = Gaze::Dir(if t < 0.75 { -0.9 } else { 0.9 }, 0.2);
            }
            Trick::Wave => {
                let k = smooth(0.0, 0.2, t) * (1.0 - smooth(1.15, 1.35, t));
                p.curl_a = lerp(p.curl_a, (t * 15.0).sin() * 1.05, k * lerp(0.6, 1.0, amp));
                p.curl_k = lerp(p.curl_k, 0.12, k);
                p.curl_len = 1.0 + 0.35 * k;
                p.lean = (t * 7.5).sin() * 0.04;
                p.mouth = 1.0;
                p.smile = 1.0;
            }
            Trick::Shake => {
                let k = hump(0.08, 0.86, t) * amp;
                p.lean = (t * 52.0).sin() * 0.2 * k;
                self.yaw_extra = (t * 52.0 + 0.8).sin() * 0.8 * k;
                p.squint = 0.7;
                p.curl_a = (t * 52.0 + 1.6).sin() * 1.2 * k;
                p.wide += 0.06 * k;
                if !mini && (at(0.25) || at(0.4) || at(0.55)) {
                    let c = self.position();
                    for _ in 0..3 {
                        let vel = v(self.rng.range(-330.0, 330.0), self.rng.range(-260.0, 20.0));
                        let (r, life) = (self.rng.range(1.2, 2.6), self.rng.range(0.3, 0.6));
                        self.drops.push(Drop { pos: c + vel * 0.07, vel, r, life, shown: c + vel * 0.07 });
                    }
                }
            }
            Trick::Juggle => {
                self.gaze = Gaze::Dir((t * 5.2).sin() * 0.5, 0.8);
                p.curl_a = (t * 10.4).sin() * 0.5;
                p.curl_k = 0.2;
                self.drops.clear();
                let n = if mini { 2 } else { 3 };
                let head = self.body.curl[CURL - 1];
                let up = self.body.up();
                let right = self.body.right();
                if t > 0.2 && t < 1.95 {
                    for i in 0..n {
                        let ph = (t * 1.25 + i as f32 / n as f32).fract();
                        let x = (ph * 2.0 - 1.0) * 19.0 * if (t * 1.25 + i as f32 / n as f32) as i32 % 2 == 0 { 1.0 } else { -1.0 };
                        let y = 4.0 * ph * (1.0 - ph) * 44.0 * amp.max(0.6);
                        let pos = head + right * x + up * (y + 4.0);
                        self.drops.push(Drop { pos, vel: V2::ZERO, r: 4.2, life: 1.0, shown: pos });
                    }
                }
                p.gape = hump(1.85, 2.15, t) * 0.4;
                p.squint = if t > 2.05 { 0.8 } else { 0.0 };
            }
            Trick::Split => return self.run_split(t, mini, p),
            Trick::Bow => {
                let k = smooth(0.0, 0.32, t) * (1.0 - smooth(0.8, 1.02, t)) * lerp(0.6, 1.0, amp);
                p.bend = c * 0.72 * k;
                p.tall -= 0.2 * k;
                p.open = 1.0 - k;
                p.curl_a += 0.7 * k;
                p.face_y = -5.0 * k;
                p.mouth = 1.0;
            }
            Trick::Stomp => {
                p.brow = 0.6;
                p.open = 0.85;
                for m in [0.12, 0.45, 0.78] {
                    if at(m) {
                        self.jump(230.0 * amp.sqrt());
                    }
                }
                if self.alt > 0.0 {
                    p.tall += 0.1;
                }
                p.curl_k = 0.65;
            }
        }
        if at(long * 0.62) && !mini {
            self.say(Sound::Boing);
        }
        t > long
    }

    fn run_split(&mut self, t: f32, mini: bool, p: &mut Pose) -> bool {
        let c = self.dir;
        let far = if mini { 26.0 } else { 44.0 };
        let floor = self.body.base;
        let (right, up) = (self.body.right(), self.body.up());
        let pull = smooth(0.0, 0.3, t);
        if t < 0.3 {
            p.wide += 0.5 * pull;
            p.tall -= 0.2 * pull;
            self.gaze = Gaze::Viewer;
            return false;
        }
        let end = if mini { 1.5 } else { 2.35 };
        let home = smooth(end - 0.42, end - 0.05, t);
        let out = smooth(0.3, 0.55, t) * (1.0 - home);
        let r = 15.5;
        if self.twin.is_none() && t < end - 0.05 {
            let pos = floor + right * (c * 24.0) + up * r;
            self.twin = Some(Twin { pos, vel: V2::ZERO, r, squash: Spring { x: 1.0, v: -8.0 }, blink: 1.0 });
            self.say(Sound::Pop);
        }
        let hop = hump(0.3, 0.55, t) * 14.0 + hump(1.0, 1.2, t) * 10.0 + hump(end - 0.42, end - 0.05, t) * 26.0;
        let dt = self.dt;
        if let Some(w) = &mut self.twin {
            w.pos = floor + right * (c * lerp(16.0, 24.0 + far, out)) + up * (r - 1.0 + hop);
            w.squash.step(1.0 + if hop > 2.0 { 0.12 } else { 0.0 }, 5.0, 0.35, dt);
            w.blink = if (1.45..1.55).contains(&t) { 0.0 } else { 1.0 };
        }
        let small = smooth(0.3, 0.45, t) * (1.0 - smooth(end - 0.12, end, t));
        p.wide -= 0.17 * small;
        p.tall -= 0.13 * small;
        p.eye = 1.1;
        self.gaze = if t < 1.6 { Gaze::Dir(c, -0.35) } else { Gaze::Viewer };
        if t > end {
            self.twin = None;
            self.body.kick(right * (-c * 190.0));
            self.say(Sound::Plop);
            return true;
        }
        false
    }

    // Drawing.

    pub fn shot(&self) -> Shot {
        let slosh = {
            let mut a = V2::ZERO;
            let p = self.body.springs.now();
            for q in &self.body.curl {
                a += *q;
            }
            let _ = p;
            (self.body.center() - self.body.local(v(0.0, 27.0))) * 0.05
        };
        let grounded = !matches!(self.on, On::Air | On::Behind(_)) && self.act != Act::Held;
        Shot {
            rim: self.body.rim,
            curl: self.body.curl,
            feet: self.feet(),
            frame: self.body.frame(),
            pose: self.body.springs.now(),
            yaw: self.yaw,
            size: self.body.size,
            base: self.anchor,
            normal: self.normal(),
            up: self.body.up(),
            shadow: if grounded { 1.0 - smooth(0.0, 90.0, self.alt + self.float) * 0.8 } else { 0.0 },
            face: if self.hatched { 1.0 } else { self.fade },
            legs: if self.hatched || self.on != On::Air && self.t > 2.2 { 1.0 } else if self.on == On::Air { 0.0 } else { smooth(1.8, 2.2, self.t) },
            time: self.time,
            stains: self.mind.stains(),
            slosh,
            drops: self.drops.clone(),
            twin: self.twin,
            noodle: self.noodle,
            rings: self.rings.clone(),
            bubble: self.bubble,
            glow: self.glow,
            ledge: self.ledge,
            shape: self.body.shape,
            sway: self.body.sway(),
            tail_root: self.body.curl_root(),
            side: self.body.curl_side,
            air: self.air,
            beat: self.beat,
            melt: self.melt,
            pot: self.table.pot,
        }
    }
}

pub fn trick_time(t: Trick) -> f32 {
    match t {
        Trick::Hop => 0.85,
        Trick::Spin => 1.15,
        Trick::Flip => 1.15,
        Trick::Puddle => 1.6,
        Trick::Tall => 1.4,
        Trick::Wave => 1.4,
        Trick::Shake => 0.95,
        Trick::Juggle => 2.3,
        Trick::Split => 2.4,
        Trick::Bow => 1.15,
        Trick::Stomp => 1.15,
    }
}
