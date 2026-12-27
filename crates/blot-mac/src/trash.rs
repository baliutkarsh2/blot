//! Everything that touches a real file. Files are only ever moved to the Trash,
//! by the one macOS call that can do nothing else.

use std::os::macos::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

use blot_core::Food;
use objc2::rc::{autoreleasepool, Retained};
use objc2_foundation::*;

use crate::rules::{self, Facts, Kind, Places, Verdict};
use crate::store::{user_home, Bite, Meal};

// From sys/stat.h. Locked by the person, or protected by macOS.
const LOCKED: u32 = 0x0000_0002 | 0x0000_0004 | 0x0002_0000 | 0x0008_0000 | 0x0010_0000;
const HIDDEN: u32 = 0x0000_8000;

pub enum Job {
    Eat { paths: Vec<PathBuf>, sure: bool, when: u64 },
    Return(Meal),
}

pub enum Reply {
    Refused(String),
    Ask(Vec<PathBuf>),
    /// What went to the Trash, and how much had to be left behind.
    Eaten { meal: Meal, left: usize },
    Returned { meal: Meal, still_gone: Vec<Bite> },
}

/// Files are handled away from the animation so it never stutters.
pub fn stomach() -> (Sender<Job>, Receiver<Reply>) {
    let (jobs, inbox) = channel::<Job>();
    let (out, replies) = channel();
    std::thread::spawn(move || {
        for job in inbox {
            let reply = autoreleasepool(|_| match job {
                Job::Eat { paths, sure, when } => digest(paths, sure, when),
                Job::Return(meal) => {
                    let still_gone = meal.bites.iter().filter(|b| restore(b).is_err()).cloned().collect();
                    Reply::Returned { meal, still_gone }
                }
            });
            if out.send(reply).is_err() {
                break;
            }
        }
    });
    (jobs, replies)
}

pub fn taste(paths: &[PathBuf]) -> Food {
    let first = paths.first().map(|p| (p.to_string_lossy(), p.is_dir()));
    rules::taste(first.as_ref().map(|(p, dir)| (p.as_ref(), *dir)))
}

fn digest(paths: Vec<PathBuf>, sure: bool, when: u64) -> Reply {
    let mut facts = Vec::with_capacity(paths.len());
    for p in &paths {
        match look_at(p) {
            Ok(f) => facts.push(f),
            Err(why) => return Reply::Refused(why.into()),
        }
    }
    let (verdict, bytes) = rules::judge(&facts, &places());
    match verdict {
        Verdict::No(why) => return Reply::Refused(why.into()),
        Verdict::AskTwice if !sure => return Reply::Ask(paths),
        _ => {}
    }
    let food = taste(&paths);
    let mut bites = Vec::new();
    let mut why = String::new();
    for p in &paths {
        match recycle(p) {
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

fn real(p: &Path) -> String {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.into()).to_string_lossy().into()
}

fn places() -> Places {
    let app = std::env::current_exe().unwrap_or_default();
    // The program sits three folders down inside Blot.app.
    let bundle = app.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).unwrap_or(&app);
    Places { home: real(&user_home()), temp: real(&std::env::temp_dir()), me: real(bundle) }
}

fn look_at(p: &Path) -> Result<Facts, &'static str> {
    let meta = std::fs::symlink_metadata(p).map_err(|_| "not there, or macOS will not let Blot see it")?;
    let real = std::fs::canonicalize(p).map_err(|_| "it cannot be read")?;
    let t = meta.file_type();
    let kind = match () {
        _ if t.is_symlink() => Kind::Link,
        _ if t.is_dir() => Kind::Folder,
        _ if t.is_file() => Kind::File,
        _ => Kind::Odd,
    };
    let dotted = p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
    let url = url(p).ok_or("its name cannot be read")?;
    let mut budget = 40_000;
    Ok(Facts {
        path: p.to_string_lossy().into(),
        real: real.to_string_lossy().into(),
        kind,
        hidden: dotted || meta.st_flags() & HIDDEN != 0,
        locked: meta.st_flags() & LOCKED != 0,
        local: is_local(&url),
        has_trash: has_trash(&url),
        bytes: weigh(p, &mut budget),
    })
}

fn weigh(p: &Path, budget: &mut usize) -> Option<u64> {
    let m = std::fs::symlink_metadata(p).ok()?;
    if !m.is_dir() {
        return Some(m.len());
    }
    let mut total = 0;
    for e in std::fs::read_dir(p).ok()?.flatten() {
        *budget = budget.checked_sub(1)?;
        total += weigh(&e.path(), budget)?;
    }
    Some(total)
}

fn url(p: &Path) -> Option<Retained<NSURL>> {
    if p.is_dir() {
        NSURL::from_directory_path(p)
    } else {
        NSURL::from_file_path(p)
    }
}

fn is_local(url: &NSURL) -> bool {
    let mut value = None;
    let ok = unsafe { url.getResourceValue_forKey_error(&mut value, NSURLVolumeIsLocalKey) };
    ok.is_ok() && value.and_then(|v| v.downcast::<NSNumber>().ok()).is_some_and(|n| n.as_bool())
}

/// Asks where the Trash for this file would be. Only a clear answer that the disk
/// has none counts, since a new disk may simply not have needed one yet.
fn has_trash(url: &NSURL) -> bool {
    let answer = NSFileManager::defaultManager()
        .URLForDirectory_inDomain_appropriateForURL_create_error(
            NSSearchPathDirectory::TrashDirectory,
            NSSearchPathDomainMask::UserDomainMask,
            Some(url),
            false,
        );
    !matches!(answer, Err(e) if e.code() == NSFeatureUnsupportedError)
}

/// Moves one thing to the Trash and returns where it is now. If macOS cannot do
/// that it fails and leaves the file alone. It never deletes instead.
fn recycle(p: &Path) -> Result<PathBuf, String> {
    let url = url(p).ok_or("its name cannot be read")?;
    let mut now = None;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, Some(&mut now))
        .map_err(|e| e.localizedDescription().to_string())?;
    // It is in the Trash either way. Without an address it can still be put back
    // by hand, so remember its usual one.
    let usual = || user_home().join(".Trash").join(p.file_name().unwrap_or_default());
    Ok(now.and_then(|u: Retained<NSURL>| u.to_file_path()).unwrap_or_else(usual))
}

/// Puts something back where it came from. If the name has been taken since, it
/// gets a number, and nothing is ever replaced.
fn restore(b: &Bite) -> Result<PathBuf, String> {
    let (Some(dir), Some(name)) = (b.from.parent(), b.from.file_name()) else {
        return Err("it has no home".into());
    };
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let taken = |n: &str| std::fs::symlink_metadata(dir.join(n)).is_ok();
    let name = rules::free_name(&name.to_string_lossy(), taken).ok_or("no free name")?;
    let to = dir.join(name);
    let from = url(&b.bin).ok_or("its name cannot be read")?;
    let target = NSURL::from_file_path(&to).ok_or("its name cannot be read")?;
    NSFileManager::defaultManager()
        .moveItemAtURL_toURL_error(&from, &target)
        .map_err(|e| e.localizedDescription().to_string())?;
    Ok(to)
}

/// True only when it is certainly gone. macOS may refuse to answer questions
/// about the Trash, and a refusal does not mean the file is missing.
pub fn gone(b: &Bite) -> bool {
    matches!(b.bin.try_exists(), Ok(false))
}
