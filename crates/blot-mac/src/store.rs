//! Blot's own small files, all in one folder under Application Support.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use blot_core::{shapes, Diary, Food, Mind, Shape, FOODS};

const KEEP_MEALS: usize = 60;

/// One eaten thing. Where it was and where it is in the Trash. Names in the Trash
/// are used again once it is emptied, so the moment the file was made tells it
/// apart from another one. Zero means nobody knows.
#[derive(Clone, Debug, PartialEq)]
pub struct Bite {
    pub from: PathBuf,
    pub bin: PathBuf,
    pub made: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Meal {
    pub when: u64,
    pub food: Food,
    pub bytes: u64,
    pub bites: Vec<Bite>,
}

impl Meal {
    pub fn name(&self) -> String {
        let first = self.bites.first().and_then(|b| b.from.file_name()).map_or("?".into(), |n| n.to_string_lossy().to_string());
        match self.bites.len() {
            0 | 1 => first,
            n => format!("{first} and {} more", n - 1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub calm: bool,
    pub sound: bool,
    /// Whether he chats, apart from what he says about files.
    pub talk: bool,
    /// Whether he has said hello.
    pub met: bool,
    pub shape: &'static Shape,
    /// Starting at login was set up once. After that it is up to the person.
    pub settled: bool,
}

impl Settings {
    fn read(text: &str) -> Settings {
        let find = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(' '));
        Settings {
            calm: find("calm") == Some("on"),
            // Before he could say hello this was off by itself, so that was nobody's wish.
            sound: find("sound") != Some("off") || find("met").is_none(),
            talk: find("talk") != Some("off"),
            met: find("met") == Some("on"),
            shape: find("shape").and_then(shapes::named).unwrap_or_else(shapes::blot),
            settled: find("login") == Some("settled"),
        }
    }
    fn write(&self) -> String {
        let on = |b| if b { "on" } else { "off" };
        let login = if self.settled { "login settled\n" } else { "" };
        let (calm, sound, talk, met) = (on(self.calm), on(self.sound), on(self.talk), on(self.met));
        format!("calm {calm}\nsound {sound}\ntalk {talk}\nmet {met}\nshape {}\n{login}", self.shape.name)
    }
}

/// A Mac file name may hold tabs and line breaks, which would break the list.
fn pack(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n")
}
fn unpack(s: &str) -> PathBuf {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        out.push(match c {
            '\\' => match it.next() {
                Some('t') => '\t',
                Some('n') => '\n',
                Some(c) => c,
                None => '\\',
            },
            c => c,
        });
    }
    out.into()
}

fn read_meals(text: &str) -> Vec<Meal> {
    let mut out: Vec<Meal> = Vec::new();
    for line in text.lines() {
        let p: Vec<&str> = line.split('\t').collect();
        let [when, food, bytes, from, bin, made] = p[..] else { continue };
        let (Ok(when), Ok(food), Ok(bytes)) = (when.parse::<u64>(), food.parse::<usize>(), bytes.parse()) else { continue };
        let bite = Bite { from: unpack(from), bin: unpack(bin), made: made.parse().unwrap_or(0) };
        match out.last_mut().filter(|m| m.when == when) {
            Some(m) => m.bites.push(bite),
            None => out.push(Meal { when, food: *FOODS.get(food).unwrap_or(&Food::Other), bytes, bites: vec![bite] }),
        }
    }
    out
}

fn line(m: &Meal, b: &Bite) -> String {
    format!("{}\t{}\t{}\t{}\t{}\t{}\n", m.when, m.food as usize, m.bytes, pack(&b.from), pack(&b.bin), b.made)
}
fn write_meals(meals: &[Meal]) -> String {
    meals.iter().flat_map(|m| m.bites.iter().map(|b| line(m, b))).collect()
}

/// Makes sure the disk has the words before the name changes hands. The full
/// flush is slow on a Mac, and keeping the two in order is all that is needed.
fn settle(f: &std::fs::File) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        use std::os::fd::AsRawFd;
        unsafe extern "C" {
            fn fcntl(fd: i32, what: i32, ...) -> i32;
        }
        const F_BARRIERFSYNC: i32 = 85;
        if unsafe { fcntl(f.as_raw_fd(), F_BARRIERFSYNC) } == 0 {
            return Ok(());
        }
    }
    f.sync_all()
}

/// Writes beside the old file and then swaps, so neither a crash nor a power cut
/// leaves half a file.
fn write_whole(path: &Path, text: &str) {
    let part = path.with_extension("part");
    let write = || {
        let mut f = std::fs::File::create(&part)?;
        f.write_all(text.as_bytes())?;
        settle(&f)?;
        std::fs::rename(&part, path)
    };
    let _ = write();
}

/// The list of meals. Two threads share it, and every file that reaches the Trash
/// is written down before the next one is touched.
#[derive(Clone)]
pub struct Pantry {
    meals: Arc<Mutex<Vec<Meal>>>,
    file: PathBuf,
}

impl Pantry {
    fn open(file: PathBuf) -> Pantry {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let meals = read_meals(&text);
        if !text.is_empty() && !text.ends_with('\n') {
            // It stopped in the middle of a line, and the next one must not join it.
            write_whole(&file, &write_meals(&meals));
        }
        Pantry { meals: Arc::new(Mutex::new(meals)), file }
    }
    fn lock(&self) -> MutexGuard<'_, Vec<Meal>> {
        self.meals.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Where a copy of the last meal waits while it can still be clicked out of him.
    pub fn belly(&self) -> PathBuf {
        self.file.with_file_name("Belly")
    }

    pub fn all(&self) -> Vec<Meal> {
        self.lock().clone()
    }
    pub fn find(&self, when: u64) -> Option<Meal> {
        self.lock().iter().find(|m| m.when == when).cloned()
    }

    /// A moment no other meal has, even if the clock was set back.
    pub fn fresh(&self, mut when: u64) -> u64 {
        let all = self.lock();
        while all.iter().any(|m| m.when == when) {
            when += 1;
        }
        when
    }

    /// Notes one eaten thing. `whole` is the size of the entire meal.
    pub fn add(&self, when: u64, food: Food, whole: u64, bite: Bite) {
        let mut all = self.lock();
        if all.last().is_none_or(|m| m.when != when) {
            all.push(Meal { when, food, bytes: whole, bites: Vec::new() });
        }
        let Some(m) = all.last_mut() else { return };
        let text = line(m, &bite);
        m.bites.push(bite);
        let mut add = std::fs::OpenOptions::new().create(true).append(true).open(&self.file);
        if add.as_mut().map_or(true, |f| f.write_all(text.as_bytes()).is_err()) {
            write_whole(&self.file, &write_meals(&all));
        }
    }

    /// Crosses out what is no longer in the Trash.
    pub fn cross_out(&self, gone: impl Fn(&Bite) -> bool) {
        let mut all = self.lock();
        let before: usize = all.iter().map(|m| m.bites.len()).sum();
        all.iter_mut().for_each(|m| m.bites.retain(|b| !gone(b)));
        all.retain(|m| !m.bites.is_empty());
        if all.iter().map(|m| m.bites.len()).sum::<usize>() != before {
            write_whole(&self.file, &write_meals(&all));
        }
    }

    /// Writes the list out properly and lets go of the oldest meals.
    pub fn tidy(&self) {
        let mut all = self.lock();
        let extra = all.len().saturating_sub(KEEP_MEALS);
        all.drain(..extra);
        write_whole(&self.file, &write_meals(&all));
    }
}

pub struct Store {
    pub home: PathBuf,
}

pub fn user_home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

impl Store {
    pub fn open() -> Store {
        let home = std::env::var_os("BLOT_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| user_home().join("Library/Application Support/Blot"));
        let _ = std::fs::create_dir_all(&home);
        Store { home }
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.home.join(name)).unwrap_or_default()
    }

    pub fn mind(&self) -> Option<Mind> {
        Mind::load(&self.read("blot.txt"))
    }
    pub fn save_mind(&self, m: &Mind) {
        write_whole(&self.home.join("blot.txt"), &m.save());
    }

    /// A diary that cannot be read is put aside and not written over.
    pub fn read_diary(&self, d: &mut Diary) {
        let (text, mut new) = (self.read("diary.txt"), d.clone());
        if new.load(&text).is_some() {
            *d = new;
        } else {
            let _ = std::fs::rename(self.home.join("diary.txt"), self.home.join("diary unread.txt"));
        }
    }
    pub fn save_diary(&self, d: &Diary) {
        write_whole(&self.home.join("diary.txt"), &d.save());
    }

    pub fn settings(&self) -> Settings {
        Settings::read(&self.read("settings.txt"))
    }
    pub fn save_settings(&self, s: Settings) {
        write_whole(&self.home.join("settings.txt"), &s.write());
    }

    pub fn pantry(&self) -> Pantry {
        Pantry::open(self.home.join("meals.txt"))
    }

    pub fn clips(&self) -> PathBuf {
        match std::env::var_os("BLOT_HOME") {
            Some(home) => PathBuf::from(home).join("clips"),
            None => user_home().join("Pictures/Blot"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meal(when: u64, names: &[&str]) -> Meal {
        let bite = |n: &&str| Bite { from: format!("/Users/sam/{n}").into(), bin: format!("/Users/sam/.Trash/{n}").into(), made: 77 };
        Meal { when, food: Food::Pdf, bytes: 12, bites: names.iter().map(bite).collect() }
    }

    #[test]
    fn the_diary_is_kept_and_a_broken_one_is_put_aside() {
        let home = std::env::temp_dir().join(format!("blot-diary-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        let store = Store { home: home.clone() };
        let mut d = Diary::default();
        store.read_diary(&mut d);
        d.call_it("Pip");
        store.save_diary(&d);
        let mut back = Diary::default();
        store.read_diary(&mut back);
        assert_eq!(back.who(), "Pip");

        std::fs::write(home.join("diary.txt"), "nonsense").unwrap();
        store.read_diary(&mut back);
        assert_eq!(back.who(), "Pip");
        assert_eq!(std::fs::read_to_string(home.join("diary unread.txt")).unwrap(), "nonsense");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn meals_survive_a_round_trip_even_with_odd_names() {
        let all = vec![meal(1, &["a.pdf"]), meal(2, &["tab\there", "line\nbreak", "back\\slash", "\\t"])];
        assert_eq!(read_meals(&write_meals(&all)), all);
        assert_eq!(all[1].name(), "tab\there and 3 more");
    }

    /// A folder of its own for one test.
    fn pantry(name: &str) -> Pantry {
        let dir = std::env::temp_dir().join(format!("blot-mac-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Pantry::open(dir.join("meals.txt"))
    }
    fn feed(p: &Pantry, m: Meal) {
        for b in &m.bites {
            p.add(m.when, m.food, m.bytes, b.clone());
        }
    }

    #[test]
    fn every_bite_is_on_disk_at_once() {
        let p = pantry("bites");
        let whole = meal(5, &["a", "b", "c"]);
        for (n, b) in whole.bites.iter().enumerate() {
            p.add(5, whole.food, whole.bytes, b.clone());
            // This is what a new Blot would find if this one stopped right here.
            let found = Pantry::open(p.file.clone()).all();
            assert_eq!(found[0].bites[..], whole.bites[..=n]);
        }
        p.tidy();
        assert_eq!(Pantry::open(p.file.clone()).all(), [whole]);
    }

    #[test]
    fn only_the_latest_meals_are_kept_and_damage_is_skipped() {
        let p = pantry("many");
        (0..100).for_each(|n| feed(&p, meal(n, &["a"])));
        p.tidy();
        let back = Pantry::open(p.file.clone()).all();
        assert_eq!((back.len(), back[0].when), (60, 40));
        assert_eq!(read_meals("rubbish\n1\t2\n\n7\t3\t9\t/a\t/b\t0\n").len(), 1);
        // Half a line is what a sudden stop leaves behind.
        assert_eq!(read_meals("7\t3\t9\t/a\t/b\t0\n8\t3\t9\t/a").len(), 1);
    }

    #[test]
    fn a_broken_last_line_does_not_spoil_the_next() {
        let p = pantry("broken");
        std::fs::write(&p.file, "7\t3\t9\t/a\t/b\t0\n8\t3\t9\t/a").unwrap();
        feed(&Pantry::open(p.file.clone()), meal(9, &["c"]));
        let whens: Vec<_> = Pantry::open(p.file.clone()).all().iter().map(|m| m.when).collect();
        assert_eq!(whens, [7, 9]);
    }

    #[test]
    fn two_meals_never_share_a_moment() {
        let p = pantry("moment");
        feed(&p, meal(7, &["a"]));
        feed(&p, meal(8, &["b"]));
        assert_eq!((p.fresh(6), p.fresh(7)), (6, 9));
    }

    #[test]
    fn giving_back_one_file_leaves_the_rest_of_the_meal() {
        let p = pantry("back");
        feed(&p, meal(1, &["a", "b"]));
        feed(&p, meal(2, &["c"]));
        p.cross_out(|b| b.from.ends_with("a") || b.from.ends_with("c"));
        let left = Pantry::open(p.file.clone()).all();
        assert_eq!((left.len(), left[0].name()), (1, "b".to_string()));
        assert!(p.find(1).is_some() && p.find(2).is_none());
    }

    #[test]
    fn settings_survive_a_round_trip_and_start_gently() {
        let first = Settings::read("");
        assert!(!first.calm && first.sound && first.talk && !first.met);
        assert_eq!(first.shape.name, "Blot");
        assert!(!first.settled);
        for settled in [true, false] {
            let s = Settings { calm: true, sound: false, talk: false, met: true, shape: shapes::named("Midnight cat").unwrap(), settled };
            assert_eq!(Settings::read(&s.write()), s);
        }
        assert_eq!(Settings::read("shape Nobody\nsound on\n").shape.name, "Blot");
        assert!(Settings::read("calm off\nsound off\n").sound, "older ones wrote that down by themselves");
        assert!(!Settings::read("sound off\nmet off\n").sound, "whoever turned it off keeps it off");
    }
}
