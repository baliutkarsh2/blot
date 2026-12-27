//! These use the real Trash, with files made here and taken out again.

use super::*;
use crate::store::Store;

struct Desk {
    dir: PathBuf,
    pantry: Pantry,
    belly: std::cell::RefCell<Belly>,
    go: AtomicBool,
}

impl Desk {
    fn new(name: &str) -> Desk {
        Desk::at(user_home().join(format!("Blot test {name} {}", std::process::id())))
    }
    fn at(dir: PathBuf) -> Desk {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let home = std::env::temp_dir().join(format!("blot {}", dir.file_name().unwrap().to_string_lossy()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let pantry = Store { home }.pantry();
        Desk { dir, belly: Belly::new(pantry.belly()).into(), pantry, go: AtomicBool::new(false) }
    }
    fn file(&self, name: &str, text: &str) -> PathBuf {
        let p = self.dir.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, text).unwrap();
        p
    }
    fn eat(&self, paths: &[PathBuf], sure: bool) -> Reply {
        digest(paths.to_vec(), sure, 1, &self.pantry, &mut self.belly.borrow_mut(), &self.go)
    }
    /// Eats and says which meal it became.
    fn ate(&self, paths: &[PathBuf]) -> u64 {
        match self.eat(paths, true) {
            Reply::Eaten { when, note, .. } => {
                assert_eq!(note, None);
                when
            }
            Reply::Refused(why) => panic!("{why}"),
            _ => panic!("it did something else"),
        }
    }
    fn back(&self, when: u64) -> Homecoming {
        match bring_back(when, &self.pantry, &mut self.belly.borrow_mut(), &self.go) {
            Reply::Returned(h) => h,
            _ => unreachable!(),
        }
    }
    fn refuses(&self, p: &Path) {
        assert!(matches!(self.eat(&[p.into()], true), Reply::Refused(_)), "{p:?}");
        assert!(!missing(p));
        assert!(self.pantry.all().is_empty());
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        for b in self.pantry.all().iter().flat_map(|m| &m.bites) {
            let _ = std::fs::remove_file(&b.bin).or_else(|_| std::fs::remove_dir_all(&b.bin));
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn run(what: &str, with: &[&str]) {
    let mut r = Command::new(what).args(with).output().unwrap();
    // A disk image can be busy for a moment.
    for _ in 0..if what == "hdiutil" { 8 } else { 0 } {
        if r.status.success() {
            break;
        }
        std::thread::sleep(Duration::from_secs(1));
        r = Command::new(what).args(with).output().unwrap();
    }
    assert!(r.status.success(), "{what} {with:?} {}", String::from_utf8_lossy(&r.stderr));
}

#[test]
fn files_come_back_exactly_as_they_were() {
    let d = Desk::new("round");
    for name in ["plain.txt", "spa ces.txt", "e\u{301}te\u{301}.txt", "\u{e9}t\u{e9} 2.txt", "🐙.txt", "tab\there.txt", "two\nlines.txt", "end.", "end "] {
        let p = d.file(name, name);
        run("xattr", &["-w", "dev.ubali.test", "kept", p.to_str().unwrap()]);
        run("chmod", &["640", p.to_str().unwrap()]);
        let before = std::fs::metadata(&p).unwrap();
        let when = d.ate(&[p.clone()]);
        assert!(missing(&p), "{name}");
        let bite = d.pantry.find(when).unwrap().bites.remove(0);
        assert!(bite.bin.to_string_lossy().contains(".Trash"), "{bite:?}");
        assert!(!missing(&bite.bin) && !gone(&bite) && !away(&bite));

        let h = d.back(when);
        assert!(h.any && h.note.is_none() && h.show.is_empty(), "{:?}", h.note);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), name);
        let after = std::fs::metadata(&p).unwrap();
        assert_eq!((before.st_mode(), before.st_ino(), before.st_mtime()), (after.st_mode(), after.st_ino(), after.st_mtime()));
        run("xattr", &["-p", "dev.ubali.test", p.to_str().unwrap()]);
        assert!(std::fs::read_dir(&d.dir).unwrap().flatten().any(|e| e.file_name() == p.file_name().unwrap()), "{name}");
        assert!(d.pantry.find(when).is_none() && missing(&bite.bin));
    }
}

/// What a normal Mac may do, unlike the ones these tests run on.
#[test]
fn a_guarded_trash_cannot_keep_a_meal_from_coming_back() {
    let d = Desk::new("guarded");
    GUARDED.set(true);
    let p = d.file("letter.txt", "dear you");
    run("xattr", &["-w", "dev.ubali.test", "kept", p.to_str().unwrap()]);
    run("chmod", &["640", p.to_str().unwrap()]);
    d.file("box/deep/a.txt", "a");
    let before = std::fs::metadata(&p).unwrap();
    for (p, inside) in [(p.clone(), p.clone()), (d.dir.join("box"), d.dir.join("box/deep/a.txt"))] {
        let text = std::fs::read_to_string(&inside).unwrap();
        let when = d.ate(&[p.clone()]);
        let bin = d.pantry.find(when).unwrap().bites.remove(0).bin;
        assert!(missing(&p) && !missing(&bin));
        let h = d.back(when);
        assert!(h.any && h.show.is_empty() && h.note.unwrap().contains("a copy of it stays"));
        assert_eq!(std::fs::read_to_string(&inside).unwrap(), text);
        // It really did come out of his belly, and nothing is left in there.
        assert!(!missing(&bin) && d.pantry.find(when).is_none());
        assert_eq!(std::fs::read_dir(d.pantry.belly()).unwrap().count(), 0);
        let _ = std::fs::remove_file(&bin).or_else(|_| std::fs::remove_dir_all(&bin));
    }
    let after = std::fs::metadata(&p).unwrap();
    assert_eq!((before.st_mode(), before.st_mtime(), before.st_birthtime()), (after.st_mode(), after.st_mtime(), after.st_birthtime()));
    run("xattr", &["-p", "dev.ubali.test", p.to_str().unwrap()]);
}

#[test]
fn finder_brings_back_an_older_meal_from_a_guarded_trash() {
    let d = Desk::new("finder");
    for name in ["old letter.txt", "it's \"odd\" 🐙.txt", "10:30.txt", "-e", "old box"] {
        let p = if name == "old box" { d.file("old box/in.txt", name).parent().unwrap().into() } else { d.file(name, name) };
        let was = std::fs::metadata(&p).unwrap().st_ino();
        let when = d.ate(&[p.clone()]);
        let bin = d.pantry.find(when).unwrap().bites.remove(0).bin;
        d.belly.borrow_mut().empty();
        GUARDED.set(true);
        let h = d.back(when);
        assert!(h.any && h.note.is_none(), "{name} {:?}", h.note);
        assert!(missing(&bin) && std::fs::metadata(&p).unwrap().st_ino() == was, "{name}");
        // Its name is taken now, and it still replaces nothing.
        let when = d.ate(&[p.clone()]);
        d.file(name, "somebody else");
        d.belly.borrow_mut().empty();
        let h = d.back(when);
        assert!(h.any && h.note.as_ref().unwrap().contains("its name was taken"), "{name} {:?}", h.note);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "somebody else");
        assert!(std::fs::metadata(&h.show[0]).unwrap().st_ino() == was);
        std::fs::remove_file(&p).unwrap();
        std::fs::remove_file(&h.show[0]).or_else(|_| std::fs::remove_dir_all(&h.show[0])).unwrap();
        let left: Vec<_> = std::fs::read_dir(&d.dir).unwrap().flatten().map(|e| e.file_name()).filter(|n| n != ".DS_Store").collect();
        assert!(left.is_empty(), "{name} {left:?}");
    }
    // Emptied in the meantime, and Finder can tell.
    let when = d.ate(&[d.file("gone.txt", "x")]);
    std::fs::remove_file(d.pantry.find(when).unwrap().bites.remove(0).bin).unwrap();
    d.belly.borrow_mut().empty();
    assert!(!d.back(when).any && d.pantry.find(when).is_none());
}

#[test]
fn nothing_stays_in_his_belly_for_long() {
    let d = Desk::new("belly");
    let inside = d.file("box/locked.txt", "x");
    run("chflags", &["uchg", inside.to_str().unwrap()]);
    let when = d.ate(&[d.dir.join("box"), d.file("a.txt", "a")]);
    let there = || std::fs::read_dir(d.pantry.belly()).map_or(0, |r| r.count());
    assert_eq!(there(), 2);
    assert!(d.belly.borrow().wait().is_some_and(|t| t < Duration::from_secs(61)));
    d.belly.borrow_mut().forget(|_, until| until <= Instant::now());
    assert_eq!(there(), 2);
    d.belly.borrow_mut().forget(|_, until| until <= Instant::now() + Duration::from_secs(61));
    assert_eq!(there(), 0);
    assert!(d.back(when).any);
    run("chflags", &["nouchg", inside.to_str().unwrap()]);

    let p = d.file("b.txt", "b");
    let mut s = Stomach::new(d.pantry.clone());
    s.send(Job::Eat { paths: vec![p.clone()], sure: true, when: 9 });
    let end = Instant::now() + Duration::from_secs(5);
    while s.reply().is_none() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(there(), 1);
    s.finish(Duration::from_secs(5));
    assert_eq!(there(), 0);
    assert!(d.back(9).any);
}

#[test]
fn folders_and_packages_are_asked_about_and_come_back_whole() {
    let d = Desk::new("folders");
    d.file("box/deep/er/a.txt", "a");
    d.file("talk.key/b.txt", "b");
    d.file("Old.app/Contents/c", "c");
    for name in ["box", "talk.key", "Old.app"] {
        let p = d.dir.join(name);
        assert!(matches!(d.eat(&[p.clone()], false), Reply::Ask(_)));
        assert!(!missing(&p));
        let when = d.ate(&[p.clone()]);
        assert!(missing(&p));
        assert!(d.back(when).any);
        assert!(p.is_dir());
    }
    assert_eq!(std::fs::read_to_string(d.dir.join("box/deep/er/a.txt")).unwrap(), "a");
}

#[test]
fn links_locked_things_and_open_doors_are_left_alone() {
    let d = Desk::new("refused");
    let real = d.file("real.txt", "x");
    let link = d.dir.join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    d.refuses(&link);
    d.refuses(&d.file(".hidden", "x"));
    let locked = d.file("locked.txt", "x");
    run("chflags", &["uchg", locked.to_str().unwrap()]);
    d.refuses(&locked);
    run("chflags", &["nouchg", locked.to_str().unwrap()]);
    d.refuses(Path::new("/etc/hosts"));
    d.refuses(&user_home().join("Library"));
    // One bad thing in a handful and nothing in it is touched.
    assert!(matches!(d.eat(&[real.clone(), link], true), Reply::Refused(_)));
    assert!(!missing(&real));
}

#[test]
fn nothing_is_ever_replaced() {
    let d = Desk::new("taken");
    let p = d.file("a.txt", "first");
    let when = d.ate(&[p.clone()]);
    d.file("a.txt", "second");
    d.file("a 2.txt", "third");
    let h = d.back(when);
    let read = |n: &str| std::fs::read_to_string(d.dir.join(n)).unwrap();
    assert_eq!((read("a.txt"), read("a 2.txt"), read("a 3.txt")), ("second".into(), "third".into(), "first".into()));
    assert_eq!(h.show, [d.dir.join("a 3.txt")]);
    assert!(h.note.unwrap().contains("a 3.txt"));
    // A folder never merges with another folder of the same name.
    d.file("box/old.txt", "old");
    let when = d.ate(&[d.dir.join("box")]);
    d.file("box/new.txt", "new");
    d.back(when);
    assert!(missing(&d.dir.join("box/old.txt")));
    assert_eq!((read("box/new.txt"), read("box 2/old.txt")), ("new".into(), "old".into()));
}

#[test]
fn the_folder_it_came_from_is_made_again() {
    let d = Desk::new("folder");
    let p = d.file("sub/a.txt", "a");
    let when = d.ate(&[p.clone()]);
    std::fs::remove_dir(p.parent().unwrap()).unwrap();
    assert!(d.back(when).any);
    assert_eq!(std::fs::read_to_string(p).unwrap(), "a");
}

#[test]
fn a_stranger_with_the_same_name_is_not_given_back() {
    let d = Desk::new("stranger");
    let p = d.file("stranger.txt", "mine");
    let when = d.ate(&[p.clone()]);
    let bite = d.pantry.find(when).unwrap().bites.remove(0);
    // Somebody empties the Trash, then throws away another file with that name.
    std::fs::remove_file(&bite.bin).unwrap();
    assert!(gone(&bite) && !away(&bite));
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(&bite.bin, "not mine").unwrap();
    assert!(gone(&bite));
    let h = d.back(when);
    assert!(!h.any && h.note.unwrap().contains("no longer in the Trash"));
    assert!(missing(&p) && d.pantry.all().is_empty());
    assert_eq!(std::fs::read_to_string(&bite.bin).unwrap(), "not mine");
    std::fs::remove_file(&bite.bin).unwrap();
}

#[test]
fn a_handful_is_one_meal_and_comes_back_together() {
    let d = Desk::new("handful");
    let mut all: Vec<_> = (0..12).map(|n| d.file(&format!("{n}.txt"), "x")).collect();
    d.file("box/in.txt", "x");
    all.extend([d.dir.join("box"), d.dir.join("box/in.txt"), d.dir.join("0.txt")]);
    let when = d.ate(&all);
    assert_eq!(d.pantry.find(when).unwrap().bites.len(), 13);
    assert!(all.iter().all(|p| missing(p)));
    let h = d.back(when);
    assert!(h.any && h.note.is_none());
    assert!(all.iter().all(|p| !missing(p)));
}

#[test]
fn leaving_stops_before_the_next_file() {
    let d = Desk::new("leaving");
    let p = d.file("a.txt", "a");
    d.go.store(true, Ordering::SeqCst);
    assert!(matches!(d.eat(&[p.clone()], true), Reply::Refused(_)));
    assert!(!missing(&p) && d.pantry.all().is_empty());
}

#[test]
fn quitting_waits_for_the_file_in_hand() {
    let d = Desk::new("quit");
    let all: Vec<_> = (0..200).map(|n| d.file(&format!("{n}.txt"), "x")).collect();
    let mut s = Stomach::new(d.pantry.clone());
    s.send(Job::Eat { paths: all.clone(), sure: true, when: 5 });
    std::thread::sleep(Duration::from_millis(60));
    s.finish(Duration::from_secs(10));
    // Whatever left the folder is on the list, and everything else never moved.
    let eaten = d.pantry.all().iter().map(|m| m.bites.len()).sum::<usize>();
    let left = all.iter().filter(|p| !missing(p)).count();
    println!("{eaten} eaten and {left} left when it had to go");
    assert_eq!(eaten + left, 200);
    if eaten > 0 {
        assert!(d.back(5).any);
    }
    assert!(all.iter().all(|p| !missing(p)));
}

/// A disk image stands in for a stick. Says whether macOS keeps a Trash on it.
fn disk(kind: &str) -> bool {
    let scrap = std::env::temp_dir().join(format!("blot-{kind}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scrap);
    std::fs::create_dir_all(&scrap).unwrap();
    let image = scrap.join("disk.dmg");
    let (name, image) = (format!("{kind}{}", std::process::id() % 10_000).to_uppercase(), image.to_str().unwrap());
    run("hdiutil", &["create", "-size", "24m", "-fs", kind, "-volname", &name, image]);
    let mount = PathBuf::from("/Volumes").join(&name);
    let (plug, unplug) = (|| run("hdiutil", &["attach", "-noautoopen", image]), || run("hdiutil", &["detach", "-force", mount.to_str().unwrap()]));
    plug();
    let d = Desk::at(mount.join("things"));
    let p = d.file("a.txt", "from the stick");
    let when = match d.eat(&[p.clone()], true) {
        Reply::Eaten { when, .. } => when,
        Reply::Refused(why) => {
            println!("{kind}. {why}");
            assert_eq!(std::fs::read_to_string(&p).unwrap(), "from the stick");
            drop(d);
            unplug();
            return false;
        }
        _ => unreachable!(),
    };
    let bite = d.pantry.find(when).unwrap().bites.remove(0);
    println!("{bite:?}");
    assert!(bite.bin.starts_with(&mount));

    unplug();
    assert!(away(&bite) && !gone(&bite));
    let h = d.back(when);
    assert!(!h.any && h.note.unwrap().contains("not plugged in"));
    assert!(d.pantry.find(when).is_some());

    plug();
    assert!(!away(&bite) && !gone(&bite));
    d.file("a.txt", "a new one");
    let h = d.back(when);
    assert!(h.any, "{:?}", h.note);
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "a new one");
    assert_eq!(std::fs::read_to_string(p.with_file_name("a 2.txt")).unwrap(), "from the stick");
    drop(d);
    unplug();
    std::fs::remove_dir_all(scrap).unwrap();
    true
}

#[test]
fn a_disk_can_leave_and_come_back() {
    assert!(disk("APFS"));
}

#[test]
fn a_stick_from_another_computer_loses_nothing() {
    assert!(disk("ExFAT"));
}
