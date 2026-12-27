//! Blot's own small files, all in one folder under Application Support.

use std::path::{Path, PathBuf};

use blot_core::{shapes, Food, Mind, Shape, FOODS};

const KEEP_MEALS: usize = 60;

/// One eaten thing. Where it was and where it is in the Trash.
#[derive(Clone, Debug, PartialEq)]
pub struct Bite {
    pub from: PathBuf,
    pub bin: PathBuf,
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
    pub shape: &'static Shape,
}

impl Settings {
    fn read(text: &str) -> Settings {
        let find = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(' '));
        Settings {
            calm: find("calm") == Some("on"),
            sound: find("sound") == Some("on"),
            shape: find("shape").and_then(shapes::named).unwrap_or_else(shapes::blot),
        }
    }
    fn write(&self) -> String {
        let on = |b| if b { "on" } else { "off" };
        format!("calm {}\nsound {}\nshape {}\n", on(self.calm), on(self.sound), self.shape.name)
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
        let [when, food, bytes, from, bin] = p[..] else { continue };
        let (Ok(when), Ok(food), Ok(bytes)) = (when.parse::<u64>(), food.parse::<usize>(), bytes.parse()) else { continue };
        let bite = Bite { from: unpack(from), bin: unpack(bin) };
        match out.last_mut().filter(|m| m.when == when) {
            Some(m) => m.bites.push(bite),
            None => out.push(Meal { when, food: *FOODS.get(food).unwrap_or(&Food::Other), bytes, bites: vec![bite] }),
        }
    }
    out
}

fn write_meals(meals: &[Meal]) -> String {
    let mut t = String::new();
    for m in &meals[meals.len().saturating_sub(KEEP_MEALS)..] {
        for b in &m.bites {
            t += &format!("{}\t{}\t{}\t{}\t{}\n", m.when, m.food as usize, m.bytes, pack(&b.from), pack(&b.bin));
        }
    }
    t
}

/// Writes beside the old file and then swaps, so a crash never leaves half a file.
fn write_whole(path: &Path, text: &str) {
    let part = path.with_extension("part");
    if std::fs::write(&part, text).is_ok() {
        let _ = std::fs::rename(&part, path);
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

    pub fn settings(&self) -> Settings {
        Settings::read(&self.read("settings.txt"))
    }
    pub fn save_settings(&self, s: Settings) {
        write_whole(&self.home.join("settings.txt"), &s.write());
    }

    pub fn meals(&self) -> Vec<Meal> {
        read_meals(&self.read("meals.txt"))
    }
    pub fn save_meals(&self, meals: &[Meal]) {
        write_whole(&self.home.join("meals.txt"), &write_meals(meals));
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
        let bite = |n: &&str| Bite { from: format!("/Users/sam/{n}").into(), bin: format!("/Users/sam/.Trash/{n}").into() };
        Meal { when, food: Food::Pdf, bytes: 12, bites: names.iter().map(bite).collect() }
    }

    #[test]
    fn meals_survive_a_round_trip_even_with_odd_names() {
        let all = vec![meal(1, &["a.pdf"]), meal(2, &["tab\there", "line\nbreak", "back\\slash", "\\t"])];
        assert_eq!(read_meals(&write_meals(&all)), all);
        assert_eq!(all[1].name(), "tab\there and 3 more");
    }

    #[test]
    fn only_the_latest_meals_are_kept_and_damage_is_skipped() {
        let many: Vec<_> = (0..100).map(|n| meal(n, &["a"])).collect();
        let back = read_meals(&write_meals(&many));
        assert_eq!((back.len(), back[0].when), (60, 40));
        assert_eq!(read_meals("rubbish\n1\t2\n\n7\t3\t9\t/a\t/b\n").len(), 1);
    }

    #[test]
    fn settings_survive_a_round_trip_and_start_gently() {
        let first = Settings::read("");
        assert!(!first.calm && !first.sound);
        assert_eq!(first.shape.name, "Blot");
        let s = Settings { calm: true, sound: false, shape: shapes::named("Midnight cat").unwrap() };
        assert_eq!(Settings::read(&s.write()), s);
        assert_eq!(Settings::read("shape Nobody\nsound on\n").shape.name, "Blot");
    }
}
