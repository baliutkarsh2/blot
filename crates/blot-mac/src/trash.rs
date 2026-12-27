//! Everything that touches a real file. Files are only ever moved to the Trash,
//! by the one macOS call that can do nothing else.

use std::ffi::{c_char, CString};
use std::io::{Error, ErrorKind};
use std::os::macos::fs::MetadataExt;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use blot_core::Food;
use objc2::rc::{autoreleasepool, Retained};
use objc2_foundation::*;

use crate::rules::{self, Facts, Kind, Outcome, Places, Verdict};
use crate::store::{user_home, Bite, Pantry};

mod belly;
use belly::Belly;

// From sys/stat.h. Locked by the person, or protected by macOS.
const LOCKED: u32 = 0x0000_0002 | 0x0000_0004 | 0x0002_0000 | 0x0008_0000 | 0x0010_0000;
const HIDDEN: u32 = 0x0000_8000;
/// Only the name is here. The rest is in iCloud or a service like it.
const DATALESS: u32 = 0x4000_0000;

unsafe extern "C" {
    fn renamex_np(from: *const c_char, to: *const c_char, flags: u32) -> i32;
}
/// Fail if the new name is taken.
const RENAME_EXCL: u32 = 4;

pub enum Job {
    Eat { paths: Vec<PathBuf>, sure: bool, when: u64 },
    Return { when: u64 },
}

pub enum Reply {
    Refused(String),
    Ask(Vec<PathBuf>),
    Eaten { when: u64, food: Food, bytes: u64, note: Option<String> },
    Returned(Homecoming),
}

/// How giving a meal back went.
#[derive(Default)]
pub struct Homecoming {
    /// At least one thing is back.
    pub any: bool,
    pub note: Option<String>,
    /// Worth showing in Finder, because it is not where the person would look.
    pub show: Vec<PathBuf>,
}

/// Files are handled on a thread of their own so the animation never stutters.
pub struct Stomach {
    jobs: Option<Sender<Job>>,
    replies: Receiver<Reply>,
    /// Set when Blot has to leave. The file in hand is finished and no other begun.
    leaving: Arc<AtomicBool>,
}

impl Stomach {
    pub fn new(pantry: Pantry) -> Stomach {
        let (jobs, inbox) = channel::<Job>();
        let (out, replies) = channel();
        let leaving = Arc::new(AtomicBool::new(false));
        let stop = leaving.clone();
        std::thread::spawn(move || {
            let mut belly = Belly::new(pantry.belly());
            loop {
                let next = match belly.wait() {
                    Some(t) => inbox.recv_timeout(t),
                    None => inbox.recv().map_err(|_| RecvTimeoutError::Disconnected),
                };
                let reply = match next {
                    Ok(job) => autoreleasepool(|_| match job {
                        Job::Eat { paths, sure, when } => digest(paths, sure, when, &pantry, &mut belly, &stop),
                        Job::Return { when } => bring_back(when, &pantry, &mut belly, &stop),
                    }),
                    Err(RecvTimeoutError::Timeout) => {
                        belly.forget(|_, until| until <= Instant::now());
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                };
                if out.send(reply).is_err() {
                    break;
                }
            }
            belly.empty();
        });
        Stomach { jobs: Some(jobs), replies, leaving }
    }

    pub fn send(&self, job: Job) {
        if let Some(j) = &self.jobs {
            let _ = j.send(job);
        }
    }

    pub fn reply(&self) -> Option<Reply> {
        self.replies.try_recv().ok()
    }

    /// Waits for the file in hand, but not for ever.
    pub fn finish(&mut self, longest: Duration) {
        self.leaving.store(true, Ordering::SeqCst);
        self.jobs = None;
        let end = Instant::now() + longest;
        while self.replies.recv_timeout(end.saturating_duration_since(Instant::now())).is_ok() {}
    }
}

pub fn taste(paths: &[PathBuf]) -> Food {
    let first = paths.first().map(|p| (p.to_string_lossy(), p.is_dir()));
    rules::taste(first.as_ref().map(|(p, dir)| (p.as_ref(), *dir)))
}

fn name(p: &Path) -> String {
    p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into()
}

fn digest(dropped: Vec<PathBuf>, sure: bool, when: u64, pantry: &Pantry, belly: &mut Belly, stop: &AtomicBool) -> Reply {
    let no = |why: &str| Reply::Refused(format!("He left that alone, {why}"));
    let paths = rules::outermost(&dropped);
    let mut facts = Vec::with_capacity(paths.len());
    for p in &paths {
        match look_at(p) {
            Ok(f) => facts.push(f),
            Err(why) => return no(why),
        }
    }
    let (verdict, bytes) = rules::judge(&facts, &places());
    match verdict {
        Verdict::No(why) => return no(why),
        Verdict::AskTwice if !sure => return Reply::Ask(dropped),
        _ => {}
    }
    let food = taste(&paths);
    let when = pantry.fresh(when);
    let mut o = Outcome::default();
    for (n, p) in paths.iter().enumerate() {
        if stop.load(Ordering::SeqCst) {
            (o.left, o.why) = (o.left + paths.len() - n, "he had to go".into());
            break;
        }
        let copy = belly.copy(p);
        let done = recycle(p);
        match (&done, copy) {
            (Ok(Some(bite)), Some(copy)) => belly.hold(bite, copy),
            // macOS said no and the thing is gone all the same, so it gets its copy back.
            (Err(_), Some(copy)) if missing(p) && move_to_free(&copy, p).is_ok() => {}
            (_, Some(copy)) => belly::clear(&copy),
            _ => {}
        }
        match done {
            Ok(Some(bite)) => {
                pantry.add(when, food, bytes, bite);
                o.eaten += 1;
            }
            Ok(None) => o.loose.push(name(p)),
            Err(_) if missing(p) => o.lost.push(name(p)),
            Err(why) => (o.left, o.why) = (o.left + 1, why),
        }
    }
    pantry.tidy();
    match o.eaten + o.loose.len() {
        0 => Reply::Refused(o.note().unwrap_or_default()),
        _ => Reply::Eaten { when, food, bytes, note: o.note() },
    }
}

fn real(p: &Path) -> String {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.into()).to_string_lossy().into()
}

/// Blot.app itself, or the bare program when it runs without one.
pub fn bundle() -> PathBuf {
    let app = std::env::current_exe().unwrap_or_default();
    app.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).unwrap_or(&app).into()
}

fn places() -> Places {
    Places { home: real(&user_home()), temp: real(&std::env::temp_dir()), me: real(&bundle()) }
}

fn missing(p: &Path) -> bool {
    matches!(std::fs::symlink_metadata(p), Err(e) if e.kind() == ErrorKind::NotFound)
}

fn look_at(p: &Path) -> Result<Facts, &'static str> {
    let path = p.to_str().ok_or("its name cannot be read")?;
    let meta = std::fs::symlink_metadata(p).map_err(|_| "it is not there, or macOS will not let Blot see it")?;
    let real = std::fs::canonicalize(p).map_err(|_| "it cannot be read")?;
    let t = meta.file_type();
    let kind = match () {
        _ if t.is_symlink() => Kind::Link,
        _ if t.is_dir() => Kind::Folder,
        _ if t.is_file() => Kind::File,
        _ => Kind::Odd,
    };
    let dotted = name(p).starts_with('.');
    let url = url(p).ok_or("its name cannot be read")?;
    let mut scale = Scale { left: 40_000, far: false };
    let bytes = scale.weigh(p);
    Ok(Facts {
        path: path.into(),
        real: real.to_string_lossy().into(),
        kind,
        hidden: dotted || meta.st_flags() & HIDDEN != 0,
        locked: meta.st_flags() & LOCKED != 0,
        local: volume_says(&url, unsafe { NSURLVolumeIsLocalKey }) == Some(true),
        far: scale.far,
        bytes,
    })
}

struct Scale {
    left: usize,
    far: bool,
}

impl Scale {
    fn weigh(&mut self, p: &Path) -> Option<u64> {
        let m = std::fs::symlink_metadata(p).ok()?;
        if m.st_flags() & DATALESS != 0 {
            // Looking inside would make macOS download it.
            self.far = true;
            return Some(0);
        }
        if !m.is_dir() {
            return Some(m.len());
        }
        let mut total = 0;
        for e in std::fs::read_dir(p).ok()? {
            self.left = self.left.checked_sub(1)?;
            total += self.weigh(&e.ok()?.path())?;
        }
        Some(total)
    }
}

fn url(p: &Path) -> Option<Retained<NSURL>> {
    if p.is_dir() {
        NSURL::from_directory_path(p)
    } else {
        NSURL::from_file_path(p)
    }
}

fn volume_says(url: &NSURL, key: &NSURLResourceKey) -> Option<bool> {
    let mut value = None;
    unsafe { url.getResourceValue_forKey_error(&mut value, key) }.ok()?;
    Some(value?.downcast::<NSNumber>().ok()?.as_bool())
}

/// False while Blot still sits in the disk image it came in, or in the read only
/// copy that macOS makes of an app that was never moved out of Downloads.
pub fn at_home() -> bool {
    let me = bundle();
    let odd = me.components().any(|c| c.as_os_str() == "AppTranslocation");
    !odd && url(&me).and_then(|u| volume_says(&u, unsafe { NSURLVolumeIsReadOnlyKey })) == Some(false)
}

/// The moment something was made. It stays the same when the thing is moved.
fn made(p: &Path) -> Option<u64> {
    let m = std::fs::symlink_metadata(p).ok()?;
    let at = m.st_birthtime().checked_mul(1_000_000_000)?.checked_add(m.st_birthtime_nsec())?;
    u64::try_from(at).ok().filter(|t| *t > 0)
}

/// Moves one thing to the Trash and says where it is now, if macOS told. If macOS
/// cannot do that it fails and leaves the file alone. It never deletes instead.
/// Asking beforehand is no use, since macOS says that sticks have no Trash and then
/// makes one on them.
fn recycle(p: &Path) -> Result<Option<Bite>, String> {
    let url = url(p).ok_or("its name cannot be read")?;
    let made = made(p).unwrap_or(0);
    let mut now = None;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, Some(&mut now))
        .map_err(|e| match e.code() {
            c if c == NSFeatureUnsupportedError => "on a disk without a Trash".into(),
            _ => e.localizedDescription().to_string(),
        })?;
    let bin = now.and_then(|u: Retained<NSURL>| u.to_file_path());
    Ok(bin.map(|bin| Bite { from: p.into(), bin, made }))
}

#[derive(Debug)]
enum Stuck {
    /// Taken out or emptied since.
    Gone,
    Held(String),
}

fn bring_back(when: u64, pantry: &Pantry, belly: &mut Belly, stop: &AtomicBool) -> Reply {
    let mut h = Homecoming::default();
    let Some(meal) = pantry.find(when) else {
        h.note = Some("That is no longer in the Trash".into());
        return Reply::Returned(h);
    };
    let mut say = Vec::new();
    for b in &meal.bites {
        let done = restore(b, belly, stop);
        if !matches!(done, Err(Stuck::Held(_))) {
            // Written down at once, like everything that happens to a file.
            pantry.cross_out(|x| x == b);
            belly.forget(|x, _| x == b);
        }
        match done {
            Ok((to, copied)) => {
                h.any = true;
                if copied {
                    say.push(format!("{} is back, and a copy of it stays in the Trash", name(&to)));
                }
                if to != b.from {
                    say.push(format!("{} came back as {}, because its name was taken", name(&b.from), name(&to)));
                    h.show.push(to);
                }
            }
            Err(Stuck::Gone) => say.push(format!("{} is no longer in the Trash", name(&b.from))),
            Err(Stuck::Held(why)) => {
                say.push(format!("{} is still in the Trash, {why}", name(&b.from)));
                h.show.push(b.bin.clone());
            }
        }
    }
    h.note = match say.len() {
        0 => None,
        1 => say.pop(),
        n => say.pop().map(|last| format!("{last}, and {} more like it", n - 1)),
    };
    Reply::Returned(h)
}

/// Puts something back where it came from. If the name has been taken since, it
/// gets a number, and nothing is ever replaced. True if a copy stays in the Trash.
fn restore(b: &Bite, belly: &Belly, stop: &AtomicBool) -> Result<(PathBuf, bool), Stuck> {
    let held = |why: &str| Stuck::Held(why.into());
    match still_there(b) {
        Some(true) | None => {}
        Some(false) => return Err(if trash_is_here(b) { Stuck::Gone } else { held("on a disk that is not plugged in") }),
    }
    let dir = b.from.parent().ok_or_else(|| held("because it has no folder to go to"))?;
    std::fs::create_dir_all(dir).map_err(|_| held("because its folder cannot be made again"))?;
    let old = b.from.file_name().and_then(|n| n.to_str()).ok_or_else(|| held("because its name cannot be read"))?;
    for n in rules::names(old) {
        let to = dir.join(n);
        match move_to_free(&b.bin, &to) {
            Ok(()) => return Ok((to, false)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) if e.kind() == ErrorKind::PermissionDenied => return way_round(b, dir, old, belly, stop),
            Err(_) => return Err(held("because it could not be moved")),
        }
    }
    Err(held("because there is no free name for it"))
}

/// For when macOS will not let Blot take it out of the Trash himself.
fn way_round(b: &Bite, dir: &Path, old: &str, belly: &Belly, stop: &AtomicBool) -> Result<(PathBuf, bool), Stuck> {
    let stuck = || Stuck::Held("because macOS did not let Blot take it out. Right click it there and press Put Back".into());
    let free = |name: &str| rules::names(name).map(|n| dir.join(n)).find(|p| missing(p)).ok_or_else(stuck);
    let to = free(old)?;
    if belly.find(b).is_some_and(|copy| move_to_free(copy, &to).is_ok()) {
        return Ok((to, true));
    }
    // Finder keeps the name it has in the Trash, and gives up if that one is taken.
    let straight = to.file_name() == b.bin.file_name();
    let place = if straight { dir.to_path_buf() } else { free("Back from the Trash")? };
    if !straight {
        std::fs::create_dir(&place).map_err(|_| stuck())?;
    }
    let said = ask_finder(&name(&b.bin), &place, stop);
    let got = place.join(name(&b.bin));
    let unknown = said.is_err_and(|why| why.contains("(-1728)"));
    let done = match still_there(&Bite { bin: got.clone(), ..b.clone() }) {
        Some(true) if straight => Ok((got, false)),
        Some(true) => free(old).and_then(|to| move_to_free(&got, &to).map(|_| (to, false)).map_err(|_| stuck())),
        _ if still_there(b) == Some(false) || unknown && still_there(b).is_none() => Err(Stuck::Gone),
        _ => Err(stuck()),
    };
    if !straight {
        // Finder likes to leave a note of its own in there.
        let _ = std::fs::remove_file(place.join(".DS_Store"));
        let _ = std::fs::remove_dir(&place);
    }
    done
}

// Finder needs a moment to notice what has just been thrown away, and it loses count
// when something else is thrown away meanwhile. It shows the Trash of every disk as
// one, so a name in there can mean two different things.
const PUT_BACK: &str = r#"on run {thing, place}
    with timeout of 100 seconds
        tell application "Finder"
            set found to 0
            repeat 14 times
                try
                    set found to count (items of trash whose name is thing)
                    if found > 0 then exit repeat
                on error why number code
                    if code is not -1728 and code is not -1719 then error why number code
                end try
                delay 0.3
            end repeat
            if found > 1 then error "There is more than one of these." number 9001
            if found is 0 and (exists item thing of trash) then error "Finder is too busy." number 9002
            move item thing of trash to (POSIX file place as alias)
        end tell
    end timeout
end run"#;

/// Finder may always open the Trash. The first time, macOS asks whether Blot may
/// talk to it. Nobody has to answer, so this does not wait for ever.
fn ask_finder(thing: &str, place: &Path, stop: &AtomicBool) -> Result<(), String> {
    let sad = |e: Error| e.to_string();
    let mut ask = Command::new("/usr/bin/osascript");
    // What is a colon on the disk is a slash in Finder.
    ask.args(["-e", PUT_BACK, "--", &thing.replace(':', "/")]).arg(place);
    let mut asked = ask.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(sad)?;
    let end = Instant::now() + Duration::from_secs(150);
    while asked.try_wait().map_err(sad)?.is_none() {
        if stop.load(Ordering::SeqCst) || Instant::now() > end {
            let _ = asked.kill();
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    let r = asked.wait_with_output().map_err(sad)?;
    r.status.success().then_some(()).ok_or_else(|| String::from_utf8_lossy(&r.stderr).into())
}

fn c_path(p: &Path) -> std::io::Result<CString> {
    CString::new(p.as_os_str().as_bytes()).map_err(Error::from)
}

/// The Macs that can be borrowed for testing leave the Trash open, so a test can
/// ask for one that is guarded.
#[cfg(any(test, feature = "puppet"))]
fn guard(from: &Path) -> std::io::Result<()> {
    let shut = std::env::var_os("BLOT_GUARD").is_some() || GUARDED.get();
    let inside = from.components().any(|c| c.as_os_str() == ".Trash");
    if shut && inside { Err(ErrorKind::PermissionDenied.into()) } else { Ok(()) }
}
#[cfg(any(test, feature = "puppet"))]
thread_local!(static GUARDED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
#[cfg(not(any(test, feature = "puppet")))]
fn guard(_: &Path) -> std::io::Result<()> {
    Ok(())
}

/// A move that fails if the name is taken, decided by the disk itself.
fn move_to_free(from: &Path, to: &Path) -> std::io::Result<()> {
    guard(from)?;
    let (a, b) = (c_path(from)?, c_path(to)?);
    if unsafe { renamex_np(a.as_ptr(), b.as_ptr(), RENAME_EXCL) } == 0 {
        return Ok(());
    }
    let e = Error::last_os_error();
    // Disks that came from other computers may not know this kind of move.
    const EINVAL: i32 = 22;
    const ENOTSUP: i32 = 45;
    if !matches!(e.raw_os_error(), Some(EINVAL | ENOTSUP)) {
        return Err(e);
    }
    if !missing(to) {
        return Err(ErrorKind::AlreadyExists.into());
    }
    // This one also refuses to replace anything.
    let (from, to) = (url(from), NSURL::from_file_path(to));
    let (Some(from), Some(to)) = (from, to) else { return Err(ErrorKind::InvalidInput.into()) };
    NSFileManager::defaultManager().moveItemAtURL_toURL_error(&from, &to).map_err(|e| Error::other(e.localizedDescription().to_string()))
}

/// Whether the very thing Blot ate is still in the Trash. None when macOS will
/// not say, which does not mean that it is missing.
fn still_there(b: &Bite) -> Option<bool> {
    match std::fs::symlink_metadata(&b.bin) {
        Ok(_) => Some(b.made == 0 || made(&b.bin).is_none_or(|m| m == b.made)),
        Err(e) if e.kind() == ErrorKind::NotFound => Some(false),
        Err(_) => None,
    }
}

fn trash_is_here(b: &Bite) -> bool {
    b.bin.parent().is_some_and(|t| !missing(t))
}

/// Certainly gone, so the list can forget it.
pub fn gone(b: &Bite) -> bool {
    still_there(b) == Some(false) && trash_is_here(b)
}

/// On a disk that is not plugged in right now.
pub fn away(b: &Bite) -> bool {
    !trash_is_here(b)
}

#[cfg(test)]
mod tests;
