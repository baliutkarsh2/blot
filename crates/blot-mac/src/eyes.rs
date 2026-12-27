//! What Blot can sense about the Mac. This file and `ears.rs` are the whole list.
//! It reads where windows are, which app owns them, how long ago anything was
//! pressed, and whether the microphone is on. It never reads titles, text, keys or
//! pixels, and none of it needs a permission.

use std::ptr::NonNull;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use blot_core::{Screen, Senses, V2};
use objc2::MainThreadMarker;
use objc2_app_kit::*;
use objc2_core_audio::*;
use objc2_core_foundation::*;
use objc2_core_graphics::*;
use objc2_foundation::*;

use crate::ears;
use crate::place::{self, Clock, Hand, Seen};

unsafe extern "C" {
    fn clock_gettime_nsec_np(which: u32) -> u64;
}

/// Seconds that only ever count up, also while the Mac sleeps.
fn steady() -> f64 {
    const CLOCK_MONOTONIC_RAW: u32 = 4;
    unsafe { clock_gettime_nsec_np(CLOCK_MONOTONIC_RAW) as f64 / 1.0e9 }
}

pub fn wall() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

/// The lock screen is up, or another person is using the Mac.
pub fn locked() -> bool {
    let Some(d) = CGSessionCopyCurrentDictionary() else { return false };
    let d: &CFDictionary<CFString, CFType> = unsafe { d.cast_unchecked() };
    let flag = |key: &str| d.get(&CFString::from_str(key))?.downcast_ref::<CFBoolean>().map(|b| b.as_bool());
    flag("CGSSessionScreenIsLocked") == Some(true) || flag("kCGSSessionOnConsoleKey") == Some(false)
}

pub struct Eyes {
    mtm: MainThreadMarker,
    pid: i32,
    /// Height of the first screen, which everything is measured from.
    pub tall: f64,
    looked: Instant,
    checked: Instant,
    quickly: Instant,
    pressed_at: Option<V2>,
    hand: Hand,
    drags: objc2::rc::Retained<NSPasteboard>,
    /// Something is being dragged. It may or may not be a file.
    pub dragging: bool,
    /// An app has the whole screen.
    pub busy: bool,
    pub saving_power: bool,
    pub locked: bool,
    clock: Clock,
}

fn number(d: &CFDictionary<CFString, CFType>, key: &CFString) -> Option<f64> {
    d.get(key)?.downcast_ref::<CFNumber>()?.as_f64()
}

/// Reads one window. Its title is never asked for.
fn seen(d: &CFDictionary<CFString, CFType>) -> Option<Seen> {
    let (id, pid, layer, alpha, owner, bounds) = unsafe {
        (kCGWindowNumber, kCGWindowOwnerPID, kCGWindowLayer, kCGWindowAlpha, kCGWindowOwnerName, kCGWindowBounds)
    };
    let mut r = CGRect::ZERO;
    let b = d.get(bounds)?;
    if !unsafe { CGRectMakeWithDictionaryRepresentation(b.downcast_ref::<CFDictionary>(), &mut r) } {
        return None;
    }
    Some(Seen {
        id: number(d, id)? as u32,
        pid: number(d, pid)? as i32,
        owner: d.get(owner).and_then(|o| o.downcast_ref::<CFString>().map(|s| s.to_string())).unwrap_or_default(),
        layer: number(d, layer)? as i32,
        alpha: number(d, alpha).unwrap_or(1.0) as f32,
        // These already go down from the top of the first screen.
        rect: blot_core::Rect::new(
            r.origin.x as f32,
            r.origin.y as f32,
            (r.origin.x + r.size.width) as f32,
            (r.origin.y + r.size.height) as f32,
        ),
    })
}

fn read(list: Option<CFRetained<CFArray>>) -> Vec<Seen> {
    let Some(list) = list else { return Vec::new() };
    // The list is documented to hold dictionaries with text keys.
    let list: &CFArray<CFDictionary<CFString, CFType>> = unsafe { list.cast_unchecked() };
    list.iter().filter_map(|d| seen(&d)).collect()
}

fn all_windows() -> Vec<Seen> {
    let which = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    read(CGWindowListCopyWindowInfo(which, kCGNullWindowID))
}

fn one_window(id: u32) -> Option<Seen> {
    // This call wants the bare numbers in the list, not number objects.
    let mut ids = [id as usize as *const std::ffi::c_void];
    let list = unsafe {
        let ids = CFArray::new(None, ids.as_mut_ptr(), 1, std::ptr::null())?;
        CGWindowListCreateDescriptionFromArray(Some(&ids))
    };
    let shown = |d: &Seen| d.alpha > 0.1;
    read(list).pop().filter(shown)
}

pub fn audio<T: Default>(object: u32, selector: u32, scope: u32) -> Option<T> {
    let mut at = AudioObjectPropertyAddress { mSelector: selector, mScope: scope, mElement: kAudioObjectPropertyElementMain };
    let mut out = T::default();
    let mut size = size_of::<T>() as u32;
    let r = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut at),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut out).cast(),
        )
    };
    (r == 0).then_some(out)
}

/// Asks whether any app is using the microphone. Listening would need permission.
/// This does not.
fn microphone_on() -> bool {
    let usual = |which| audio::<u32>(kAudioObjectSystemObject as u32, which, kAudioObjectPropertyScopeGlobal);
    let Some(mic) = usual(kAudioHardwarePropertyDefaultInputDevice).filter(|m| *m != 0) else { return false };
    let on = audio::<u32>(mic, kAudioDevicePropertyDeviceIsRunningSomewhere, kAudioObjectPropertyScopeInput);
    // Some headsets are one device for both directions. Those are also running
    // when somebody only listens, so there it matters who records.
    let both = || usual(kAudioHardwarePropertyDefaultOutputDevice) == Some(mic);
    on.is_some_and(|on| on != 0) && (!both() || ears::recording().unwrap_or(true))
}

/// Seconds since an event of this kind. It says when, never what.
fn since(kind: CGEventType) -> f64 {
    CGEventSource::seconds_since_last_event_type(CGEventSourceStateID::CombinedSessionState, kind)
}
const ANYTHING: CGEventType = CGEventType(u32::MAX);

impl Eyes {
    pub fn new(mtm: MainThreadMarker) -> Eyes {
        let long_ago = Instant::now() - Duration::from_secs(60);
        Eyes {
            mtm,
            pid: std::process::id() as i32,
            tall: 0.0,
            looked: long_ago,
            checked: long_ago,
            quickly: Instant::now(),
            pressed_at: None,
            hand: Hand::default(),
            drags: NSPasteboard::pasteboardWithName(unsafe { NSPasteboardNameDrag }),
            dragging: false,
            busy: false,
            saving_power: false,
            locked: false,
            clock: Clock::default(),
        }
    }

    /// Asks what kind of thing is being dragged, without looking at which one.
    pub fn dragging_files(&self) -> bool {
        let file = unsafe { NSPasteboardTypeFileURL };
        self.dragging && self.drags.types().is_some_and(|t| t.iter().any(|k| *k == *file))
    }

    pub fn note_change(&mut self) {
        self.looked = Instant::now() - Duration::from_secs(60);
    }

    /// How sharp the screen under a point is. Two on a Retina display.
    pub fn sharpness(&self, p: V2) -> f32 {
        let (x, y) = (p.x as f64, self.tall - p.y as f64);
        let screens = NSScreen::screens(self.mtm);
        let far = |s: &NSScreen| {
            let f = s.frame();
            let dx = (f.origin.x - x).max(x - f.origin.x - f.size.width).max(0.0);
            let dy = (f.origin.y - y).max(y - f.origin.y - f.size.height).max(0.0);
            dx * dx + dy * dy
        };
        let near = screens.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
        near.map_or(2.0, |s| s.backingScaleFactor() as f32)
    }

    pub fn look(&mut self, s: &mut Senses, standing_on: Option<u64>, sleepy: bool) {
        self.quick(s);
        // macOS only announces window moves to apps with extra permission, so
        // Blot looks for itself, and looks harder while the mouse is dragging.
        let moving = s.button && self.pressed_at.is_some_and(|p| p.dist(s.cursor) > 4.0);
        let every = match () {
            _ if moving => 0,
            _ if sleepy => 900,
            _ => 280,
        };
        if self.looked.elapsed() >= Duration::from_millis(every) {
            self.looked = Instant::now();
            if !s.button {
                self.hand.rest(self.drags.changeCount());
            }
            s.screens = self.screens();
            let all = all_windows();
            s.windows = place::windows(&all, self.pid);
            let front = NSWorkspace::sharedWorkspace().frontmostApplication().map(|a| a.processIdentifier());
            s.focus = place::focus(&all, &s.windows, front);
        } else if let Some(id) = standing_on {
            // The one window that matters every frame is the one it stands on.
            match one_window(id as u32) {
                Some(now) => s.windows.iter_mut().filter(|w| w.id == id).for_each(|w| w.rect = now.rect),
                None => s.windows.retain(|w| w.id != id),
            }
        }
        if self.checked.elapsed() > Duration::from_millis(700) {
            self.checked = Instant::now();
            s.mic = microphone_on();
            let now = NSCalendar::currentCalendar()
                .components_fromDate(NSCalendarUnit::Hour | NSCalendarUnit::Minute, &NSDate::now());
            s.hour = now.hour() as f32 + now.minute() as f32 / 60.0;
            self.busy = self.screen_taken();
            self.locked = locked();
            self.saving_power = NSProcessInfo::processInfo().isLowPowerModeEnabled();
        }
    }

    fn quick(&mut self, s: &mut Senses) {
        let p = NSEvent::mouseLocation();
        s.cursor = place::flip_point(p.x, p.y, self.tall);
        s.button = NSEvent::pressedMouseButtons() & 1 != 0;
        if !s.button {
            self.pressed_at = None;
        } else {
            self.pressed_at.get_or_insert(s.cursor);
        }
        self.dragging = self.hand.dragging(s.button, || self.drags.changeCount());
        s.typed = since(CGEventType::KeyDown) <= self.quickly.elapsed().as_secs_f64();
        s.idle = since(ANYTHING) as f32;
        self.quickly = Instant::now();
        self.clocks(s);
    }

    /// Time goes on while nobody can see Blot.
    pub fn clocks(&mut self, s: &mut Senses) {
        s.up = steady();
        s.unix = self.clock.tell(wall(), s.up);
    }

    fn screens(&mut self) -> Vec<Screen> {
        let all = NSScreen::screens(self.mtm);
        self.tall = all.firstObject().map_or(self.tall, |s| s.frame().size.height);
        let down = |r: NSRect| place::flip(r.origin.x, r.origin.y, r.size.width, r.size.height, self.tall);
        all.iter().map(|s| place::screen(down(s.frame()), down(s.visibleFrame()))).collect()
    }

    /// A film, a game or a presentation. The app in front says so itself.
    fn screen_taken(&self) -> bool {
        let now = NSApplication::sharedApplication(self.mtm).currentSystemPresentationOptions();
        now.intersects(
            NSApplicationPresentationOptions::FullScreen
                | NSApplicationPresentationOptions::HideMenuBar
                | NSApplicationPresentationOptions::HideDock,
        )
    }
}
