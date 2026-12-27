//! Blot's own small files, all in one folder under AppData\Local\Blot.

use std::io::Write;
use std::path::{Path, PathBuf};

use blot_core::{shapes, Mind, Shape};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;

use crate::belly::Meals;
use crate::bin;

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

/// The old file stays whole until the new one is safely on the disk.
pub fn write_whole(path: &Path, text: &str) {
    let part = path.with_extension("part");
    let written = std::fs::File::create(&part).and_then(|mut f| {
        f.write_all(text.as_bytes())?;
        f.sync_all()
    });
    // A virus scanner may be looking at the old file for a moment.
    for _ in 0..5 {
        if written.is_err() || std::fs::rename(&part, path).is_ok() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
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

    pub fn meals(&self) -> Meals {
        Meals::open(self.home.join("meals.txt"))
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
