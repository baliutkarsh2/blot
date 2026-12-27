//! Starting with Windows. It is on from the first run. Once someone turns it off,
//! in the menu or in Task Manager, it stays off.

use std::path::{Path, PathBuf};

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;

use crate::bin::wide;

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
/// Where Task Manager keeps what it was told about each entry.
const APPROVED: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");

pub struct Login {
    name: HSTRING,
}

impl Login {
    pub fn new() -> Login {
        // A copy with a home of its own must not disturb the real entry.
        Login::named(if std::env::var_os("BLOT_HOME").is_some() { "Blot trial" } else { "Blot" })
    }

    fn named(name: &str) -> Login {
        Login { name: name.into() }
    }

    /// Only true if Windows really would start this very program.
    pub fn is_on(&self) -> bool {
        let me = std::env::current_exe().unwrap_or_default();
        self.saved().is_some_and(|p| same(&p, &me)) && !self.refused()
    }

    pub fn set(&self, on: bool) {
        if let (true, Ok(me)) = (on, std::env::current_exe()) {
            self.save(&me);
            self.remove(APPROVED);
        } else {
            self.remove(RUN);
        }
    }

    /// Runs at every start. `home` remembers that the first run is over.
    pub fn settle(&self, home: &Path) {
        if std::env::var_os("BLOT_HOME").is_some() {
            return;
        }
        self.settle_in(home);
    }

    fn settle_in(&self, home: &Path) {
        let Ok(me) = std::env::current_exe() else { return };
        let done = home.join("login.txt");
        let first = !done.exists();
        if first && std::fs::write(&done, "Starting with Windows has been set up once.\n").is_err() {
            return;
        }
        match self.saved() {
            None if first && !self.refused() => self.set(true),
            Some(old) if !is_right(&old, old.exists(), &me, &installed()) => self.save(&me),
            _ => {}
        }
    }

    /// The program that Windows would start.
    fn saved(&self) -> Option<PathBuf> {
        let mut buf = [0u16; 1024];
        let mut size = size_of_val(&buf) as u32;
        let r = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, RUN, &self.name, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut size))
        };
        let n = (size as usize / 2).saturating_sub(1);
        (r == ERROR_SUCCESS).then(|| program_in(&String::from_utf16_lossy(&buf[..n])))
    }

    fn refused(&self) -> bool {
        let mut buf = [0u8; 64];
        let mut size = buf.len() as u32;
        let r = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, APPROVED, &self.name, RRF_RT_REG_BINARY, None, Some(buf.as_mut_ptr().cast()), Some(&mut size))
        };
        // The first byte is odd for everything that has been switched off.
        r == ERROR_SUCCESS && size > 0 && buf[0] & 1 == 1
    }

    fn save(&self, program: &Path) {
        let line = wide(format!("\"{}\" --login", program.display()));
        let raw: Vec<u8> = line.iter().flat_map(|c| c.to_le_bytes()).collect();
        self.open(RUN, |key| unsafe {
            let _ = RegSetValueExW(key, &self.name, None, REG_SZ, Some(&raw));
        });
    }

    fn remove(&self, from: PCWSTR) {
        self.open(from, |key| unsafe {
            let _ = RegDeleteValueW(key, &self.name);
        });
    }

    fn open(&self, path: PCWSTR, f: impl FnOnce(HKEY)) {
        let mut key = HKEY::default();
        unsafe {
            if RegCreateKeyW(HKEY_CURRENT_USER, path, &mut key) == ERROR_SUCCESS {
                f(key);
                let _ = RegCloseKey(key);
            }
        }
    }
}

/// Where the installer puts it.
fn installed() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join(r"Programs\Blot")
}

fn program_in(line: &str) -> PathBuf {
    match line.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or("").into(),
        None => line.split(" --").next().unwrap_or("").trim().into(),
    }
}

fn same(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// An installed copy keeps its place. Otherwise the copy opened last is the one
/// to start, which also covers one that has been moved.
fn is_right(saved: &Path, exists: bool, me: &Path, installed: &Path) -> bool {
    same(saved, me) || (exists && saved.parent().is_some_and(|p| same(p, installed)))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Trial(Login, PathBuf);
    impl Trial {
        fn new(name: &str) -> Trial {
            let home = std::env::temp_dir().join(name);
            let _ = std::fs::remove_dir_all(&home);
            std::fs::create_dir_all(&home).unwrap();
            let t = Trial(Login::named(name), home);
            t.0.remove(RUN);
            t.0.remove(APPROVED);
            t
        }
        /// What Task Manager writes.
        fn task_manager(&self, on: bool) {
            let raw = [if on { 2u8 } else { 3 }, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8];
            self.0.open(APPROVED, |key| unsafe {
                assert_eq!(RegSetValueExW(key, &self.0.name, None, REG_BINARY, Some(&raw)), ERROR_SUCCESS);
            });
        }
    }
    impl Drop for Trial {
        fn drop(&mut self) {
            self.0.remove(RUN);
            self.0.remove(APPROVED);
            let _ = std::fs::remove_dir_all(&self.1);
        }
    }

    #[test]
    fn the_first_run_turns_it_on_and_only_the_first() {
        let t = Trial::new("BlotTestFirst");
        assert!(!t.0.is_on());
        t.0.settle_in(&t.1);
        assert!(t.0.is_on());
        assert_eq!(t.0.saved(), std::env::current_exe().ok());
        t.0.set(false);
        for _ in 0..3 {
            t.0.settle_in(&t.1);
            assert!(!t.0.is_on(), "it came back after being turned off");
        }
    }

    #[test]
    fn task_manager_has_the_last_word_until_the_menu_is_used() {
        let t = Trial::new("BlotTestTaskManager");
        t.0.settle_in(&t.1);
        t.task_manager(false);
        assert!(!t.0.is_on());
        t.0.settle_in(&t.1);
        assert!(!t.0.is_on());
        t.0.set(true);
        assert!(t.0.is_on());
        t.task_manager(true);
        assert!(t.0.is_on());
    }

    #[test]
    fn the_tick_is_only_for_this_program() {
        let t = Trial::new("BlotTestOther");
        t.0.save(Path::new(r"C:\Windows\notepad.exe"));
        assert!(!t.0.is_on());
        t.0.set(true);
        assert!(t.0.is_on());
    }

    #[test]
    fn a_moved_program_is_found_again_without_being_switched_back_on() {
        let t = Trial::new("BlotTestMoved");
        t.0.settle_in(&t.1);
        t.0.save(Path::new(r"C:\gone\Blot.exe"));
        t.task_manager(false);
        t.0.settle_in(&t.1);
        assert_eq!(t.0.saved(), std::env::current_exe().ok());
        assert!(!t.0.is_on());
    }

    #[test]
    fn the_installed_copy_keeps_its_place() {
        let home = Path::new(r"C:\Users\sam\AppData\Local\Programs\Blot");
        let (inside, other) = (home.join("Blot.exe"), PathBuf::from(r"D:\Downloads\Blot.exe"));
        assert!(is_right(&inside, true, &other, home));
        assert!(!is_right(&inside, false, &other, home));
        assert!(!is_right(&other, true, &inside, home));
        assert!(is_right(Path::new(r"d:\downloads\blot.EXE"), true, &other, home));
    }

    #[test]
    fn the_program_is_read_out_of_the_line() {
        for line in [r#""C:\a b\Blot.exe" --login"#, r#""C:\a b\Blot.exe""#, r"C:\a b\Blot.exe --login", r"C:\a b\Blot.exe"] {
            assert_eq!(program_in(line), Path::new(r"C:\a b\Blot.exe"), "{line}");
        }
    }
}
