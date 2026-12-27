//! Blot's own small files, all in one folder under AppData\Local\Blot.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

use blot_core::{shapes, Food, Mind, Shape, FOODS};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;

use crate::bin::{self, Bite, Verdict};

const KEEP_MEALS: usize = 60;

#[derive(Clone, Debug)]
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
    pub fn read(text: &str) -> Settings {
        let find = |key: &str| text.lines().filter_map(|l| l.split_once(' ')).find(|(k, _)| *k == key).map(|(_, v)| v.trim());
        Settings {
            calm: find("calm") == Some("on"),
            sound: find("sound") == Some("on"),
            shape: find("shape").and_then(shapes::named).unwrap_or(shapes::blot()),
        }
    }

    pub fn write(&self) -> String {
        let on = |b| if b { "on" } else { "off" };
        format!("calm {}\nsound {}\nshape {}\n", on(self.calm), on(self.sound), self.shape.name)
    }
}

pub struct Store {
    pub home: PathBuf,
}

fn write_whole(path: &Path, text: &str) {
    let part = path.with_extension("part");
    if std::fs::write(&part, text).is_ok() {
        let _ = std::fs::rename(&part, path);
    }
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
        Mind::load(&std::fs::read_to_string(self.home.join("blot.txt")).ok()?)
    }
    pub fn save_mind(&self, m: &Mind) {
        write_whole(&self.home.join("blot.txt"), &m.save());
    }

    pub fn settings(&self) -> Settings {
        Settings::read(&std::fs::read_to_string(self.home.join("settings.txt")).unwrap_or_default())
    }
    pub fn save_settings(&self, s: Settings) {
        write_whole(&self.home.join("settings.txt"), &s.write());
    }

    pub fn meals(&self) -> Vec<Meal> {
        let text = std::fs::read_to_string(self.home.join("meals.txt")).unwrap_or_default();
        let mut out: Vec<Meal> = Vec::new();
        for line in text.lines() {
            let p: Vec<&str> = line.split('\t').collect();
            let [when, food, bytes, from, bin] = p[..] else { continue };
            let (Ok(when), Ok(food), Ok(bytes)) = (when.parse::<u64>(), food.parse::<usize>(), bytes.parse()) else { continue };
            let bite = Bite { from: from.into(), bin: bin.into() };
            match out.last_mut().filter(|m| m.when == when) {
                Some(m) => m.bites.push(bite),
                None => out.push(Meal { when, food: *FOODS.get(food).unwrap_or(&Food::Other), bytes, bites: vec![bite] }),
            }
        }
        out
    }
    pub fn save_meals(&self, meals: &[Meal]) {
        let mut t = String::new();
        for m in &meals[meals.len().saturating_sub(KEEP_MEALS)..] {
            for b in &m.bites {
                t += &format!("{}\t{}\t{}\t{}\t{}\n", m.when, m.food as usize, m.bytes, b.from.display(), b.bin.display());
            }
        }
        write_whole(&self.home.join("meals.txt"), &t);
    }
}

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");

pub fn starts_with_windows() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, w!("Blot"), RRF_RT_REG_SZ, None, None, None) == ERROR_SUCCESS }
}

pub fn start_with_windows(on: bool) {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN, None, KEY_SET_VALUE, &mut key) != ERROR_SUCCESS {
            return;
        }
        if let (true, Ok(me)) = (on, std::env::current_exe()) {
            let text = bin::wide(format!("\"{}\"", me.display()));
            let raw: Vec<u8> = text.iter().flat_map(|c| c.to_le_bytes()).collect();
            let _ = RegSetValueExW(key, w!("Blot"), None, REG_SZ, Some(&raw));
        } else {
            let _ = RegDeleteValueW(key, w!("Blot"));
        }
        let _ = RegCloseKey(key);
    }
}

pub enum Job {
    Eat { paths: Vec<PathBuf>, sure: bool, when: u64 },
    Return(Meal),
}

pub enum Reply {
    Refused(String),
    Ask(Vec<PathBuf>),
    /// What went to the bin, and whether anything had to be left behind.
    Eaten { meal: Meal, left: usize },
    Returned { meal: Meal, still_gone: Vec<Bite> },
}

/// Files are handled away from the animation so it never stutters.
pub fn stomach() -> (Sender<Job>, Receiver<Reply>) {
    let (jobs, inbox) = channel::<Job>();
    let (out, replies) = channel();
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        }
        for job in inbox {
            let reply = match job {
                Job::Eat { paths, sure, when } => digest(paths, sure, when),
                Job::Return(meal) => {
                    let still_gone = meal.bites.iter().filter(|b| bin::restore(b).is_err()).cloned().collect();
                    Reply::Returned { meal, still_gone }
                }
            };
            if out.send(reply).is_err() {
                break;
            }
        }
    });
    (jobs, replies)
}

fn digest(paths: Vec<PathBuf>, sure: bool, when: u64) -> Reply {
    let (verdict, food, bytes) = bin::judge(&paths);
    match verdict {
        Verdict::No(why) => return Reply::Refused(why.into()),
        Verdict::AskTwice if !sure => return Reply::Ask(paths),
        _ => {}
    }
    let mut bites = Vec::new();
    let mut why = String::new();
    for p in &paths {
        match bin::recycle(p) {
            Ok(bin) => bites.push(Bite { from: p.clone(), bin }),
            Err(e) => why = e,
        }
    }
    if bites.is_empty() {
        return Reply::Refused(why);
    }
    let left = paths.len() - bites.len();
    Reply::Eaten { meal: Meal { when, food, bytes, bites }, left }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back_for_every_shape() {
        for shape in shapes::all() {
            let s = Settings { calm: true, sound: false, shape };
            assert_eq!(Settings::read(&s.write()), s);
        }
    }

    /// The Mac version reads the same file.
    #[test]
    fn the_shape_is_one_line_with_its_full_name() {
        let s = Settings::read("calm off\nsound on\nshape Midnight cat\n");
        assert_eq!((s.sound, s.shape.name), (true, "Midnight cat"));
        assert_eq!(s.write(), "calm off\nsound on\nshape Midnight cat\n");
    }

    #[test]
    fn missing_or_strange_settings_mean_plain_blot() {
        for text in ["", "shape\n", "shape Nobody\ncalm maybe\n", "calm off\nsound off\n", "\u{0}\u{1}garbage"] {
            let s = Settings::read(text);
            assert_eq!((s.calm, s.sound, s.shape.name), (false, false, "Blot"), "{text:?}");
        }
        // Files from before there were shapes.
        assert!(Settings::read("calm on\nsound off\n").calm);
    }
}
