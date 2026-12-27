//! What the window does in which he becomes somebody else. Everybody there is on
//! the first page, and new ones are made on the second. Places are in points and
//! go down from the top of the page.

use std::time::Instant;

use blot_core::mix::{Recipe, Role, ROLES};
use blot_core::{shapes, v, Rect, Shape, Trick, PACKS, V2};

use crate::sticker::{Desk, Sticker, AHEAD, EDGE};

pub const SIDE: f32 = 20.0;
pub const HEADING: f32 = 36.0;
pub const TILE_H: f32 = 128.0;
/// The part of a tile that belongs to the picture. The name is below it.
pub const ART_H: f32 = 104.0;
const TILE_W: f32 = 104.0;
const FEET: f32 = 93.0;
const ZOOM: f32 = 0.88;
const GAP: f32 = 12.0;
const ARROW: f32 = 28.0;

/// The smallest the window can get.
pub const LEAST: V2 = v(540.0, 430.0);

/// The large one is painted no larger than this while it moves, in pixels for
/// every point of the creature. Any more is slow and nobody can see it.
const COARSE: f32 = 4.0;
/// How long anybody keeps moving while nobody touches anything.
const PATIENCE: f32 = 20.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    /// Everyone.
    All,
    Mix,
    /// Everyone again, to pick one for the mixer.
    Pick(Role),
}

/// Something that can be pressed. A tile is named by its place in `shapes::all()`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    Nothing,
    Tile(usize),
    Surprise,
    Mix,
    Back,
    // The mixer.
    Model,
    Reel(usize),
    Step(usize, bool),
    Dice,
    Copy,
    Paste,
}

/// The buttons that macOS draws, which can carry one number.
pub const BUTTONS: [Spot; 6] = [Spot::Dice, Spot::Copy, Spot::Paste, Spot::Back, Spot::Mix, Spot::Surprise];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Enter,
    Tab,
    BackTab,
    Escape,
}

/// How often it has to be looked at.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pace {
    Still,
    Slow,
    Full,
}

/// What is left for the window to do, since nothing here can touch the screen.
#[derive(Default, Debug)]
pub struct Todo {
    pub wear: Option<&'static Shape>,
    pub copy: Option<String>,
    pub paste: bool,
    /// Another page is open.
    pub page: bool,
    /// Things on this page have moved.
    pub layout: bool,
    /// The search field should be emptied.
    pub clear: bool,
    pub scroll: Option<f32>,
    pub words: bool,
    pub touched: Vec<Spot>,
    pub close: bool,
}

pub struct Tile {
    pub who: usize,
    pub rect: Rect,
}

#[derive(Default)]
pub struct Grid {
    pub tiles: Vec<Tile>,
    pub headings: Vec<(&'static str, f32)>,
    pub tall: f32,
}

fn plain(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Everyone whose name has these letters in it, by pack and spread over this width.
pub fn lay_out(w: f32, find: &str) -> Grid {
    let find = plain(find);
    let cols = ((w - SIDE * 2.0) / TILE_W).floor().max(1.0);
    let step = (w - SIDE * 2.0) / cols;
    let cols = cols as usize;
    let mut g = Grid { tall: 6.0, ..Grid::default() };
    for pack in PACKS {
        let members = shapes::all().iter().enumerate().filter(|(_, s)| s.pack == pack && plain(s.name).contains(&find));
        let members: Vec<usize> = members.map(|(who, _)| who).collect();
        if members.is_empty() {
            continue;
        }
        g.headings.push((pack.name(), g.tall));
        g.tall += HEADING;
        for (i, who) in members.iter().enumerate() {
            let (x, y) = (SIDE + (i % cols) as f32 * step, g.tall + (i / cols) as f32 * TILE_H);
            g.tiles.push(Tile { who: *who, rect: Rect::new(x, y, x + step, y + TILE_H) });
        }
        g.tall += members.len().div_ceil(cols) as f32 * TILE_H + 8.0;
    }
    g.tall += 10.0;
    g
}

/// Where to scroll so that everything from `top` to `bottom` can be seen.
pub fn reveal(top: f32, bottom: f32, now: f32, view: f32, tall: f32) -> f32 {
    let to = if top < now { top } else if bottom > now + view { bottom - view } else { now };
    to.clamp(0.0, (tall - view).max(0.0))
}

pub struct Places {
    pub model: Rect,
    pub words: Rect,
    pub reels: [Rect; 4],
    /// Dice, copy and paste.
    pub buttons: [Rect; 3],
}

/// The large one on top, then what it is, the four pickers and the buttons.
pub fn places(w: f32, h: f32) -> Places {
    let inner = (w - SIDE * 2.0).min(760.0);
    let left = (w - inner) * 0.5;
    let row = |n: usize, wide: f32, of: usize, y0: f32, y1: f32| {
        let x = (w - wide * of as f32 - GAP * (of - 1) as f32) * 0.5 + n as f32 * (wide + GAP);
        Rect::new(x, y0, x + wide, y1)
    };
    let low = h - 50.0;
    let buttons = [0, 1, 2].map(|n| row(n, 150.0, 3, low, low + 32.0));
    let top = low - 16.0 - (h * 0.26).clamp(118.0, 160.0);
    let reels = [0, 1, 2, 3].map(|n| row(n, (inner - GAP * 3.0) / 4.0, 4, top, low - 16.0));
    let words = Rect::new(left, top - 48.0, left + inner, top - 10.0);
    Places { model: Rect::new(left, 10.0, left + inner, words.y0 - 8.0), words, reels, buttons }
}

/// The arrows at both ends of a picker.
pub fn arrows(r: Rect) -> [Rect; 2] {
    let (y0, y1) = (r.y0 + 22.0, r.y1 - 22.0);
    [Rect::new(r.x0, y0, r.x0 + ARROW, y1), Rect::new(r.x1 - ARROW, y0, r.x1, y1)]
}

/// Where the creature stands inside a picker.
fn art(r: Rect) -> Rect {
    Rect::new(r.x0 + ARROW, r.y0 + 27.0, r.x1 - ARROW, r.y1 - 30.0)
}

/// How large the window should be, given the room there is without the Dock.
pub fn size(work: Rect) -> V2 {
    v((work.w() - 40.0).clamp(LEAST.x, 720.0), (work.h() - 150.0).clamp(LEAST.y, 640.0))
}

/// Above him if there is room, otherwise beside him, and always fully on screen.
pub fn beside(near: V2, w: f32, h: f32, work: Rect) -> V2 {
    let mut p = v(near.x - w * 0.5, near.y - 80.0 - h);
    if p.y < work.y0 + 8.0 {
        let (left, right) = (near.x - 80.0 - w, near.x + 80.0);
        p = v(if right + w < work.x1 - 8.0 { right } else { left }, near.y - h * 0.6);
    }
    v(p.x.min(work.x1 - w - 12.0).max(work.x0 + 12.0), p.y.min(work.y1 - h - 12.0).max(work.y0 + 12.0))
}

pub fn part(role: usize) -> &'static str {
    ["Body", "Head", "Tail", "Coat"][role]
}

pub struct Sheet {
    pub page: Page,
    pub worn: &'static Shape,
    pub grid: Grid,
    pub hot: Spot,
    /// Whether the keyboard chose what is hot.
    pub keys: bool,
    pub recipe: Recipe,
    pub scroll: f32,
    pub todo: Todo,
    find: String,
    /// The width of the first page, and the whole of the mixer.
    wide: f32,
    size: V2,
    /// Everyone, then the four pickers and last the large one.
    crowd: Vec<Sticker>,
    /// Those that have not come to rest.
    restless: Vec<usize>,
    pointer: Option<V2>,
    /// Seconds since anybody did anything.
    since: f32,
    /// The large one has stopped, and its picture is as sharp as it can be.
    still: bool,
    down: Spot,
    turned: f32,
    note: Option<(&'static str, f32)>,
    /// Blot changes a moment after the last change to a mix, not at every step.
    wear_in: Option<f32>,
    opened: Instant,
    time: f32,
    frame: usize,
}

/// Where the pickers are in the crowd. The large one comes right after them.
pub fn reel(n: usize) -> usize {
    shapes::all().len() + n
}
fn place_of(s: &Shape) -> Option<usize> {
    shapes::all().iter().position(|o| o.name == s.name)
}
fn recipe_of(s: &Shape) -> Recipe {
    Recipe::parse(s.name).unwrap_or(Recipe([place_of(s).unwrap_or(0); 4]))
}

impl Sheet {
    pub fn new(worn: &'static Shape) -> Sheet {
        let recipe = recipe_of(worn);
        let parts = ROLES.map(|r| recipe.of(r)).into_iter().chain([recipe.shape()]);
        let crowd = shapes::all().iter().chain(parts).enumerate().map(|(i, s)| Sticker::new(s, i as u64 + 1)).collect();
        Sheet {
            page: if worn.name.contains('+') { Page::Mix } else { Page::All },
            worn,
            grid: Grid::default(),
            hot: Spot::Nothing,
            keys: false,
            recipe,
            scroll: 0.0,
            todo: Todo { page: true, ..Todo::default() },
            find: String::new(),
            wide: 0.0,
            size: V2::ZERO,
            crowd,
            restless: Vec::new(),
            pointer: None,
            since: 0.0,
            still: false,
            down: Spot::Nothing,
            turned: 0.0,
            note: None,
            wear_in: None,
            opened: Instant::now(),
            time: 0.0,
            frame: 0,
        }
    }

    pub fn resize(&mut self, wide: f32, size: V2) {
        if wide != self.wide {
            self.wide = wide;
            self.grid = lay_out(wide, &self.find);
            self.todo.layout = true;
        }
        if size != self.size {
            self.size = size;
            self.crowd[reel(0)..].iter_mut().for_each(Sticker::refit);
            self.todo.layout = true;
        }
    }

    pub fn places(&self) -> Places {
        places(self.size.x, self.size.y)
    }

    pub fn title(&self) -> &'static str {
        match self.page {
            Page::All => "What should Blot be?",
            Page::Mix => "Mix your own",
            Page::Pick(Role::Body) => "Whose body?",
            Page::Pick(Role::Head) => "Whose head?",
            Page::Pick(Role::Tail) => "Whose tail?",
            Page::Pick(Role::Coat) => "Whose coat?",
        }
    }

    pub fn words(&self) -> String {
        match self.note {
            Some((note, _)) => note.into(),
            None if self.recipe.0.iter().all(|i| *i == self.recipe.0[0]) => {
                format!("{}. Change a part or roll the dice.", self.recipe.describe())
            }
            None => self.recipe.describe(),
        }
    }

    /// The one that is marked on this page.
    pub fn chosen(&self) -> Option<usize> {
        match self.page {
            Page::Pick(role) => Some(self.recipe.0[role as usize]),
            _ => place_of(self.worn),
        }
    }

    pub fn rect(&self, who: usize) -> Option<Rect> {
        self.grid.tiles.iter().find(|t| t.who == who).map(|t| t.rect)
    }

    /// Everything on this page that can be pressed, for people who listen to it.
    pub fn knobs(&self) -> Vec<(Spot, Rect, String, bool)> {
        if self.page != Page::Mix {
            let name = |who: usize| shapes::all()[who].name.to_string();
            return self.grid.tiles.iter().map(|t| (Spot::Tile(t.who), t.rect, name(t.who), self.chosen() == Some(t.who))).collect();
        }
        let mut out = Vec::new();
        for (n, r) in self.places().reels.into_iter().enumerate() {
            let [less, more] = arrows(r);
            out.push((Spot::Step(n, false), less, format!("{} before", part(n)), false));
            out.push((Spot::Reel(n), art(r), format!("{} of {}", part(n), self.recipe.of(ROLES[n]).name), false));
            out.push((Spot::Step(n, true), more, format!("{} after", part(n)), false));
        }
        out
    }

    fn go(&mut self, page: Page) {
        self.page = page;
        (self.hot, self.down, self.pointer) = (Spot::Nothing, Spot::Nothing, None);
        self.todo.page = true;
        self.clear();
        if let (true, Some(who)) = (page != Page::Mix, self.chosen()) {
            self.show(who);
        }
    }

    fn clear(&mut self) {
        self.find.clear();
        self.grid = lay_out(self.wide, "");
        (self.todo.layout, self.todo.clear) = (true, true);
    }

    pub fn show(&mut self, who: usize) {
        let Some(r) = self.rect(who) else { return };
        let to = reveal(r.y0 - HEADING, r.y1 + 8.0, self.scroll, self.size.y, self.grid.tall);
        if to != self.scroll {
            self.scroll = to;
            self.todo.scroll = Some(to);
        }
    }

    /// Shows the one it wears, right after the window has got its size.
    pub fn arrive(&mut self) {
        if let Some(who) = self.chosen() {
            self.show(who);
        }
    }

    /// One page back, or out if there is none.
    fn back(&mut self) {
        match self.page {
            Page::All => self.todo.close = true,
            Page::Mix => self.go(Page::All),
            Page::Pick(_) => self.go(Page::Mix),
        }
    }

    pub fn find(&mut self, text: &str) {
        if self.page == Page::Mix || text == self.find {
            return;
        }
        self.find = text.into();
        self.grid = lay_out(self.wide, text);
        (self.scroll, self.todo.scroll, self.todo.layout) = (0.0, Some(0.0), true);
        let begins = |t: &&Tile| plain(shapes::all()[t.who].name).starts_with(&plain(text));
        let best = self.grid.tiles.iter().find(begins).or(self.grid.tiles.first()).map(|t| t.who);
        match best {
            Some(who) if !plain(text).is_empty() => self.focus(Spot::Tile(who)),
            _ => {
                self.heat(Spot::Nothing);
                self.arrive();
            }
        }
    }

    // The mouse.

    fn spot(&self, p: V2) -> Spot {
        if self.page != Page::Mix {
            return self.grid.tiles.iter().find(|t| t.rect.contains(p)).map_or(Spot::Nothing, |t| Spot::Tile(t.who));
        }
        let at = self.places();
        for (n, r) in at.reels.iter().enumerate() {
            if let Some(way) = arrows(*r).iter().position(|a| a.contains(p)) {
                return Spot::Step(n, way == 1);
            }
            if r.contains(p) {
                return Spot::Reel(n);
            }
        }
        if at.model.contains(p) { Spot::Model } else { Spot::Nothing }
    }

    pub fn point(&mut self, p: Option<V2>) {
        if p == self.pointer {
            return;
        }
        (self.pointer, self.since, self.keys) = (p, 0.0, false);
        let spot = p.map_or(Spot::Nothing, |p| self.spot(p));
        self.heat(spot);
    }

    pub fn press(&mut self, p: V2) {
        self.point(Some(p));
        self.down = self.spot(p);
    }

    pub fn release(&mut self, p: V2) {
        self.point(Some(p));
        let down = std::mem::replace(&mut self.down, Spot::Nothing);
        if down == self.spot(p) {
            self.act(down);
        }
    }

    /// Turns the picker under the pointer. Says whether there was one.
    pub fn wheel(&mut self, turn: f32) -> bool {
        let (Spot::Reel(n) | Spot::Step(n, _)) = self.hot else { return false };
        self.turned += turn;
        if self.turned.abs() >= 1.0 {
            self.turn_reel(n, self.turned < 0.0);
            self.turned = 0.0;
        }
        true
    }

    fn heat(&mut self, spot: Spot) {
        self.since = 0.0;
        if spot == self.hot {
            return;
        }
        let old = std::mem::replace(&mut self.hot, spot);
        self.todo.touched.extend([old, spot]);
        if let Some(i) = self.sticker_at(spot).filter(|i| Some(*i) != self.sticker_at(old)) {
            self.crowd[i].push(3.4);
            if matches!(spot, Spot::Tile(_)) {
                self.crowd[i].hop();
            }
            self.stir(i);
        }
    }

    fn sticker_at(&self, spot: Spot) -> Option<usize> {
        match spot {
            Spot::Tile(who) => Some(who),
            Spot::Reel(n) | Spot::Step(n, _) => Some(reel(n)),
            _ => None,
        }
    }

    fn stir(&mut self, i: usize) {
        if !self.restless.contains(&i) {
            self.restless.push(i);
        }
    }

    // What happens when something is pressed.

    pub fn act(&mut self, spot: Spot) {
        match spot {
            Spot::Tile(who) => self.choose(who),
            Spot::Surprise => {
                let n = shapes::all().len();
                let who = (self.dice() / 97) as usize % n;
                self.clear();
                let who = if Some(who) == self.chosen() { (who + 1) % n } else { who };
                self.choose(who);
                self.show(who);
            }
            Spot::Mix => {
                self.recipe = recipe_of(self.worn);
                for (n, role) in ROLES.into_iter().enumerate() {
                    self.crowd[reel(n)].wear(self.recipe.of(role));
                }
                self.crowd[reel(4)].wear(self.recipe.shape());
                (0..5).for_each(|n| self.stir(reel(n)));
                self.go(Page::Mix);
            }
            Spot::Back => self.back(),
            Spot::Model => {
                self.crowd[reel(4)].perform(if self.frame % 2 == 0 { Trick::Spin } else { Trick::Puddle });
                self.stir(reel(4));
            }
            Spot::Reel(n) => {
                self.go(Page::Pick(ROLES[n]));
                self.keys = true;
            }
            Spot::Step(n, on) => self.turn_reel(n, on),
            Spot::Dice => self.mix(Recipe::random(self.dice())),
            Spot::Copy => self.todo.copy = Some(self.recipe.to_string()),
            Spot::Paste => self.todo.paste = true,
            Spot::Nothing => {}
        }
    }

    fn dice(&self) -> u32 {
        self.opened.elapsed().as_nanos() as u32
    }

    fn choose(&mut self, who: usize) {
        if let Page::Pick(role) = self.page {
            self.go(Page::Mix);
            self.put(role as usize, who);
            self.focus(Spot::Reel(role as usize));
            return;
        }
        self.wear_in = None;
        self.wears(&shapes::all()[who]);
        self.crowd[who].push(7.0);
        self.crowd[who].perform(Trick::Spin);
        self.stir(who);
        self.todo.wear = Some(self.worn);
    }

    /// He is this one now, whoever decided it.
    pub fn wears(&mut self, shape: &'static Shape) {
        let old = self.chosen();
        self.worn = shape;
        self.todo.touched.extend([old, self.chosen()].into_iter().flatten().map(Spot::Tile));
    }

    fn put(&mut self, role: usize, who: usize) {
        let mut r = self.recipe;
        r.0[role] = who;
        self.mix(r);
    }

    fn turn_reel(&mut self, n: usize, on: bool) {
        let all = shapes::all().len();
        self.put(n, (self.recipe.0[n] + if on { 1 } else { all - 1 }) % all);
    }

    pub fn mix(&mut self, recipe: Recipe) {
        let old = std::mem::replace(&mut self.recipe, recipe);
        for (n, role) in ROLES.into_iter().enumerate() {
            if old.0[n] != recipe.0[n] {
                self.crowd[reel(n)].wear(recipe.of(role));
                self.stir(reel(n));
                self.todo.touched.push(Spot::Reel(n));
            }
        }
        self.crowd[reel(4)].wear(recipe.shape());
        self.crowd[reel(4)].hop();
        self.stir(reel(4));
        self.worn = recipe.shape();
        (self.wear_in, self.note, self.todo.words, self.since) = (Some(0.35), None, true, 0.0);
    }

    pub fn copied(&mut self, done: bool) {
        self.say(if done { "Copied. Send it to a friend." } else { "The clipboard is busy. Try again." });
    }

    /// What was on the clipboard. Only the start of long texts matters.
    pub fn pasted(&mut self, text: Option<&str>) {
        let start = text.map(|t| t.chars().take(1000).collect::<String>());
        match start.as_deref().and_then(Recipe::find) {
            Some(r) => self.mix(r),
            None => self.say("There is no recipe on the clipboard. One looks like tiger+bunny+dragon+bee."),
        }
    }

    fn say(&mut self, note: &'static str) {
        (self.note, self.todo.words) = (Some((note, 3.5)), true);
    }

    pub fn wear_now(&mut self) {
        if self.wear_in.take().is_some() {
            self.todo.wear = Some(self.worn);
        }
    }

    // The keyboard.

    fn focus(&mut self, spot: Spot) {
        self.keys = true;
        self.heat(spot);
        self.todo.touched.push(spot);
        if let Spot::Tile(who) = spot {
            self.show(who);
        }
    }

    pub fn key(&mut self, key: Key) {
        match (key, self.page) {
            (Key::Escape, _) if !self.find.is_empty() => {
                self.clear();
                self.heat(Spot::Nothing);
                self.arrive();
            }
            (Key::Escape, _) => self.back(),
            (_, Page::Mix) => self.mixer_key(key),
            _ => self.grid_key(key),
        }
    }

    fn mixer_key(&mut self, key: Key) {
        const STOPS: [Spot; 7] = [Spot::Reel(0), Spot::Reel(1), Spot::Reel(2), Spot::Reel(3), Spot::Dice, Spot::Copy, Spot::Paste];
        let hot = if let Spot::Step(n, _) = self.hot { Spot::Reel(n) } else { self.hot };
        let now = STOPS.iter().position(|s| *s == hot);
        let step = |by: usize| STOPS[now.map_or(0, |i| (i + by) % STOPS.len())];
        match (key, hot) {
            (Key::Left | Key::Right, Spot::Reel(n)) => {
                self.turn_reel(n, key == Key::Right);
                self.focus(hot);
            }
            (Key::Enter, _) if now.is_some() => {
                self.keys = true;
                self.act(hot);
            }
            (Key::Left | Key::Up | Key::BackTab, _) => self.focus(step(STOPS.len() - 1)),
            (Key::Right | Key::Down | Key::Tab, _) => self.focus(step(1)),
            _ => {}
        }
    }

    fn grid_key(&mut self, key: Key) {
        let tiles = &self.grid.tiles;
        let find = |who: Option<usize>| tiles.iter().position(|t| Some(t.who) == who);
        let hot = if let Spot::Tile(who) = self.hot { Some(who) } else { None };
        let Some(i) = find(hot).or(find(self.chosen())).or((!tiles.is_empty()).then_some(0)) else { return };
        let row = |i, way| self.row(i, way);
        let next = match key {
            Key::Right => (i + 1).min(tiles.len() - 1),
            Key::Left => i.saturating_sub(1),
            Key::Down => row(i, 1.0),
            Key::Up => row(i, -1.0),
            Key::Home => 0,
            Key::End => tiles.len() - 1,
            Key::PageDown => row(row(row(i, 1.0), 1.0), 1.0),
            Key::PageUp => row(row(row(i, -1.0), -1.0), -1.0),
            Key::Enter => return self.choose(tiles[i].who),
            _ => return,
        };
        self.focus(Spot::Tile(tiles[next].who));
    }

    /// The closest one in the next row up or down.
    fn row(&self, i: usize, way: f32) -> usize {
        let (tiles, from) = (&self.grid.tiles, self.grid.tiles[i].rect);
        let far = |r: Rect| (r.y0 - from.y0).abs() * 10.0 + (r.x0 - from.x0).abs();
        let there = (0..tiles.len()).filter(|j| (tiles[*j].rect.y0 - from.y0) * way > 1.0);
        there.min_by(|a, b| far(tiles[*a].rect).total_cmp(&far(tiles[*b].rect))).unwrap_or(i)
    }

    // Pictures.

    /// Where the feet are on the page.
    pub fn feet(&self, i: usize) -> V2 {
        let n = i.wrapping_sub(reel(0));
        if i < reel(0) {
            return self.rect(i).map_or(V2::ZERO, |r| v(r.center().x, r.y0 + FEET));
        }
        let (at, (tall, low)) = (self.places(), self.crowd[i].stands());
        let room = if n == 4 { at.model } else { art(at.reels[n]) };
        // The large one stands in the middle and the small ones side by side.
        v(room.center().x, if n == 4 { room.center().y + tall * 0.5 + 4.0 } else { room.y1 } - low)
    }

    /// Paints one of the crowd at `k` pixels to a point, or less if it has to be
    /// quick, and says how many. Its place on the desk is counted from its feet.
    pub fn paint(&mut self, i: usize, k: f32, dark: bool, desk: &mut Desk) -> f32 {
        let half = |r: Rect| r.w() * 0.5 - EDGE - 1.5;
        if i < reel(0) {
            let half = half(self.grid.tiles.first().map_or(Rect::new(0.0, 0.0, TILE_W, 0.0), |t| t.rect));
            self.crowd[i].paint_small(desk, ZOOM, k, half, dark);
            return k;
        }
        let (n, at) = (i - reel(0), self.places());
        let s = &mut self.crowd[i];
        if n == 4 {
            s.fit(desk, at.model.w() - 20.0, at.model.h() - 40.0, 3.0);
            let k = if self.still { k } else { k.min(COARSE / s.zoom()) };
            s.paint(desk, s.zoom(), k, at.model.w() * 0.5, 2.0, dark);
            k
        } else {
            let room = art(at.reels[n]);
            s.fit(desk, room.w(), room.h(), 1.0);
            s.paint_small(desk, s.zoom(), k, room.w() * 0.5 + 6.0, dark);
            k
        }
    }

    /// Every picture has to be made again.
    pub fn forget(&mut self) {
        self.crowd.iter_mut().for_each(|s| s.made = false);
    }

    /// The next one without a picture. Whoever can be seen comes first.
    pub fn unmade(&self) -> Option<usize> {
        if self.page == Page::Mix {
            return (reel(0)..=reel(4)).find(|i| !self.crowd[*i].made);
        }
        let seen = |t: &&Tile| t.rect.y1 > self.scroll && t.rect.y0 < self.scroll + self.size.y;
        let none = |t: &&Tile| !self.crowd[t.who].made;
        self.grid.tiles.iter().filter(seen).find(none).or_else(|| self.grid.tiles.iter().find(none)).map(|t| t.who)
    }

    /// Lets time pass and says whose picture has changed.
    pub fn tick(&mut self, dt: f32) -> Vec<usize> {
        self.frame += 1;
        self.time += dt;
        self.since += dt;
        if let Some(left) = &mut self.wear_in {
            *left -= dt;
            if *left <= 0.0 {
                self.wear_now();
            }
        }
        if let Some((_, left)) = &mut self.note {
            *left -= dt;
            if *left <= 0.0 {
                (self.note, self.todo.words) = (None, true);
            }
        }
        let (mix, model, full) = (self.page == Page::Mix, reel(4), self.pace() == Pace::Full);
        let on_page = |i: &usize| (*i >= reel(0)) == mix;
        // Whoever is not on this page stops where it is.
        self.restless.retain(on_page);
        let mut living = self.restless.clone();
        let mut changed = Vec::new();
        let still = self.since > PATIENCE && self.crowd[model].can_freeze();
        if mix && still && !self.still {
            changed.push(model);
        } else if mix && !still && !living.contains(&model) {
            living.push(model);
        }
        self.still = mix && still;
        for i in living {
            let hot = self.sticker_at(self.hot) == Some(i);
            let goal = match (hot, mix) {
                (true, false) if self.down != Spot::Nothing => 0.97,
                (true, false) => 1.13,
                (true, true) => 1.08,
                _ => 1.0,
            };
            let near = self.pointer.filter(|_| !self.keys && (hot || i == model));
            let cursor = near.map_or(AHEAD, |p| (p - self.feet(i)) * (1.0 / if i < reel(0) { ZOOM } else { self.crowd[i].zoom() }));
            let (mut left, mut lively) = (dt, false);
            while left > 0.0 {
                lively |= self.crowd[i].live(left.min(0.034), goal, cursor, 1.0e9 + self.time as f64);
                left -= 0.034;
            }
            let done = (!hot || self.since > PATIENCE) && self.crowd[i].can_freeze();
            if done {
                self.restless.retain(|j| *j != i);
            }
            // The large one costs the most, so it moves at half the speed of the rest.
            let every = if full && (i == model || !lively) { 2 } else { 1 };
            if done || (self.frame + i) % every == 0 {
                changed.push(i);
            }
        }
        changed
    }

    pub fn pace(&self) -> Pace {
        match self.page {
            Page::Mix if !self.restless.is_empty() || self.since < 1.2 => Pace::Full,
            Page::Mix if !self.still => Pace::Slow,
            _ if !self.restless.is_empty() => Pace::Full,
            _ if self.waiting() => Pace::Slow,
            _ => Pace::Still,
        }
    }

    /// Something has to happen in a moment, even if nobody is looking.
    pub fn waiting(&self) -> bool {
        self.wear_in.is_some() || self.note.is_some()
    }

    /// The part of the page where this one is drawn. The large one may have been larger
    /// a moment ago, so it gets everything above the words.
    pub fn room(&self, i: usize) -> Option<Rect> {
        match i.wrapping_sub(reel(0)) {
            _ if i < reel(0) => self.rect(i),
            4 => Some(Rect::new(0.0, 0.0, self.size.x, self.places().words.y0)),
            n => Some(self.places().reels[n]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHONE: V2 = v(720.0, 640.0);

    fn open(name: &str, size: V2) -> Sheet {
        let mut s = Sheet::new(shapes::named(name).unwrap());
        s.resize(size.x, size);
        s.arrive();
        s.todo = Todo::default();
        s
    }

    fn who(name: &str) -> usize {
        shapes::all().iter().position(|s| s.name == name).unwrap()
    }

    fn click(s: &mut Sheet, r: Rect) {
        s.press(r.center());
        s.release(r.center());
    }

    fn wait(s: &mut Sheet, secs: f32) {
        for _ in 0..(secs * 60.0) as usize {
            s.tick(1.0 / 60.0);
        }
    }

    #[test]
    fn everyone_has_a_place_of_their_own() {
        for w in [LEAST.x, 700.0, 1100.0, 1900.0] {
            let g = lay_out(w, "");
            assert_eq!((g.tiles.len(), g.headings.len()), (shapes::all().len(), PACKS.len()));
            for (i, a) in g.tiles.iter().enumerate() {
                assert!(a.rect.x0 >= SIDE - 0.1 && a.rect.x1 <= w - SIDE + 0.1 && a.rect.y1 <= g.tall && a.rect.w() >= TILE_W);
                for b in &g.tiles[..i] {
                    assert!(a.who != b.who && (a.rect.x0 >= b.rect.x1 - 0.1 || a.rect.x1 <= b.rect.x0 + 0.1 || a.rect.y0 >= b.rect.y1));
                }
            }
        }
    }

    #[test]
    fn typing_finds_people() {
        let mut s = open("Blot", PHONE);
        s.find("MID");
        assert_eq!(s.grid.tiles.len(), 1);
        assert_eq!((s.grid.headings.len(), s.hot, s.keys), (1, Spot::Tile(who("Midnight cat")), true));
        s.key(Key::Enter);
        assert_eq!(s.todo.wear.map(|s| s.name), Some("Midnight cat"));
        // Whoever starts with it goes before those who only have it in the middle.
        s.find("ow");
        assert!(s.grid.tiles.len() > 1 && s.hot == Spot::Tile(who("Owl")));
        s.find("zzzz");
        assert!(s.grid.tiles.is_empty());
        s.key(Key::Enter);
        s.key(Key::Down);
        s.key(Key::Escape);
        assert!(s.todo.clear && !s.todo.close && s.grid.tiles.len() == shapes::all().len());
        s.key(Key::Escape);
        assert!(s.todo.close);
    }

    #[test]
    fn it_scrolls_no_further_than_it_has_to() {
        assert_eq!(reveal(100.0, 200.0, 50.0, 300.0, 2000.0), 50.0);
        assert_eq!(reveal(100.0, 200.0, 150.0, 300.0, 2000.0), 100.0);
        assert_eq!(reveal(500.0, 600.0, 0.0, 300.0, 2000.0), 300.0);
        assert_eq!(reveal(1950.0, 2050.0, 0.0, 300.0, 2000.0), 1700.0);
        assert_eq!(reveal(-20.0, 90.0, 40.0, 300.0, 200.0), 0.0);
        for name in ["Blot", "Tussock", "Fox"] {
            let s = open(name, PHONE);
            let r = s.rect(who(name)).unwrap();
            assert!(r.y0 >= s.scroll && r.y1 <= s.scroll + PHONE.y, "{name}");
        }
    }

    #[test]
    fn only_the_one_under_the_pointer_moves() {
        let mut s = open("Blot", PHONE);
        assert!(s.tick(0.02).is_empty() && s.pace() == Pace::Still);
        let (fox, blot) = (who("Fox"), who("Blot"));
        s.point(Some(s.rect(fox).unwrap().center()));
        assert!(s.hot == Spot::Tile(fox) && s.pace() == Pace::Full);
        for _ in 0..200 {
            assert!(s.tick(1.0 / 60.0).iter().all(|i| *i == fox));
        }
        s.point(Some(s.rect(blot).unwrap().center()));
        s.point(None);
        wait(&mut s, 6.0);
        assert!(s.hot == Spot::Nothing && s.pace() == Pace::Still && s.tick(0.02).is_empty());
        // A pointer that was left there does not keep him busy forever.
        s.point(Some(s.rect(blot).unwrap().center()));
        wait(&mut s, 30.0);
        assert!(s.hot == Spot::Tile(blot) && s.pace() == Pace::Still);
    }

    #[test]
    fn a_click_turns_him_into_it() {
        let mut s = open("Blot", PHONE);
        let (a, b) = (s.rect(0).unwrap(), s.rect(1).unwrap());
        s.press(a.center());
        s.release(b.center());
        assert!(s.todo.wear.is_none());
        click(&mut s, b);
        assert_eq!(s.todo.wear.map(|s| s.name), Some(shapes::all()[1].name));
        assert_eq!(s.chosen(), Some(1));
        for _ in 0..40 {
            let old = s.worn;
            s.act(Spot::Surprise);
            assert!(s.worn != old && s.todo.wear == Some(s.worn));
        }
    }

    #[test]
    fn arrows_go_where_they_point() {
        let mut s = open("Blot", PHONE);
        s.key(Key::Home);
        assert_eq!(s.hot, Spot::Tile(s.grid.tiles[0].who));
        for _ in 0..200 {
            let Spot::Tile(from) = s.hot else { panic!() };
            s.key(Key::Down);
            let Spot::Tile(to) = s.hot else { panic!() };
            let (a, b) = (s.rect(from).unwrap(), s.rect(to).unwrap());
            assert!(from == to || b.y0 > a.y0);
            assert!(b.y0 >= s.scroll && b.y1 <= s.scroll + PHONE.y);
        }
        s.key(Key::End);
        assert_eq!(s.hot, Spot::Tile(s.grid.tiles.last().unwrap().who));
        s.key(Key::PageUp);
        s.key(Key::Left);
        s.key(Key::Right);
        assert!(matches!(s.hot, Spot::Tile(_)));
    }

    #[test]
    fn mixing_works_with_mouse_and_keys() {
        let mut s = open("Fox", PHONE);
        s.act(Spot::Mix);
        assert!(s.page == Page::Mix && s.recipe.to_string() == "fox+fox+fox+fox");
        assert!(s.words().ends_with("Change a part or roll the dice."));
        s.act(Spot::Dice);
        let rolled = s.recipe;
        assert!(s.worn == rolled.shape() && s.todo.wear.is_none());
        wait(&mut s, 0.5);
        assert_eq!(s.todo.wear.take(), Some(rolled.shape()));

        // Someone else's head, picked from the sheet.
        let head = s.places().reels[1];
        click(&mut s, head);
        assert!(s.page == Page::Pick(Role::Head) && s.chosen() == Some(rolled.0[1]));
        s.find("goat");
        s.key(Key::Enter);
        assert!(s.page == Page::Mix && s.recipe.0[1] == who("Goat") && s.hot == Spot::Reel(1));
        s.key(Key::Left);
        assert_eq!(s.recipe.0[1], who("Goat") - 1);
        s.key(Key::Right);
        s.key(Key::Tab);
        assert_eq!(s.hot, Spot::Reel(2));
        assert_eq!((s.recipe.0[0], s.recipe.0[2], s.recipe.0[3]), (rolled.0[0], rolled.0[2], rolled.0[3]));
        let more = arrows(s.places().reels[3])[1];
        click(&mut s, more);
        assert_ne!(s.recipe.0[3], rolled.0[3]);
        // It moves for a while and then stops for a last and sharper picture.
        s.point(None);
        wait(&mut s, 5.0);
        assert!(s.pace() == Pace::Slow && s.paint(reel(4), 2.0, false, &mut Desk::default()) < 2.0);
        for _ in 0..1200 {
            s.tick(1.0 / 12.0);
        }
        assert!(s.pace() == Pace::Still && s.tick(0.1).is_empty() && s.paint(reel(4), 2.0, false, &mut Desk::default()) == 2.0);
        s.point(Some(s.places().model.center()));
        assert!(s.pace() == Pace::Full && s.tick(0.1).contains(&reel(4)));
        s.key(Key::Escape);
        assert!(s.page == Page::All && !s.todo.close);

        // It opens again with the mixed one still in its pickers.
        let s = open("bear+unicorn+bee+toucan", PHONE);
        assert!(s.page == Page::Mix && s.recipe.to_string() == "bear+unicorn+bee+toucan" && s.chosen().is_none());
    }

    #[test]
    fn a_recipe_travels_over_the_clipboard() {
        let mut s = open("bear+unicorn+bee+toucan", PHONE);
        s.act(Spot::Copy);
        let text = s.todo.copy.take().unwrap();
        s.copied(true);
        assert_eq!(s.words(), "Copied. Send it to a friend.");
        wait(&mut s, 4.0);
        assert!(s.words().starts_with("Bear with"));
        let mut other = open("Fox", PHONE);
        other.act(Spot::Mix);
        other.pasted(Some(&text));
        assert_eq!(other.recipe, s.recipe);
        other.pasted(Some("https://example.com/#Midnight Cat+cow+fox+BEE"));
        assert_eq!(other.recipe.to_string(), "midnight-cat+cow+fox+bee");
        for text in [None, Some(""), Some("hello"), Some(&*"tiger+".repeat(90_000))] {
            other.pasted(text);
            assert_eq!(other.recipe.to_string(), "midnight-cat+cow+fox+bee");
            assert!(other.words().starts_with("There is no recipe"));
        }
    }

    #[test]
    fn the_mixer_fits_in_every_window() {
        for (w, h) in [(LEAST.x, LEAST.y), (LEAST.x, 900.0), (720.0, 640.0), (1900.0, 1000.0)] {
            let p = places(w, h);
            assert!(p.model.h() > 80.0 && p.model.y0 >= 0.0, "{w} {h} {:?}", p.model);
            let mut all = vec![p.model, p.words];
            all.extend(p.reels);
            all.extend(p.buttons);
            for (i, a) in all.iter().enumerate() {
                assert!(a.x0 >= 0.0 && a.x1 <= w && a.y1 <= h && a.w() > 40.0 && a.h() > 30.0, "{w} {h} {a:?}");
                for b in &all[..i] {
                    assert!(a.x1 <= b.x0 || b.x1 <= a.x0 || a.y1 <= b.y0 || b.y1 <= a.y0, "{w} {h} {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn it_opens_on_the_screen_and_not_on_top_of_him() {
        for (w, h) in [(1512.0, 875.0), (1024.0, 681.0), (3840.0, 2080.0), (1280.0, 677.0)] {
            let work = Rect::new(-w, 38.0, 0.0, 38.0 + h);
            let size = size(work);
            for (x, y) in [(0.02, 1.0), (0.5, 1.0), (0.98, 1.0), (0.5, 0.4), (0.1, 0.1), (0.95, 0.2)] {
                let p = beside(v(-w + w * x, 38.0 + h * y - 25.0), size.x, size.y + 52.0, work);
                assert!(p.x >= work.x0 && p.x + size.x <= work.x1 && p.y >= work.y0 && p.y + size.y + 52.0 <= work.y1, "{w} {h} {p:?}");
            }
        }
    }

    #[test]
    fn all_pictures_get_made_and_stay_on_their_tile() {
        let mut desk = Desk::default();
        for name in ["Tussock", "bear+unicorn+bee+toucan"] {
            let mut s = open(name, PHONE);
            let start = Instant::now();
            let mut n = 0;
            while let Some(i) = s.unmade() {
                if n == 0 && s.page == Page::All {
                    let y = s.feet(i).y - s.scroll;
                    assert!(y > 0.0 && y < PHONE.y + TILE_H);
                }
                s.paint(i, 1.0, false, &mut desk);
                let (o, f) = (&desk.out, s.feet(i));
                let ink = |y: usize| o.px[y * o.w..(y + 1) * o.w].iter().any(|p| *p == 0xffffffff);
                let top = f.y + (o.y + (0..o.h).find(|y| ink(*y)).unwrap() as i32) as f32;
                if let Some(r) = s.rect(i).filter(|_| i < reel(0)) {
                    assert!(top >= r.y0 - 1.0, "{} is {} too tall", shapes::all()[i].name, r.y0 - top);
                    assert!(f.x + o.x as f32 + 9.0 >= r.x0 && f.x + (o.x + o.w as i32) as f32 - 9.0 <= r.x1 + 1.0, "{}", shapes::all()[i].name);
                }
                n += 1;
            }
            println!("{n} pictures in {:?}", start.elapsed());
            assert_eq!(n, if s.page == Page::Mix { 5 } else { shapes::all().len() });
        }
    }

    #[test]
    fn nothing_of_the_large_one_stays_behind() {
        let mut desk = Desk::default();
        let mut s = open("Fox", PHONE);
        s.act(Spot::Mix);
        let k = s.paint(reel(4), 1.0, false, &mut desk);
        let feet = s.feet(reel(4)).y + (desk.out.y + desk.out.h as i32) as f32 / k;
        s.resize(LEAST.x, LEAST);
        let (over, at) = (s.room(reel(4)).unwrap(), s.places());
        assert!(feet > at.model.y1, "the test shows nothing");
        assert!(over.y1 >= feet.min(at.words.y0) && over.y0 <= 0.0 && over.x0 <= 0.0 && over.x1 >= LEAST.x);
    }
}
