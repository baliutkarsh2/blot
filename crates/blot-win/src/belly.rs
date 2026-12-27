//! What Blot has eaten, and the thread that does the eating.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use blot_core::{Food, FOODS};
use windows::Win32::System::Com::*;

use crate::bin::{self, Bite, Miss, Verdict};
use crate::store::{write_down, write_whole};

const KEEP: usize = 60;

/// One drop. The time it was dropped also tells it from the others.
#[derive(Clone, Debug, PartialEq)]
pub struct Meal {
    pub when: u64,
    pub food: Food,
    pub bytes: u64,
    pub bites: Vec<Bite>,
}

impl Meal {
    pub fn name(&self) -> String {
        let first = self.bites.first().map_or("?".into(), |b| name(&b.from));
        match self.bites.len() {
            0 | 1 => first,
            n => format!("{first} and {} more", n - 1),
        }
    }

    fn lines(&self) -> String {
        self.bites.iter().map(|b| self.line(b)).collect()
    }
    fn line(&self, b: &Bite) -> String {
        format!("{}\t{}\t{}\t{}\t{}\n", self.when, self.food as usize, self.bytes, b.from.display(), b.bin.display())
    }
}

fn name(p: &Path) -> String {
    p.file_name().map_or("?".into(), |n| n.to_string_lossy().to_string())
}

/// Keeps the start and the end of a long name, which say the most.
pub fn brief(s: &str, room: usize) -> String {
    let all: Vec<char> = s.chars().collect();
    if all.len() <= room {
        return s.into();
    }
    let tail = room / 4;
    let (head, end) = (&all[..room - tail - 1], &all[all.len() - tail..]);
    head.iter().chain(&['…']).chain(end).collect()
}

fn read(raw: &[u8]) -> Vec<Meal> {
    let mut out: Vec<Meal> = Vec::new();
    // A line without its end was cut off by a power cut and could name anything.
    let whole = raw.split_inclusive(|b| *b == b'\n').filter_map(|l| l.strip_suffix(b"\n"));
    for line in whole.filter_map(|l| std::str::from_utf8(l).ok()) {
        let p: Vec<&str> = line.trim_end_matches('\r').split('\t').collect();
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

/// Everything that can still be given back, oldest first. Each change is on the
/// disk before anybody hears of it.
#[derive(Clone)]
pub struct Meals {
    file: PathBuf,
    list: Arc<Mutex<Vec<Meal>>>,
}

impl Meals {
    pub fn open(file: PathBuf) -> Meals {
        // An empty list is fine, but if nothing in it makes sense the one before is better.
        let list = [file.clone(), file.with_extension("old")].iter().find_map(|f| {
            let raw = std::fs::read(f).ok()?;
            let list = read(&raw);
            (raw.is_empty() || !list.is_empty()).then_some(list)
        });
        Meals { file, list: Arc::new(Mutex::new(list.unwrap_or_default())) }
    }

    fn write(&self, list: &[Meal]) {
        write_whole(&self.file, &list.iter().map(Meal::lines).collect::<String>());
    }

    /// Remembers one more file of a meal.
    fn add(&self, when: u64, food: Food, bytes: u64, bite: Bite) {
        let mut list = self.list.lock().unwrap();
        if let Some(m) = list.last_mut().filter(|m| m.when == when) {
            let line = m.line(&bite);
            m.bites.push(bite);
            let added = std::fs::OpenOptions::new().append(true).open(&self.file).and_then(|mut f| {
                f.write_all(line.as_bytes())?;
                f.sync_all()
            });
            if added.is_err() {
                self.write(&list);
            }
            return;
        }
        list.push(Meal { when, food, bytes, bites: vec![bite] });
        while list.len() > KEEP {
            // What is no longer in the bin goes first, then the oldest.
            let emptied = |m: &Meal| m.bites.iter().all(|b| bin::gone(&b.bin) && bin::plugged_in(&b.bin));
            let i = list.iter().position(emptied).unwrap_or(0);
            list.remove(i);
        }
        self.write(&list);
    }

    fn take_off(&self, when: u64, done: &[Bite]) {
        let mut list = self.list.lock().unwrap();
        for m in list.iter_mut().filter(|m| m.when == when) {
            m.bites.retain(|b| !done.contains(b));
        }
        list.retain(|m| !m.bites.is_empty());
        self.write(&list);
    }

    fn find(&self, when: u64) -> Option<Meal> {
        self.list.lock().unwrap().iter().find(|m| m.when == when).cloned()
    }

    /// The meals that can be given back right now, oldest first. One from a disk
    /// that is not plugged in is left out and kept for later.
    pub fn ready(&self) -> Vec<Meal> {
        let mut list = self.list.lock().unwrap();
        let before = list.len();
        list.retain(|m| m.bites.iter().any(|b| !bin::gone(&b.bin) || !bin::on_main_drive(&b.bin)));
        if list.len() != before {
            self.write(&list);
        }
        list.iter().filter(|m| m.bites.iter().any(|b| !bin::gone(&b.bin))).cloned().collect()
    }

    /// Writes down what is about to be eaten. A file is in the bin a moment before
    /// it is on the list, and a crash right then must not lose sight of it.
    fn plan(&self, when: u64, food: Food, bytes: u64, paths: &[PathBuf]) {
        let paths: String = paths.iter().map(|p| format!("{}\n", p.display())).collect();
        let _ = write_down(&self.plan_file(), &format!("{when}\t{}\t{bytes}\n{paths}", food as usize));
    }
    fn plan_file(&self) -> PathBuf {
        self.file.with_file_name("eating.txt")
    }
    fn plan_is_done(&self) {
        let _ = std::fs::remove_file(self.plan_file());
    }

    /// If the last Blot stopped in the middle of a meal, one file may have gone to
    /// the bin without being on the list.
    fn recover(&self) {
        let text = std::fs::read_to_string(self.plan_file()).unwrap_or_default();
        self.find_missing(&text);
        self.plan_is_done();
    }

    fn find_missing(&self, text: &str) {
        let mut lines = text.lines();
        let head: Vec<u64> = lines.next().unwrap_or("").split('\t').filter_map(|n| n.parse().ok()).collect();
        let [when, food, bytes] = head[..] else { return };
        let food = *FOODS.get(food as usize).unwrap_or(&Food::Other);
        let known = self.find(when).map_or(Vec::new(), |m| m.bites);
        for from in lines.map(PathBuf::from).filter(|p| bin::gone(p) && known.iter().all(|b| b.from != *p)) {
            if let Some(bin) = bin::look_for(&from, when) {
                return self.add(when, food, bytes, Bite { from, bin });
            }
        }
    }

    /// A time for a new meal that no other one has.
    pub fn moment(&self, now: u64) -> u64 {
        let list = self.list.lock().unwrap();
        (now..).find(|w| list.iter().all(|m| m.when != *w)).unwrap_or(now)
    }
}

enum Job {
    Eat { paths: Vec<PathBuf>, sure: bool, when: u64 },
    Return(u64),
}

#[derive(Debug, PartialEq)]
pub enum Reply {
    /// Nothing was moved.
    Refused { when: u64, why: String },
    Ask { when: u64, paths: Vec<PathBuf> },
    /// The first of it is safely in the bin, and the rest follows.
    Eating { when: u64, food: Food, bytes: u64 },
    /// No more of it is coming. Some was perhaps left alone, or lost for good.
    Eaten { when: u64, left: Vec<(PathBuf, String)>, lost: Vec<PathBuf> },
    /// Where everything came back to, and what did not come back.
    Returned { when: u64, food: Food, back: Vec<(PathBuf, PathBuf)>, stuck: Vec<(PathBuf, String)> },
}

#[derive(Default)]
struct Stop {
    closing: AtomicBool,
    unwanted: AtomicU64,
}

impl Stop {
    fn eating(&self, when: u64) -> bool {
        self.closing.load(SeqCst) || self.unwanted.load(SeqCst) == when
    }
}

/// Files are handled away from the animation so it never stutters.
pub struct Stomach {
    jobs: Option<Sender<Job>>,
    replies: Receiver<Reply>,
    stop: Arc<Stop>,
    thread: Option<JoinHandle<()>>,
}

impl Stomach {
    pub fn new(meals: Meals) -> Stomach {
        let (jobs, inbox) = channel();
        let (out, replies) = channel();
        let stop = Arc::new(Stop::default());
        let halt = stop.clone();
        let thread = std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
            }
            bin::see_online_files();
            meals.recover();
            let say = |r| {
                let _ = out.send(r);
            };
            for job in inbox {
                match job {
                    Job::Eat { paths, sure, when } => digest(&meals, &halt, &say, &bin::recycle, paths, sure, when),
                    Job::Return(when) => give_back(&meals, &say, when),
                }
            }
        });
        Stomach { jobs: Some(jobs), replies, stop, thread: Some(thread) }
    }

    fn send(&self, job: Job) {
        if let Some(j) = &self.jobs {
            let _ = j.send(job);
        }
    }
    pub fn eat(&self, paths: Vec<PathBuf>, sure: bool, when: u64) {
        self.send(Job::Eat { paths, sure, when });
    }
    pub fn give_back(&self, when: u64) {
        self.send(Job::Return(when));
    }
    /// Stops a meal after the file in hand and brings back what was eaten of it.
    pub fn spit_out(&self, when: u64) {
        self.stop.unwanted.store(when, SeqCst);
        self.give_back(when);
    }
    pub fn unwanted(&self, when: u64) -> bool {
        self.stop.unwanted.load(SeqCst) == when
    }
    pub fn news(&self) -> Option<Reply> {
        self.replies.try_recv().ok()
    }

    /// Finishes the file in hand and leaves the rest of a meal alone. Says
    /// whether that was done in time.
    pub fn close(&mut self, wait: Duration) -> bool {
        self.stop.closing.store(true, SeqCst);
        self.jobs = None;
        let start = Instant::now();
        while self.thread.as_ref().is_some_and(|t| !t.is_finished()) {
            if start.elapsed() > wait {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        self.thread.take().is_none_or(|t| t.join().is_ok())
    }
}

type Swallow<'a> = &'a dyn Fn(&Path) -> Result<PathBuf, Miss>;

fn digest(meals: &Meals, stop: &Stop, say: &dyn Fn(Reply), swallow: Swallow, paths: Vec<PathBuf>, sure: bool, when: u64) {
    let (verdict, food, bytes) = bin::judge(&paths);
    match verdict {
        Verdict::No(why) => return say(Reply::Refused { when, why: why.into() }),
        Verdict::AskTwice if !sure => return say(Reply::Ask { when, paths }),
        _ => {}
    }
    meals.plan(when, food, bytes, &paths);
    let (mut left, mut lost) = (Vec::new(), Vec::new());
    let mut folders: Vec<PathBuf> = Vec::new();
    let mut eaten = 0;
    for p in paths {
        if stop.eating(when) {
            break;
        }
        // It may have gone along inside a folder already.
        if folders.iter().any(|f| bin::inside(&p, f)) {
            continue;
        }
        let folder = p.is_dir();
        match swallow(&p) {
            Ok(bin) => {
                meals.add(when, food, bytes, Bite { from: p.clone(), bin });
                eaten += 1;
                if eaten == 1 {
                    say(Reply::Eating { when, food, bytes });
                }
                if folder {
                    folders.push(p);
                }
            }
            Err(Miss::Kept(why)) => left.push((p, why)),
            Err(Miss::Lost) => lost.push(p),
        }
    }
    meals.plan_is_done();
    if eaten == 0 && lost.is_empty() {
        let why = left.pop().map_or("you changed your mind".into(), |(_, why)| why);
        return say(Reply::Refused { when, why });
    }
    say(Reply::Eaten { when, left, lost });
}

fn give_back(meals: &Meals, say: &dyn Fn(Reply), when: u64) {
    let Some(meal) = meals.find(when) else { return };
    let (mut back, mut stuck, mut done) = (Vec::new(), Vec::new(), Vec::new());
    // Last in, first out, so a folder is home before what was taken out of it.
    for b in meal.bites.iter().rev() {
        match bin::restore(b) {
            Ok(now) => {
                back.push((b.from.clone(), now));
                done.push(b.clone());
            }
            Err(why) => {
                let emptied = bin::plugged_in(&b.bin) && bin::gone(&b.bin);
                if emptied {
                    done.push(b.clone());
                }
                // Somebody may have put it back by hand.
                if !emptied || bin::gone(&b.from) {
                    let still = if bin::gone(&b.bin) { "" } else { ". It is still in the Recycle Bin" };
                    stuck.push((b.from.clone(), format!("{}{still}", why.trim_end_matches('.'))));
                }
            }
        }
    }
    meals.take_off(when, &done);
    say(Reply::Returned { when, food: meal.food, back, stuck });
}

/// What to tell somebody about files that did not go down, if anything.
pub fn about_eating(left: &[(PathBuf, String)], lost: &[PathBuf]) -> Option<String> {
    let kept = left.first().map(|(p, why)| match left.len() {
        1 => format!("{} was left alone, {why}.", brief(&name(p), 44)),
        n => format!("{n} of those were left alone. The first was {}, {why}.", brief(&name(p), 44)),
    });
    let gone = lost.first().map(|p| {
        let it = match lost.len() {
            1 => format!("{} is", brief(&name(p), 44)),
            n => format!("{} and {} more are", brief(&name(p), 44), n - 1),
        };
        format!("{it} gone for good. Windows deleted it and kept no copy in the Recycle Bin.")
    });
    match (gone, kept) {
        (Some(g), Some(k)) => Some(format!("{g} {k}")),
        (g, k) => g.or(k),
    }
}

/// What to tell somebody about files that are not simply back where they were,
/// and the folder to look in.
pub fn about_returning(back: &[(PathBuf, PathBuf)], stuck: &[(PathBuf, String)]) -> Option<(String, PathBuf)> {
    if let Some((p, why)) = stuck.first() {
        let more = if stuck.len() > 1 { format!(" and {} more", stuck.len() - 1) } else { String::new() };
        let text = format!("{}{more} could not be put back, {why}.", brief(&name(p), 44));
        return Some((text, "shell:RecycleBinFolder".into()));
    }
    let renamed: Vec<_> = back.iter().filter(|(from, now)| name(from).to_lowercase() != name(now).to_lowercase()).collect();
    let (from, now) = renamed.first()?;
    let home = now.parent().unwrap_or(now).to_path_buf();
    let more = if renamed.len() > 1 { format!(" There are {} more like it.", renamed.len() - 1) } else { String::new() };
    let (old, new) = (brief(&name(from), 44), brief(&name(now), 44));
    let text = format!("The name {old} was taken, so it came back as {new} in {}.{more}", brief(&home.display().to_string(), 70));
    Some((text, home))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Kitchen {
        dir: PathBuf,
        meals: Meals,
        said: RefCell<Vec<Reply>>,
        stop: Stop,
    }

    impl Kitchen {
        fn new(name: &str) -> Kitchen {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            let dir = std::env::temp_dir().join("blot-tests").join(format!("belly-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let meals = Meals::open(dir.join("meals.txt"));
            Kitchen { dir, meals, said: RefCell::default(), stop: Stop::default() }
        }
        fn file(&self, name: &str) -> PathBuf {
            let p = self.dir.join(name);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, name).unwrap();
            p
        }
        fn eat_with(&self, paths: &[PathBuf], when: u64, swallow: Swallow) {
            digest(&self.meals, &self.stop, &|r| self.said.borrow_mut().push(r), swallow, paths.to_vec(), true, when);
        }
        fn eat(&self, paths: &[PathBuf], when: u64) {
            self.eat_with(paths, when, &bin::recycle);
        }
        fn back(&self, when: u64) -> Reply {
            give_back(&self.meals, &|r| self.said.borrow_mut().push(r), when);
            self.said.borrow_mut().pop().unwrap()
        }
        /// What a new Blot would find after this one is gone.
        fn on_disk(&self) -> Vec<Meal> {
            Meals::open(self.meals.file.clone()).list.lock().unwrap().clone()
        }
    }

    impl Drop for Kitchen {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn made_up(when: u64, bin: &str) -> Meal {
        Meal { when, food: Food::Pdf, bytes: 7, bites: vec![Bite { from: r"C:\home\a.pdf".into(), bin: bin.into() }] }
    }

    #[test]
    fn each_file_is_on_the_list_before_the_next_one_moves() {
        let k = Kitchen::new("each");
        let all: Vec<PathBuf> = (0..4).map(|i| k.file(&format!("{i}.txt"))).collect();
        let moved = RefCell::new(Vec::new());
        k.eat_with(&all, 5, &|p| {
            let known: Vec<PathBuf> = k.on_disk().iter().flat_map(|m| m.bites.iter().map(|b| b.from.clone())).collect();
            assert_eq!(known, *moved.borrow());
            moved.borrow_mut().push(p.to_path_buf());
            bin::recycle(p)
        });
        assert_eq!(k.on_disk()[0].bites.len(), 4);
        assert_eq!(k.on_disk(), *k.meals.list.lock().unwrap());
        assert!(!k.meals.plan_file().exists());
        assert!(matches!(k.back(5), Reply::Returned { back, stuck, .. } if back.len() == 4 && stuck.is_empty()));
        assert!(all.iter().all(|p| p.exists()) && k.on_disk().is_empty());
    }

    #[test]
    fn a_crash_between_the_bin_and_the_list_is_made_good() {
        let k = Kitchen::new("crash");
        let all: Vec<PathBuf> = (0..4).map(|i| k.file(&format!("{i}.txt"))).collect();
        // An older file of the same name is in the bin already, and is not it.
        k.eat(&[all[2].clone()], 1);
        let older = k.on_disk()[0].bites[0].clone();
        std::thread::sleep(Duration::from_millis(30));
        let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
        std::fs::write(&all[2], "newer").unwrap();

        k.meals.plan(when, Food::Text, 9, &all);
        k.meals.add(when, Food::Text, 9, Bite { from: all[0].clone(), bin: bin::recycle(&all[0]).unwrap() });
        // The next one could not be moved, and then it all stopped.
        let lost_track = bin::recycle(&all[2]).unwrap();

        let next = Meals::open(k.meals.file.clone());
        next.recover();
        let now = k.on_disk();
        assert_eq!(now.len(), 2);
        assert_eq!(now[1].bites.iter().map(|b| b.from.clone()).collect::<Vec<_>>(), [all[0].clone(), all[2].clone()]);
        assert_eq!(now[1].bites[1].bin, lost_track);
        assert!(!k.meals.plan_file().exists());
        next.recover();
        assert_eq!(k.on_disk(), now, "once is enough");

        give_back(&next, &|_| {}, when);
        assert_eq!(std::fs::read_to_string(&all[2]).unwrap(), "newer");
        std::fs::remove_file(&all[2]).unwrap();
        assert_eq!(k.on_disk()[0].bites, [older]);
        give_back(&next, &|_| {}, 1);
        assert!(all.iter().all(|p| p.exists()));

        // Nothing was in hand when it stopped, or the note itself is broken.
        for text in ["", "garbage", "5\t1\t2\n", &format!("5\t1\t2\n{}\n", all[0].display()), "5\t1\t2\nC:\\never was.txt\n"] {
            std::fs::write(k.meals.plan_file(), text).unwrap();
            next.recover();
            assert!(k.on_disk().is_empty(), "{text:?}");
        }
    }

    #[test]
    fn closing_finishes_the_file_in_hand_and_leaves_the_rest() {
        let k = Kitchen::new("closing");
        let all: Vec<PathBuf> = (0..5).map(|i| k.file(&format!("{i}.txt"))).collect();
        k.eat_with(&all, 5, &|p| {
            if p == all[1] {
                k.stop.closing.store(true, SeqCst);
            }
            bin::recycle(p)
        });
        let there: Vec<bool> = all.iter().map(|p| p.exists()).collect();
        assert_eq!(there, [false, false, true, true, true]);
        assert_eq!(k.on_disk()[0].bites.len(), 2);
        k.back(5);
        assert!(all.iter().all(|p| p.exists()));
    }

    #[test]
    fn quitting_during_a_real_meal_loses_nothing() {
        let k = Kitchen::new("quit");
        let all: Vec<PathBuf> = (0..40).map(|i| k.file(&format!("{i}.txt"))).collect();
        let mut s = Stomach::new(k.meals.clone());
        s.eat(all.clone(), true, 9);
        while !matches!(s.news(), Some(Reply::Eating { when: 9, .. })) {
            std::thread::yield_now();
        }
        assert!(s.close(Duration::from_secs(20)));
        let kept = k.on_disk();
        let gone: Vec<&PathBuf> = all.iter().filter(|p| !p.exists()).collect();
        assert_eq!(kept[0].bites.iter().map(|b| &b.from).collect::<Vec<_>>(), gone);
        assert!(!gone.is_empty() && kept[0].bites.iter().all(|b| b.bin.exists()));
        k.back(9);
        assert!(all.iter().all(|p| p.exists()));
    }

    #[test]
    fn only_the_meal_asked_for_comes_back() {
        let k = Kitchen::new("which");
        let (a, b, c) = (k.file("a.txt"), k.file("b.txt"), k.file("c.txt"));
        k.eat(&[a.clone()], 1);
        k.eat(&[b.clone()], 2);
        k.eat(&[c.clone()], 3);
        k.back(2);
        assert_eq!([a.exists(), b.exists(), c.exists()], [false, true, false]);
        assert_eq!(k.on_disk().iter().map(|m| m.when).collect::<Vec<_>>(), [1, 3]);
        k.said.borrow_mut().clear();
        give_back(&k.meals, &|_| panic!("it is already back"), 2);
        k.back(1);
        k.back(3);
        assert!(a.exists() && c.exists());
    }

    #[test]
    fn a_meal_nobody_wants_any_more_stops_and_comes_back() {
        let k = Kitchen::new("unwanted");
        let all: Vec<PathBuf> = (0..30).map(|i| k.file(&format!("{i}.txt"))).collect();
        let mut s = Stomach::new(k.meals.clone());
        s.eat(all.clone(), true, 9);
        s.spit_out(9);
        assert!(s.unwanted(9) && !s.unwanted(8));
        // Closing would drop what is still waiting, so hear the end of it first.
        let end = Instant::now() + Duration::from_secs(20);
        let mut finished = false;
        while !finished && Instant::now() < end {
            finished = matches!(s.news(), Some(Reply::Returned { .. } | Reply::Refused { .. }));
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(finished && s.close(Duration::from_secs(20)));
        assert!(all.iter().all(|p| p.exists()) && k.on_disk().is_empty());
    }

    #[test]
    fn a_lost_file_is_called_lost() {
        let k = Kitchen::new("lost");
        let (a, b, c) = (k.file("a.txt"), k.file("b.txt"), k.file("c.txt"));
        let swallow = |p: &Path| match p {
            p if p == a => Err(Miss::Lost),
            p if p == b => Err(Miss::Kept("it is open".into())),
            p => bin::recycle(p),
        };
        k.eat_with(&[a.clone(), b.clone(), c.clone()], 4, &swallow);
        let Some(Reply::Eaten { when: 4, left, lost }) = k.said.borrow_mut().pop() else { panic!() };
        assert_eq!((&left, &lost), (&vec![(b.clone(), "it is open".to_string())], &vec![a.clone()]));
        let text = about_eating(&left, &lost).unwrap();
        assert!(text.starts_with("a.txt is gone for good.") && text.ends_with("b.txt was left alone, it is open."), "{text}");
        assert!(k.on_disk()[0].bites.iter().all(|b| b.from == c), "only what is in the bin is on the list");

        // On its own as well, and never as a file that was left alone.
        k.eat_with(&[a.clone()], 5, &swallow);
        assert_eq!(k.said.borrow_mut().pop(), Some(Reply::Eaten { when: 5, left: vec![], lost: vec![a.clone()] }));
        k.eat_with(&[b.clone()], 6, &swallow);
        assert_eq!(k.said.borrow_mut().pop(), Some(Reply::Refused { when: 6, why: "it is open".into() }));
        assert_eq!(about_eating(&[], &[]), None);
        k.back(4);
    }

    #[test]
    fn a_folder_and_a_file_from_inside_it_both_come_back() {
        for (n, order) in [[0, 1], [1, 0]].iter().enumerate() {
            let k = Kitchen::new(&format!("nested{n}"));
            let inner = k.file("album/one.txt");
            let other = k.file("album/two.txt");
            let both = [k.dir.join("album"), inner.clone()];
            k.eat(&order.map(|i| both[i].clone()), 1);
            assert!(!both[0].exists());
            let Some(Reply::Eaten { left, lost, .. }) = k.said.borrow_mut().pop() else { panic!() };
            assert!(left.is_empty() && lost.is_empty());
            let Reply::Returned { back, stuck, .. } = k.back(1) else { panic!() };
            assert!(stuck.is_empty() && about_returning(&back, &stuck).is_none(), "{back:?}");
            assert!(inner.exists() && other.exists());
            let folders = std::fs::read_dir(&k.dir).unwrap().filter(|e| e.as_ref().unwrap().path().is_dir()).count();
            assert_eq!(folders, 1, "no second copy of the folder");
        }
    }

    #[test]
    fn somebody_is_told_where_a_renamed_file_went() {
        let k = Kitchen::new("renamed");
        let p = k.file("note.txt");
        k.eat(&[p.clone()], 1);
        std::fs::write(&p, "newer").unwrap();
        let Reply::Returned { back, stuck, .. } = k.back(1) else { panic!() };
        let (text, place) = about_returning(&back, &stuck).unwrap();
        let now = back[0].1.file_name().unwrap().to_str().unwrap();
        assert_ne!(now, "note.txt");
        assert!(text.contains("The name note.txt was taken") && text.contains(now), "{text}");
        assert_eq!(place.canonicalize().unwrap(), k.dir.canonicalize().unwrap());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "newer");
    }

    #[test]
    fn somebody_is_told_when_a_file_cannot_come_back() {
        let k = Kitchen::new("stuck");
        let p = k.file("sub/note.txt");
        k.eat(&[p.clone()], 1);
        // Its folder has become a file, so there is nowhere to put it.
        std::fs::remove_dir(p.parent().unwrap()).unwrap();
        std::fs::write(p.parent().unwrap(), "in the way").unwrap();
        let Reply::Returned { back, stuck, .. } = k.back(1) else { panic!() };
        let (text, place) = about_returning(&back, &stuck).unwrap();
        assert!(text.starts_with("note.txt could not be put back") && text.ends_with("It is still in the Recycle Bin."), "{text}");
        assert_eq!(place, Path::new("shell:RecycleBinFolder"));
        assert_eq!(k.on_disk().len(), 1, "it can be tried again");
        std::fs::remove_file(p.parent().unwrap()).unwrap();
        k.back(1);
        assert!(p.exists() && k.on_disk().is_empty());

        // One that was emptied out of the bin is not promised to be there.
        k.eat(&[p.clone()], 2);
        let bin = k.on_disk()[0].bites[0].clone();
        bin::restore(&bin).unwrap();
        assert!(matches!(k.back(2), Reply::Returned { stuck, .. } if stuck.is_empty()), "it was put back by hand");
        k.eat(&[p.clone()], 3);
        let bin = k.on_disk()[0].bites[0].clone();
        bin::restore(&bin).unwrap();
        std::fs::remove_file(&p).unwrap();
        let Reply::Returned { back, stuck, .. } = k.back(3) else { panic!() };
        let text = about_returning(&back, &stuck).unwrap().0;
        assert_eq!(text, "note.txt could not be put back, it is no longer in the Recycle Bin.");
    }

    #[test]
    fn a_meal_on_an_unplugged_disk_is_kept_for_later() {
        let k = Kitchen::new("unplugged");
        let letter = (b'D'..=b'Z').map(|c| c as char).find(|c| !Path::new(&format!("{c}:\\")).exists()).unwrap();
        let away = made_up(1, &format!("{letter}:\\$Recycle.Bin\\S-1\\$RAAAAAA.pdf"));
        let emptied = made_up(2, r"C:\$Recycle.Bin\S-1\$RBBBBBB.pdf");
        k.meals.write(&[away.clone(), emptied]);
        let meals = Meals::open(k.meals.file.clone());
        assert!(meals.ready().is_empty(), "neither can be given back now");
        assert_eq!(k.on_disk(), [away.clone()], "only the one that was emptied is forgotten");
        let Err(why) = bin::restore(&away.bites[0]) else { panic!() };
        assert_eq!(why, "its drive is not plugged in");
        give_back(&meals, &|_| {}, 1);
        assert_eq!(k.on_disk(), [away]);
    }

    #[test]
    fn a_line_cut_short_is_not_believed() {
        let k = Kitchen::new("cut");
        let whole = made_up(1, r"C:\$Recycle.Bin\S-1\$RAAAAAA.pdf");
        let cut = made_up(2, r"C:\$Recycle.Bin\S-1\$RBBBBBB.pdf").lines();
        for n in 0..cut.len() {
            assert_eq!(read(format!("{}{}", whole.lines(), &cut[..n]).as_bytes()), [whole.clone()]);
        }
        assert_eq!(read(format!("{}{cut}", whole.lines()).as_bytes()).len(), 2);
        assert_eq!(read(format!("garbage\n1\t2\n{}\0\0\0", whole.lines()).as_bytes()), [whole.clone()]);
        // The next meal tidies up what was cut.
        std::fs::write(&k.meals.file, format!("{}{}", whole.lines(), &cut[..20])).unwrap();
        Meals::open(k.meals.file.clone()).add(3, Food::Pdf, 1, whole.bites[0].clone());
        assert_eq!(k.on_disk().iter().map(|m| m.when).collect::<Vec<_>>(), [1, 3]);

        // A list that is all damage, or missing, gives way to the one before it.
        for damage in [Some("\0\0\0\0\0"), None] {
            k.meals.write(&[whole.clone()]);
            k.meals.write(&[whole.clone(), made_up(4, "")]);
            match damage {
                Some(d) => std::fs::write(&k.meals.file, d).unwrap(),
                None => std::fs::remove_file(&k.meals.file).unwrap(),
            }
            assert_eq!(k.on_disk(), [whole.clone()], "{damage:?}");
        }
        k.meals.write(&[]);
        assert!(k.on_disk().is_empty(), "nothing left is not damage");
    }

    #[test]
    fn a_long_list_drops_what_is_gone_first() {
        let k = Kitchen::new("many");
        let there = k.file("there.txt");
        let real = |when| Meal { bites: vec![Bite { from: there.clone(), bin: there.clone() }], ..made_up(when, "") };
        let mut all: Vec<Meal> = (1..=KEEP as u64).map(real).collect();
        all[30] = made_up(31, r"C:\$Recycle.Bin\S-1\$RBBBBBB.pdf");
        k.meals.write(&all);
        let meals = Meals::open(k.meals.file.clone());
        let whens = || k.on_disk().iter().map(|m| m.when).collect::<Vec<_>>();
        meals.add(100, Food::Pdf, 1, real(0).bites[0].clone());
        assert!(whens().len() == KEEP && !whens().contains(&31) && whens().contains(&1));
        meals.add(101, Food::Pdf, 1, real(0).bites[0].clone());
        assert!(whens().len() == KEEP && !whens().contains(&1) && whens().ends_with(&[100, 101]));
        assert_eq!(meals.ready().len(), KEEP, "and all of them are offered");
        assert_eq!((meals.moment(100), meals.moment(500)), (102, 500), "no two meals share a time");
    }

    #[test]
    fn long_names_keep_their_ending() {
        let s = brief("a very long file name that nobody could possibly read in a menu.pdf", 44);
        assert!(s.ends_with("a menu.pdf") && s.chars().count() == 44, "{s}");
        assert_eq!(brief("notes.txt", 44), "notes.txt");
    }
}
