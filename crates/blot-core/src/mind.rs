use crate::diary::{Diary, Moment, Note};
use crate::math::*;
use crate::vigil::Vigil;
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trick {
    Hop,
    Spin,
    Flip,
    Puddle,
    Tall,
    Wave,
    Shake,
    Juggle,
    Split,
    Bow,
    Stomp,
}

pub const TRICKS: [Trick; 11] = [
    Trick::Hop,
    Trick::Spin,
    Trick::Flip,
    Trick::Puddle,
    Trick::Tall,
    Trick::Wave,
    Trick::Shake,
    Trick::Juggle,
    Trick::Split,
    Trick::Bow,
    Trick::Stomp,
];
pub const T: usize = TRICKS.len();

/// What sort of file a meal was. Decides its colour and how it chews.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Food {
    Picture,
    Video,
    Music,
    Pdf,
    Text,
    Sheet,
    Slides,
    Archive,
    Code,
    Program,
    Folder,
    Other,
}

pub const FOODS: [Food; 12] = [
    Food::Picture,
    Food::Video,
    Food::Music,
    Food::Pdf,
    Food::Text,
    Food::Sheet,
    Food::Slides,
    Food::Archive,
    Food::Code,
    Food::Program,
    Food::Folder,
    Food::Other,
];
pub const F: usize = FOODS.len();

impl Food {
    pub fn from_name(name: &str) -> Food {
        let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        match ext.as_str() {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" | "svg" | "tif" | "tiff" | "psd" | "raw"
            | "ico" | "avif" => Food::Picture,
            "mp4" | "mov" | "mkv" | "avi" | "webm" | "wmv" | "m4v" => Food::Video,
            "mp3" | "wav" | "flac" | "m4a" | "ogg" | "aac" | "mid" => Food::Music,
            "pdf" => Food::Pdf,
            "txt" | "md" | "doc" | "docx" | "rtf" | "odt" | "pages" | "tex" | "log" => Food::Text,
            "xls" | "xlsx" | "csv" | "tsv" | "ods" | "numbers" => Food::Sheet,
            "ppt" | "pptx" | "key" | "odp" => Food::Slides,
            "zip" | "rar" | "7z" | "gz" | "tar" | "xz" | "bz2" | "iso" => Food::Archive,
            "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "c" | "cpp" | "h" | "java" | "go" | "rb" | "sh" | "ps1"
            | "html" | "css" | "json" | "xml" | "yaml" | "yml" | "toml" | "sql" | "ipynb" => Food::Code,
            "exe" | "msi" | "msix" | "dmg" | "pkg" | "deb" | "apk" | "bat" | "cmd" => Food::Program,
            _ => Food::Other,
        }
    }

    pub fn colour(self) -> [f32; 3] {
        let c: [u8; 3] = match self {
            Food::Picture => [255, 116, 140],
            Food::Video => [160, 108, 255],
            Food::Music => [58, 214, 184],
            Food::Pdf => [255, 92, 62],
            Food::Text => [84, 148, 255],
            Food::Sheet => [58, 200, 112],
            Food::Slides => [255, 172, 46],
            Food::Archive => [206, 160, 92],
            Food::Code => [150, 226, 84],
            Food::Program => [255, 84, 200],
            Food::Folder => [255, 206, 92],
            Food::Other => [160, 166, 206],
        };
        [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0]
    }

    pub fn crunchy(self) -> bool {
        matches!(self, Food::Archive | Food::Program | Food::Folder)
    }
}

/// What it can do with a ball.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Game {
    Kick,
    Pounce,
    Fetch,
    Juggle,
}

impl Game {
    pub const ALL: [Game; 4] = [Game::Kick, Game::Pounce, Game::Fetch, Game::Juggle];
}

pub const HABIT: f32 = 3.0;
const DAY: f64 = 86_400.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Bed {
    pub app: String,
    /// How far along the edge it slept, from 0 to 1.
    pub along: f32,
    pub x: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Quirks {
    pub bold: f32,
    pub lazy: f32,
    pub nosy: f32,
    pub silly: f32,
}

#[derive(Clone, Debug)]
pub struct Mind {
    pub born: f64,
    pub seed: u64,
    pub joy: f32,
    pub energy: f32,
    /// Seconds the person has been here without giving it any attention.
    pub neglect: f32,
    pub lessons: [f32; T],
    pub chains: [[f32; T]; T],
    pub places: Vec<(String, f32)>,
    pub hours: [f32; 24],
    pub diet: [f32; F],
    pub meals: u32,
    pub pets: u32,
    pub bed: Option<Bed>,
    pub last_seen: f64,
    pub diary: Diary,
    /// How often each game with the ball made somebody join in.
    pub play: [f32; 4],
    /// Keeping someone company while they concentrate.
    pub vigil: Option<Vigil>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lesson {
    pub trick: Trick,
    pub after: Option<Trick>,
    /// This pet turned it into a habit.
    pub learned: bool,
}

impl Mind {
    pub fn new(seed: u64, unix: f64) -> Mind {
        Mind {
            born: unix,
            seed,
            joy: 0.6,
            energy: 1.0,
            neglect: 0.0,
            lessons: [0.0; T],
            chains: [[0.0; T]; T],
            places: Vec::new(),
            hours: [0.0; 24],
            diet: [0.0; F],
            meals: 0,
            pets: 0,
            bed: None,
            last_seen: unix,
            diary: Diary::default(),
            play: [0.0; 4],
            vigil: None,
        }
    }

    pub fn quirks(&self) -> Quirks {
        let mut r = Rng::new(self.seed);
        r.next();
        Quirks { bold: r.f(), lazy: r.f(), nosy: r.f(), silly: r.f() }
    }

    /// How much it likes each game. It starts with its nature and grows with company.
    pub fn games(&self) -> [f32; 4] {
        let q = self.quirks();
        let born = [0.4 + 1.6 * q.bold, 0.4 + 1.6 * q.nosy, 0.4 + 1.2 * (1.0 - q.lazy), 0.4 + 1.6 * q.silly];
        [0, 1, 2, 3].map(|i| born[i] + self.play[i])
    }

    /// Somebody took the ball right after this game.
    pub fn enjoyed(&mut self, game: Game) {
        for k in &mut self.play {
            *k *= 0.95;
        }
        self.play[game as usize] = (self.play[game as usize] + 0.7).min(6.0);
        self.diary.note(Note::Played);
    }

    pub fn days_old(&self, unix: f64) -> f32 {
        ((unix - self.born) / DAY).max(0.0) as f32
    }

    /// Lets time pass. Only time spent together can make it sad.
    pub fn live(&mut self, dt: f32, present: bool, asleep: bool, hour: f32, unix: f64) {
        if present {
            self.joy = (self.joy - dt / (7.0 * 3600.0)).max(0.0);
            if !asleep {
                self.neglect += dt;
            }
            self.hours[(hour as usize).min(23)] += dt / 3600.0;
        }
        self.energy = if asleep {
            (self.energy + dt / 1500.0).min(1.0)
        } else {
            (self.energy - dt / (3.2 * 3600.0)).max(0.0)
        };
        self.diary.live(&Moment { dt, present, hour, unix, seed: self.seed, born: self.born, joy: self.joy });
        let gap = (unix - self.last_seen).clamp(0.0, 60.0 * DAY) as f32 / DAY as f32;
        self.last_seen = unix;
        if gap > 0.0 {
            let month = 0.5f32.powf(gap / 30.0);
            let fortnight = 0.5f32.powf(gap / 14.0);
            self.lessons.iter_mut().for_each(|k| *k *= month);
            self.chains.iter_mut().flatten().for_each(|k| *k *= month);
            self.diet.iter_mut().for_each(|k| *k *= fortnight);
            self.hours.iter_mut().for_each(|k| *k *= fortnight);
            self.places.iter_mut().for_each(|k| k.1 *= fortnight);
        }
    }

    pub fn petted(&mut self, place: Option<&str>) {
        self.pets += 1;
        self.diary.note(Note::Stroke);
        self.joy = (self.joy + 0.25).min(1.0);
        self.neglect = 0.0;
        if let Some(p) = place {
            self.like_place(p, 1.0);
        }
    }

    pub fn fed(&mut self, food: Food, bytes: u64) {
        self.meals += 1;
        self.diary.note(Note::Meal(food));
        self.joy = (self.joy + 0.35).min(1.0);
        self.neglect = 0.0;
        let bite = 1.0 + ((bytes as f32 / 1.0e6) + 1.0).ln() * 0.25;
        self.diet[food as usize] += bite;
    }

    pub fn like_place(&mut self, app: &str, much: f32) {
        if app.is_empty() {
            return;
        }
        if let Some(p) = self.places.iter_mut().find(|p| p.0 == app) {
            p.1 += much;
        } else {
            self.places.push((app.to_string(), much));
        }
        self.places.sort_by(|a, b| b.1.total_cmp(&a.1));
        self.places.truncate(12);
    }

    pub fn liking(&self, app: &str) -> f32 {
        self.places.iter().find(|p| p.0 == app).map_or(0.0, |p| p.1)
    }

    /// A pet right after `trick`. `after` is the habit it followed on from.
    pub fn reward(&mut self, trick: Trick, after: Option<Trick>) -> Lesson {
        let t = trick as usize;
        if let Some(a) = after.filter(|a| self.knows(*a) && *a != trick) {
            let k = &mut self.chains[a as usize][t];
            let before = *k;
            *k = (*k + 1.0).min(8.0);
            return Lesson { trick, after: Some(a), learned: before < HABIT - 0.4 && *k >= HABIT - 0.4 };
        }
        let before = self.lessons[t];
        self.lessons[t] = (before + 1.0).min(12.0);
        let learned = before < HABIT - 0.4 && self.lessons[t] >= HABIT - 0.4;
        if learned {
            self.diary.note(Note::Learned(trick));
        }
        Lesson { trick, after: None, learned }
    }

    pub fn knows(&self, t: Trick) -> bool {
        self.lessons[t as usize] >= HABIT - 0.4
    }

    pub fn follows(&self, a: Trick) -> Option<Trick> {
        let row = &self.chains[a as usize];
        let (i, k) = row.iter().enumerate().max_by(|x, y| x.1.total_cmp(y.1))?;
        (*k >= HABIT - 0.4).then(|| TRICKS[i])
    }

    /// The favourite trick and everything it has learned to do after it.
    pub fn routine(&self) -> Vec<Trick> {
        let best = (0..T).max_by(|a, b| self.lessons[*a].total_cmp(&self.lessons[*b])).unwrap_or(0);
        if !self.knows(TRICKS[best]) {
            return Vec::new();
        }
        let mut out = vec![TRICKS[best]];
        while let Some(n) = self.follows(*out.last().unwrap()) {
            if out.contains(&n) || out.len() >= 5 {
                break;
            }
            out.push(n);
        }
        out
    }

    pub fn trick_weights(&self, last: Option<Trick>) -> [f32; T] {
        let mut w = [1.0; T];
        for i in 0..T {
            w[i] += self.lessons[i] * 3.0;
            if last == Some(TRICKS[i]) {
                w[i] *= if self.lessons[i] > 0.5 { 0.6 } else { 0.15 };
            }
        }
        w
    }

    pub fn trick_after(&self, a: Trick) -> [f32; T] {
        let mut w = [1.0; T];
        for i in 0..T {
            w[i] += self.chains[a as usize][i] * 4.0;
        }
        w[a as usize] = 0.0;
        w
    }

    /// Whether the person is normally around at this hour.
    pub fn usual_hour(&self, hour: f32) -> bool {
        let total: f32 = self.hours.iter().sum();
        if total < 12.0 {
            return (7.0..23.5).contains(&hour);
        }
        let peak = self.hours.iter().cloned().fold(0.0, f32::max);
        let h = (hour as usize).min(23);
        let near = self.hours[h].max(self.hours[(h + 1) % 24]).max(self.hours[(h + 23) % 24]);
        near > peak * 0.2
    }

    /// Up to three colours from what it has eaten, with how strongly each shows.
    pub fn stains(&self) -> [([f32; 3], f32); 3] {
        let mut order: Vec<usize> = (0..F).collect();
        order.sort_by(|a, b| self.diet[*b].total_cmp(&self.diet[*a]));
        let mut out = [([0.42, 0.5, 0.95], 0.0); 3];
        for (k, i) in order.into_iter().take(3).enumerate() {
            let d = self.diet[i];
            if d > 0.02 {
                out[k] = (FOODS[i].colour(), 1.0 - (-d * 0.55).exp());
            }
        }
        out
    }

    pub fn save(&self) -> String {
        let mut s = String::from("blot 1\n");
        let list = |k: &[f32]| k.iter().map(|x| format!("{x:.4}")).collect::<Vec<_>>().join(" ");
        let _ = writeln!(s, "born {}", self.born);
        let _ = writeln!(s, "seed {}", self.seed);
        let _ = writeln!(s, "seen {}", self.last_seen);
        let _ = writeln!(s, "mood {} {} {}", self.joy, self.energy, self.neglect);
        let _ = writeln!(s, "counts {} {}", self.meals, self.pets);
        let _ = writeln!(s, "lessons {}", list(&self.lessons));
        for (i, row) in self.chains.iter().enumerate() {
            if row.iter().any(|k| *k > 0.01) {
                let _ = writeln!(s, "chain {i} {}", list(row));
            }
        }
        let _ = writeln!(s, "hours {}", list(&self.hours));
        let _ = writeln!(s, "diet {}", list(&self.diet));
        for (name, k) in &self.places {
            let _ = writeln!(s, "place {k:.4} {name}");
        }
        if let Some(b) = &self.bed {
            let _ = writeln!(s, "bed {:.4} {:.1} {}", b.along, b.x, b.app);
        }
        self.diary.save_today(&mut s);
        if self.play.iter().any(|k| *k > 0.0) {
            let _ = writeln!(s, "play {}", list(&self.play));
        }
        if let Some(f) = &self.vigil {
            let _ = writeln!(s, "focus {}", f.save());
        }
        s
    }

    /// Reads a save, ignoring anything damaged. None if it is not a save at all.
    pub fn load(text: &str) -> Option<Mind> {
        let mut lines = text.lines();
        if lines.next()?.trim() != "blot 1" {
            return None;
        }
        fn fill(into: &mut [f32], parts: &[&str], max: f32) {
            for (slot, p) in into.iter_mut().zip(parts) {
                if let Some(x) = num(p) {
                    *slot = x.clamp(0.0, max);
                }
            }
        }
        fn num(p: &str) -> Option<f32> {
            p.parse::<f32>().ok().filter(|x| x.is_finite())
        }
        let mut m = Mind::new(1, 0.0);
        for line in lines {
            let p: Vec<&str> = line.split_whitespace().collect();
            let Some((key, rest)) = p.split_first() else { continue };
            let first = rest.first().copied().unwrap_or("");
            match *key {
                "born" => m.born = first.parse().ok().filter(|x: &f64| x.is_finite()).unwrap_or(m.born),
                "seed" => m.seed = first.parse().unwrap_or(m.seed),
                "seen" => m.last_seen = first.parse().ok().filter(|x: &f64| x.is_finite()).unwrap_or(m.last_seen),
                "mood" => {
                    let mut k = [m.joy, m.energy, m.neglect];
                    fill(&mut k, rest, 1.0e6);
                    (m.joy, m.energy, m.neglect) = (k[0].min(1.0), k[1].min(1.0), k[2]);
                }
                "counts" => {
                    m.meals = first.parse().unwrap_or(0);
                    m.pets = rest.get(1).and_then(|x| x.parse().ok()).unwrap_or(0);
                }
                "lessons" => fill(&mut m.lessons, rest, 12.0),
                "chain" => {
                    if let Some(row) = first.parse::<usize>().ok().filter(|i| *i < T) {
                        fill(&mut m.chains[row], &rest[1..], 8.0);
                    }
                }
                "hours" => fill(&mut m.hours, rest, 1.0e5),
                "diet" => fill(&mut m.diet, rest, 1.0e5),
                "play" => fill(&mut m.play, rest, 6.0),
                "place" => {
                    if let (Some(k), true) = (num(first), rest.len() > 1 && m.places.len() < 12) {
                        m.places.push((rest[1..].join(" "), k.max(0.0)));
                    }
                }
                "focus" => m.vigil = Vigil::load(rest),
                "bed" => {
                    if let (Some(along), Some(x)) = (num(first), rest.get(1).and_then(|x| num(x))) {
                        m.bed = Some(Bed { app: rest[2..].join(" "), along: clamp01(along), x });
                    }
                }
                _ => m.diary.load_today(key, rest),
            }
        }
        Some(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_pets_make_a_habit_and_habits_chain() {
        let mut m = Mind::new(7, 0.0);
        assert!(!m.reward(Trick::Flip, None).learned);
        assert!(!m.reward(Trick::Flip, None).learned);
        assert!(m.reward(Trick::Flip, None).learned);
        assert_eq!(m.routine(), vec![Trick::Flip]);
        for _ in 0..3 {
            m.reward(Trick::Bow, Some(Trick::Flip));
        }
        assert_eq!(m.routine(), vec![Trick::Flip, Trick::Bow]);
    }

    #[test]
    fn time_away_never_makes_it_sad() {
        let mut m = Mind::new(7, 0.0);
        m.joy = 0.8;
        m.live(0.1, false, false, 9.0, 14.0 * DAY);
        assert_eq!(m.joy, 0.8);
        assert_eq!(m.neglect, 0.0);
    }

    /// Versions without a diary write everything but these three lines and skip
    /// them when they read.
    #[test]
    fn saves_from_before_the_diary_still_load() {
        let mut m = Mind::new(5, 1.79e9);
        m.live(0.1, true, false, 12.0, 1.8e9);
        m.petted(None);
        let new = m.save();
        let old: String = new.lines().filter(|l| !["today ", "ate ", "wore "].iter().any(|k| l.starts_with(k))).map(|l| format!("{l}\n")).collect();
        assert_eq!(old.lines().count() + 3, new.lines().count());
        let mut back = Mind::load(&old).unwrap();
        assert_eq!(back.save(), old);
        back.live(0.1, true, false, 12.0, 1.8e9);
        back.petted(None);
        assert_eq!((back.pets, back.diary.pages.len()), (2, 0));
        assert!(back.diary.today_page().text.len() > 20);
    }

    #[test]
    fn saves_survive_a_round_trip_and_damage() {
        let mut m = Mind::new(99, 1000.0);
        m.live(0.1, true, false, 12.0, 1.8e9);
        m.diary.looks_like("Red panda");
        m.fed(Food::Pdf, 5_000_000);
        m.reward(Trick::Spin, None);
        m.like_place("windowsterminal", 2.0);
        m.bed = Some(Bed { app: "some app".into(), along: 0.4, x: 300.0 });
        m.enjoyed(Game::Fetch);
        let text = m.save();
        let back = Mind::load(&text).unwrap();
        assert_eq!(back.save(), text);
        assert_eq!(back.diary.today, m.diary.today);
        assert!(Mind::load("nonsense").is_none());
        for cut in 0..text.len() {
            if text.is_char_boundary(cut) {
                let _ = Mind::load(&text[..cut]);
            }
        }
        let broken = text.replace("today", "today x -9 1e9").replace("ate", "ate -1");
        Mind::load(&broken).unwrap().diary.today_page();
        let broken = text.replace("mood", "mood nan inf").replace("chain", "chain 999");
        assert!(Mind::load(&broken).unwrap().joy.is_finite());
    }
}
