//! Runs Blot on the Mac. The main thread owns everything you see. Files are
//! handled on another, so a slow disk never makes it stutter.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::fs::File;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use block2::RcBlock;
use blot_core::clip::Recorder;
use blot_core::paint::{marks_bounds, Canvas, Painter};
use blot_core::mix::Recipe;
use blot_core::{shapes, talk, v, Act, Blot, Event, Food, On, Rect, Senses, Prank, Shape, Sound, Talk, Trick, PRANKS, TRICKS, V2};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{define_class, msg_send, sel, AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::CGSize;
use objc2_foundation::*;
use objc2_quartz_core::{CADisplayLink, CAFrameRateRange};
use objc2_service_management::{SMAppService, SMAppServiceStatus};

use crate::bubble::Bubble;
use crate::ears::Ears;
use crate::eyes::Eyes;
use crate::menu::{self, Item, Login, Pick};
use crate::panel::{self, Panel};
use crate::store::{Pantry, Settings, Store};
use crate::trash::{self, Job, Reply, Stomach};
use crate::toy::Toy;
use crate::voice::Voice;
use crate::{book, chooser, eyes, hotkey, place};

/// How far away Blot notices that a file is coming and opens its mouth.
const HALO: f32 = 74.0;
/// How close a file has to be before he takes it from whatever is below. A quick
/// hand is done long before he has seen the file on himself.
const CLOSE: f32 = 58.0;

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
    Wear(&'static Shape),
    ScreenOff(bool),
    Away(bool),
    Display,
    Named(String),
    /// Music or Spotify started or stopped playing.
    Player(usize, bool),
}

thread_local! {
    static INBOX: RefCell<VecDeque<Msg>> = const { RefCell::new(VecDeque::new()) };
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static POINTER: Cell<V2> = const { Cell::new(V2::ZERO) };
}

/// Leaves a message for the next look. Safe to call from anywhere on this thread.
pub fn post(m: Msg) {
    INBOX.with(|i| i.borrow_mut().push_back(m));
}
/// Runs this once nothing is borrowed any more. Everything that opens a window or
/// waits for an answer goes through here.
fn later(f: impl Fn() + 'static) {
    unsafe { NSRunLoop::mainRunLoop().performBlock(&RcBlock::new(f)) };
}
/// Leaves a message and has it read at once. Nothing of his may be borrowed here.
pub fn tell(m: Msg) {
    post(m);
    pulse();
}
pub fn pointer() -> V2 {
    POINTER.get()
}
/// Where the pointer is right now, and whether a file let go here would land on Blot.
pub fn mouth() -> Option<(V2, bool)> {
    with_app(|a| {
        let p = NSEvent::mouseLocation();
        let p = place::flip_point(p.x, p.y, a.eyes.tall);
        (p, a.on_body(p))
    })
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
            chooser::hurry();
            with_app(|a| a.leave());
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
    let ready = |a: &mut App| {
        a.blot.stay();
        (a.items(), a.keeper.clone())
    };
    let Some((items, keeper)) = with_app(ready) else { return };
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

pub(crate) struct App {
    mtm: MainThreadMarker,
    keeper: Retained<Keeper>,
    timer: Retained<NSTimer>,
    link: Retained<CADisplayLink>,
    status: Retained<NSStatusItem>,
    /// Since when the menu bar says that the time is up.
    rang: Option<Instant>,
    clip: Arc<AtomicBool>,
    _lock: Option<File>,
    pub(crate) blot: Blot,
    pub(crate) senses: Senses,
    pub(crate) eyes: Eyes,
    pub(crate) ears: Ears,
    pub(crate) store: Store,
    painter: Painter,
    canvas: Canvas,
    print_canvas: Canvas,
    skin: Panel,
    prints: Panel,
    printed: Instant,
    pub(crate) talk: Talk,
    pub(crate) bubble: Bubble,
    /// They knew each other before he could talk.
    old_friend: bool,
    /// Made when the ball is taken out for the first time.
    toy: Option<Toy>,
    pub(crate) voice: Voice,
    settings: Settings,
    pantry: Pantry,
    /// The meals in the menu that was opened last.
    listed: Vec<u64>,
    stomach: Stomach,
    bowl: Option<Bowl>,
    plate: VecDeque<(u64, Food, u64, V2)>,
    /// The meal its belly gives back when clicked.
    tasted: Option<u64>,
    /// What it acts out once the file is really back.
    bringing: Option<Food>,
    /// Something is on its way out of the Trash. Finder may be asking about it.
    fetching: bool,
    /// Waiting to be dropped a second time.
    asked: Option<(Vec<PathBuf>, Instant)>,
    pub(crate) note: Option<String>,
    recorder: Recorder,
    behind: Option<u64>,
    raised: Instant,
    last: Instant,
    saved: Instant,
    want_save: bool,
    held: bool,
    smelling: bool,
    /// A file is right here, and when it was let go without reaching his mouth.
    offered: bool,
    rush: place::Rush,
    let_go: Option<Instant>,
    /// Scrolling over Blot belongs to the page below, so it steps aside.
    aside_until: Option<Instant>,
    away_until: Option<Instant>,
    /// Asked for from the menu. The window in front comes back first.
    mischief: Option<(Instant, Prank)>,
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
    let mut me = App::new(mtm, keeper, store, lock);
    me.first_day();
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
        let old_friend = store.mind().is_some();
        let mut talk = Talk::default();
        talk.chatty = settings.talk;
        let mut blot = match store.mind() {
            Some(m) => Blot::wake(m, &senses),
            None => Blot::hatch((senses.unix * 1000.0) as u64, &senses),
        };
        store.read_diary(&mut blot.mind.diary);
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
        let pantry = store.pantry();
        let now = Instant::now();
        App {
            mtm,
            keeper,
            timer,
            link,
            status,
            rang: None,
            clip: Arc::default(),
            _lock: lock,
            blot,
            senses,
            eyes,
            ears: Ears::new(mtm),
            stomach: Stomach::new(pantry.clone()),
            pantry,
            listed: Vec::new(),
            store,
            painter: Painter::default(),
            canvas: Canvas::default(),
            print_canvas: Canvas::default(),
            skin,
            prints,
            printed: now,
            talk,
            bubble: Bubble::new(mtm),
            old_friend,
            toy: None,
            voice: Voice::default(),
            settings,
            bowl: None,
            plate: VecDeque::new(),
            tasted: None,
            bringing: None,
            fetching: false,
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
            offered: false,
            rush: place::Rush::default(),
            let_go: None,
            aside_until: None,
            away_until: None,
            mischief: None,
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
        if self.rang.is_some_and(|t| t.elapsed() > Duration::from_secs(120)) {
            self.rang = None;
            self.sign(None);
        }
        if self.clip.swap(false, Ordering::Relaxed) {
            self.talk.tell(talk::CLIP);
        }
        while let Some(r) = self.stomach.reply() {
            self.swallow(r);
        }
        if self.want_save && self.saved.elapsed() > Duration::from_secs(4) || self.saved.elapsed() > Duration::from_secs(300) {
            self.save();
        }
        if self.away_until.is_some_and(|t| Instant::now() > t) {
            self.away_until = None;
        }
        if self.eyes.locked {
            self.eyes.locked = eyes::locked();
        }
        if self.screen_off || self.elsewhere || self.eyes.locked || self.away_until.is_some() {
            self.eyes.clocks(&mut self.senses);
            self.ring(false);
            return self.vanish(1000);
        }
        let on = match self.blot.on {
            On::Edge(w) | On::Behind(w) => Some(w),
            _ => None,
        };
        self.eyes.look(&mut self.senses, on, self.blot.asleep());
        let wanted = self.blot.listening() && !self.senses.mic && !self.eyes.saving_power;
        self.senses.music = self.ears.music(wanted, self.senses.up);
        #[cfg(feature = "puppet")]
        crate::puppet::act(self);
        self.ring(!self.eyes.busy);
        if self.eyes.busy {
            return self.vanish(700);
        }

        let mut left = self.last.elapsed().as_secs_f32().min(0.4);
        self.last = Instant::now();
        while left > 0.0 {
            let dt = left.min(0.034);
            self.blot.tick(dt, &self.senses);
            self.recorder.watch(&self.blot, dt);
            self.talk.tick(dt, &self.blot, &self.senses);
            left -= dt;
        }
        self.meet();
        chooser::insist();
        if let Some((_, p)) = self.mischief.take_if(|m| Instant::now() > m.0) {
            self.blot.prank(p, &self.senses);
        }
        self.serve();
        if self.settings.sound && !self.senses.mic && self.blot.may_speak() {
            self.voice.ready();
        }
        for e in self.blot.events() {
            match e {
                Event::Sound(s) if self.settings.sound && !self.senses.mic => self.voice.say(s, self.blot.shape().pitch),
                Event::Sound(_) => {}
                Event::Save => self.want_save = true,
                Event::Restore => {
                    if let Some(when) = self.tasted.take() {
                        self.fetching = true;
                        self.stomach.send(Job::Return { when });
                    }
                }
            }
        }
        self.reach();
        self.place();
        self.draw();
        let fps = self.blot.fps().min(if self.eyes.saving_power { 30.0 } else { 60.0 });
        let away = self.senses.cursor.dist(self.blot.position());
        Duration::from_secs_f32(place::pace(1.0 / fps, away, self.senses.button))
    }

    /// Says that the time to focus is over, also when Blot cannot be seen.
    fn ring(&mut self, seen: bool) {
        if self.blot.rings(&self.senses) {
            self.note = Some("Time’s up. Nice. Go stretch for a bit".into());
            if seen {
                self.talk.tell(talk::TIME_IS_UP);
            }
            self.rang = Some(Instant::now());
            self.sign(Some("Time’s up"));
        }
    }

    /// Words beside the drop in the menu bar, which can be seen when he cannot.
    fn sign(&self, text: Option<&str>) {
        self.status.setLength(if text.is_some() { NSVariableStatusItemLength } else { NSSquareStatusItemLength });
        if let Some(b) = self.status.button(self.mtm) {
            b.setTitle(&NSString::from_str(text.unwrap_or("")));
            b.setImagePosition(if text.is_some() { NSCellImagePosition::ImageLeading } else { NSCellImagePosition::ImageOnly });
        }
    }

    fn vanish(&mut self, ms: u64) -> Duration {
        self.blot.drop_ball(&self.senses);
        self.skin.hide();
        self.prints.hide();
        self.bubble.hide();
        if let Some(t) = &mut self.toy {
            t.hide();
        }
        // His copy of the last meal does not wait, so neither does the offer.
        self.blot.allow_undo((self.blot.undo_left() - self.last.elapsed().as_secs_f32()).max(0.0));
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
        if self.blot.ball_held() && !self.senses.button {
            self.blot.drop_ball(&self.senses);
        }
        let busy = self.held || self.blot.ball_held();
        let coming = self.eyes.dragging && !busy && p.dist(self.blot.position()) < HALO;
        if self.smelling && !coming && self.bowl.is_none() {
            // The drag went elsewhere and nobody said so.
            self.smelling = false;
            self.blot.food_near(None);
        }
        if self.aside_until.is_some_and(|t| Instant::now() > t) {
            self.aside_until = None;
        }
        // The mouth opens for a file that is still on its way. The panel takes the drag
        // from whatever is below when it is close, and he only eats what is let go on him.
        let on = coming && self.on_body(p);
        let away = p.dist(self.blot.position());
        let close = away < CLOSE;
        if self.senses.button {
            self.offered = !busy && self.eyes.dragging_files();
        } else if std::mem::take(&mut self.offered) && close {
            self.let_go = Some(Instant::now());
        }
        let file = coming && self.offered;
        let feeding = on || file && close;
        if self.let_go.take_if(|t| t.elapsed() > Duration::from_millis(600)).is_some() {
            self.talk.tell(talk::MISSED);
        }
        if file && !on && self.bowl.is_none() {
            self.smelling = true;
            self.blot.food_near(Some((p, Food::Other)));
        }
        let touching = self.blot.catches(p) && self.aside_until.is_none();
        POINTER.set(p);
        // A button already down over something else belongs to that something.
        let free = !self.senses.button;
        // The panel has to be ready before the file is here, because a flick crosses
        // the last stretch between two looks. A tab or a bit of text is none of his business.
        let other = self.eyes.dragging && !self.offered;
        let flick = !free && !busy && away < CLOSE + self.rush.follow(p, Instant::now()) * 0.12 && !other;
        // The drop arrives a moment after the button came up.
        self.skin.catch(self.held || feeding || flick || self.let_go.is_some() || touching && free);
        if let Some(t) = &mut self.toy {
            t.catch(&self.blot, p, self.senses.button);
        }
        self.bubble.catch(p, self.senses.button, self.aside_until.is_some());
    }

    pub(crate) fn on_body(&self, p: V2) -> bool {
        place::on_body(p, |q| self.blot.touches(q))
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
                None => {
                    self.toy.iter().for_each(Toy::raise_shadow);
                    self.skin.to_front();
                    self.toy.iter().for_each(Toy::raise_ball);
                }
            }
            self.bubble.raise();
        }
    }

    fn draw(&mut self) {
        let k = self.eyes.sharpness(self.blot.position());
        self.painter.draw(&self.blot.shot(), k, &mut self.canvas);
        self.skin.show(&self.canvas, k, self.eyes.tall, self.blot.position());
        if let Some(t) = &mut self.toy {
            t.draw(&self.blot, k, self.eyes.tall);
        }
        self.speak(k);

        if self.blot.marks.is_empty() {
            self.prints.hide();
        } else if self.printed.elapsed() > Duration::from_millis(80) {
            self.printed = Instant::now();
            if let Some(r) = marks_bounds(&self.blot.marks) {
                let (x, y) = ((r.x0 * k).floor() as i32, (r.y0 * k).floor() as i32);
                let (w, h) = ((r.w() * k) as usize + 2, (r.h() * k) as usize + 2);
                self.print_canvas.reset(x, y, w.min(8000), h.min(8000));
                self.painter.draw_marks(&self.blot.marks, k, &mut self.print_canvas);
                self.prints.show(&self.print_canvas, k, self.eyes.tall, v(r.center().x, r.y0));
            }
        }
    }

    fn speak(&mut self, k: f32) {
        let shown = self.talk.shown();
        let him = shown.and_then(|_| talk::outline(&self.canvas));
        let c = self.blot.position();
        let near = |s: &&blot_core::Screen| v(c.x.clamp(s.work.x0, s.work.x1), c.y.clamp(s.work.y0, s.work.y1)).dist(c);
        let screens = self.senses.screens.iter();
        let Some(s) = screens.min_by(|a, b| near(a).total_cmp(&near(b))) else { return self.bubble.hide() };
        let room = Rect::new(s.work.x0 * k, s.work.y0 * k, s.work.x1 * k, s.work.y1 * k);
        self.bubble.draw(shown, him, room, k, self.eyes.tall);
    }

    /// Says hello once, when he has settled and someone is there to see it.
    fn meet(&mut self) {
        let settled = self.blot.act.is_calm() && self.blot.on != On::Air;
        if self.settings.met || !settled || self.senses.idle > 30.0 {
            return;
        }
        if self.old_friend {
            self.talk.news(self.settings.sound);
        } else {
            self.talk.hello();
        }
        self.settings.met = true;
        self.store.save_settings(self.settings);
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
            Msg::Dropped(p, paths) => {
                (self.offered, self.let_go) = (false, None);
                self.chew(p, paths)
            }
            Msg::Press(p) if self.bubble.touches(p) => {
                if self.talk.offers() {
                    self.blot.tapped();
                } else {
                    self.talk.skip();
                }
            }
            Msg::Press(p) if self.blot.grab_ball(p) => {}
            Msg::Press(p) => {
                self.held = true;
                self.blot.press_on(p);
            }
            Msg::Release => {
                self.blot.drop_ball(&self.senses);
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
            Msg::Wear(s) => {
                self.away_until = None;
                if s != self.blot.shape() {
                    self.become_a(s);
                }
            }
            Msg::ScreenOff(b) => self.screen_off = b,
            Msg::Away(b) => self.elsewhere = b,
            Msg::Display => {
                self.eyes.note_change();
                // Footprints would hang in the air where the floor used to be.
                self.blot.marks.clear();
                if let Some(t) = &mut self.toy {
                    t.look_again();
                }
            }
            Msg::Named(name) => {
                self.blot.mind.diary.call_it(&name);
                self.blot.perform(Trick::Hop);
                self.save();
                let diary = self.blot.mind.diary.clone();
                later(move || book::renamed(&diary));
            }
            Msg::Player(who, playing) => self.ears.tune.said(who, playing),
        }
    }

    fn save(&mut self) {
        (self.saved, self.want_save) = (Instant::now(), false);
        self.blot.remember_bed(&self.senses);
        // The diary goes first. If the power fails in between, a day is still open
        // that already has its page, and that is noticed.
        if std::mem::take(&mut self.blot.mind.diary.changed) {
            self.store.save_diary(&self.blot.mind.diary);
        }
        self.store.save_mind(&self.blot.mind);
    }

    /// Finishes the file in hand, so that nothing goes to the Trash unrecorded.
    fn leave(&mut self) {
        self.stomach.finish(Duration::from_secs(5));
        self.save();
    }

    // Eating.

    pub(crate) fn chew(&mut self, at: V2, paths: Vec<PathBuf>) {
        if self.fetching {
            // Eaten later, it would go to the Trash when nobody expects that any more.
            self.talk.tell(talk::WAIT);
            return self.blot.refuse();
        }
        let sure = self.asked.take().is_some_and(|(p, t)| p == sorted(&paths) && t.elapsed() < Duration::from_secs(30));
        let food = trash::taste(&paths);
        self.blot.food_near(Some((at, food)));
        self.bowl = Some(Bowl { at, food });
        self.stomach.send(Job::Eat { paths, sure, when: self.now() });
    }

    fn swallow(&mut self, r: Reply) {
        let bowl = self.bowl.take();
        match r {
            Reply::Refused(why) => {
                self.talk.tell(match why.strip_prefix("He left that alone, ") {
                    Some(w) => talk::nope(w),
                    None => why.clone(),
                });
                self.note = Some(why);
                self.blot.refuse();
            }
            Reply::Ask(paths) => {
                self.note = Some("Drop it once more if you are sure".into());
                self.talk.tell(talk::TWICE);
                self.asked = Some((sorted(&paths), Instant::now()));
                self.blot.hesitate();
            }
            Reply::Eaten { when, food, bytes, note } => {
                self.note = note;
                let at = bowl.map_or(self.blot.position(), |b| b.at);
                self.plate.push_back((when, food, bytes, at));
            }
            Reply::Returned(h) => {
                self.fetching = false;
                self.bowl = bowl;
                self.note = h.note;
                if h.any {
                    self.talk.tell(talk::BACK);
                }
                match self.bringing.take() {
                    Some(food) if h.any => self.blot.burp(food),
                    None if h.any => {}
                    _ => self.blot.refuse(),
                }
                // It is not where the person would look, so Finder shows them.
                let show: Vec<_> = h.show.iter().filter_map(NSURL::from_file_path).collect();
                if !show.is_empty() {
                    NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&show));
                }
            }
        }
    }

    /// Hands over what is ready, one mouthful at a time.
    fn serve(&mut self) {
        if let Some(b) = &self.bowl {
            self.blot.food_near(Some((b.at, b.food)));
        }
        if !matches!(self.blot.act, Act::Eat { .. } | Act::Burp) {
            if let Some((when, food, bytes, at)) = self.plate.pop_front() {
                self.tasted = Some(when);
                self.blot.eat(food, bytes, at);
            }
        }
    }

    // The menu.

    fn now(&self) -> u64 {
        (eyes::wall() * 1000.0) as u64
    }

    pub(crate) fn items(&mut self) -> Vec<Item> {
        if self.rang.take().is_some() {
            self.sign(None);
        }
        self.pantry.cross_out(trash::gone);
        let mut meals = self.pantry.all();
        // Those on a disk that is not plugged in are kept, but there is no point in showing them.
        meals.retain(|m| !m.bites.iter().all(trash::away));
        self.listed = meals.iter().map(|m| m.when).collect();
        let diary = &self.blot.mind.diary;
        menu::items(&menu::State {
            note: self.note.as_deref(),
            meals: &meals,
            now: self.now(),
            calm: self.settings.calm,
            sound: self.settings.sound,
            talk: self.settings.talk,
            mic: self.senses.mic,
            on: self.blot.on,
            feeling: self.blot.feeling(),
            knows: TRICKS.map(|t| self.blot.mind.knows(t)),
            login: match unsafe { SMAppService::mainAppService().status() } {
                SMAppServiceStatus::Enabled => Login::On,
                _ if trash::at_home() => Login::Off,
                _ => Login::Homeless,
            },
            away: self.away_until.is_some(),
            who: diary.who(),
            named: !diary.name.is_empty(),
            occasion: diary.occasion(),
            ball_out: self.blot.ball_out(),
            focus: self.blot.focus_left(self.senses.unix),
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
                if self.settings.sound {
                    self.talk.tell(if self.senses.mic { talk::MIC } else { talk::LOUD });
                    self.voice.say(Sound::Aha, self.blot.shape().pitch);
                }
            }
            Pick::Prank(n) => {
                self.away_until = None;
                self.mischief = PRANKS.get(n).map(|p| (Instant::now() + Duration::from_millis(600), p.0));
            }
            Pick::Talk => {
                self.settings.talk = !self.settings.talk;
                self.talk.chatty = self.settings.talk;
                self.store.save_settings(self.settings);
            }
            Pick::Nap | Pick::Dance | Pick::Climb | Pick::Peek | Pick::Trick(_) => {
                self.away_until = None;
                match p {
                    Pick::Nap => self.blot.nap(),
                    Pick::Dance => self.blot.boogie(),
                    Pick::Climb => self.blot.climb(&self.senses),
                    Pick::Trick(n) if n < TRICKS.len() => self.blot.perform(TRICKS[n]),
                    _ => _ = self.blot.try_peek(),
                }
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
            Pick::Meal(n) => {
                if let Some(m) = self.listed.get(n).and_then(|when| self.pantry.find(*when)) {
                    self.bringing = Some(m.food);
                    self.fetching = true;
                    self.stomach.send(Job::Return { when: m.when });
                }
            }
            Pick::Shape(n) => {
                if let Some(s) = shapes::all().get(n) {
                    self.become_a(s);
                }
            }
            Pick::Surprise => self.become_a(Recipe::random(self.now() as u32).shape()),
            Pick::Shapes => {
                let (mtm, near, worn, tall) = (self.mtm, self.blot.position(), self.settings.shape, self.eyes.tall);
                let work = self.senses.screen_at(near).work;
                later(move || chooser::open(mtm, worn, near, work, tall));
            }
            Pick::Diary => {
                let (mtm, near, tall) = (self.mtm, self.blot.position(), self.eyes.tall);
                let (diary, clips) = (self.blot.mind.diary.clone(), self.store.clips());
                later(move || book::open(mtm, near, tall, &diary, clips.clone()));
            }
            Pick::Name => {
                let (mtm, name) = (self.mtm, self.blot.mind.diary.name.clone());
                later(move || book::ask_name(mtm, &name));
            }
            Pick::Ball if self.blot.ball_out() => self.blot.put_away_ball(),
            Pick::Ball => {
                let mtm = self.mtm;
                self.toy.get_or_insert_with(|| Toy::new(mtm));
                self.away_until = None;
                self.blot.take_out_ball(&self.senses);
                self.raised -= Duration::from_secs(2);
            }
            Pick::Focus | Pick::FocusLong => {
                self.away_until = None;
                self.blot.focus(if p == Pick::Focus { 1500.0 } else { 3000.0 }, &self.senses);
            }
            Pick::Unfocus => self.blot.stop_focus(),
        }
    }

    fn become_a(&mut self, s: &'static Shape) {
        self.settings.shape = s;
        self.store.save_settings(self.settings);
        self.blot.turn_into(s);
        chooser::worn(s);
    }

    /// Starts with the Mac from the first day. Only once, so whoever turns it off
    /// here or in System Settings has the last word.
    fn first_day(&mut self) {
        let test = std::env::var_os("BLOT_HOME").is_some();
        if self.settings.settled || test || trash::bundle().extension().is_none() || !trash::at_home() {
            return;
        }
        let me = unsafe { SMAppService::mainAppService() };
        let on = || unsafe { me.status() } == SMAppServiceStatus::Enabled;
        if on() || unsafe { me.registerAndReturnError() }.is_ok() {
            self.settings.settled = true;
            self.store.save_settings(self.settings);
        }
    }

    fn toggle_login(&mut self) {
        self.settings.settled = true;
        self.store.save_settings(self.settings);
        let r = unsafe {
            let me = SMAppService::mainAppService();
            match me.status() {
                SMAppServiceStatus::Enabled => me.unregisterAndReturnError(),
                // It was turned off in System Settings, and only there can it be turned on.
                SMAppServiceStatus::RequiresApproval => {
                    SMAppService::openSystemSettingsLoginItems();
                    Ok(())
                }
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
        let (dir, done) = (self.store.clips(), self.clip.clone());
        self.blot.perform(Trick::Bow);
        std::thread::spawn(move || {
            let _ = std::fs::create_dir_all(&dir);
            let part = dir.join(format!("{name}.part"));
            if std::fs::write(&part, film.gif()).is_ok() {
                let saved = std::fs::rename(part, dir.join(name)).is_ok();
                done.store(saved, Ordering::Relaxed);
            }
        });
    }
}

/// The same things can be dropped again in another order, because the one under
/// the pointer comes first.
fn sorted(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut p = paths.to_vec();
    p.sort();
    p
}
