//! Runs Blot on the Mac. The main thread owns everything you see. Files are
//! handled on another, so a slow disk never makes it stutter.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::fs::File;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use block2::RcBlock;
use blot_core::clip::Recorder;
use blot_core::paint::{marks_bounds, Canvas, Painter};
use blot_core::{shapes, Act, Blot, Event, Food, On, Senses, Trick, V2};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{define_class, msg_send, sel, AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::CGSize;
use objc2_foundation::*;
use objc2_quartz_core::{CADisplayLink, CAFrameRateRange};
use objc2_service_management::{SMAppService, SMAppServiceStatus};

use crate::eyes::Eyes;
use crate::menu::{self, Item, Pick};
use crate::panel::{self, Panel};
use crate::store::{Meal, Settings, Store};
use crate::trash::{self, Job, Reply};
use crate::voice::Voice;
use crate::{hotkey, place};

/// How far the air around Blot catches a dragged file.
const HALO: f32 = 74.0;

#[derive(Debug)]
pub enum Msg {
    FoodNear(V2, Food),
    FoodGone,
    Dropped(V2, Vec<PathBuf>),
    Press(V2),
    Release,
    Scrolled,
    Call,
    Pick(Pick),
    ScreenOff(bool),
    Away(bool),
    Display,
}

thread_local! {
    static INBOX: RefCell<VecDeque<Msg>> = const { RefCell::new(VecDeque::new()) };
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static POINTER: Cell<V2> = const { Cell::new(V2::ZERO) };
    static IN_REACH: Cell<bool> = const { Cell::new(false) };
}

/// Leaves a message for the next look. Safe to call from anywhere on this thread.
pub fn post(m: Msg) {
    INBOX.with(|i| i.borrow_mut().push_back(m));
}
pub fn pointer() -> V2 {
    POINTER.get()
}
pub fn in_reach() -> bool {
    IN_REACH.get()
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

fn pulse() {
    with_app(|a| {
        let wait = a.step();
        a.schedule(wait);
    });
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "BlotKeeper"]
    struct Keeper;

    unsafe impl NSObjectProtocol for Keeper {}

    unsafe impl NSApplicationDelegate for Keeper {
        #[unsafe(method(applicationDidChangeScreenParameters:))]
        fn screens_changed(&self, _: &NSNotification) {
            post(Msg::Display);
        }
        /// Opening Blot twice just calls over the one that is already here.
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopened(&self, _: &NSApplication, _: bool) -> bool {
            post(Msg::Call);
            pulse();
            false
        }
        #[unsafe(method(applicationWillTerminate:))]
        fn leaving(&self, _: &NSNotification) {
            with_app(|a| a.save());
        }
    }

    unsafe impl NSMenuDelegate for Keeper {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, m: &NSMenu) {
            if let Some(items) = with_app(|a| a.items()) {
                m.removeAllItems();
                fill(m, &items, self);
            }
        }
    }

    impl Keeper {
        #[unsafe(method(pick:))]
        fn pick(&self, from: &NSMenuItem) {
            if let Some(p) = Pick::from_tag(from.tag()) {
                post(Msg::Pick(p));
                pulse();
            }
        }
        #[unsafe(method(frame:))]
        fn frame(&self, _: &CADisplayLink) {
            pulse();
        }
    }
);

fn fill(m: &NSMenu, items: &[Item], keeper: &Keeper) {
    let mtm = keeper.mtm();
    let add = |text: &str, pick: Option<Pick>| {
        let action = pick.map(|_| sel!(pick:));
        let i = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &NSString::from_str(text), action, ns_string!(""))
        };
        if let Some(p) = pick {
            unsafe { i.setTarget(Some(keeper)) };
            i.setTag(p.tag());
        }
        m.addItem(&i);
        i
    };
    for item in items {
        match item {
            Item::Note(s) => add(s, None).setEnabled(false),
            Item::Do(p, s) => {
                add(s, Some(*p));
            }
            Item::Check(p, s, on) => {
                add(s, Some(*p)).setState(if *on { NSControlStateValueOn } else { NSControlStateValueOff })
            }
            Item::Line => m.addItem(&NSMenuItem::separatorItem(mtm)),
            Item::More(s, inner) => {
                let sub = NSMenu::new(mtm);
                sub.setAutoenablesItems(false);
                fill(&sub, inner, keeper);
                add(s, None).setSubmenu(Some(&sub));
            }
        }
    }
}

/// The menu for a right click on Blot. It blocks until it closes, so nothing may
/// be borrowed here. Timers keep running and Blot stays alive behind it.
pub fn open_menu() {
    let Some((items, keeper)) = with_app(|a| (a.items(), a.keeper.clone())) else { return };
    let m = NSMenu::new(keeper.mtm());
    m.setAutoenablesItems(false);
    fill(&m, &items, &keeper);
    m.popUpMenuPositioningItem_atLocation_inView(None, NSEvent::mouseLocation(), None);
}

/// Something is on its way down while macOS moves the file.
struct Bowl {
    at: V2,
    food: Food,
}

struct App {
    mtm: MainThreadMarker,
    keeper: Retained<Keeper>,
    timer: Retained<NSTimer>,
    link: Retained<CADisplayLink>,
    _status: Retained<NSStatusItem>,
    _lock: Option<File>,
    blot: Blot,
    senses: Senses,
    eyes: Eyes,
    store: Store,
    painter: Painter,
    canvas: Canvas,
    print_canvas: Canvas,
    skin: Panel,
    prints: Panel,
    printed: Instant,
    voice: Voice,
    settings: Settings,
    meals: Vec<Meal>,
    jobs: Sender<Job>,
    replies: Receiver<Reply>,
    bowl: Option<Bowl>,
    plate: VecDeque<(Food, u64, V2)>,
    /// Waiting to be dropped a second time.
    asked: Option<(Vec<PathBuf>, Instant)>,
    note: Option<String>,
    recorder: Recorder,
    behind: Option<u64>,
    raised: Instant,
    last: Instant,
    saved: Instant,
    want_save: bool,
    held: bool,
    smelling: bool,
    /// Scrolling over Blot belongs to the page below, so it steps aside.
    aside_until: Option<Instant>,
    away_until: Option<Instant>,
    screen_off: bool,
    elsewhere: bool,
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("Blot starts on the main thread");
    let store = Store::open();
    let lock = File::create(store.home.join("lock")).ok();
    if lock.as_ref().is_some_and(|l| matches!(l.try_lock(), Err(std::fs::TryLockError::WouldBlock))) {
        return;
    }
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    // Without this macOS slows the animation down whenever a window covers Blot.
    let _awake = NSProcessInfo::processInfo().beginActivityWithOptions_reason(
        NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
        ns_string!("Blot is walking about"),
    );
    let keeper: Retained<Keeper> = unsafe { msg_send![Keeper::alloc(mtm), init] };
    app.setDelegate(Some(ProtocolObject::from_ref(&*keeper)));
    watch_the_screen();
    hotkey::listen();
    let me = App::new(mtm, keeper, store, lock);
    APP.with(|a| *a.borrow_mut() = Some(me));
    pulse();
    app.run();
}

/// Rests while the display sleeps or another person is logged in.
fn watch_the_screen() {
    let centre = NSWorkspace::sharedWorkspace().notificationCenter();
    let on = |name: &NSNotificationName, make: fn() -> Msg| {
        let block = RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| post(make()));
        // The centre keeps the block for as long as the app runs.
        let _ = unsafe {
            centre.addObserverForName_object_queue_usingBlock(Some(name), None, Some(&NSOperationQueue::mainQueue()), &block)
        };
    };
    unsafe {
        on(NSWorkspaceScreensDidSleepNotification, || Msg::ScreenOff(true));
        on(NSWorkspaceScreensDidWakeNotification, || Msg::ScreenOff(false));
        on(NSWorkspaceSessionDidResignActiveNotification, || Msg::Away(true));
        on(NSWorkspaceSessionDidBecomeActiveNotification, || Msg::Away(false));
    }
}

fn status_item(mtm: MainThreadMarker, keeper: &Keeper, icon: Option<Retained<NSImage>>) -> Retained<NSStatusItem> {
    let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSSquareStatusItemLength);
    if let Some(b) = item.button(mtm) {
        match icon {
            Some(i) => b.setImage(Some(&i)),
            None => b.setTitle(ns_string!("Blot")),
        }
        b.setToolTip(Some(ns_string!("Blot")));
    }
    let m = NSMenu::new(mtm);
    m.setAutoenablesItems(false);
    m.setDelegate(Some(ProtocolObject::from_ref(keeper)));
    item.setMenu(Some(&m));
    item
}

fn icon() -> Option<Retained<NSImage>> {
    let picture = panel::image(&place::badge(54))?;
    let i = NSImage::initWithCGImage_size(NSImage::alloc(), &picture, CGSize::new(18.0, 18.0));
    i.setTemplate(true);
    Some(i)
}

impl App {
    fn new(mtm: MainThreadMarker, keeper: Retained<Keeper>, store: Store, lock: Option<File>) -> App {
        let mut eyes = Eyes::new(mtm);
        let mut senses = Senses::default();
        // The first look learns the screens and the second places the pointer.
        eyes.look(&mut senses, None, false);
        eyes.look(&mut senses, None, false);
        let settings = store.settings();
        let mut blot = match store.mind() {
            Some(m) => Blot::wake(m, &senses),
            None => Blot::hatch((senses.unix * 1000.0) as u64, &senses),
        };
        blot.calm = settings.calm;
        let status = status_item(mtm, &keeper, icon());
        blot.wear(settings.shape);

        let skin = Panel::new(mtm, true);
        let prints = Panel::new(mtm, false);
        let link = unsafe { skin.view.displayLinkWithTarget_selector(&keeper, sel!(frame:)) };
        link.setPreferredFrameRateRange(CAFrameRateRange { minimum: 30.0, maximum: 60.0, preferred: 60.0 });
        link.setPaused(true);
        let tick = RcBlock::new(|_: std::ptr::NonNull<NSTimer>| pulse());
        let timer = unsafe { NSTimer::timerWithTimeInterval_repeats_block(3600.0, true, &tick) };
        // The common modes include open menus, so Blot keeps moving behind them.
        unsafe {
            let run_loop = NSRunLoop::mainRunLoop();
            run_loop.addTimer_forMode(&timer, NSRunLoopCommonModes);
            link.addToRunLoop_forMode(&run_loop, NSRunLoopCommonModes);
        }
        let (jobs, replies) = trash::stomach();
        let now = Instant::now();
        App {
            mtm,
            keeper,
            timer,
            link,
            _status: status,
            _lock: lock,
            blot,
            senses,
            eyes,
            meals: store.meals(),
            store,
            painter: Painter::default(),
            canvas: Canvas::default(),
            print_canvas: Canvas::default(),
            skin,
            prints,
            printed: now,
            voice: Voice::default(),
            settings,
            jobs,
            replies,
            bowl: None,
            plate: VecDeque::new(),
            asked: None,
            note: None,
            recorder: Recorder::default(),
            behind: None,
            raised: now,
            last: now,
            saved: now,
            want_save: true,
            held: false,
            smelling: false,
            aside_until: None,
            away_until: None,
            screen_off: false,
            elsewhere: false,
        }
    }

    /// Full speed follows the screen itself, so motion is even. Anything slower
    /// uses the timer, which also catches the link if macOS pauses it.
    fn schedule(&mut self, wait: Duration) {
        let smooth = wait < Duration::from_millis(18);
        self.link.setPaused(!smooth);
        let next = if smooth { 0.1 } else { wait.as_secs_f64() };
        self.timer.setTolerance(next * 0.1);
        self.timer.setFireDate(&NSDate::dateWithTimeIntervalSinceNow(next));
    }

    /// Lives one moment and says how long until the next.
    fn step(&mut self) -> Duration {
        while let Some(m) = INBOX.with(|i| i.borrow_mut().pop_front()) {
            self.hear(m);
        }
        while let Ok(r) = self.replies.try_recv() {
            self.swallow(r);
        }
        if self.want_save && self.saved.elapsed() > Duration::from_secs(4) || self.saved.elapsed() > Duration::from_secs(300) {
            self.save();
        }
        if self.away_until.is_some_and(|t| Instant::now() > t) {
            self.away_until = None;
        }
        if self.screen_off || self.elsewhere || self.away_until.is_some() {
            return self.vanish(1000);
        }
        let on = match self.blot.on {
            On::Edge(w) | On::Behind(w) => Some(w),
            _ => None,
        };
        self.eyes.look(&mut self.senses, on, self.blot.asleep());
        if self.eyes.busy {
            return self.vanish(700);
        }

        let mut left = self.last.elapsed().as_secs_f32().min(0.4);
        self.last = Instant::now();
        while left > 0.0 {
            let dt = left.min(0.034);
            self.blot.tick(dt, &self.senses);
            self.recorder.watch(&self.blot, dt);
            left -= dt;
        }
        self.serve();
        for e in self.blot.events() {
            match e {
                Event::Sound(s) if self.settings.sound && !self.senses.mic => self.voice.say(s, self.blot.shape().pitch),
                Event::Sound(_) => {}
                Event::Save => self.want_save = true,
                Event::Restore => {
                    if let Some(m) = self.meals.pop() {
                        self.give_back(m);
                    }
                }
            }
        }
        self.reach();
        self.place();
        self.draw();
        let fps = self.blot.fps().min(if self.eyes.saving_power { 30.0 } else { 60.0 });
        let away = self.senses.cursor.dist(self.blot.position());
        Duration::from_secs_f32(place::pace(1.0 / fps, away))
    }

    fn vanish(&mut self, ms: u64) -> Duration {
        self.skin.hide();
        self.prints.hide();
        self.last = Instant::now();
        Duration::from_millis(ms)
    }

    /// Decides whether the pointer belongs to Blot right now or to the app below.
    fn reach(&mut self) {
        let p = self.senses.cursor;
        if self.held && !self.senses.button {
            // The button came up somewhere the panel could not see.
            self.held = false;
            self.blot.button_up();
        }
        if self.smelling && !self.eyes.dragging && self.bowl.is_none() {
            // The drag ended elsewhere and nobody said so.
            self.smelling = false;
            self.blot.food_near(None);
        }
        if self.aside_until.is_some_and(|t| Instant::now() > t) {
            self.aside_until = None;
        }
        let near = p.dist(self.blot.position()) < HALO;
        let feeding = self.eyes.dragging && near && !self.held;
        let touching = self.blot.touches(p) && self.aside_until.is_none();
        POINTER.set(p);
        IN_REACH.set(near);
        // A button already down over something else belongs to that something.
        let free = !self.senses.button;
        self.skin.catch(self.held || feeding || touching && free);
    }

    /// Keeps it in front of everything, or tucked just behind one window.
    fn place(&mut self) {
        let behind = self.blot.behind();
        let stale = self.raised.elapsed() > Duration::from_millis(if behind.is_some() { 250 } else { 1500 });
        if behind != self.behind || stale {
            self.raised = Instant::now();
            self.behind = behind;
            match behind {
                Some(w) => self.skin.just_behind(w),
                None => self.skin.to_front(),
            }
        }
    }

    fn draw(&mut self) {
        let k = self.eyes.sharpness(self.blot.position());
        self.painter.draw(&self.blot.shot(), k, &mut self.canvas);
        self.skin.show(&self.canvas, k, self.eyes.tall);

        if self.blot.marks.is_empty() {
            self.prints.hide();
        } else if self.printed.elapsed() > Duration::from_millis(80) {
            self.printed = Instant::now();
            if let Some(r) = marks_bounds(&self.blot.marks) {
                let (x, y) = ((r.x0 * k).floor() as i32, (r.y0 * k).floor() as i32);
                let (w, h) = ((r.w() * k) as usize + 2, (r.h() * k) as usize + 2);
                self.print_canvas.reset(x, y, w.min(8000), h.min(8000));
                self.painter.draw_marks(&self.blot.marks, k, &mut self.print_canvas);
                self.prints.show(&self.print_canvas, k, self.eyes.tall);
            }
        }
    }

    fn hear(&mut self, m: Msg) {
        match m {
            Msg::FoodNear(p, f) => {
                self.smelling = true;
                self.blot.food_near(Some((p, f)));
            }
            Msg::FoodGone => {
                self.smelling = false;
                self.blot.food_near(None);
            }
            Msg::Dropped(p, paths) => self.chew(p, paths),
            Msg::Press(p) => {
                self.held = true;
                self.blot.button_down(p);
            }
            Msg::Release => {
                if std::mem::take(&mut self.held) {
                    self.blot.button_up();
                }
            }
            Msg::Scrolled => self.aside_until = Some(Instant::now() + Duration::from_millis(1500)),
            Msg::Call => {
                self.away_until = None;
                self.blot.perform(Trick::Wave);
            }
            Msg::Pick(p) => self.pick(p),
            Msg::ScreenOff(b) => self.screen_off = b,
            Msg::Away(b) => self.elsewhere = b,
            Msg::Display => self.eyes.note_change(),
        }
    }

    fn save(&mut self) {
        (self.saved, self.want_save) = (Instant::now(), false);
        self.blot.remember_bed(&self.senses);
        self.store.save_mind(&self.blot.mind);
    }

    // Eating.

    fn chew(&mut self, at: V2, paths: Vec<PathBuf>) {
        let sure = self.asked.take().is_some_and(|(p, t)| p == paths && t.elapsed() < Duration::from_secs(30));
        let food = trash::taste(&paths);
        self.blot.food_near(Some((at, food)));
        self.bowl = Some(Bowl { at, food });
        let _ = self.jobs.send(Job::Eat { paths, sure, when: self.now() });
    }

    fn swallow(&mut self, r: Reply) {
        let bowl = self.bowl.take();
        match r {
            Reply::Refused(why) => {
                self.note = Some(format!("It left that alone, {why}"));
                self.blot.refuse();
            }
            Reply::Ask(paths) => {
                self.note = Some("Drop it once more if you are sure".into());
                self.asked = Some((paths, Instant::now()));
                self.blot.hesitate();
            }
            Reply::Eaten { meal, left } => {
                self.note = (left > 0).then(|| format!("It could not eat {left} of those, so they are still there"));
                let at = bowl.map_or(self.blot.position(), |b| b.at);
                self.plate.push_back((meal.food, meal.bytes, at));
                self.meals.push(meal);
                self.store.save_meals(&self.meals);
            }
            Reply::Returned { mut meal, still_gone } => {
                self.note = None;
                if !still_gone.is_empty() {
                    self.note = Some(format!("{} could not be put back, it is still in the Trash", meal.name()));
                    meal.bites = still_gone;
                    self.meals.push(meal);
                }
                self.store.save_meals(&self.meals);
            }
        }
    }

    /// Hands over what is ready, one mouthful at a time.
    fn serve(&mut self) {
        if let Some(b) = &self.bowl {
            self.blot.food_near(Some((b.at, b.food)));
        }
        if !matches!(self.blot.act, Act::Eat { .. } | Act::Burp) {
            if let Some((food, bytes, at)) = self.plate.pop_front() {
                self.blot.eat(food, bytes, at);
            }
        }
    }

    fn give_back(&mut self, m: Meal) {
        let _ = self.jobs.send(Job::Return(m));
    }

    // The menu.

    fn now(&self) -> u64 {
        (self.senses.unix * 1000.0) as u64
    }

    fn items(&mut self) -> Vec<Item> {
        let before = self.meals.len();
        self.meals.retain(|m| !m.bites.iter().all(trash::gone));
        if self.meals.len() != before {
            self.store.save_meals(&self.meals);
        }
        menu::items(&menu::State {
            note: self.note.as_deref(),
            meals: &self.meals,
            now: self.now(),
            calm: self.settings.calm,
            sound: self.settings.sound,
            login: unsafe { SMAppService::mainAppService().status() } == SMAppServiceStatus::Enabled,
            away: self.away_until.is_some(),
            shape: self.settings.shape,
        })
    }

    fn pick(&mut self, p: Pick) {
        match p {
            Pick::Clip => self.save_clip(),
            Pick::Clips => {
                let dir = self.store.clips();
                let _ = std::fs::create_dir_all(&dir);
                if let Some(u) = NSURL::from_directory_path(&dir) {
                    NSWorkspace::sharedWorkspace().openURL(&u);
                }
            }
            Pick::Calm => {
                self.settings.calm = !self.settings.calm;
                self.blot.calm = self.settings.calm;
                self.store.save_settings(self.settings);
            }
            Pick::Sound => {
                self.settings.sound = !self.settings.sound;
                self.store.save_settings(self.settings);
            }
            Pick::Login => self.toggle_login(),
            Pick::Break => {
                self.away_until = match self.away_until {
                    Some(_) => None,
                    None => Some(Instant::now() + Duration::from_secs(3600)),
                };
            }
            Pick::Quit => {
                self.save();
                // Quitting runs our own goodbye, so let this borrow end first.
                let mtm = self.mtm;
                let block = RcBlock::new(move || NSApplication::sharedApplication(mtm).terminate(None::<&AnyObject>));
                unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&block) };
            }
            Pick::Meal(n) if n < self.meals.len() => {
                let m = self.meals.remove(n);
                self.blot.burp(m.food);
                self.give_back(m);
            }
            Pick::Shape(n) => {
                if let Some(s) = shapes::all().get(n) {
                    self.settings.shape = s;
                    self.store.save_settings(self.settings);
                    self.blot.turn_into(s);
                }
            }
            Pick::Meal(_) => {}
        }
    }

    fn toggle_login(&mut self) {
        let r = unsafe {
            let me = SMAppService::mainAppService();
            match me.status() {
                SMAppServiceStatus::Enabled => me.unregisterAndReturnError(),
                _ => me.registerAndReturnError(),
            }
        };
        if let Err(e) = r {
            self.note = Some(format!("Start at login did not change, {}", e.localizedDescription()));
        }
    }

    fn save_clip(&mut self) {
        if self.recorder.is_empty() {
            return;
        }
        let film = self.recorder.clone();
        let when = NSDateFormatter::new();
        when.setDateFormat(Some(ns_string!("yyyy-MM-dd HH.mm.ss")));
        let name = format!("Blot {}.gif", when.stringFromDate(&NSDate::now()));
        let dir = self.store.clips();
        self.blot.perform(Trick::Bow);
        std::thread::spawn(move || {
            let _ = std::fs::create_dir_all(&dir);
            let part = dir.join(format!("{name}.part"));
            if std::fs::write(&part, film.gif()).is_ok() {
                let _ = std::fs::rename(part, dir.join(name));
            }
        });
    }
}
