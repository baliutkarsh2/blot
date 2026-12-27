//! macOS can forbid an app to take things out of the Trash, even what it has put
//! there itself. So for as long as a click on his belly counts, an instant copy of
//! the meal waits in his own folder. On the disks that Macs use it takes no room.

use super::*;

const KEPT: Duration = Duration::from_secs(60);
/// Copying a folder with more in it than this would take longer than a blink.
const MANY: usize = 3_000;

unsafe extern "C" {
    fn clonefile(from: *const c_char, to: *const c_char, flags: u32) -> i32;
}
const CLONE_NOFOLLOW: u32 = 1;

pub struct Belly {
    dir: PathBuf,
    held: Vec<(Bite, PathBuf, Instant)>,
    count: u32,
}

impl Belly {
    /// Whatever a sudden stop left behind is cleared away first.
    pub fn new(dir: PathBuf) -> Belly {
        let mut b = Belly { dir, held: Vec::new(), count: 0 };
        b.empty();
        b
    }

    /// Copies something before it goes to the Trash. Not every disk can do that.
    pub fn copy(&mut self, p: &Path) -> Option<PathBuf> {
        let mut scale = Scale { left: MANY, far: false };
        scale.weigh(p)?;
        std::fs::create_dir_all(&self.dir).ok()?;
        self.count += 1;
        let to = self.dir.join(self.count.to_string());
        let (a, b) = (c_path(p).ok()?, c_path(&to).ok()?);
        (unsafe { clonefile(a.as_ptr(), b.as_ptr(), CLONE_NOFOLLOW) } == 0).then_some(to)
    }

    pub fn hold(&mut self, bite: &Bite, copy: PathBuf) {
        self.held.push((bite.clone(), copy, Instant::now() + KEPT));
    }

    pub fn find(&self, b: &Bite) -> Option<&Path> {
        self.held.iter().find(|(bite, ..)| bite == b).map(|(_, copy, _)| copy.as_path())
    }

    /// How long until something in here is too old.
    pub fn wait(&self) -> Option<Duration> {
        self.held.iter().map(|(.., until)| until.saturating_duration_since(Instant::now())).min()
    }

    /// Lets go of the copies this is true for.
    pub fn forget(&mut self, done: impl Fn(&Bite, Instant) -> bool) {
        self.held.retain(|(bite, copy, until)| {
            let out = done(bite, *until);
            if out {
                clear(copy);
            }
            !out
        });
    }

    pub fn empty(&mut self) {
        self.held.clear();
        // Never through a link, wherever that may lead.
        if std::fs::symlink_metadata(&self.dir).is_ok_and(|m| m.is_dir()) {
            clear(&self.dir);
        }
    }
}

/// Removes one of the copies made here.
pub fn clear(p: &Path) {
    let gone = || match std::fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(p).is_ok(),
        Ok(_) => std::fs::remove_file(p).is_ok(),
        Err(_) => true,
    };
    if !gone() {
        // Something inside a folder was locked, and so is its copy.
        for (what, how) in [("/usr/bin/chflags", "nouchg,nouappnd"), ("/bin/chmod", "u+rwX")] {
            let _ = Command::new(what).args(["-R", how]).arg(p).output();
        }
        gone();
    }
}
