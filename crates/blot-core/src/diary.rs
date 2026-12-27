//! Blot keeps a diary. It counts what happens during a day and writes a few lines
//! about it when the day is over. It never knows the name of a file or a window.

use crate::lines::{self as say, Lines};
use crate::math::Rng;
use crate::mind::{Food, Trick, F, FOODS, TRICKS};
use std::collections::HashMap;
use std::fmt::Write;

const DAY: f64 = 86_400.0;
/// A day ends when nearly everybody is asleep, so a late night belongs to the
/// day before.
const DAWN: f64 = 4.0 * 3600.0;
/// Clocks that say it is earlier than 2020 have not been set yet.
const SANE: f64 = 1.5778e9;
const KEEP_PAGES: usize = 400;
/// No line comes back for this many days, unless there is nothing else left.
const FRESH: i32 = 35;
/// And this is how long it stays away when there is a choice.
const RESTED: i32 = 70;
const LONGEST: usize = 330;
/// A party that was missed can still be had for this long.
const PATIENCE: i32 = 14;
const NAME_ROOM: usize = 20;

/// Something worth remembering until tonight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Note {
    Meal(Food),
    /// That meal could not be taken after all, so it never happened.
    Spat(Food),
    GaveBack,
    Refused,
    Stroke,
    /// What it stood on went away.
    Fell,
    /// A window was moved so fast that it came off.
    Flung,
    Thrown,
    Splat,
    Nap { terminal: bool, window: bool },
    Learned(Trick),
    Prank,
    Caught,
    Wall,
    Roof,
    Hid,
    Danced,
    Played,
    Focused,
}

/// What a day is made of. New ones go at the end, or old saves are misread.
#[derive(Clone, Copy)]
#[repr(usize)]
enum N {
    Stroke,
    Refused,
    GaveBack,
    Fell,
    Flung,
    Thrown,
    Splat,
    NapTerminal,
    NapWindow,
    NapFloor,
    Caught,
    Prank,
    Wall,
    Roof,
    Hid,
    Danced,
    Played,
    Focused,
    Turned,
    /// Which tricks were learned, one bit each.
    Learned,
    /// Which things happened for the first time, one bit each.
    Firsts,
    Named,
    /// The party it had, counted from one.
    Party,
    /// Seconds spent together.
    Together,
    /// Minutes past midnight, when it got late.
    Late,
    /// Minutes past midnight, when it began.
    Began,
    /// Days that were missed before this one.
    Missed,
    /// It ended up as ink again.
    Home,
}
const NS: usize = N::Home as usize + 1;

/// Things that can only happen once, in the order they are told.
const FIRSTS: [&str; 14] = [
    say::FIRST_TRICK,
    say::FIRST_SHAPE,
    say::FIRST_MEAL,
    say::FIRST_STROKE,
    say::FIRST_THROW,
    say::FIRST_FALL,
    say::FIRST_BALL,
    say::FIRST_DANCE,
    say::FIRST_FOCUS,
    say::FIRST_CAUGHT,
    say::FIRST_RETURN,
    say::FIRST_ROOF,
    say::FIRST_TERMINAL,
    say::FIRST_LATE,
];
const ALL_FIRSTS: u32 = (1 << FIRSTS.len()) - 1;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Day {
    /// Days since 1970, where the person lives.
    pub date: i32,
    n: [u32; NS],
    ate: [u32; F],
    shape: String,
}

/// How it looked back on the day, for the drawing on the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scene {
    #[default]
    Calm,
    Party,
    Proud,
    Full,
    Cross,
    Loved,
    Asleep,
    Sly,
    Lively,
}
const SCENES: [(Scene, &str); 9] = [
    (Scene::Calm, "calm"),
    (Scene::Party, "party"),
    (Scene::Proud, "proud"),
    (Scene::Full, "full"),
    (Scene::Cross, "cross"),
    (Scene::Loved, "loved"),
    (Scene::Asleep, "asleep"),
    (Scene::Sly, "sly"),
    (Scene::Lively, "lively"),
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub date: i32,
    pub shape: String,
    pub scene: Scene,
    pub joy: f32,
    pub meals: u32,
    pub strokes: u32,
    pub falls: u32,
    pub naps: u32,
    pub text: String,
    topics: u32,
    lines: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Party {
    Week,
    Month,
    Hundred,
    Birthday,
    /// The first of January, from midnight on.
    NewYear,
    /// A day with a joke or a heart in it.
    Small,
}

#[derive(Clone, Debug, Default)]
pub struct Diary {
    /// What the person calls it. Empty until they choose something.
    pub name: String,
    pub pages: Vec<Page>,
    pub today: Day,
    /// Something in here other than today has to be written to disk.
    pub changed: bool,
    firsts: u32,
    /// The day it hatched.
    born: i32,
    /// The day of the last birthday or the like that it had a party for, and the
    /// last ordinary date that it cheered about.
    kept: i32,
    cheered: i32,
    seed: u64,
    joy: f32,
    /// The date by the calendar, which changes at midnight.
    calendar: i32,
    /// The dates it has already found nothing to celebrate on.
    looked: (i32, i32),
    /// How long the clock has been saying that it is an earlier day.
    doubt: f32,
    spare: f32,
}

/// What the diary has to know about its writer each moment.
pub struct Moment {
    pub dt: f32,
    pub present: bool,
    pub hour: f32,
    pub unix: f64,
    pub seed: u64,
    pub born: f64,
    pub joy: f32,
}

/// Seconds since 1970 on the clock on the wall. The time zone follows from the
/// hour, to the nearest quarter.
fn on_the_wall(unix: f64, hour: f32) -> f64 {
    let quarter = 900.0;
    let mut zone = ((hour as f64 * 3600.0 - unix.rem_euclid(DAY)) / quarter).round() * quarter;
    if zone > 13.5 * 3600.0 {
        zone -= DAY;
    }
    if zone <= -10.5 * 3600.0 {
        zone += DAY;
    }
    unix + zone
}

fn day_of(wall: f64) -> i32 {
    ((wall - DAWN) / DAY).floor() as i32
}

/// Year, month and day.
pub fn civil(date: i32) -> (i32, u32, u32) {
    let z = date as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((yoe + era * 400 + (month <= 2) as i64) as i32, month, day)
}

pub fn date_of(year: i32, month: u32, day: u32) -> i32 {
    let y = (year - (month <= 2) as i32) as i64;
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (month as i64 + if month > 2 { -3 } else { 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146_097 + doe - 719_468) as i32
}

/// 0 is Monday.
fn weekday(date: i32) -> usize {
    (date + 3).rem_euclid(7) as usize
}

const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];

/// Such as "Saturday" and "26 December 2026".
pub fn date_words(date: i32) -> (&'static str, String) {
    let (y, m, d) = civil(date);
    (WEEKDAYS[weekday(date)], format!("{d} {} {y}", MONTHS[m as usize - 1]))
}

/// The day of the year on which something from `born` comes round again.
fn anniversary(born: i32, year: i32) -> i32 {
    let (_, m, d) = civil(born);
    let leap = date_of(year, 3, 1) - date_of(year, 2, 28) == 2;
    date_of(year, m, if (m, d) == (2, 29) && !leap { 28 } else { d })
}

fn years_old(born: i32, date: i32) -> i32 {
    let year = civil(date).0;
    year - civil(born).0 - (anniversary(born, year) > date) as i32
}

/// The last milestone up to this day, and when it was.
fn milestone(born: i32, date: i32) -> Option<(Party, i32)> {
    let mut last = None;
    for (party, day) in [(Party::Week, born + 7), (Party::Month, born + 30), (Party::Hundred, born + 100)] {
        if day <= date {
            last = Some((party, day));
        }
    }
    let n = years_old(born, date);
    if n > 0 {
        last = Some((Party::Birthday, anniversary(born, civil(born).0 + n)));
    }
    last.filter(|(_, day)| date - day < PATIENCE)
}

fn occasion(date: i32) -> Option<Lines> {
    Some(match civil(date) {
        (_, 1, 1) => say::NEW_YEAR,
        (_, 2, 14) => say::HEARTS,
        (_, 2, 29) => say::LEAP_DAY,
        (_, 3, 14) => say::PI_DAY,
        (_, 4, 1) => say::FOOLS,
        (_, 10, 31) => say::COSTUMES,
        (_, 12, 31) => say::LAST_DAY,
        _ => return None,
    })
}

fn count(n: u32) -> String {
    const WORDS: [&str; 21] = [
        "no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen",
        "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen", "twenty",
    ];
    WORDS.get(n as usize).map_or(n.to_string(), |w| w.to_string())
}

fn times(n: u32) -> String {
    match n {
        1 => "once".into(),
        2 => "twice".into(),
        n => format!("{} times", count(n)),
    }
}

/// Such as "a tiger", "an owl" or "a Siamese cat".
fn as_shape(name: &str) -> String {
    let small = if name.starts_with("Siamese") { name.to_string() } else { name.to_lowercase() };
    let vowel = small.starts_with(['a', 'e', 'i', 'o', 'u']) && !small.starts_with("uni");
    format!("{} {small}", if vowel { "an" } else { "a" })
}

fn trick_words(t: Trick) -> &'static str {
    match t {
        Trick::Hop => "hopping",
        Trick::Spin => "spinning",
        Trick::Flip => "doing a flip",
        Trick::Puddle => "being a puddle",
        Trick::Tall => "being tall",
        Trick::Wave => "waving",
        Trick::Shake => "shaking myself",
        Trick::Juggle => "juggling",
        Trick::Split => "being two of me",
        Trick::Bow => "bowing",
        Trick::Stomp => "stomping",
    }
}

fn dish(food: Food, n: u32) -> String {
    let (one, many) = match food {
        Food::Picture => ("a picture", "pictures"),
        Food::Video => ("a video", "videos"),
        Food::Music => ("a song", "songs"),
        Food::Pdf => ("a PDF", "PDFs"),
        Food::Text => ("a document", "documents"),
        Food::Sheet => ("a spreadsheet", "spreadsheets"),
        Food::Slides => ("a presentation", "presentations"),
        Food::Archive => ("an archive", "archives"),
        Food::Code => ("a bit of code", "bits of code"),
        Food::Program => ("a program", "programs"),
        Food::Folder => ("a folder", "folders"),
        Food::Other => ("something strange", "strange things"),
    };
    if n == 1 {
        one.into()
    } else {
        format!("{} {many}", count(n))
    }
}

fn hour_words(minutes: u32) -> &'static str {
    match minutes / 60 {
        0 => "midnight",
        1 => "one in the morning",
        2 => "two in the morning",
        _ => "three in the morning",
    }
}

/// Remembers a line without keeping the whole of it.
fn mark(line: &str) -> u32 {
    line.bytes().fold(0x811c_9dc5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

/// Tidies up what somebody typed as a name. Empty means that it is just Blot.
pub fn clean_name(typed: &str) -> String {
    let words: Vec<&str> = typed.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect();
    let name: String = words.join(" ").chars().take(NAME_ROOM).collect();
    let name = name.trim().to_string();
    if name == "Blot" {
        String::new()
    } else {
        name
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Topic {
    Special,
    Away,
    First,
    Season,
    Early,
    Shape,
    Learned,
    Meal,
    Returned,
    Refused,
    Stroke,
    Fell,
    Thrown,
    Mischief,
    Explored,
    Company,
    Nap,
    Busy,
    Quiet,
    Late,
    Ending,
}

struct Piece {
    topic: Topic,
    weight: f32,
    lines: Lines,
    n: u32,
}

impl Day {
    fn get(&self, k: N) -> u32 {
        self.n[k as usize]
    }

    fn add(&mut self, k: N) {
        self.n[k as usize] = self.n[k as usize].saturating_add(1);
    }

    fn meals(&self) -> u32 {
        self.ate.iter().sum()
    }

    fn naps(&self) -> u32 {
        self.get(N::NapTerminal) + self.get(N::NapWindow) + self.get(N::NapFloor)
    }

    /// Whether there was anybody around to have a day with.
    fn lived(&self) -> bool {
        let events = N::Named as usize + 1;
        self.get(N::Together) > 120 || self.n[..events].iter().any(|n| *n > 0) || self.meals() > 0
    }

    fn menu(&self) -> String {
        let mut kinds: Vec<usize> = (0..F).filter(|i| self.ate[*i] > 0).collect();
        kinds.sort_by_key(|i| (std::cmp::Reverse(self.ate[*i]), *i));
        let mut parts: Vec<String> = kinds.iter().take(3).map(|i| dish(FOODS[*i], self.ate[*i])).collect();
        if kinds.len() > 3 {
            parts.push("a few other things".into());
        }
        let last = parts.pop().unwrap_or("nothing".into());
        if parts.is_empty() {
            last
        } else {
            format!("{} and {last}", parts.join(", "))
        }
    }

    fn learned(&self) -> Vec<Trick> {
        TRICKS.iter().enumerate().filter(|(i, _)| self.get(N::Learned) >> i & 1 == 1).map(|(_, t)| *t).collect()
    }

    /// Everything there is to say about this day.
    fn topics(&self) -> Vec<Piece> {
        let mut out = Vec::new();
        let mut put = |topic, weight, lines, n| out.push(Piece { topic, weight, lines, n });
        let get = |k| self.get(k);

        // A weekend apart is nothing special.
        let missed = get(N::Missed);
        if missed >= 2 {
            put(Topic::Away, if missed > 3 { 6.0 } else { 1.0 }, say::AWAY, missed);
        }
        match self.learned()[..] {
            [] => {}
            [one] => {
                put(Topic::Learned, 5.0, std::slice::from_ref(&say::TRICKS[one as usize]), 1);
                put(Topic::Learned, 4.0, say::LEARNED, 1);
            }
            ref many => put(Topic::Learned, 9.0, say::LEARNED_MORE, many.len() as u32),
        }
        let turned = get(N::Turned);
        if turned > 2 {
            put(Topic::Shape, 5.0, say::TURNED_OFTEN, turned);
        } else if turned > 0 && get(N::Home) > 0 {
            put(Topic::Shape, 4.0, say::HOME_AGAIN, turned);
        } else if turned > 0 {
            put(Topic::Shape, 4.5, say::TURNED, turned);
        } else if self.is_dressed() {
            put(Topic::Shape, 0.6, say::STILL, 1);
        }

        let meals = self.meals();
        if meals > 0 {
            let (lines, weight) = match meals {
                1 => (say::ONE_MEAL, 1.3),
                2..=4 => (say::SOME_MEALS, 1.8),
                _ => (say::MANY_MEALS, 3.6),
            };
            put(Topic::Meal, weight, lines, meals);
            let most = (0..F).max_by_key(|i| self.ate[*i]).unwrap_or(0);
            let (one, any) = say::TASTES[most];
            if self.ate[most] == 1 {
                put(Topic::Meal, 1.4, one, 1);
            }
            put(Topic::Meal, 1.0, any, self.ate[most]);
        }
        if get(N::GaveBack) > 0 {
            put(Topic::Returned, 2.4, say::GAVE_BACK, get(N::GaveBack));
        }
        if get(N::Refused) > 0 {
            put(Topic::Refused, 1.8, say::REFUSED, get(N::Refused));
        }

        match get(N::Stroke) {
            0 => {}
            1 => put(Topic::Stroke, 1.8, say::STROKED_ONCE, 1),
            n @ 2..=9 => put(Topic::Stroke, 1.9, say::STROKED, n),
            n => put(Topic::Stroke, 2.8, say::STROKED_LOTS, n),
        }
        match get(N::Fell) {
            0 => {}
            1 => put(Topic::Fell, 2.3, say::FELL_ONCE, 1),
            n @ 2..=4 => put(Topic::Fell, 3.0, say::FELL_MORE, n),
            n => put(Topic::Fell, 4.2, say::FELL_LOTS, n),
        }
        if get(N::Flung) > 0 {
            put(Topic::Fell, 2.8, say::FLUNG, get(N::Flung));
        }
        if get(N::Splat) > 0 {
            put(Topic::Thrown, 2.6, say::SPLAT, get(N::Splat));
        }
        match get(N::Thrown) {
            0 => {}
            n @ 1..=2 => put(Topic::Thrown, 2.2, say::THROWN, n),
            n => put(Topic::Thrown, 3.0, say::THROWN_MORE, n),
        }

        if get(N::Caught) > 0 {
            put(Topic::Mischief, 2.8, say::CAUGHT, get(N::Caught));
        } else if get(N::Prank) > 0 {
            put(Topic::Mischief, 1.3, say::GOT_AWAY, get(N::Prank));
        }
        if get(N::Roof) > 0 {
            put(Topic::Explored, 1.5, say::ROOF, get(N::Roof));
        } else if get(N::Wall) > 0 {
            put(Topic::Explored, 0.9, say::WALL, get(N::Wall));
        }
        if get(N::Hid) > 0 {
            put(Topic::Explored, 1.0, say::HID, get(N::Hid));
        }
        for (k, lines) in [(N::Danced, say::DANCED), (N::Played, say::PLAYED), (N::Focused, say::FOCUSED)] {
            if get(k) > 0 {
                put(Topic::Company, 2.4, lines, get(k));
            }
        }

        let naps = self.naps();
        if naps > 3 {
            put(Topic::Nap, 1.8, say::SLEPT_OFTEN, naps);
        }
        for (k, lines, w) in [
            (N::NapTerminal, say::SLEPT_TERMINAL, 1.4),
            (N::NapWindow, say::SLEPT_WINDOW, 0.9),
            (N::NapFloor, say::SLEPT_FLOOR, 0.6),
        ] {
            if get(k) > 0 {
                put(Topic::Nap, w, lines, naps);
            }
        }
        if naps > 0 {
            put(Topic::Nap, 0.8, say::SLEPT, naps);
        }

        if get(N::Late) > 20 {
            put(Topic::Late, 3.4, say::LATE, get(N::Late));
        }
        if (1..390).contains(&get(N::Began)) {
            put(Topic::Early, 1.7, say::EARLY, 1);
        }
        if get(N::Together) > 5 * 3600 && get(N::Stroke) < 4 {
            put(Topic::Busy, 1.9, say::BUSY, 1);
        }
        let (lines, w) = match weekday(self.date) {
            0 => (say::MONDAY, 0.8),
            1 => (&say::MIDWEEK[0..1], 0.3),
            2 => (&say::MIDWEEK[1..2], 0.3),
            3 => (&say::MIDWEEK[2..3], 0.3),
            4 => (say::FRIDAY, 0.8),
            _ => (say::WEEKEND, 0.5),
        };
        put(Topic::Season, w, lines, 1);
        put(Topic::Season, 0.35, say::MONTHS[civil(self.date).1 as usize - 1], 1);
        put(Topic::Quiet, 0.7, say::QUIET, 1);
        out
    }

    fn is_dressed(&self) -> bool {
        !self.shape.is_empty() && self.shape != "Blot"
    }

    fn fill(&self, line: &str, topic: Topic, n: u32, name: &str) -> String {
        let trick = self.learned().first().map_or("", |t| trick_words(*t));
        let shape = as_shape(&self.shape);
        let hour = hour_words(self.get(N::Late));
        let menu = self.menu();
        let mut s = line
            .replace("{times}", &times(n))
            .replace("{n}", &count(n))
            .replace("{days}", &count(n))
            .replace("{menu}", &menu)
            .replace("{shape}", if topic == Topic::First && !self.is_dressed() { "somebody else" } else { &shape })
            .replace("{trick}", trick)
            .replace("{hour}", hour)
            .replace("{name}", name);
        if let Some(c) = s.chars().next() {
            s.replace_range(..c.len_utf8(), &c.to_uppercase().to_string());
        }
        s
    }
}

impl Diary {
    /// What it is called.
    pub fn who(&self) -> &str {
        if self.name.is_empty() {
            "Blot"
        } else {
            &self.name
        }
    }

    pub fn call_it(&mut self, typed: &str) {
        let name = clean_name(typed);
        if name != self.name {
            self.today.n[N::Named as usize] = !name.is_empty() as u32;
            self.name = name;
            self.changed = true;
        }
    }

    pub fn note(&mut self, what: Note) {
        let (k, first) = match what {
            Note::Meal(f) => {
                self.today.ate[f as usize] += 1;
                return self.first(2);
            }
            Note::Spat(f) => {
                let n = &mut self.today.ate[f as usize];
                *n = n.saturating_sub(1);
                return;
            }
            Note::Learned(t) => {
                self.today.n[N::Learned as usize] |= 1 << t as usize;
                return self.first(0);
            }
            Note::Nap { terminal: true, .. } => (N::NapTerminal, Some(12)),
            Note::Nap { window: true, .. } => (N::NapWindow, None),
            Note::Nap { .. } => (N::NapFloor, None),
            Note::GaveBack => (N::GaveBack, Some(10)),
            Note::Refused => (N::Refused, None),
            Note::Stroke => (N::Stroke, Some(3)),
            Note::Fell => (N::Fell, Some(5)),
            Note::Flung => (N::Flung, None),
            Note::Thrown => (N::Thrown, Some(4)),
            Note::Splat => (N::Splat, None),
            Note::Prank => (N::Prank, None),
            Note::Caught => (N::Caught, Some(9)),
            Note::Wall => (N::Wall, None),
            Note::Roof => (N::Roof, Some(11)),
            Note::Hid => (N::Hid, None),
            Note::Danced => (N::Danced, Some(7)),
            Note::Played => (N::Played, Some(6)),
            Note::Focused => (N::Focused, Some(8)),
        };
        self.today.add(k);
        if let Some(i) = first {
            self.first(i);
        }
    }

    fn first(&mut self, i: usize) {
        if self.firsts >> i & 1 == 0 {
            self.firsts |= 1 << i;
            self.today.n[N::Firsts as usize] |= 1 << i;
            self.changed = true;
        }
    }

    /// The shape it has right now. Noticing a new one is how it knows it turned.
    pub fn looks_like(&mut self, shape: &str) {
        if self.today.shape == shape {
            return;
        }
        let ink = shape == "Blot";
        let before = std::mem::replace(&mut self.today.shape, shape.to_string());
        if !before.is_empty() {
            self.today.add(N::Turned);
            self.today.n[N::Home as usize] = ink as u32;
            if !ink {
                self.first(1);
            }
        }
    }

    /// A pet from before there was a diary has already done most things.
    fn begin(&mut self, m: &Moment, date: i32, wall: f64) {
        self.born = day_of(wall - (m.unix - m.born).clamp(0.0, 200.0 * 366.0 * DAY));
        if self.born < date {
            self.firsts = ALL_FIRSTS;
        }
        self.changed = true;
    }

    pub fn live(&mut self, m: &Moment) {
        if m.unix < SANE {
            return;
        }
        let wall = on_the_wall(m.unix, m.hour);
        let date = day_of(wall);
        (self.seed, self.joy) = (m.seed, m.joy);
        self.calendar = (wall / DAY).floor() as i32;
        if self.born == 0 {
            self.begin(m, date, wall);
        }
        if self.today.date == 0 {
            self.today.date = date;
        } else if date > self.today.date {
            self.turn_page(date);
        } else if date + 1 < self.today.date {
            // A clock that is wrong for a moment must not cost it a page, so this
            // has to go on for an hour before it is believed.
            self.doubt += m.dt;
            if self.doubt > 3600.0 {
                self.today.date = date;
                self.kept = self.kept.min(date);
                self.cheered = self.cheered.min(date - 1);
                self.changed = true;
            }
        } else {
            self.doubt = 0.0;
        }

        if m.present && self.doubt == 0.0 {
            let minutes = (wall.rem_euclid(DAY) / 60.0) as u32;
            if self.today.get(N::Together) == 0 && self.spare == 0.0 && minutes >= 240 {
                self.today.n[N::Began as usize] = minutes;
            }
            self.spare += m.dt;
            self.today.n[N::Together as usize] += self.spare as u32;
            self.spare = self.spare.fract().max(1e-6);
            if minutes < 240 && minutes > self.today.get(N::Late) {
                self.today.n[N::Late as usize] = minutes;
                if minutes > 60 {
                    self.first(13);
                }
            }
        }
    }

    /// Writes down the day that has ended and starts the next one.
    fn turn_page(&mut self, date: i32) {
        let old = self.today.date;
        let already = self.pages.iter().any(|p| p.date == old);
        if self.today.lived() && !already {
            let page = self.compose(true);
            self.pages.push(page);
            self.pages.sort_by_key(|p| p.date);
            let extra = self.pages.len().saturating_sub(KEEP_PAGES);
            self.pages.drain(..extra);
        }
        let last = self.pages.last().map_or(old, |p| p.date.max(self.born));
        let missed = (date - last - 1).clamp(0, 9999) as u32;
        self.today = Day { date, shape: std::mem::take(&mut self.today.shape), ..Default::default() };
        if !self.pages.is_empty() {
            self.today.n[N::Missed as usize] = missed;
        }
        self.spare = 0.0;
        self.doubt = 0.0;
        self.changed = true;
    }

    /// If there is something to celebrate, hands it out once.
    pub fn party(&mut self) -> Option<Party> {
        let dates = (self.today.date, self.calendar);
        if self.today.date == 0 || self.looked == dates {
            return None;
        }
        if let Some((party, day)) = milestone(self.born, self.today.date).filter(|(_, day)| *day > self.kept) {
            self.kept = day;
            self.today.n[N::Party as usize] = party as u32 + 1;
            self.changed = true;
            return Some(party);
        }
        if self.cheered < self.calendar {
            let party = match civil(self.calendar) {
                (_, 1, 1) => Party::NewYear,
                _ => Party::Small,
            };
            if occasion(self.calendar).is_some() {
                self.cheered = self.calendar;
                self.changed = true;
                return Some(party);
            }
        }
        self.looked = dates;
        None
    }

    /// The milestone that today is about, and whether it is the day itself.
    fn milestone_today(&self) -> Option<(Party, bool)> {
        let (party, day) = milestone(self.born, self.today.date)?;
        if day == self.today.date {
            return Some((party, true));
        }
        (self.today.get(N::Party) == party as u32 + 1).then_some((party, false))
    }

    /// A few words about today for the top of the menu, on days that matter.
    pub fn occasion(&self) -> Option<String> {
        let who = self.who();
        let (party, on_time) = self.milestone_today()?;
        let years = years_old(self.born, self.today.date);
        Some(match (party, on_time) {
            (Party::Week, true) => format!("{who} is one week old today"),
            (Party::Month, true) => format!("{who} is one month old today"),
            (Party::Hundred, true) => format!("{who} is a hundred days old today"),
            (Party::Birthday, true) => format!("{who} is {} today", if years == 1 { "one year old".into() } else { count(years as u32) }),
            _ => format!("{who} is catching up on a party"),
        })
    }

    /// The page for today, as far as it goes.
    pub fn today_page(&self) -> Page {
        let mut p = self.compose(false);
        let special = self.today.date == self.born || self.milestone_today().is_some() || occasion(self.today.date).is_some();
        if !self.today.lived() && !special {
            p.text = say::BLANK.into();
        }
        p
    }

    fn compose(&self, over: bool) -> Page {
        let day = &self.today;
        let mut rng = Rng::new(self.seed ^ (day.date as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        rng.warm_up();
        let mut said_on: HashMap<u32, i32> = HashMap::new();
        for p in &self.pages {
            for l in &p.lines {
                said_on.insert(*l, p.date);
            }
        }
        let rest = |line: &str| said_on.get(&mark(line)).map_or(i32::MAX, |d| (day.date - d).abs());
        let was = |back: usize| self.pages.iter().rev().nth(back).map_or(0, |p| p.topics);

        let mut said: Vec<(Topic, &'static str, u32)> = Vec::new();
        let mut starts: Vec<String> = Vec::new();
        let start = |line: &str| line.split_whitespace().take(2).collect::<Vec<_>>().join(" ");
        let choose = |rng: &mut Rng, lines: Lines, starts: &mut Vec<String>| -> &'static str {
            let longest = lines.iter().map(|l| rest(l)).max().unwrap_or(0);
            let ready: Vec<&'static str> = lines.iter().copied().filter(|l| rest(l) >= longest.min(RESTED)).collect();
            let other: Vec<&'static str> = ready.iter().copied().filter(|l| !starts.contains(&start(l))).collect();
            let from = if other.is_empty() { &ready } else { &other };
            let line = from[(rng.f() * from.len() as f32) as usize % from.len()];
            starts.push(start(line));
            line
        };

        // Days that matter come first.
        if day.date == self.born {
            said.push((Topic::Special, say::HATCHED, 1));
        } else if let Some((party, on_time)) = self.milestone_today() {
            let years = years_old(self.born, day.date).max(1) as u32;
            let line = match party {
                Party::Week => say::WEEK,
                Party::Month => say::MONTH,
                Party::Hundred => say::HUNDRED,
                _ if years == 1 => say::ONE_YEAR,
                _ => choose(&mut rng, say::BIRTHDAY, &mut starts),
            };
            said.push((Topic::Special, line, years));
            if !on_time {
                said.push((Topic::Special, choose(&mut rng, say::LATE_PARTY, &mut starts), 1));
            }
        } else if let Some(lines) = occasion(day.date) {
            said.push((Topic::Special, choose(&mut rng, lines, &mut starts), 1));
        }
        if day.get(N::Named) > 0 && !self.name.is_empty() {
            said.push((Topic::Special, choose(&mut rng, say::NAMED, &mut starts), 1));
        }
        for (i, line) in FIRSTS.iter().enumerate() {
            if day.get(N::Firsts) >> i & 1 == 1 && said.len() < 2 {
                said.push((Topic::First, line, 1));
            }
        }

        let mut pieces = day.topics();
        for p in &mut pieces {
            // Yesterday's news is old news.
            for (back, k) in [(0, 0.35), (1, 0.65)] {
                if was(back) >> p.topic as u32 & 1 == 1 && p.weight < 5.0 {
                    p.weight *= k;
                }
            }
            match p.lines.iter().map(|l| rest(l)).max() {
                Some(RESTED..) => {}
                Some(FRESH..) => p.weight *= 0.5,
                _ => p.weight = 0.0,
            }
        }
        pieces.retain(|p| p.weight > 0.0);
        let firsts = day.get(N::Firsts);
        let told = |t: Topic| match t {
            Topic::Learned => firsts & 1 != 0,
            Topic::Shape => firsts & 2 != 0,
            Topic::Meal => firsts & 4 != 0,
            Topic::Stroke => firsts & 8 != 0,
            Topic::Thrown => firsts & 16 != 0,
            Topic::Fell => firsts & 32 != 0,
            _ => false,
        };
        pieces.retain(|p| !told(p.topic));
        let room = if said.is_empty() { 2 } else { 2usize.saturating_sub(said.len()) };
        for turn in 0..room {
            let weights: Vec<f32> = pieces.iter().map(|p| p.weight * p.weight).collect();
            let news = pieces.iter().any(|p| p.weight >= 1.0);
            if pieces.is_empty() || turn > 0 && !rng.chance(if news { 0.8 } else { 0.45 }) {
                break;
            }
            let p = &pieces[rng.pick_weighted(&weights)];
            let (topic, n) = (p.topic, p.n);
            let line = choose(&mut rng, p.lines, &mut starts);
            said.push((topic, line, n));
            pieces.retain(|p| p.topic != topic);
        }
        said.sort_by_key(|s| s.0 as u32);
        // The longest day still has to fit on a small page.
        let name = self.who();
        let size = |said: &[(Topic, &'static str, u32)]| said.iter().map(|s| day.fill(s.1, s.0, s.2, name).len() + 1).sum::<usize>();
        while said.len() > 1 && size(&said) > LONGEST {
            said.pop();
        }
        let ending = choose(&mut rng, say::ENDINGS, &mut starts);
        if over && size(&said) + ending.len() < LONGEST && (said.len() < 2 || rng.chance(0.65)) {
            said.push((Topic::Ending, ending, 1));
        }

        let text: Vec<String> = said.iter().map(|s| day.fill(s.1, s.0, s.2, name)).collect();
        Page {
            date: day.date,
            shape: day.shape.clone(),
            scene: self.scene(&said),
            joy: self.joy,
            meals: day.meals(),
            strokes: day.get(N::Stroke),
            falls: day.get(N::Fell) + day.get(N::Flung),
            naps: day.naps(),
            text: text.join(" "),
            topics: said.iter().fold(0, |m, s| m | 1 << s.0 as u32),
            lines: said.iter().map(|s| mark(s.1)).collect(),
        }
    }

    fn scene(&self, said: &[(Topic, &'static str, u32)]) -> Scene {
        let loud = |t: Topic| match t {
            Topic::Special if self.milestone_today().is_some() || civil(self.today.date).1 == 1 => Some(Scene::Party),
            Topic::Learned => Some(Scene::Proud),
            Topic::Meal => Some(Scene::Full),
            Topic::Fell => Some(Scene::Cross),
            Topic::Stroke => Some(Scene::Loved),
            Topic::Nap | Topic::Late => Some(Scene::Asleep),
            Topic::Mischief => Some(Scene::Sly),
            Topic::Shape | Topic::Thrown | Topic::Company | Topic::Special | Topic::First => Some(Scene::Lively),
            _ => None,
        };
        said.iter().find_map(|s| loud(s.0)).unwrap_or_default()
    }

    // On disk. Today is kept with the rest of the mind, because it changes all the
    // time. Everything else is in a file of its own that older versions leave alone.

    pub fn save(&self) -> String {
        let mut s = String::from("blot diary 1\n");
        let _ = writeln!(s, "name\t{}", self.name);
        let _ = writeln!(s, "days\t{}\t{}\t{}\t{}", self.born, self.kept, self.cheered, self.firsts);
        for p in &self.pages {
            let scene = SCENES.iter().find(|k| k.0 == p.scene).map_or("calm", |k| k.1);
            let lines: Vec<String> = p.lines.iter().map(|l| format!("{l:x}")).collect();
            let _ = writeln!(
                s,
                "page\t{}\t{}\t{scene}\t{:.2}\t{} {} {} {}\t{:x} {}\t{}",
                p.date,
                p.shape,
                p.joy,
                p.meals,
                p.strokes,
                p.falls,
                p.naps,
                p.topics,
                lines.join(" "),
                p.text
            );
        }
        s
    }

    /// Reads a diary and keeps the day that is already going on. None if it is
    /// not a diary at all.
    pub fn load(&mut self, text: &str) -> Option<()> {
        let mut rows = text.lines();
        if rows.next()?.trim() != "blot diary 1" {
            return None;
        }
        let nums = |s: &str| s.split(' ').map(|n| n.parse().unwrap_or(0)).collect::<Vec<u32>>();
        let mut pages = Vec::new();
        for row in rows {
            let p: Vec<&str> = row.split('\t').collect();
            match p[..] {
                ["name", name] => self.name = clean_name(name),
                ["days", born, kept, cheered, firsts] => {
                    let day = |s: &str| s.parse::<i32>().unwrap_or(0).clamp(0, 2_000_000);
                    (self.born, self.kept, self.cheered) = (day(born), day(kept), day(cheered));
                    self.firsts = firsts.parse().unwrap_or(ALL_FIRSTS);
                }
                ["page", date, shape, scene, joy, counts, lines, text] if text.len() < 2000 => {
                    let Ok(date) = date.parse::<i32>() else { continue };
                    let c = nums(counts);
                    let c = |i: usize| c.get(i).copied().unwrap_or(0);
                    let mut marks = lines.split(' ').map(|l| u32::from_str_radix(l, 16).unwrap_or(0));
                    pages.push(Page {
                        date: date.clamp(0, 2_000_000),
                        shape: shape.into(),
                        scene: SCENES.iter().find(|k| k.1 == scene).map_or(Scene::Calm, |k| k.0),
                        joy: joy.parse::<f32>().ok().filter(|j| j.is_finite()).unwrap_or(0.6).clamp(0.0, 1.0),
                        meals: c(0),
                        strokes: c(1),
                        falls: c(2),
                        naps: c(3),
                        topics: marks.next().unwrap_or(0),
                        lines: marks.collect(),
                        text: text.into(),
                    });
                }
                _ => {}
            }
        }
        let extra = pages.len().saturating_sub(KEEP_PAGES);
        self.pages = pages.split_off(extra);
        Some(())
    }

    pub(crate) fn save_today(&self, s: &mut String) {
        let list = |k: &[u32]| k.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(" ");
        if self.today.date != 0 {
            let _ = writeln!(s, "today {} {}", self.today.date, list(&self.today.n));
            let _ = writeln!(s, "ate {}", list(&self.today.ate));
            let _ = writeln!(s, "wore {}", self.today.shape);
        }
    }

    pub(crate) fn load_today(&mut self, key: &str, rest: &[&str]) {
        let fill = |into: &mut [u32], from: &[&str]| {
            for (slot, n) in into.iter_mut().zip(from) {
                *slot = n.parse().unwrap_or(0);
            }
        };
        match (key, rest) {
            ("today", [date, counts @ ..]) => {
                self.today.date = date.parse().unwrap_or(0).clamp(0, 2_000_000);
                fill(&mut self.today.n, counts);
            }
            ("ate", counts) => fill(&mut self.today.ate, counts),
            ("wore", name) => self.today.shape = name.join(" "),
            _ => {}
        }
    }

    /// A page out of nowhere, for showing what a diary is like.
    pub fn sample(seed: u64) -> Page {
        let mut rng = Rng::new(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5EED);
        rng.warm_up();
        let date = date_of(2027, 1, 1) + (rng.f() * 365.0) as i32;
        let mut d = Diary { born: date - 40, kept: date, seed, joy: 0.8, firsts: ALL_FIRSTS, ..Default::default() };
        d.today.date = date;
        d.today.shape = "Blot".into();
        make_up(&mut d, &mut rng);
        d.compose(true)
    }
}

/// An ordinary day that never was.
fn make_up(d: &mut Diary, rng: &mut Rng) {
    let mut maybe = |d: &mut Diary, p: f32, most: f32, what: Note| {
        if rng.chance(p) {
            (0..1 + (rng.f() * rng.f() * most) as u32).for_each(|_| d.note(what));
        }
    };
    for f in [Food::Pdf, Food::Picture, Food::Text, Food::Archive, Food::Sheet, Food::Code, Food::Other] {
        maybe(d, 0.14, 4.0, Note::Meal(f));
    }
    maybe(d, 0.7, 16.0, Note::Stroke);
    maybe(d, 0.45, 7.0, Note::Fell);
    maybe(d, 0.2, 5.0, Note::Thrown);
    maybe(d, 0.08, 2.0, Note::Splat);
    maybe(d, 0.1, 2.0, Note::Flung);
    maybe(d, 0.4, 3.0, Note::Nap { terminal: true, window: true });
    maybe(d, 0.3, 3.0, Note::Nap { terminal: false, window: true });
    maybe(d, 0.3, 3.0, Note::Prank);
    maybe(d, 0.15, 2.0, Note::Caught);
    maybe(d, 0.25, 2.0, Note::Wall);
    maybe(d, 0.15, 2.0, Note::Roof);
    maybe(d, 0.3, 3.0, Note::Hid);
    d.today.n[N::Together as usize] = (rng.f() * 9.0 * 3600.0) as u32;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noon(date: i32) -> f64 {
        date as f64 * DAY + DAY / 2.0
    }

    fn moment(unix: f64, zone: f64) -> Moment {
        let hour = ((unix + zone * 3600.0).rem_euclid(DAY) / 3600.0) as f32;
        Moment { dt: 1.0, present: true, hour, unix, seed: 7, born: noon(20_800), joy: 0.7 }
    }

    /// Lives through some days at noon in London, a little busier or lazier each time.
    fn months(days: i32, seed: u64, mut today: impl FnMut(&mut Diary, &mut Rng, i32)) -> Diary {
        let mut d = Diary::default();
        let mut rng = Rng::new(seed);
        for i in 0..days {
            let m = Moment { seed, dt: 200.0, ..moment(noon(20_800 + i), 0.0) };
            d.live(&m);
            d.party();
            d.looks_like("Blot");
            today(&mut d, &mut rng, i);
        }
        d
    }

    fn check(d: &Diary, who: &str) {
        let mut last: HashMap<u32, i32> = Default::default();
        for p in &d.pages {
            assert!(!p.text.contains(['{', '}']) && !p.text.contains("  "), "{who} {}", p.text);
            assert!(p.text.len() <= LONGEST + 40 && p.text.len() > 20, "{who} {} {}", p.text.len(), p.text);
            assert!(p.text.ends_with(['.', '?', '!']), "{}", p.text);
            for l in &p.lines {
                if let Some(before) = last.insert(*l, p.date) {
                    assert!(p.date - before > 31, "{who} said it again after {} days. {}", p.date - before, p.text);
                }
            }
        }
    }

    #[test]
    fn a_year_without_repeating_itself() {
        let kinds: [(&str, fn(&mut Diary, &mut Rng, i32)); 6] = [
            ("mixed", |d, r, _| make_up(d, r)),
            ("nothing ever happens", |_, _, _| {}),
            ("one PDF a day", |d, _, _| d.note(Note::Meal(Food::Pdf))),
            ("one stroke and one fall", |d, _, _| {
                d.note(Note::Stroke);
                d.note(Note::Fell);
            }),
            ("late every night", |d, _, _| d.today.n[N::Late as usize] = 130),
            ("everything at once", |d, r, i| {
                make_up(d, r);
                make_up(d, r);
                d.looks_like(["Tiger", "Owl", "Blot"][i as usize % 3]);
                d.note(Note::Learned(TRICKS[i as usize % 11]));
                d.note(Note::Danced);
                d.note(Note::Played);
                d.note(Note::Focused);
            }),
        ];
        for (who, day) in kinds {
            for seed in 1..5 {
                let d = months(380, seed, day);
                assert_eq!(d.pages.len(), 379, "{who}");
                check(&d, who);
            }
        }
    }

    #[test]
    fn it_never_says_what_did_not_happen() {
        let d = months(300, 3, |d, _, _| d.note(Note::Meal(Food::Pdf)));
        for p in &d.pages[1..] {
            for wrong in ["twice", "fell", "stroked", "threw", "terminal", "video", "times"] {
                let ok = ["video", "times"].contains(&wrong) && !p.text.contains(wrong);
                assert!(ok || !p.text.contains(&format!(" {wrong} ")) || p.topics >> Topic::Quiet as u32 & 1 == 1, "{}", p.text);
            }
        }
    }

    #[test]
    fn days_begin_at_dawn_wherever_you_are() {
        for zone in [-10.0, -5.0, 0.0, 5.75, 9.5, 13.0] {
            let local = |h: f64| 20_820.0 * DAY + h * 3600.0 - zone * 3600.0;
            for (h, want) in [(12.0, 20_820), (23.9, 20_820), (24.5, 20_820), (27.9, 20_820), (28.1, 20_821), (4.1, 20_820), (3.9, 20_819)] {
                let m = moment(local(h), zone);
                assert_eq!(day_of(on_the_wall(m.unix, m.hour)), want, "{zone} {h}");
            }
        }
    }

    #[test]
    fn dates_are_right() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(date_words(date_of(2026, 12, 26)), ("Saturday", "26 December 2026".into()));
        assert_eq!(date_words(date_of(2028, 2, 29)).0, "Tuesday");
        for d in 0..60_000 {
            let (y, m, k) = civil(d);
            assert_eq!(date_of(y, m, k), d);
        }
    }

    #[test]
    fn a_wrong_clock_costs_nothing() {
        let mut d = Diary::default();
        d.live(&moment(noon(20_820), 0.0));
        d.note(Note::Stroke);
        // A flat battery sends the clock back to 2021 until the network fixes it.
        for _ in 0..600 {
            d.live(&moment(noon(18_700), 0.0));
        }
        d.live(&moment(1.0e9, 0.0));
        assert_eq!((d.today.date, d.today.get(N::Stroke), d.pages.len()), (20_820, 1, 0));
        // Flying west does not start the day again either.
        d.live(&moment(20_821.0 * DAY + 5.0 * 3600.0, 0.0));
        assert_eq!((d.today.date, d.pages.len()), (20_821, 1));
        d.live(&moment(20_821.0 * DAY + 5.0 * 3600.0, -8.0));
        assert_eq!((d.today.date, d.pages.len()), (20_821, 1));
        // Years ahead and back again. The day it already wrote is not written twice.
        d.note(Note::Stroke);
        d.live(&moment(noon(40_000), 0.0));
        assert_eq!(d.pages.len(), 2);
        for _ in 0..4000 {
            d.live(&moment(noon(20_821), 0.0));
        }
        assert_eq!(d.today.date, 20_821);
        d.live(&moment(noon(20_822), 0.0));
        assert_eq!((d.today.date, d.pages.len()), (20_822, 2));
    }

    #[test]
    fn every_party_happens_once_even_when_it_is_late() {
        let mut d = Diary::default();
        let mut had = Vec::new();
        let mut late = Page::default();
        // Off from day 95 to day 104, so the hundredth day has to wait.
        for i in (0..800).filter(|i| !(95..104).contains(i)) {
            for h in [9.0, 15.0] {
                d.live(&Moment { dt: 200.0, ..moment(noon(20_800 + i) + (h - 12.0) * 3600.0, 0.0) });
                if let Some(p) = d.party().filter(|p| !matches!(p, Party::Small | Party::NewYear)) {
                    had.push((p, i));
                }
            }
            if i == 105 {
                late = d.pages.last().unwrap().clone();
            }
        }
        let year = anniversary(20_800, 2027) - 20_800;
        assert_eq!(
            had,
            [(Party::Week, 7), (Party::Month, 30), (Party::Hundred, 104), (Party::Birthday, year), (Party::Birthday, year + 366)]
        );
        assert!(late.text.contains("hundred days") && say::LATE_PARTY.iter().any(|l| late.text.contains(l)), "{}", late.text);
        assert!(late.scene == Scene::Party);
    }

    #[test]
    fn new_year_starts_at_midnight() {
        let mut d = Diary::default();
        let eve = date_of(2026, 12, 31);
        d.live(&moment(noon(eve), 0.0));
        while let Some(p) = d.party() {
            assert!(p != Party::NewYear);
        }
        d.live(&moment(noon(eve) + 12.1 * 3600.0, 0.0));
        assert_eq!(d.party(), Some(Party::NewYear));
        assert_eq!(d.party(), None);
        assert_eq!(d.today.date, eve);
    }

    #[test]
    fn birthdays_on_a_leap_day() {
        let born = date_of(2024, 2, 29);
        assert_eq!(anniversary(born, 2025), date_of(2025, 2, 28));
        assert_eq!(anniversary(born, 2028), date_of(2028, 2, 29));
        assert_eq!(years_old(born, date_of(2025, 2, 27)), 0);
        assert_eq!(years_old(born, date_of(2025, 2, 28)), 1);
        assert_eq!(years_old(born, date_of(2028, 2, 28)), 3);
    }

    #[test]
    fn an_old_pet_has_no_first_time_again() {
        let mut d = Diary::default();
        d.live(&moment(noon(20_850), 0.0));
        d.note(Note::Stroke);
        d.note(Note::Meal(Food::Pdf));
        assert_eq!(d.today.get(N::Firsts), 0);
        assert!(!d.today_page().text.contains("hatched"));
    }

    #[test]
    fn it_survives_the_disk_and_damage() {
        let mut d = months(60, 5, |d, r, _| make_up(d, r));
        d.call_it("  Sir \t Pudding\n the Third of Somewhere ");
        assert_eq!(d.name, "Sir Pudding the Thir");
        d.looks_like("Red panda");
        let text = d.save();
        let mut back = Diary::default();
        back.load(&text).unwrap();
        assert_eq!((back.save(), &back.pages), (text.clone(), &d.pages));
        let mut today = String::new();
        d.save_today(&mut today);
        for row in today.lines() {
            let p: Vec<&str> = row.split_whitespace().collect();
            back.load_today(p[0], &p[1..]);
        }
        assert_eq!(back.today, d.today);
        assert!(Diary::default().load("something else").is_none());
        for cut in (0..text.len()).filter(|c| text.is_char_boundary(*c)).step_by(7) {
            let _ = Diary::default().load(&text[..cut]);
        }
        let mut odd = Diary::default();
        odd.load("blot diary 1\nname\ndays\t-5\tx\t99999999999\t\npage\t-1\tX\tnone\tNaN\t1\t\t").unwrap();
        odd.live(&moment(noon(20_820), 0.0));
        odd.today_page();
        odd.party();
    }

    #[test]
    fn it_stays_small() {
        let d = months(900, 2, |d, r, _| {
            make_up(d, r);
            make_up(d, r);
        });
        assert_eq!(d.pages.len(), KEEP_PAGES);
        assert!(d.save().len() < 220_000, "{}", d.save().len());
    }

    #[test]
    fn being_away_is_noticed_kindly() {
        let mut d = months(5, 9, |d, _, _| d.note(Note::Stroke));
        d.live(&moment(noon(20_810), 0.0));
        assert_eq!(d.today.get(N::Missed), 5);
        d.note(Note::Stroke);
        assert!(d.today_page().text.contains("five days"), "{}", d.today_page().text);
    }

    /// Not a test but a way to read what it writes.
    #[test]
    #[ignore]
    fn read_aloud() {
        let d = months(366, 4, |d, r, i| {
            make_up(d, r);
            if i % 40 == 9 {
                d.looks_like("Tiger");
            }
            if i % 40 == 12 {
                d.looks_like("Blot");
            }
            if i % 50 == 3 {
                d.note(Note::Learned(TRICKS[(i / 50) as usize]));
            }
        });
        for p in &d.pages {
            println!("{} {:?} {}", date_words(p.date).1, p.scene, p.text);
        }
    }
}
