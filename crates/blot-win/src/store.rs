//! Blot's own small files, all in one folder under AppData\Local\Blot.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use blot_core::{shapes, Diary, Mind, Shape};

use crate::belly::Meals;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub calm: bool,
    pub sound: bool,
    /// Whether he chats, apart from what he says about files.
    pub talk: bool,
    /// Whether he has said hello.
    pub met: bool,
    pub shape: &'static Shape,
}

impl Settings {
    pub fn read(text: &str) -> Settings {
        let find = |key: &str| text.lines().filter_map(|l| l.split_once(' ')).find(|(k, _)| *k == key).map(|(_, v)| v.trim());
        Settings {
            calm: find("calm") == Some("on"),
            // Before he could say hello this was off by itself, so that was nobody's wish.
            sound: find("sound") != Some("off") || find("met").is_none(),
            talk: find("talk") != Some("off"),
            met: find("met") == Some("on"),
            shape: find("shape").and_then(shapes::named).unwrap_or(shapes::blot()),
        }
    }

    pub fn write(&self) -> String {
        let on = |b| if b { "on" } else { "off" };
        let (calm, sound, talk, met) = (on(self.calm), on(self.sound), on(self.talk), on(self.met));
        format!("calm {calm}\nsound {sound}\ntalk {talk}\nmet {met}\nshape {}\n", self.shape.name)
    }
}

pub struct Store {
    pub home: PathBuf,
}

/// Writes a file and waits until it is really on the disk.
pub fn write_down(path: &Path, text: &str) -> std::io::Result<()> {
    let mut f = File::create(path)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()
}

/// A battery can run out in the middle of this, so the new file is safely on the
/// disk before it takes the place of the last one, and the last one is kept.
pub fn write_whole(path: &Path, text: &str) {
    let part = path.with_extension("part");
    if write_down(&part, text).is_err() {
        return;
    }
    let _ = std::fs::rename(path, path.with_extension("old"));
    // A virus scanner may be looking at the old file for a moment.
    for _ in 0..5 {
        if std::fs::rename(&part, path).is_ok() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Reads a file, or the copy before it if the file is missing or makes no sense.
fn read_whole<T>(path: &Path, parse: impl Fn(&str) -> Option<T>) -> Option<T> {
    [path.to_path_buf(), path.with_extension("old")]
        .iter()
        .find_map(|p| std::fs::read_to_string(p).ok().filter(|t| !t.contains('\0')).and_then(|t| parse(&t)))
}

impl Store {
    pub fn open() -> Store {
        let home = std::env::var_os("BLOT_HOME").map(PathBuf::from).unwrap_or_else(|| {
            let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
            base.join("Blot")
        });
        let _ = std::fs::create_dir_all(&home);
        Store { home }
    }

    pub fn mind(&self) -> Option<Mind> {
        read_whole(&self.home.join("blot.txt"), Mind::load)
    }
    pub fn save_mind(&self, m: &Mind) {
        write_whole(&self.home.join("blot.txt"), &m.save());
    }

    /// Fills in everything but today, which is kept with the mind.
    pub fn read_diary(&self, d: &mut Diary) {
        let read = |t: &str| {
            let mut new = d.clone();
            new.load(t).map(|_| new)
        };
        if let Some(new) = read_whole(&self.home.join("diary.txt"), read) {
            *d = new;
        }
    }
    pub fn save_diary(&self, d: &Diary) {
        write_whole(&self.home.join("diary.txt"), &d.save());
    }

    pub fn settings(&self) -> Settings {
        read_whole(&self.home.join("settings.txt"), |t| Some(Settings::read(t))).unwrap_or_else(|| Settings::read(""))
    }
    pub fn save_settings(&self, s: Settings) {
        write_whole(&self.home.join("settings.txt"), &s.write());
    }

    pub fn meals(&self) -> Meals {
        Meals::open(self.home.join("meals.txt"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_replaced_whole_or_not_at_all() {
        let d = std::env::temp_dir().join("blot-tests").join(format!("whole-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("mind.txt");
        write_whole(&p, "old");
        // A write that cannot even start leaves the old one as it was.
        std::fs::create_dir(d.join("mind.part")).unwrap();
        write_whole(&p, "new");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "old");
        std::fs::remove_dir(d.join("mind.part")).unwrap();
        write_whole(&p, "new");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "new");
        assert!(!d.join("mind.part").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn settings_come_back_for_every_shape() {
        for shape in shapes::all() {
            let s = Settings { calm: true, sound: false, talk: false, met: true, shape };
            assert_eq!(Settings::read(&s.write()), s);
        }
    }

    #[test]
    fn a_broken_save_falls_back_to_the_one_before() {
        let home = std::env::temp_dir().join("BlotTestSave");
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let store = Store { home: home.clone() };
        assert!(store.mind().is_none());
        let mut m = Mind::new(9, 1.0e9);
        m.pets = 41;
        store.save_mind(&m);
        m.pets = 42;
        store.save_mind(&m);
        assert_eq!(store.mind().unwrap().pets, 42);
        // What a dead battery leaves behind, then a file that never arrived.
        for damage in ["", "\0\0\0\0\0\0\0\0"] {
            std::fs::write(home.join("blot.txt"), damage).unwrap();
            assert_eq!(store.mind().unwrap().pets, 41, "{damage:?}");
        }
        std::fs::remove_file(home.join("blot.txt")).unwrap();
        assert_eq!(store.mind().unwrap().pets, 41);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn the_diary_survives_a_lost_mind_and_a_broken_file() {
        let home = std::env::temp_dir().join("BlotTestDiary");
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let store = Store { home: home.clone() };
        let mut d = Diary::default();
        store.read_diary(&mut d);
        assert_eq!(d.who(), "Blot");
        for name in ["Inky", "Sir Pudding"] {
            d.call_it(name);
            store.save_diary(&d);
        }
        let mut back = Diary::default();
        store.read_diary(&mut back);
        assert_eq!(back.who(), "Sir Pudding");
        std::fs::write(home.join("diary.txt"), "\0\0\0").unwrap();
        let mut back = Diary::default();
        store.read_diary(&mut back);
        assert_eq!(back.who(), "Inky");
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// The Mac version reads the same file.
    #[test]
    fn the_shape_is_one_line_with_its_full_name() {
        let s = Settings::read("calm off\nsound on\nshape Midnight cat\n");
        assert_eq!((s.sound, s.shape.name), (true, "Midnight cat"));
        assert_eq!(s.write(), "calm off\nsound on\ntalk on\nmet off\nshape Midnight cat\n");
    }

    #[test]
    fn missing_or_strange_settings_mean_plain_blot() {
        for text in ["", "shape\n", "shape Nobody\ncalm maybe\n", "calm off\nsound on\n", "\u{0}\u{1}garbage"] {
            let s = Settings::read(text);
            assert_eq!((s.calm, s.sound, s.talk, s.met, s.shape.name), (false, true, true, false, "Blot"), "{text:?}");
        }
        // Files from before there were shapes.
        assert!(Settings::read("calm on\nsound off\n").calm);
        assert!(Settings::read("calm on\nsound off\n").sound, "older ones wrote that down by themselves");
        for met in ["on", "off"] {
            assert!(!Settings::read(&format!("sound off\nmet {met}\n")).sound, "whoever turned it off keeps it off");
        }
    }
}
