//! Runs Blot on the real desktop. One thread owns everything you see. Files are
//! handled on another, so a slow disk never makes it stutter.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use blot_core::blot::{SLIP, UNDO_SECONDS};
use blot_core::clip::Recorder;
use blot_core::paint::{marks_bounds, Canvas, Painter};
use blot_core::{talk, v, Act, Blot, Event, Food, On, Prank, Rect, Senses, Shape, Sound, Talk, Trick, PRANKS, TRICKS, V2};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::awake::{self, Awake};
use crate::belly::{about_eating, about_returning, brief, Meals, Reply, Stomach};
use crate::book;
use crate::bubble::Bubble;
use crate::chooser;
use crate::ears::Ears;
use crate::eyes::{self, Eyes};
use crate::login::Login;
use crate::menu::{self, Item, Tray};
use crate::mouth::Mouth;
use crate::nose::{Load, Nose, Smell, CLOSE, HALO, REACH};
use crate::sprite::Sprite;
use crate::store::{Settings, Store};
use crate::toy::Toy;
use crate::voice::Voice;

/// How long the net stays out after the button came up.
const LINGER: Duration = Duration::from_millis(500);

const HELLO: u32 = WM_APP + 2;
const SAVED: u32 = WM_APP + 3;

const CLIP: u32 = 1;
const CLIPS: u32 = 2;
const CALM: u32 = 3;
const SOUND: u32 = 4;
const LOGIN: u32 = 5;
const BREAK: u32 = 6;
const QUIT: u32 = 7;
pub(crate) const SHAPES: u32 = 8;
const DIARY: u32 = 9;
const NAME: u32 = 10;
pub(crate) const BALL: u32 = 40;
const TALK: u32 = 14;
const NAP: u32 = 15;
const DANCE: u32 = 16;
const CLIMB: u32 = 17;
const PEEK: u32 = 18;
const PRANK: u32 = 20;
const TRICK: u32 = 50;
const FOCUS: u32 = 11;
const FOCUS_LONG: u32 = 12;
const UNFOCUS: u32 = 13;
const MEAL: u32 = 100;
/// How many meals are shown at once.
const PAGE: usize = 15;
/// Windows closes a program that takes longer than about five seconds to say goodbye.
const GOODBYE: Duration = Duration::from_secs(4);

#[derive(Debug)]
pub enum Msg {
    FoodNear(i32, i32, Food),
    /// Something is dragged over it that is not a file.
    NotFood,
    FoodGone,
    Dropped(i32, i32, Vec<PathBuf>),
    Press(i32, i32),
    /// The bubble was clicked.
    Read,
    Release,
    GrabBall(i32, i32),
    DropBall,
    Menu,
    Call,
    Clip,
    Saved,
    /// The last notice was clicked.
    Told,
    Pick(u32),
    Wear(&'static Shape),
    Named(String),
    ScreenOff(bool),
    Locked(bool),
    /// Something about the session changed, so ask how things are.
    Doubt,
    Woke,
    Display,
    TrayLost,
    Save,
    Leave,
    Quit,
}

thread_local! {
    static INBOX: RefCell<VecDeque<Msg>> = const { RefCell::new(VecDeque::new()) };
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static TRAY_LOST: u32 = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
}

pub fn post(m: Msg) {
    INBOX.with(|i| i.borrow_mut().push_back(m));
}

/// Timing marks, only in test builds.
fn lap(_slot: Option<usize>) {
    #[cfg(feature = "puppet")]
    crate::puppet::lap(_slot);
}

/// Something is on its way down while Windows moves the file.
struct Bowl {
    when: u64,
    at: V2,
    food: Food,
}

pub struct App {
    pub(crate) blot: Blot,
    pub(crate) senses: Senses,
    pub(crate) eyes: Eyes,
    ears: Ears,
    pub(crate) store: Store,
    #[cfg_attr(not(feature = "puppet"), allow(dead_code))]
    pub(crate) mouth: IDropTarget,
    painter: Painter,
    canvas: Canvas,
    print_canvas: Canvas,
    sprite: Sprite,
    prints: Sprite,
    /// Made when the ball is taken out for the first time.
    toy: Option<Toy>,
    printed: Instant,
    talk: Talk,
    bubble: Option<Bubble>,
    /// He has already said that he does not eat what is being dragged.
    puzzled: bool,
    tray: Tray,
    tried: Instant,
    awake: Awake,
    began: u64,
    login: Login,
    voice: Voice,
    settings: Settings,
    /// They knew each other before he could talk.
    old_friend: bool,
    meals: Meals,
    stomach: Stomach,
    /// The meals in the menu that was opened last.
    offered: Vec<u64>,
    /// The meal a click on the belly brings back.
    undoable: Option<u64>,
    /// The meal picked from the menu, which is brought up once it is back.
    picked: Option<u64>,
    nose: Nose,
    bowl: Option<Bowl>,
    plate: VecDeque<(u64, Food, u64, V2)>,
    /// Waiting to be dropped a second time.
    asked: Option<(Vec<PathBuf>, Instant)>,
    note: Option<String>,
    /// The folder that the last notice was about.
    told: Option<PathBuf>,
    recorder: Recorder,
    behind: Option<u64>,
    pub(crate) last: Instant,
    pub(crate) frames: u64,
    saved: Instant,
    want_save: bool,
    raised: Instant,
    pressed_at: Option<V2>,
    away_until: Option<Instant>,
    /// Asked for from the menu. The window in front comes back first.
    mischief: Option<(Instant, Prank)>,
    want_menu: bool,
    menu_open: bool,
    /// When the net around him was last out, and how far it went.
    cast: Option<(Instant, f32)>,
    /// The button went down over a folder or the desktop.
    from_files: bool,
    pub(crate) quit: bool,
}

unsafe extern "system" fn on_sprite(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    let at = || ((b.0 & 0xffff) as i16 as i32, (b.0 >> 16 & 0xffff) as i16 as i32);
    unsafe {
        match m {
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_SETCURSOR => {
                if let Ok(c) = LoadCursorW(None, IDC_HAND) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                SetCapture(w);
                let mut p = POINT { x: at().0, y: at().1 };
                let _ = windows::Win32::Graphics::Gdi::ClientToScreen(w, &mut p);
                post(Msg::Press(p.x, p.y));
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
            }
            WM_CAPTURECHANGED => post(Msg::Release),
            WM_RBUTTONUP => post(Msg::Menu),
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => pass_wheel(m, a, b),
            _ => return DefWindowProcW(w, m, a, b),
        }
    }
    LRESULT(0)
}

/// Scrolling over Blot should scroll the page underneath.
pub(crate) fn pass_wheel(m: u32, a: WPARAM, b: LPARAM) {
    APP.with(|app| {
        let app = app.try_borrow();
        let Some(app) = app.as_ref().ok().and_then(|a| a.as_ref()) else { return };
        if let Some(under) = app.senses.window_at(app.senses.cursor) {
            unsafe {
                let _ = PostMessageW(Some(HWND(under.id as isize as *mut _)), m, a, b);
            }
        }
    });
}

unsafe extern "system" fn on_control(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    match m {
        menu::TRAY => match b.0 as u32 & 0xffff {
            WM_CONTEXTMENU => post(Msg::Menu),
            NIN_SELECT => post(Msg::Call),
            NIN_BALLOONUSERCLICK => post(Msg::Told),
            _ => {}
        },
        HELLO => post(Msg::Call),
        SAVED => post(Msg::Saved),
        WM_HOTKEY if a.0 as i32 == awake::HOTKEY => post(Msg::Clip),
        WM_TIMER => pulse(),
        WM_DISPLAYCHANGE | WM_DPICHANGED => post(Msg::Display),
        WM_WTSSESSION_CHANGE => match a.0 as u32 {
            WTS_SESSION_LOCK => post(Msg::Locked(true)),
            WTS_SESSION_UNLOCK => post(Msg::Locked(false)),
            _ => post(Msg::Doubt),
        },
        WM_POWERBROADCAST => {
            match a.0 as u32 {
                PBT_POWERSETTINGCHANGE if b.0 != 0 => {
                    let s = unsafe { &*(b.0 as *const POWERBROADCAST_SETTING) };
                    if s.PowerSetting == GUID_CONSOLE_DISPLAY_STATE {
                        post(Msg::ScreenOff(s.Data[0] == 0));
                    }
                }
                PBT_APMSUSPEND => {
                    post(Msg::Save);
                    pulse();
                }
                PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => post(Msg::Woke),
                _ => {}
            }
            return LRESULT(1);
        }
        WM_ENDSESSION if a.0 != 0 => {
            // An installer that needs the file asks for this one to go.
            post(if b.0 as u32 & ENDSESSION_CLOSEAPP != 0 { Msg::Quit } else { Msg::Leave });
            pulse();
        }
        #[cfg(not(feature = "puppet"))]
        WM_SETTINGCHANGE => menu::follow_theme(),
        WM_CLOSE => post(Msg::Quit),
        _ if m == TRAY_LOST.with(|t| *t) => post(Msg::TrayLost),
        _ => return unsafe { DefWindowProcW(w, m, a, b) },
    }
    LRESULT(0)
}

fn pulse() {
    APP.with(|a| {
        if let Ok(mut a) = a.try_borrow_mut() {
            if let Some(a) = a.as_mut() {
                a.step();
            }
        }
    });
}

/// Tells the real one apart from copies on trial.
fn title() -> HSTRING {
    std::env::var_os("BLOT_HOME").map_or("Blot".into(), |home| HSTRING::from(home.as_os_str()))
}

pub fn run() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let name = Store::open().home.to_string_lossy().to_lowercase().replace(['\\', ':'], "_");
        let how = std::env::args().nth(1).unwrap_or_default();
        let Ok(lock) = CreateMutexW(None, true, &HSTRING::from(format!("Local\\Blot{name}"))) else { return };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // After a crash the old copy may need a moment to be gone.
            let wait = if how == "--again" { 10_000 } else { 0 };
            if !matches!(WaitForSingleObject(lock, wait), WAIT_OBJECT_0 | WAIT_ABANDONED) {
                // Opening it twice just calls over the one that is already here.
                if let (true, Ok(w)) = (how.is_empty(), FindWindowW(w!("BlotControl"), &title())) {
                    let _ = PostMessageW(Some(w), HELLO, WPARAM(0), LPARAM(0));
                }
                return;
            }
        }
        // The installer looks for this one, which copies on trial do not have.
        let _here = std::env::var_os("BLOT_HOME").is_none().then(|| CreateMutexW(None, false, w!("Local\\Blot is running")));
        awake::insure();
        if OleInitialize(None).is_err() {
            return;
        }
        menu::follow_theme();
        // Windows may still be putting the desktop together.
        let app = (0..60).find_map(|tries| {
            std::thread::sleep(Duration::from_secs(tries.min(1)));
            App::new(Store::open()).ok()
        });
        if let Some(app) = app {
            APP.with(|a| *a.borrow_mut() = Some(app));
            live();
            APP.with(|a| a.borrow_mut().take());
        }
        OleUninitialize();
    }
}

fn live() {
    let mut due = Instant::now();
    loop {
        let began = Instant::now();
        let mut woken = false;
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if !book::heard(&m) {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
        }
        woken |= INBOX.with(|i| !i.borrow().is_empty()) || eyes::changed();
        if !woken && Instant::now() < due {
            rest(due);
            continue;
        }
        let (wait, menu, owner, quit) = APP.with(|a| {
            let mut a = a.borrow_mut();
            let a = a.as_mut().unwrap();
            let wait = a.step();
            let menu = std::mem::take(&mut a.want_menu).then(|| {
                a.blot.stay();
                a.menu()
            });
            a.menu_open = menu.is_some();
            (wait, menu, a.tray_owner(), a.quit)
        });
        #[cfg(feature = "puppet")]
        crate::puppet::drag();
        if quit {
            return;
        }
        if let Some(items) = menu {
            let picked = menu::choose(owner, &items);
            APP.with(|a| a.borrow_mut().iter_mut().for_each(|a| a.menu_open = false));
            post(Msg::Pick(picked));
            continue;
        }
        if wait < Duration::from_millis(18) {
            next_frame(began, wait);
            due = Instant::now();
        } else {
            due = Instant::now() + wait;
        }
    }
}

/// Waits for the screen itself, so motion is even. Fast screens get every second
/// or third picture. When there is no screen to wait for it just waits.
fn next_frame(began: Instant, wait: Duration) {
    while began.elapsed() < wait.mul_f32(0.75) {
        let asked = Instant::now();
        let ok = unsafe { DwmFlush() }.is_ok();
        if !ok || asked.elapsed() < Duration::from_micros(300) {
            std::thread::sleep(Duration::from_millis(3));
        }
    }
}

fn rest(due: Instant) {
    let ms = due.saturating_duration_since(Instant::now()).as_millis() as u32 + 1;
    unsafe {
        MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
    }
}

pub(crate) fn class(name: PCWSTR, f: WNDPROC) {
    unsafe {
        let c = WNDCLASSW {
            lpfnWndProc: f,
            hInstance: GetModuleHandleW(None).unwrap_or_default().into(),
            lpszClassName: name,
            ..Default::default()
        };
        RegisterClassW(&c);
    }
}

impl App {
    fn new(store: Store) -> Result<App> {
        class(w!("Blot"), Some(on_sprite));
        class(w!("BlotPrints"), Some(quiet));
        class(w!("BlotControl"), Some(on_control));
        class(w!("BlotSheet"), Some(chooser::on_sheet));
        class(w!("BlotBook"), Some(book::on_book));
        class(w!("BlotPage"), Some(book::on_page));
        let sprite = Sprite::new(w!("Blot"), w!("Blot"), false)?;
        let prints = Sprite::new(w!("BlotPrints"), w!("Blot"), true)?;
        let mouth: IDropTarget = Mouth::new(sprite.hwnd).into();
        let control = unsafe {
            RegisterDragDrop(sprite.hwnd, &mouth)?;
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                w!("BlotControl"),
                &title(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )?
        };
        let login = Login::new();
        login.settle(&store.home);
        let mut eyes = Eyes::new();
        eyes.own = vec![sprite.hwnd, prints.hwnd, control];
        let mut senses = Senses::default();
        eyes.look(&mut senses, None, false);
        let settings = store.settings();
        let old_friend = store.mind().is_some();
        let mut blot = match store.mind() {
            Some(m) => Blot::wake(m, &senses),
            None => Blot::hatch((senses.unix * 1000.0) as u64, &senses),
        };
        blot.calm = settings.calm;
        blot.wear(settings.shape);
        let mut talk = Talk::default();
        talk.chatty = settings.talk;
        let bubble = Bubble::new().ok();
        eyes.own.extend(bubble.iter().map(|b| b.window()));
        let meals = store.meals();
        store.read_diary(&mut blot.mind.diary);
        let mut tray = Tray::new(control);
        tray.name = blot.mind.diary.who().into();
        tray.keep();
        let now = Instant::now();
        Ok(App {
            blot,
            senses,
            eyes,
            ears: Ears::default(),
            stomach: Stomach::new(meals.clone()),
            meals,
            offered: Vec::new(),
            undoable: None,
            picked: None,
            nose: Nose::default(),
            store,
            mouth,
            painter: Painter::default(),
            canvas: Canvas::default(),
            print_canvas: Canvas::default(),
            sprite,
            prints,
            toy: None,
            printed: now,
            talk,
            bubble,
            puzzled: false,
            tray,
            tried: now,
            awake: Awake::new(control),
            began: awake::began(),
            login,
            voice: Voice::default(),
            settings,
            old_friend,
            bowl: None,
            plate: VecDeque::new(),
            asked: None,
            note: None,
            told: None,
            recorder: Recorder::default(),
            behind: None,
            last: now,
            frames: 0,
            saved: now,
            want_save: true,
            raised: now,
            pressed_at: None,
            away_until: None,
            mischief: None,
            want_menu: false,
            menu_open: false,
            cast: None,
            from_files: false,
            quit: false,
        })
    }

    fn tray_owner(&self) -> HWND {
        self.tray.owner()
    }

    fn world(&self, x: i32, y: i32) -> V2 {
        v(x as f32 / self.eyes.scale, y as f32 / self.eyes.scale)
    }

    /// Lives one moment and says how long until the next.
    pub fn step(&mut self) -> Duration {
        #[cfg(feature = "puppet")]
        crate::puppet::orders(self);
        lap(None);
        if self.awake.slept() {
            self.revive();
        }
        while let Some(m) = INBOX.with(|i| i.borrow_mut().pop_front()) {
            self.hear(m);
        }
        if self.quit {
            return self.vanish(0);
        }
        while let Some(r) = self.stomach.news() {
            self.swallow(r);
        }
        if self.want_save && self.saved.elapsed() > Duration::from_secs(4) || self.saved.elapsed() > Duration::from_secs(300) {
            self.save();
        }
        if self.away_until.is_some_and(|t| Instant::now() > t) {
            self.away_until = None;
        }
        let patience = Duration::from_secs(if self.tray.there { 300 } else { 3 });
        if self.tried.elapsed() > patience {
            self.tried = Instant::now();
            self.tray.keep();
        }
        if !self.quit && self.sprite.is_lost() && awake::start_again(self.began) {
            self.leave();
            self.quit = true;
        }
        if self.awake.nobody_there() || self.away_until.is_some() {
            eyes::clocks(&mut self.senses);
            self.ring(false);
            return self.vanish(1000);
        }
        let on = match self.blot.on {
            blot_core::On::Edge(w) | blot_core::On::Behind(w) => Some(w),
            _ => None,
        };
        self.eyes.look(&mut self.senses, on, self.blot.asleep());
        lap(Some(0));
        #[cfg(feature = "puppet")]
        crate::puppet::senses(self);
        self.ring(!self.eyes.busy);
        if self.eyes.busy {
            return self.vanish(700);
        }

        let wanted = self.blot.listening() && !self.senses.mic && !self.eyes.saving_power;
        self.ears.listen(wanted);
        self.senses.music = self.ears.music();
        #[cfg(feature = "puppet")]
        crate::puppet::music(self);

        let mut left = self.last.elapsed().as_secs_f32().min(0.4);
        self.last = Instant::now();
        while left > 0.0 {
            let dt = left.min(0.034);
            self.blot.tick(dt, &self.senses);
            self.recorder.watch(&self.blot, dt);
            self.talk.tick(dt, &self.blot, &self.senses);
            left -= dt;
        }
        lap(Some(1));
        self.meet();
        if let Some((_, p)) = self.mischief.take_if(|m| Instant::now() > m.0) {
            self.blot.prank(p, &self.senses);
        }
        self.sniff();
        self.serve();
        if self.settings.sound && !self.senses.mic && self.blot.may_speak() {
            self.voice.ready();
        }
        for e in self.blot.events() {
            match e {
                Event::Sound(s) if self.settings.sound && !self.senses.mic => self.voice.say(s, self.blot.shape().pitch),
                Event::Sound(_) => {}
                Event::Save => self.want_save = true,
                Event::Restore => self.take_back(),
            }
        }
        self.place();
        lap(Some(2));
        self.draw();
        self.frames += 1;
        // With the button down somebody may be bringing a file.
        let fps = if self.senses.button { 60.0 } else { self.blot.fps() }.min(if self.eyes.saving_power { 30.0 } else { 60.0 });
        Duration::from_secs_f32(1.0 / fps)
    }

    fn vanish(&mut self, ms: u64) -> Duration {
        self.sprite.hide();
        self.prints.hide();
        self.bubble.iter_mut().for_each(|b| b.hide());
        self.blot.drop_ball(&self.senses);
        if let Some(t) = &mut self.toy {
            t.hide();
        }
        self.ears.listen(false);
        self.last = Instant::now();
        Duration::from_millis(ms)
    }

    /// Says once that the time to focus is over, also when it cannot be seen.
    fn ring(&mut self, seen: bool) {
        if self.blot.rings(&self.senses) {
            self.told = None;
            self.tray.tell("Time’s up. Nice. Go stretch for a bit.");
            if seen {
                self.talk.tell(talk::TIME_IS_UP);
            }
        }
    }

    /// Keeps it in front of everything, or tucked just behind one window.
    fn place(&mut self) {
        if self.menu_open {
            // He would climb over his own menu.
            return;
        }
        let behind = self.blot.behind();
        let stale = self.raised.elapsed() > Duration::from_millis(if behind.is_some() { 250 } else { 1500 });
        if behind != self.behind || stale {
            self.raised = Instant::now();
            self.behind = behind;
            let toy = self.toy.as_ref().filter(|_| self.blot.ball().is_some());
            toy.inspect(|t| t.raise_shadow());
            match behind {
                Some(w) => self.sprite.just_behind(HWND(w as isize as *mut _)),
                None => self.sprite.to_front(),
            }
            toy.inspect(|t| t.raise_ball());
            self.bubble.iter().for_each(|b| b.raise());
        }
    }

    fn draw(&mut self) {
        let k = self.eyes.scale;
        let shot = self.blot.shot();
        self.painter.draw(&shot, k, &mut self.canvas);
        lap(Some(3));
        let him = self.talk.shown().and_then(|_| talk::outline(&self.canvas));
        if let Some(r) = self.net() {
            self.halo(self.blot.position() * k, r * k);
        }
        if let Some(p) = self.blot.kept() {
            self.halo(p * k, SLIP * k);
        }
        self.sprite.show(&self.canvas);
        lap(Some(4));
        if let Some(t) = &mut self.toy {
            t.draw(&self.blot, &self.senses, k);
            lap(Some(5));
        }
        self.speak(him, k);
        #[cfg(feature = "puppet")]
        crate::puppet::report(self);

        if self.blot.marks.is_empty() {
            self.prints.hide();
        } else if self.printed.elapsed() > Duration::from_millis(80) {
            self.printed = Instant::now();
            if let Some(r) = marks_bounds(&self.blot.marks) {
                let (x, y) = ((r.x0 * k).floor() as i32, (r.y0 * k).floor() as i32);
                let (w, h) = (((r.x1 - r.x0) * k) as usize + 2, ((r.y1 - r.y0) * k) as usize + 2);
                self.print_canvas.reset(x, y, w.min(8000), h.min(8000));
                self.painter.draw_marks(&self.blot.marks, k, &mut self.print_canvas);
                self.prints.show(&self.print_canvas);
            }
        }
    }

    /// How far around Blot a file may be coming in, if one may be coming at all.
    fn net(&mut self) -> Option<f32> {
        let s = &self.senses;
        if self.blot.ball_held() {
            return None;
        }
        if !s.button {
            self.pressed_at = None;
            self.from_files = false;
            self.nose.button_is_up();
            // Whoever carries the file finds out a moment later than he does that it
            // was let go, and by then the net still has to be there.
            return self.cast.filter(|c| c.0.elapsed() < LINGER).map(|c| c.1);
        }
        if self.pressed_at.is_none() {
            self.from_files = eyes::over_files();
        }
        let from = *self.pressed_at.get_or_insert(s.cursor);
        let holding = self.blot.act == Act::Held;
        let near = s.cursor.dist(self.blot.position()) < HALO * 2.2;
        let carrying = near && !holding && !eyes::dragging_window() && from.dist(s.cursor) > 10.0 && !self.blot.touches(from);
        let net = self.nose.net().filter(|_| carrying);
        // Only for something that is really being carried. After selecting text or
        // drawing a line the next press has to go where it always goes.
        let file = self.from_files || self.nose.has_file();
        self.cast = net.filter(|_| file).map(|r| (Instant::now(), r));
        net
    }

    fn speak(&mut self, him: Option<Rect>, k: f32) {
        let Some(b) = &mut self.bubble else { return };
        if self.menu_open && !b.visible() {
            // It would come up on top of his own menu.
            return;
        }
        let Some(him) = him else { return b.hide() };
        let c = him.center() * (1.0 / k);
        let near = |s: &&blot_core::Screen| v(c.x.clamp(s.full.x0, s.full.x1), c.y.clamp(s.full.y0, s.full.y1)).dist(c);
        let Some(s) = self.senses.screens.iter().min_by(|a, b| near(a).total_cmp(&near(b))) else { return b.hide() };
        let room = Rect::new(s.full.x0 * k, s.full.y0 * k, s.full.x1 * k, s.full.y1 * k);
        let press = self.senses.button.then_some(self.senses.cursor * k);
        b.draw(self.talk.shown(), him, room, k, press);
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

    fn sniff(&mut self) {
        let at = self.senses.cursor;
        self.puzzled &= self.senses.button;
        if self.nose.puzzled() && !self.puzzled && self.blot.touches(at) {
            self.puzzled = true;
            self.talk.tell(talk::NOT_A_FILE);
        }
        match self.nose.follow(self.senses.button, at.dist(self.blot.position())) {
            Smell::Near(food) => self.blot.food_near(Some((at, food))),
            Smell::Gone => {
                self.blot.food_near(None);
                if !self.senses.button && at.dist(self.blot.position()) < CLOSE {
                    self.talk.tell(talk::MISSED);
                }
            }
            Smell::Same => {}
        }
    }

    /// Whether something let go here is meant for Blot.
    fn within_reach(&self, p: V2) -> bool {
        let around = (0..16).map(|i| i as f32 * std::f32::consts::TAU / 16.0);
        self.blot.touches(p) || around.into_iter().any(|a| self.blot.touches(p + v(a.cos(), a.sin()) * REACH))
    }

    /// The air around Blot catches what is dragged there too. One step of alpha
    /// out of 255 cannot be seen but can be dropped on.
    fn halo(&mut self, c: V2, r: f32) {
        let old = std::mem::take(&mut self.canvas);
        let x0 = old.x.min((c.x - r) as i32);
        let y0 = old.y.min((c.y - r) as i32);
        let x1 = (old.x + old.w as i32).max((c.x + r) as i32);
        let y1 = (old.y + old.h as i32).max((c.y + r) as i32);
        self.canvas.reset(x0, y0, (x1 - x0) as usize, (y1 - y0) as usize);
        for y in 0..self.canvas.h {
            for x in 0..self.canvas.w {
                let d = v((x as i32 + x0) as f32, (y as i32 + y0) as f32) - c;
                if d.x * d.x + d.y * d.y < r * r {
                    self.canvas.px[y * self.canvas.w + x] = 0x0100_0000;
                }
            }
        }
        for y in 0..old.h {
            let to = (y as i32 + old.y - y0) as usize * self.canvas.w + (old.x - x0) as usize;
            for x in 0..old.w {
                let p = old.px[y * old.w + x];
                if p >> 24 != 0 {
                    self.canvas.px[to + x] = p;
                }
            }
        }
    }

    fn hear(&mut self, m: Msg) {
        match m {
            Msg::FoodNear(x, y, f) => {
                let p = self.world(x, y);
                self.nose.over(Load::File(f));
                self.blot.food_near(Some((p, f)));
            }
            Msg::NotFood => self.nose.over(Load::Other),
            Msg::FoodGone => {
                if self.nose.left() {
                    self.blot.food_near(None);
                    if self.cast.take().is_some() && !self.senses.button {
                        self.talk.tell(talk::MISSED);
                    }
                }
            }
            Msg::Dropped(x, y, paths) => {
                self.cast = None;
                self.taste(self.world(x, y), paths)
            }
            Msg::Press(x, y) => {
                let p = self.world(x, y);
                self.blot.press_on(p);
            }
            Msg::Release => self.blot.button_up(),
            Msg::Read if self.talk.offers() => self.blot.tapped(),
            Msg::Read => self.talk.skip(),
            Msg::GrabBall(x, y) => {
                let p = self.world(x, y);
                self.blot.grab_ball(p);
            }
            Msg::DropBall => self.blot.drop_ball(&self.senses),
            Msg::Menu => self.want_menu = true,
            Msg::Call => {
                self.away_until = None;
                self.blot.perform(Trick::Wave);
            }
            Msg::Clip => self.save_clip(),
            Msg::Saved => {
                self.told = Some(clips_folder());
                self.tray.tell("The clip is saved. Click here to see it.");
                self.talk.tell(talk::CLIP);
            }
            Msg::Told => {
                if let Some(f) = &self.told {
                    open_folder(f);
                }
            }
            Msg::Pick(id) => self.pick(id),
            Msg::Wear(shape) => self.wear(shape),
            Msg::Named(name) => self.call_it(&name),
            Msg::ScreenOff(b) => self.awake.screen_off = b,
            Msg::Locked(b) => self.awake.locked = b,
            Msg::Doubt => self.awake.check(),
            Msg::Woke => self.revive(),
            Msg::Display => self.new_display(),
            Msg::TrayLost => self.tray.keep(),
            Msg::Save => self.save(),
            Msg::Leave => self.leave(),
            Msg::Quit => {
                chooser::close();
                book::close();
                unsafe {
                    let _ = EndMenu();
                }
                self.leave();
                self.quit = true;
            }
        }
    }

    fn wear(&mut self, shape: &'static Shape) {
        self.away_until = None;
        if shape != self.blot.shape() {
            self.blot.turn_into(shape);
            self.settings.shape = shape;
            self.store.save_settings(self.settings);
        }
    }

    fn call_it(&mut self, name: &str) {
        self.blot.mind.diary.call_it(name);
        self.tray.name = self.blot.mind.diary.who().into();
        self.tray.keep();
        self.blot.perform(Trick::Hop);
        self.save();
        book::renamed(&self.blot.mind.diary);
    }

    /// After a sleep nothing is taken for granted.
    fn revive(&mut self) {
        self.awake.check();
        self.awake.keys();
        self.eyes.open();
        self.new_display();
        self.tray.keep();
        self.sprite.look_again();
        self.prints.look_again();
        self.bubble.iter_mut().for_each(|b| b.look_again());
        if let Some(t) = &mut self.toy {
            t.look_again();
        }
        self.sprite.to_front();
        self.behind = None;
        self.last = Instant::now();
    }

    fn new_display(&mut self) {
        let scale = eyes::dpi_scale();
        eyes::note_change();
        if (scale - self.eyes.scale).abs() > 0.001 {
            self.blot.remember_bed(&self.senses);
            self.eyes.scale = scale;
            self.eyes.look(&mut self.senses, None, false);
            let undo = self.blot.undo_left();
            self.blot = Blot::wake(self.blot.mind.clone(), &self.senses);
            self.blot.calm = self.settings.calm;
            self.blot.wear(self.settings.shape);
            self.blot.allow_undo(undo);
        }
    }

    /// Gets everything onto the disk, a meal it is in the middle of included.
    fn leave(&mut self) {
        self.save();
        self.vanish(0);
        self.stomach.close(GOODBYE);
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

    // Eating.

    fn taste(&mut self, at: V2, paths: Vec<PathBuf>) {
        self.nose.dropped();
        let sure = self.asked.take().is_some_and(|(p, t)| p == sorted(&paths) && t.elapsed() < Duration::from_secs(30));
        let food = paths.first().map_or(Food::Other, |p| Food::from_name(&p.to_string_lossy()));
        let when = self.meals.moment((self.senses.unix * 1000.0) as u64);
        self.blot.food_near(Some((at, food)));
        self.bowl = Some(Bowl { when, at, food });
        if !self.blot.can_undo() {
            self.undoable = None;
        }
        self.keep_undo();
        self.stomach.eat(paths, sure, when);
    }

    fn keep_undo(&mut self) {
        self.blot.allow_undo(self.blot.undo_left().max(UNDO_SECONDS));
    }

    /// Nothing came of a drop, so a click can only ask for the meal before it.
    fn drop_undo(&mut self) {
        if self.undoable.is_none() {
            self.blot.allow_undo(0.0);
        }
    }

    fn tell(&mut self, text: String, place: PathBuf) {
        self.tray.tell(&text);
        (self.note, self.told) = (Some(text), Some(place));
    }

    fn swallow(&mut self, r: Reply) {
        match r {
            Reply::Refused { when, why } => {
                self.empty_bowl(when);
                self.note = Some(format!("He left that alone, {why}"));
                self.talk.tell(talk::nope(&why));
                self.drop_undo();
                self.blot.refuse();
            }
            Reply::Ask { when, paths } => {
                self.empty_bowl(when);
                self.note = Some("Drop it once more if you are sure".into());
                self.talk.tell(talk::TWICE);
                self.asked = Some((sorted(&paths), Instant::now()));
                self.drop_undo();
                self.blot.hesitate();
            }
            Reply::Eating { when, food, bytes } => {
                let at = self.empty_bowl(when).unwrap_or(self.blot.position());
                self.note = None;
                if !self.stomach.unwanted(when) {
                    self.undoable = Some(when);
                    self.keep_undo();
                    self.plate.push_back((when, food, bytes, at));
                }
            }
            Reply::Eaten { when, left, lost } => {
                if self.empty_bowl(when).is_some() {
                    self.drop_undo();
                    self.blot.refuse();
                }
                if let Some(text) = about_eating(&left, &lost) {
                    self.tell(text, "shell:RecycleBinFolder".into());
                }
            }
            Reply::Returned { when, food, back, stuck } => {
                self.note = None;
                if !back.is_empty() {
                    self.talk.tell(talk::BACK);
                }
                if self.undoable == Some(when) {
                    self.undoable = None;
                    self.blot.allow_undo(0.0);
                }
                let picked = self.picked.take_if(|w| *w == when).is_some();
                if back.is_empty() && !stuck.is_empty() {
                    self.blot.refuse();
                } else if picked && !back.is_empty() {
                    let undo = self.blot.undo_left();
                    self.blot.burp(food);
                    self.blot.allow_undo(undo);
                }
                if let Some((text, place)) = about_returning(&back, &stuck) {
                    self.tell(text, place);
                }
            }
        }
    }

    fn empty_bowl(&mut self, when: u64) -> Option<V2> {
        self.bowl.take_if(|b| b.when == when).map(|b| b.at)
    }

    /// Hands over what is ready, one mouthful at a time.
    fn serve(&mut self) {
        if let Some(b) = &self.bowl {
            self.blot.food_near(Some((b.at, b.food)));
        }
        if !matches!(self.blot.act, Act::Eat { .. } | Act::Burp) {
            if let Some((_, food, bytes, at)) = self.plate.pop_front() {
                self.blot.eat(food, bytes, at);
            }
        }
    }

    /// The belly was clicked, which only ever asks for the last thing dropped.
    fn take_back(&mut self) {
        let waiting = self.bowl.take().map(|b| b.when);
        self.blot.food_near(None);
        if let Some(when) = waiting.or(self.undoable.take()) {
            self.give_back(when);
        }
    }

    fn give_back(&mut self, when: u64) {
        self.plate.retain(|p| p.0 != when);
        self.stomach.spit_out(when);
    }

    // The menu.

    pub(crate) fn menu(&mut self) -> Vec<Item> {
        let ready = self.meals.ready();
        self.offered = ready.iter().map(|m| m.when).collect();
        let now = (self.senses.unix * 1000.0) as u64;
        let mut items = vec![Item::Note(self.blot.feeling().into()), Item::Line];
        let diary = &self.blot.mind.diary;
        if let Some(day) = diary.occasion() {
            items.extend([Item::Note(day), Item::Line]);
        }
        if let Some(n) = &self.note {
            items.extend([Item::Note(n.clone()), Item::Line]);
        }
        let meals: Vec<Item> = (0..ready.len())
            .rev()
            .map(|i| {
                let m = &ready[i];
                Item::Do(MEAL + i as u32, format!("{}\t{}", brief(&m.name(), 44), ago(now.saturating_sub(m.when) / 1000)))
            })
            .collect();
        match ready.last() {
            None => items.push(Item::Note("His belly is empty".into())),
            Some(m) => items.push(Item::Do(MEAL + ready.len() as u32 - 1, format!("Give back {}", brief(&m.name(), 34)))),
        }
        if meals.len() > 1 {
            items.push(Item::More("Give back something else".into(), fold(meals.into_iter().skip(1).collect())));
        }
        let mut clip = String::from("Save the last 15 seconds");
        if self.awake.has_key {
            clip = clip + "\t" + awake::HOTKEY_NAME;
        }
        items.extend([
            Item::Line,
            self.tricks(),
            Item::Do(SHAPES, "Turn into something else".into()),
            Item::Do(DIARY, format!("Read {}'s diary", diary.who())),
            Item::Do(NAME, if diary.name.is_empty() { "Give him a name" } else { "Change his name" }.into()),
            Item::Do(BALL, if self.blot.ball_out() { "Put the ball away" } else { "Take out the ball" }.into()),
            self.company(),
            Item::Line,
            Item::Do(CLIP, clip),
            Item::Do(CLIPS, "Show saved clips".into()),
            Item::Line,
            Item::Check(CALM, "Calm mode".into(), self.settings.calm),
            Item::Check(TALK, "Chatting".into(), self.settings.talk),
            Item::Check(SOUND, if self.senses.mic { "Sound (off while your mic is on)" } else { "Sound" }.into(), self.settings.sound),
            Item::Check(LOGIN, "Start with Windows".into(), self.login.is_on()),
            Item::Line,
            Item::Do(BREAK, if self.away_until.is_some() { "Come back" } else { "Go away for an hour" }.into()),
            Item::Do(QUIT, "Quit".into()),
        ]);
        items
    }

    fn tricks(&self) -> Item {
        let mut all: Vec<Item> = (0..).zip(TRICKS).map(|(i, t)| Item::Check(TRICK + i, format!("{t:?}"), self.blot.mind.knows(t))).collect();
        all.push(Item::Note("Pet him right after one, 3 times, and he learns it".into()));
        all.extend([Item::Line, Item::Do(DANCE, "Dance".into()), Item::Do(NAP, "Take a nap".into())]);
        if self.blot.on == On::Floor {
            all.push(Item::Do(CLIMB, "Climb something".into()));
        }
        if matches!(self.blot.on, On::Edge(_)) {
            all.push(Item::Do(PEEK, "Hide behind the window".into()));
        }
        let naughty = (0..).zip(PRANKS).map(|(i, (_, name))| Item::Do(PRANK + i, name.into())).collect();
        all.extend([Item::Line, Item::More("Misbehave".into(), naughty)]);
        Item::More("Tricks".into(), all)
    }

    fn company(&self) -> Item {
        match self.blot.focus_left(self.senses.unix) {
            Some(left) => Item::Do(UNFOCUS, format!("Stop focusing\t{}", still(left))),
            None => Item::More(
                "Focus together".into(),
                vec![Item::Do(FOCUS, "25 minutes".into()), Item::Do(FOCUS_LONG, "50 minutes".into())],
            ),
        }
    }

    fn pick(&mut self, id: u32) {
        match id {
            FOCUS | FOCUS_LONG => {
                self.away_until = None;
                self.blot.focus(if id == FOCUS { 1500.0 } else { 3000.0 }, &self.senses);
            }
            UNFOCUS => self.blot.stop_focus(),
            SHAPES => {
                let p = self.blot.position() * self.eyes.scale;
                chooser::open(POINT { x: p.x as i32, y: p.y as i32 }, self.settings.shape);
            }
            DIARY | NAME => {
                let p = self.blot.position() * self.eyes.scale;
                book::open(POINT { x: p.x as i32, y: p.y as i32 }, &self.blot.mind.diary, clips_folder(), id == NAME);
            }
            BALL => self.fetch_ball(),
            NAP | DANCE | CLIMB | PEEK => {
                self.away_until = None;
                match id {
                    NAP => self.blot.nap(),
                    DANCE => self.blot.boogie(),
                    CLIMB => self.blot.climb(&self.senses),
                    _ => _ = self.blot.try_peek(),
                }
            }
            TRICK.. if id < TRICK + TRICKS.len() as u32 => {
                self.away_until = None;
                self.blot.perform(TRICKS[(id - TRICK) as usize]);
            }
            PRANK.. if id < PRANK + PRANKS.len() as u32 => {
                self.away_until = None;
                self.mischief = Some((Instant::now() + Duration::from_millis(600), PRANKS[(id - PRANK) as usize].0));
            }
            TALK => {
                self.settings.talk = !self.settings.talk;
                self.talk.chatty = self.settings.talk;
                self.store.save_settings(self.settings);
            }
            CLIP => self.save_clip(),
            CLIPS => {
                let dir = clips_folder();
                let _ = std::fs::create_dir_all(&dir);
                open_folder(&dir);
            }
            CALM => {
                self.settings.calm = !self.settings.calm;
                self.blot.calm = self.settings.calm;
                self.store.save_settings(self.settings);
            }
            SOUND => {
                self.settings.sound = !self.settings.sound;
                self.store.save_settings(self.settings);
                if self.settings.sound {
                    self.talk.tell(if self.senses.mic { talk::MIC } else { talk::LOUD });
                    self.voice.say(Sound::Aha, self.blot.shape().pitch);
                }
            }
            LOGIN => self.login.set(!self.login.is_on()),
            BREAK => {
                self.away_until = match self.away_until {
                    Some(_) => None,
                    None => Some(Instant::now() + Duration::from_secs(3600)),
                };
            }
            QUIT => post(Msg::Quit),
            id => {
                self.picked = id.checked_sub(MEAL).and_then(|i| self.offered.get(i as usize)).copied();
                if let Some(when) = self.picked {
                    self.give_back(when);
                }
            }
        }
    }

    fn fetch_ball(&mut self) {
        if self.blot.ball_out() {
            self.blot.put_away_ball();
            return;
        }
        if self.toy.is_none() {
            self.toy = Toy::new().ok();
            self.eyes.own.extend(self.toy.iter().flat_map(|t| t.windows()));
        }
        if self.toy.is_some() {
            self.away_until = None;
            self.blot.take_out_ball(&self.senses);
            self.raised -= Duration::from_secs(2);
        }
    }

    fn save_clip(&mut self) {
        if self.recorder.is_empty() {
            return;
        }
        let film = self.recorder.clone();
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let name = format!("Blot {}-{:02}-{:02} {:02}.{:02}.{:02}.gif", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
        let dir = clips_folder();
        self.blot.perform(Trick::Bow);
        let owner = self.tray_owner().0 as usize;
        std::thread::spawn(move || {
            let _ = std::fs::create_dir_all(&dir);
            let part = dir.join(format!("{name}.part"));
            if std::fs::write(&part, film.gif()).is_ok() {
                let _ = std::fs::rename(part, dir.join(name));
                let _ = unsafe { PostMessageW(Some(HWND(owner as *mut _)), SAVED, WPARAM(0), LPARAM(0)) };
            }
        });
    }
}

unsafe extern "system" fn quiet(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(w, m, a, b) }
}

#[cfg(feature = "puppet")]
pub(crate) fn with_app<T>(f: impl FnOnce(&App) -> T) -> Option<T> {
    APP.with(|a| a.try_borrow().ok()?.as_ref().map(f))
}

/// Whether letting go here would feed Blot. Nothing is said while he is in the
/// middle of something else.
pub fn within_reach(x: i32, y: i32) -> Option<bool> {
    APP.with(|a| a.try_borrow().ok()?.as_ref().map(|a| a.within_reach(a.world(x, y))))
}

fn open_folder(p: &Path) {
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(p.as_os_str()), None, None, SW_SHOWNORMAL);
    }
}

fn clips_folder() -> PathBuf {
    if let Some(home) = std::env::var_os("BLOT_HOME") {
        return PathBuf::from(home).join("clips");
    }
    unsafe {
        SHGetKnownFolderPath(&FOLDERID_Pictures, KNOWN_FOLDER_FLAG(0), None)
            .ok()
            .and_then(|p| p.to_string().ok())
            .map_or_else(std::env::temp_dir, PathBuf::from)
            .join("Blot")
    }
}

/// Puts the older part of a long list one step further away.
fn fold(mut rows: Vec<Item>) -> Vec<Item> {
    if rows.len() > PAGE + 1 {
        let older = fold(rows.split_off(PAGE));
        rows.extend([Item::Line, Item::More("Older".into(), older)]);
    }
    rows
}

fn still(left: f32) -> String {
    match (left / 60.0).ceil() as u32 {
        0 | 1 => "1 minute left".into(),
        n => format!("{n} minutes left"),
    }
}

fn ago(secs: u64) -> String {
    match secs {
        0..=89 => "just now".into(),
        90..=5399 => format!("{} minutes ago", (secs + 30) / 60),
        5400..=129_599 => format!("{} hours ago", (secs + 1800) / 3600),
        _ => format!("{} days ago", (secs + 43_200) / 86_400),
    }
}

/// The same things can be dropped again in another order, because the one under
/// the pointer comes first.
fn sorted(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut p = paths.to_vec();
    p.sort();
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_meal_is_somewhere_in_the_menu() {
        fn ids(items: &[Item], out: &mut Vec<u32>) {
            assert!(items.len() <= PAGE + 2, "a list as tall as the screen");
            for i in items {
                match i {
                    Item::Do(id, _) => out.push(*id),
                    Item::More(_, inner) => ids(inner, out),
                    _ => {}
                }
            }
        }
        for n in [0, 1, 15, 16, 17, 31, 60] {
            let mut found = Vec::new();
            ids(&fold((0..n).map(|i| Item::Do(i, String::new())).collect()), &mut found);
            assert_eq!(found, (0..n).collect::<Vec<_>>());
        }
    }

    /// Plugging out a monitor while the lid is closed must not leave it stranded.
    #[test]
    fn it_comes_back_from_a_screen_that_is_gone() {
        use blot_core::{Mind, Rect, Screen, Senses};
        let screen = |x: f32, w: f32, h: f32| Screen { full: Rect::new(x, 0.0, x + w, h), work: Rect::new(x, 0.0, x + w, h - 48.0) };
        let (laptop, side) = (screen(0.0, 1280.0, 800.0), screen(1280.0, 2560.0, 1440.0));
        let small = screen(0.0, 800.0, 600.0);
        for left in [laptop, small] {
            let mut s = Senses { screens: vec![laptop, side], cursor: v(3000.0, 300.0), ..Default::default() };
            let mut b = Blot::wake(Mind::new(3, 1.0e9), &s);
            (0..120).for_each(|_| b.tick(1.0 / 60.0, &s));
            assert!(side.full.contains(b.position()), "{:?}", b.position());
            s.screens = vec![left];
            s.cursor = v(300.0, 300.0);
            (0..600).for_each(|_| b.tick(1.0 / 60.0, &s));
            assert!(left.full.contains(b.position()), "{:?}", b.position());
        }
    }

    #[test]
    fn times_read_naturally() {
        assert_eq!(ago(5), "just now");
        assert_eq!(ago(120), "2 minutes ago");
        assert_eq!(ago(7200), "2 hours ago");
        assert_eq!(ago(172_800), "2 days ago");
    }
}
