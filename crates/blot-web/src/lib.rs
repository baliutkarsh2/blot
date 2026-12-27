//! Blot for a web page. The page calls these plain functions and reads text,
//! sound and pictures straight out of memory.
#![cfg(target_arch = "wasm32")]

use std::cell::RefCell;
use std::collections::VecDeque;

use blot_core::mix::{gives, Recipe, ROLES};
use blot_core::paint::{marks_bounds, Canvas, Painter};
use blot_core::*;

/// Files being dropped are noticed this far from the body.
const HALO: f32 = 74.0;

#[derive(Default)]
struct Page {
    blot: Option<Blot>,
    senses: Senses,
    painter: Painter,
    body: Canvas,
    marks: Canvas,
    picture: Canvas,
    ball: Canvas,
    ball_ground: Canvas,
    /// The one that shows off in the shape picker.
    model: Option<Blot>,
    plate: VecDeque<(Food, u64, V2)>,
    events: VecDeque<Event>,
    ear: Ear,
    /// Pretend music, for a page that plays none.
    beat: Option<Music>,
    text: Vec<u8>,
    samples: Vec<i16>,
}

thread_local!(static PAGE: RefCell<Page> = RefCell::default());

fn page<T>(f: impl FnOnce(&mut Page) -> T) -> T {
    PAGE.with(|p| f(&mut p.borrow_mut()))
}

fn with<T: Default>(f: impl FnOnce(&mut Blot, &Senses) -> T) -> T {
    page(|p| p.blot.as_mut().map(|b| f(b, &p.senses)).unwrap_or_default())
}

impl Page {
    fn read(&self, len: usize) -> String {
        String::from_utf8_lossy(&self.text[..len.min(self.text.len())]).into_owned()
    }
    fn write(&mut self, s: String) -> usize {
        self.text = s.into_bytes();
        self.text.len()
    }
}

fn food(i: usize) -> Food {
    FOODS[i.min(FOODS.len() - 1)]
}

// Memory shared with the page.

#[no_mangle]
pub extern "C" fn text(len: usize) -> *mut u8 {
    page(|p| {
        p.text.resize(p.text.len().max(len), 0);
        p.text.as_mut_ptr()
    })
}

/// Everything there is to choose from, one per line.
#[no_mangle]
pub extern "C" fn catalogue() -> usize {
    let mut out = String::new();
    for s in shapes::all() {
        out += &format!("shape\t{}\t{}\t{}\n", s.pack.name(), s.name, s.pitch);
    }
    for t in TRICKS {
        out += &format!("trick\t{t:?}\n");
    }
    for f in FOODS {
        let c = f.colour().map(|x| (x * 255.0) as u8);
        out += &format!("food\t{f:?}\t{}\t{}\t{}\n", c[0], c[1], c[2]);
    }
    page(|p| p.write(out))
}

// What it can sense.

#[no_mangle]
pub extern "C" fn screen(w: f32, h: f32, floor: f32) {
    let full = Rect::new(0.0, 0.0, w, h);
    page(|p| p.senses.screens = vec![Screen { full, work: Rect::new(0.0, 0.0, w, floor) }]);
}

/// The part of a long page that can be seen. Its bottom edge is the floor.
#[no_mangle]
pub extern "C" fn view(top: f32, w: f32, h: f32) {
    let r = Rect::new(0.0, top, w, top + h);
    page(|p| p.senses.screens = vec![Screen { full: r, work: r }]);
}

#[no_mangle]
pub extern "C" fn clear_windows() {
    page(|p| p.senses.windows.clear());
}

/// Front to back. The name waits in the shared text.
#[no_mangle]
pub extern "C" fn add_window(id: u32, x0: f32, y0: f32, x1: f32, y1: f32, name: usize) {
    page(|p| {
        let app = p.read(name);
        let terminal = app == "terminal";
        p.senses.windows.push(Win { id: id as u64, rect: Rect::new(x0, y0, x1, y1), app, terminal });
    });
}

#[no_mangle]
pub extern "C" fn sense(x: f32, y: f32, button: bool, typed: bool, idle: f32, unix: f64, hour: f32, focus: u32) {
    page(|p| {
        let s = &mut p.senses;
        (s.cursor, s.button, s.typed, s.idle) = (v(x, y), button, typed, idle);
        (s.unix, s.hour, s.focus) = (unix, hour, (focus > 0).then_some(focus as u64));
    });
}

// Its life.

#[no_mangle]
pub extern "C" fn hatch(seed: u32) {
    page(|p| p.blot = Some(Blot::hatch(seed as u64, &p.senses)));
}

/// Hatches again without forgetting anything.
#[no_mangle]
pub extern "C" fn hatch_again() {
    page(|p| {
        let Some(old) = p.blot.take() else { return };
        let mut b = Blot::hatch(old.mind.seed, &p.senses);
        b.wear(old.shape());
        b.calm = old.calm;
        b.mind = old.mind;
        p.blot = Some(b);
    });
}

/// Wakes from a saved mind of this length in the shared text.
#[no_mangle]
pub extern "C" fn wake(len: usize) -> bool {
    page(|p| {
        let mind = Mind::load(&p.read(len));
        let found = mind.is_some();
        if let Some(m) = mind {
            p.blot = Some(Blot::wake(m, &p.senses));
        }
        found
    })
}

#[no_mangle]
pub extern "C" fn save() -> usize {
    page(|p| {
        let Some(b) = p.blot.as_mut() else { return 0 };
        b.remember_bed(&p.senses);
        let text = b.mind.save();
        p.write(text)
    })
}

/// Lives for `left` seconds and says how often it wants to be drawn.
#[no_mangle]
pub extern "C" fn tick(mut left: f32) -> f32 {
    page(|p| {
        let Some(b) = p.blot.as_mut() else { return 1.0 };
        while left > 0.0 {
            let dt = left.min(0.034);
            p.beat = p.beat.map(|m| m.later(dt));
            p.senses.music = p.beat.or(p.senses.music.map(|m| m.later(dt)));
            b.tick(dt, &p.senses);
            left -= 0.034;
            p.senses.typed = false;
        }
        let news: Vec<Event> = b.events().into_iter().collect();
        if news.iter().any(|e| matches!(e, Event::Restore)) {
            // The one that goes back may still be waiting for its turn.
            p.plate.pop_back();
        }
        p.events.extend(news);
        if !matches!(b.act, Act::Eat { .. } | Act::Burp) {
            if let Some((f, bytes, at)) = p.plate.pop_front() {
                b.eat(f, bytes, at);
            }
        }
        b.fps()
    })
}

/// 0 for nothing, 1 to give the last file back, 2 to save, 10 and up for sounds.
#[no_mangle]
pub extern "C" fn next_event() -> u32 {
    page(|p| match p.events.pop_front() {
        None => 0,
        Some(Event::Restore) => 1,
        Some(Event::Save) => 2,
        Some(Event::Sound(s)) => 10 + s as u32,
    })
}

#[no_mangle]
pub extern "C" fn sound(which: u32, seed: u32) -> *const i16 {
    use Sound::*;
    let all = [Plop, Boing, Slurp, Crunch, Gulp, Burp, Tap, Purr, Aha, Pop];
    page(|p| {
        p.samples = blot_core::sound::samples(all[which as usize % all.len()], seed as u64);
        p.samples.as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn sound_len() -> usize {
    page(|p| p.samples.len())
}

// Hands on.

#[no_mangle]
pub extern "C" fn touches(x: f32, y: f32) -> bool {
    with(|b, _| b.catches(v(x, y)))
}

#[no_mangle]
pub extern "C" fn button_down(x: f32, y: f32) {
    with(|b, _| b.button_down(v(x, y)));
}

#[no_mangle]
pub extern "C" fn button_up() {
    with(|b, _| b.button_up());
}

/// Returns true while the file is close enough to be dropped on it.
#[no_mangle]
pub extern "C" fn food_near(x: f32, y: f32, kind: usize) -> bool {
    with(|b, _| {
        let at = v(x, y);
        let near = at.dist(b.position()) < HALO || b.touches(at);
        b.food_near(near.then_some((at, food(kind))));
        near
    })
}

#[no_mangle]
pub extern "C" fn food_gone() {
    with(|b, _| b.food_near(None));
}

#[no_mangle]
pub extern "C" fn eat(kind: usize, bytes: f64, x: f32, y: f32) {
    page(|p| p.plate.push_back((food(kind), bytes as u64, v(x, y))));
}

#[no_mangle]
pub extern "C" fn refuse() {
    with(|b, _| b.refuse());
}

#[no_mangle]
pub extern "C" fn hesitate() {
    with(|b, _| b.hesitate());
}

#[no_mangle]
pub extern "C" fn burp(kind: usize) {
    with(|b, _| b.burp(food(kind)));
}

#[no_mangle]
pub extern "C" fn can_undo() -> bool {
    with(|b, _| b.can_undo())
}

// Asking for things.

#[no_mangle]
pub extern "C" fn trick(i: usize) {
    with(|b, _| b.perform(TRICKS[i % TRICKS.len()]));
}

#[no_mangle]
pub extern "C" fn prank(i: u32) {
    let p = [Prank::Stare, Prank::Tap, Prank::Prints, Prank::Sit][i as usize % 4];
    with(|b, s| b.prank(p, s));
}

#[no_mangle]
pub extern "C" fn nap() {
    with(|b, _| b.nap());
}

#[no_mangle]
pub extern "C" fn climb() {
    with(|b, s| b.climb(s));
}

#[no_mangle]
pub extern "C" fn forgive() {
    with(|b, _| b.forgive());
}

#[no_mangle]
pub extern "C" fn drop_in(x: f32, y: f32) {
    with(|b, _| b.drop_in(v(x, y)));
}

#[no_mangle]
pub extern "C" fn peek() -> bool {
    with(|b, _| b.try_peek())
}

#[no_mangle]
pub extern "C" fn walk_to(x: f32) {
    with(|b, _| b.walk_to(x));
}

#[no_mangle]
pub extern "C" fn turn_into(i: usize) {
    with(|b, _| b.turn_into(&shapes::all()[i % shapes::all().len()]));
}

#[no_mangle]
pub extern "C" fn wear(i: usize) {
    with(|b, _| b.wear(&shapes::all()[i % shapes::all().len()]));
}

// Mixing. A recipe is text such as tiger+bunny+dragon+bee, or a link that ends
// in # and a recipe. Those that take a length read it from the shared text.

fn recipe(len: usize) -> Option<Recipe> {
    Recipe::find(&page(|p| p.read(len)))
}

/// Leaves the tidy recipe and its line of plain words in the shared text, with a
/// tab between them.
fn told(r: Recipe) -> usize {
    page(|p| p.write(format!("{r}\t{}", r.describe())))
}

/// Returns 0 when it is not a recipe.
#[no_mangle]
pub extern "C" fn mix_read(len: usize) -> usize {
    recipe(len).map_or(0, told)
}

/// A recipe of numbers from the catalogue.
#[no_mangle]
pub extern "C" fn mix_of(body: usize, head: usize, tail: usize, coat: usize) -> usize {
    told(Recipe([body, head, tail, coat].map(|i| i % shapes::all().len())))
}

/// A random one that tends to look good.
#[no_mangle]
pub extern "C" fn mix_roll(seed: u32) -> usize {
    told(Recipe::random(seed))
}

/// Whether a creature has anything to give. Roles are 0 body, 1 head, 2 tail and
/// 3 coat.
#[no_mangle]
pub extern "C" fn mix_gives(role: usize, i: usize) -> bool {
    gives(ROLES[role % 4], i % shapes::all().len())
}

/// Melts and rises as the mixed one.
#[no_mangle]
pub extern "C" fn mix_turn_into(len: usize) -> bool {
    let r = recipe(len);
    r.is_some_and(|r| with(|b, _| (b.turn_into(r.shape()), true).1))
}

#[no_mangle]
pub extern "C" fn mix_wear(len: usize) -> bool {
    let r = recipe(len);
    r.is_some_and(|r| with(|b, _| (b.wear(r.shape()), true).1))
}

/// Makes it the model for `draw_pose`.
#[no_mangle]
pub extern "C" fn mix_pose(len: usize) -> bool {
    recipe(len).map(|r| model(r.shape())).is_some()
}

#[no_mangle]
pub extern "C" fn set_calm(on: bool) {
    with(|b, _| b.calm = on);
}

#[no_mangle]
pub extern "C" fn set_mood(joy: f32, energy: f32) {
    with(|b, _| (b.mind.joy, b.mind.energy) = (joy, energy));
}

// The ball. While it is held it follows the pointer from `sense`.

#[no_mangle]
pub extern "C" fn take_out_ball() {
    with(|b, s| b.take_out_ball(s));
}

#[no_mangle]
pub extern "C" fn put_away_ball() {
    with(|b, _| b.put_away_ball());
}

#[no_mangle]
pub extern "C" fn ball_out() -> bool {
    with(|b, _| b.ball_out())
}

#[no_mangle]
pub extern "C" fn touches_ball(x: f32, y: f32) -> bool {
    with(|b, _| b.touches_ball(v(x, y)))
}

/// Returns false when the point is not on the ball.
#[no_mangle]
pub extern "C" fn grab_ball(x: f32, y: f32) -> bool {
    with(|b, _| b.grab_ball(v(x, y)))
}

/// Lets go of it, as fast as the pointer was going.
#[no_mangle]
pub extern "C" fn drop_ball() {
    with(|b, s| b.drop_ball(s));
}

/// Throws it without a pointer, in units a second. Up is negative.
#[no_mangle]
pub extern "C" fn throw_ball(x: f32, y: f32) {
    with(|b, s| b.throw_ball(v(x, y), s));
}

/// Place, speed, who has it (nobody, hand or pet) and whether it lies still.
#[no_mangle]
pub extern "C" fn ball_state() -> usize {
    page(|p| {
        let Some(k) = p.blot.as_ref().and_then(|b| b.ball()) else { return 0 };
        let at = k.shown();
        let who = format!("{:?}", k.keeper).to_lowercase();
        let line = format!("{:.1}\t{:.1}\t{:.0}\t{:.0}\t{who}\t{}", at.x, at.y, k.vel.x, k.vel.y, k.asleep);
        p.write(line)
    })
}

/// The ball alone, on canvas 3. Goes in front of the pet.
#[no_mangle]
pub extern "C" fn draw_ball(scale: f32) -> bool {
    page(|p| {
        let Some(look) = p.blot.as_ref().and_then(|b| b.ball_look()) else { return false };
        look.draw(scale, &mut p.ball);
        for_page(&mut p.ball);
        true
    })
}

/// Its shadow and splashes, on canvas 4. Goes behind the pet.
#[no_mangle]
pub extern "C" fn draw_ball_ground(scale: f32) -> bool {
    page(|p| {
        let Some(look) = p.blot.as_ref().and_then(|b| b.ball_look()) else { return false };
        let any = look.draw_ground(scale, &mut p.ball_ground);
        if any {
            for_page(&mut p.ball_ground);
        }
        any
    })
}

// Keeping someone company.

/// How loud the page's own music is right now, from 0 to 1, and the seconds
/// since the last time. Returns true once it has found a beat.
#[no_mangle]
pub extern "C" fn hear(dt: f32, level: f32) -> bool {
    page(|p| {
        p.ear.hear(dt, level);
        p.senses.music = p.ear.music();
        p.senses.music.is_some()
    })
}

/// Makes it dance right away to a beat nobody hears. 0 ends the music.
#[no_mangle]
pub extern "C" fn play_beat(a_minute: f32, power: f32) {
    page(|p| {
        let on = a_minute.is_finite() && a_minute > 0.0;
        p.beat = on.then(|| Music { beats: 0.0, period: 60.0 / a_minute.clamp(50.0, 200.0), power: power.clamp(0.0, 1.0) });
        p.senses.music = p.beat;
    });
    if a_minute > 0.0 {
        dance();
    }
}

/// Dances as soon as there is music, without waiting until it feels like it.
#[no_mangle]
pub extern "C" fn dance() {
    with(|b, _| b.dance());
}

/// Dances with one of its moves only. Anything past the last one means all.
#[no_mangle]
pub extern "C" fn dance_move(i: usize) {
    with(|b, _| b.rehearse((i < blot::dance::MOVES).then_some(i)));
}

/// Some key was pressed. Which one is none of its business.
#[no_mangle]
pub extern "C" fn tap_key() {
    page(|p| p.senses.typed = true);
}

#[no_mangle]
pub extern "C" fn focus(secs: f32) {
    with(|b, s| b.focus(secs, s));
}

#[no_mangle]
pub extern "C" fn end_focus() {
    with(|b, _| b.stop_focus());
}

/// Seconds left, or -1 when it is not keeping anyone company.
#[no_mangle]
pub extern "C" fn focus_left() -> f32 {
    page(|p| p.blot.as_ref().and_then(|b| b.focus_left(p.senses.unix)).unwrap_or(-1.0))
}

/// True once, when the time is up.
#[no_mangle]
pub extern "C" fn focus_rings() -> bool {
    with(|b, s| b.rings(s))
}

// Looking at it.

/// Where it is and how it is doing, as one line of words and numbers.
#[no_mangle]
pub extern "C" fn state() -> usize {
    page(|p| {
        let Some(b) = p.blot.as_ref() else { return 0 };
        let act = format!("{:?}", b.act);
        let act = act.split([' ', '{', '(']).next().unwrap_or("").to_string();
        let trick = if let Act::Do { trick, .. } = b.act { format!("{trick:?}") } else { String::new() };
        let (on, win) = match b.on {
            On::Air => ("air", 0),
            On::Floor => ("floor", 0),
            On::Edge(w) => ("edge", w),
            On::Behind(w) => ("behind", w),
            On::Wall(_) => ("wall", 0),
            On::Roof => ("roof", 0),
            On::Glass(w) => ("glass", w.unwrap_or(0)),
        };
        let at = b.position();
        let m = &b.mind;
        // A mixed one counts as its body here, and its recipe comes last.
        let mixed = Recipe::parse(b.shape().name);
        let shape = mixed.map_or_else(|| shapes::all().iter().position(|s| std::ptr::eq(s, b.shape())), |r| Some(r.0[0])).unwrap_or(0);
        let lessons: Vec<String> = m.lessons.iter().map(|l| format!("{l:.1}")).collect();
        let line = format!(
            "{act}\t{on}\t{win}\t{:.1}\t{:.1}\t{:.3}\t{:.3}\t{}\t{}\t{shape}\t{}\t{}\t{trick}\t{}",
            at.x,
            at.y,
            m.joy,
            m.energy,
            m.pets,
            m.meals,
            lessons.join(","),
            b.marks.len(),
            mixed.map(|r| r.to_string()).unwrap_or_default(),
        );
        p.write(line)
    })
}

fn entry(p: &blot_core::Page) -> String {
    let (day, date) = diary::date_words(p.date);
    format!("{day}\t{date}\t{}\t{}", p.shape, p.text)
}

/// A page from a diary that nobody kept, a different one for every number. The
/// day, the date, the shape and the entry, with tabs between them.
#[no_mangle]
pub extern "C" fn diary_sample(n: u32) -> usize {
    page(|p| p.write(entry(&Diary::sample(n as u64))))
}

/// What this one would write about today so far, in the same form.
#[no_mangle]
pub extern "C" fn diary_today() -> usize {
    page(|p| {
        let line = p.blot.as_ref().map(|b| entry(&b.mind.diary.today_page()));
        p.write(line.unwrap_or_default())
    })
}

/// Turns the painter's pixels into the order and form a page canvas wants.
fn for_page(c: &mut Canvas) {
    for p in &mut c.px {
        let a = *p >> 24;
        if a == 0 {
            continue;
        }
        let ch = |n: u32| (((*p >> n) & 255) * 255 / a).min(255);
        *p = a << 24 | ch(0) << 16 | ch(8) << 8 | ch(16);
    }
}

#[no_mangle]
pub extern "C" fn draw(scale: f32) {
    page(|p| {
        let Some(b) = p.blot.as_ref() else { return };
        p.painter.draw(&b.shot(), scale, &mut p.body);
        for_page(&mut p.body);
    });
}

/// Inky footprints. Returns false when there are none.
#[no_mangle]
pub extern "C" fn draw_marks(scale: f32) -> bool {
    page(|p| {
        let Some(r) = p.blot.as_ref().and_then(|b| marks_bounds(&b.marks)) else { return false };
        let (x, y) = ((r.x0 * scale).floor() as i32, (r.y0 * scale).floor() as i32);
        let (w, h) = (((r.x1 - r.x0) * scale) as usize + 2, ((r.y1 - r.y0) * scale) as usize + 2);
        p.marks.reset(x, y, w.min(4000), h.min(4000));
        p.painter.draw_marks(&p.blot.as_ref().unwrap().marks, scale, &mut p.marks);
        for_page(&mut p.marks);
        true
    })
}

fn studio() -> Senses {
    let r = Rect::new(0.0, 0.0, 800.0, 400.0);
    Senses {
        unix: 1.8e9,
        hour: 12.0,
        cursor: v(340.0, 330.0),
        screens: vec![Screen { full: r, work: r }],
        ..Default::default()
    }
}

/// A new model for one square of the picker, already standing still.
#[no_mangle]
pub extern "C" fn pose(shape: usize) {
    model(&shapes::all()[shape % shapes::all().len()]);
}

fn model(shape: &'static Shape) {
    let s = studio();
    let mut b = Blot::wake(Mind::new(7, s.unix), &s);
    b.wear(shape);
    b.mind.joy = 0.8;
    b.act = Act::Rest { dur: 60.0 };
    for _ in 0..40 {
        b.tick(0.033, &s);
    }
    page(|p| p.model = Some(b));
}

#[no_mangle]
pub extern "C" fn pose_trick(i: usize) {
    page(|p| {
        if let Some(b) = p.model.as_mut() {
            b.perform(TRICKS[i % TRICKS.len()]);
        }
    });
}

/// Draws the model in the middle of a square with this many pixels to a side.
#[no_mangle]
pub extern "C" fn draw_pose(dt: f32, scale: f32, side: usize, floor: bool) {
    page(|p| {
        let Some(b) = p.model.as_mut() else { return };
        if dt > 0.0 {
            b.tick(dt.min(0.05), &studio());
        }
        let c = v(400.0, 400.0 - 36.0) * scale;
        p.picture.reset(c.x as i32 - side as i32 / 2, c.y as i32 - side as i32 / 2, side, side);
        let mut shot = b.shot();
        if !floor {
            shot.shadow = 0.0;
        }
        p.painter.draw_into(&shot, scale, &mut p.picture);
        for_page(&mut p.picture);
    });
}

fn canvas<T>(which: u32, f: impl FnOnce(&Canvas) -> T) -> T {
    page(|p| f([&p.body, &p.marks, &p.picture, &p.ball, &p.ball_ground][which as usize % 5]))
}

#[no_mangle]
pub extern "C" fn pixels(which: u32) -> *const u32 {
    canvas(which, |c| c.px.as_ptr())
}
#[no_mangle]
pub extern "C" fn canvas_x(which: u32) -> i32 {
    canvas(which, |c| c.x)
}
#[no_mangle]
pub extern "C" fn canvas_y(which: u32) -> i32 {
    canvas(which, |c| c.y)
}
#[no_mangle]
pub extern "C" fn canvas_w(which: u32) -> usize {
    canvas(which, |c| c.w)
}
#[no_mangle]
pub extern "C" fn canvas_h(which: u32) -> usize {
    canvas(which, |c| c.h)
}
