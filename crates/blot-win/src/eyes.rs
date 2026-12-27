//! What Blot can sense about the computer. This file is the whole list. It reads
//! where windows are, which program owns them, whether anything was pressed, and
//! whether the microphone is on. It never reads titles, text, keys or pixels.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use blot_core::{v, Rect, Screen, Senses, Win};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static CHANGED: AtomicBool = AtomicBool::new(true);
static MOVING: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// Windows seen last time. Hooks run on this same thread.
    static SEEN: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
}

pub fn changed() -> bool {
    CHANGED.load(Ordering::Relaxed)
}
pub fn note_change() {
    CHANGED.store(true, Ordering::Relaxed);
}
/// Whether the pointer is over a folder window or the desktop, where files are. A
/// quick hand is done before Windows shows that anything is being dragged.
pub fn over_files() -> bool {
    unsafe {
        let mut p = POINT::default();
        if GetCursorPos(&mut p).is_err() {
            return false;
        }
        let mut name = [0u16; 32];
        let n = GetClassNameW(GetAncestor(WindowFromPoint(p), GA_ROOT), &mut name) as usize;
        ["CabinetWClass", "Progman", "WorkerW"].contains(&String::from_utf16_lossy(&name[..n]).as_str())
    }
}
/// Whether Windows is showing the picture of something that is being dragged.
pub fn drag_picture() -> bool {
    unsafe { FindWindowW(w!("SysDragImage"), None).is_ok_and(|w| IsWindowVisible(w).as_bool()) }
}
pub fn dragging_window() -> bool {
    MOVING.load(Ordering::Relaxed)
}

const TERMINALS: [&str; 16] = [
    "windowsterminal", "cmd", "powershell", "pwsh", "conhost", "openconsole", "wezterm-gui", "alacritty", "kitty",
    "mintty", "conemu64", "conemu", "hyper", "tabby", "ghostty", "warp",
];

struct Known {
    pid: u32,
    app: String,
    shell: bool,
}

pub struct Eyes {
    pub own: Vec<HWND>,
    pub scale: f32,
    known: HashMap<isize, Known>,
    hooks: Vec<HWINEVENTHOOK>,
    /// Nothing at first, because a computer may have been on for seconds only.
    looked: Option<Instant>,
    checked: Option<Instant>,
    input: u32,
    cursor: POINT,
    button: bool,
    /// A full-screen app, game or presentation has the screen.
    pub busy: bool,
    pub saving_power: bool,
}

unsafe extern "system" fn on_event(_: HWINEVENTHOOK, event: u32, w: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW.0 || child != 0 {
        return;
    }
    let matters = match event {
        EVENT_SYSTEM_MOVESIZESTART | EVENT_SYSTEM_MOVESIZEEND => {
            MOVING.store(event == EVENT_SYSTEM_MOVESIZESTART, Ordering::Relaxed);
            true
        }
        EVENT_OBJECT_DESTROY | EVENT_OBJECT_HIDE | EVENT_OBJECT_CLOAKED => {
            SEEN.with(|s| s.borrow().contains(&(w.0 as isize)))
        }
        EVENT_OBJECT_SHOW => unsafe {
            let style = WINDOW_STYLE(GetWindowLongW(w, GWL_STYLE) as u32);
            style.contains(WS_CAPTION) && !style.contains(WS_CHILD)
        },
        _ => true,
    };
    if matters {
        note_change();
    }
}

pub fn dpi_scale() -> f32 {
    unsafe {
        let m = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        x as f32 / 96.0
    }
}

fn past(t: Option<Instant>, ms: u64) -> bool {
    t.is_none_or(|t| t.elapsed() > Duration::from_millis(ms))
}

fn frame_of(w: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe {
        DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, size_of::<RECT>() as u32).ok()?;
    }
    Some(r)
}

fn program(pid: u32) -> String {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buf = [0u16; 520];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        if !ok {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buf[..n as usize]).to_lowercase();
        path.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe").to_string()
    }
}

fn is_shell(w: HWND) -> bool {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(w, &mut buf) } as usize;
    let name = String::from_utf16_lossy(&buf[..n]);
    matches!(
        name.as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "NotifyIconOverflowWindow"
            | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow" | "TopLevelWindowForOverflowXamlIsland"
            | "ForegroundStaging" | "MultitaskingViewFrame" | "TaskListThumbnailWnd" | "Windows.Internal.Shell.TabProxyWindow"
    )
}

fn microphone_on() -> bool {
    const ROOT: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
    fn any_open(path: &str) -> bool {
        unsafe {
            let mut key = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(path), None, KEY_READ, &mut key) != ERROR_SUCCESS {
                return false;
            }
            let mut found = false;
            for i in 0..400 {
                let mut name = [0u16; 512];
                let mut n = name.len() as u32;
                if RegEnumKeyExW(key, i, Some(PWSTR(name.as_mut_ptr())), &mut n, None, None, None, None) != ERROR_SUCCESS {
                    break;
                }
                let (mut stop, mut size) = (1u64, 8u32);
                let sub = HSTRING::from_wide(&name[..n as usize]);
                let r = RegGetValueW(
                    key,
                    &sub,
                    w!("LastUsedTimeStop"),
                    RRF_RT_REG_QWORD,
                    None,
                    Some(&mut stop as *mut _ as *mut _),
                    Some(&mut size),
                );
                if r == ERROR_SUCCESS && stop == 0 {
                    found = true;
                    break;
                }
            }
            let _ = RegCloseKey(key);
            found
        }
    }
    any_open(ROOT) || any_open(&format!(r"{ROOT}\NonPackaged"))
}

/// The time of day, and a clock that nobody can set.
pub fn clocks(s: &mut Senses) {
    s.unix = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    s.up = unsafe { GetTickCount64() } as f64 / 1000.0;
}

impl Eyes {
    pub fn new() -> Eyes {
        let mut e = Eyes {
            own: Vec::new(),
            scale: dpi_scale(),
            known: HashMap::new(),
            hooks: Vec::new(),
            looked: None,
            checked: None,
            input: 0,
            cursor: POINT::default(),
            button: false,
            busy: false,
            saving_power: false,
        };
        e.open();
        e
    }

    /// Starts watching, or starts over if it was watching already.
    pub fn open(&mut self) {
        for h in self.hooks.drain(..) {
            unsafe {
                let _ = UnhookWinEvent(h);
            }
        }
        for (a, b) in [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ] {
            unsafe {
                let h = SetWinEventHook(a, b, None, Some(on_event), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
                self.hooks.push(h);
            }
        }
        MOVING.store(false, Ordering::Relaxed);
        note_change();
        (self.looked, self.checked) = (None, None);
    }

    fn unit(&self, r: RECT) -> Rect {
        let k = 1.0 / self.scale;
        Rect::new(r.left as f32 * k, r.top as f32 * k, r.right as f32 * k, r.bottom as f32 * k)
    }

    pub fn look(&mut self, s: &mut Senses, standing_on: Option<u64>, sleepy: bool) {
        self.quick(s);
        let every = if MOVING.load(Ordering::Relaxed) {
            0
        } else if sleepy {
            900
        } else {
            280
        };
        if CHANGED.swap(false, Ordering::Relaxed) || past(self.looked, every) {
            self.looked = Some(Instant::now());
            self.windows(s);
        } else if let Some(id) = standing_on {
            // The one window that matters every frame is the one it stands on.
            let w = HWND(id as isize as *mut _);
            let here = unsafe { IsWindowVisible(w).as_bool() && !IsIconic(w).as_bool() };
            match frame_of(w).filter(|_| here) {
                Some(r) => {
                    let r = self.unit(r);
                    if let Some(k) = s.windows.iter_mut().find(|k| k.id == id) {
                        k.rect = r;
                    }
                }
                None => s.windows.retain(|k| k.id != id),
            }
        }
        if past(self.checked, 700) {
            self.checked = Some(Instant::now());
            s.mic = microphone_on();
            self.busy = self.screen_taken();
            let mut p = SYSTEM_POWER_STATUS::default();
            self.saving_power = unsafe { GetSystemPowerStatus(&mut p) }.is_ok() && p.SystemStatusFlag == 1;
        }
    }

    fn quick(&mut self, s: &mut Senses) {
        unsafe {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let left = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
            let down = |k: VIRTUAL_KEY| GetAsyncKeyState(k.0 as i32) < 0;
            let any = down(VK_LBUTTON) || down(VK_RBUTTON) || down(VK_MBUTTON);
            let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
            let _ = GetLastInputInfo(&mut last);
            let new_input = last.dwTime != self.input;
            let mouse = p != self.cursor || any || self.button;
            s.typed = new_input && !mouse && self.input != 0;
            s.idle = GetTickCount().wrapping_sub(last.dwTime) as f32 / 1000.0;
            s.cursor = v(p.x as f32 / self.scale, p.y as f32 / self.scale);
            s.button = down(left);
            (self.input, self.cursor, self.button) = (last.dwTime, p, any);
            clocks(s);
            let t = GetLocalTime();
            s.hour = t.wHour as f32 + t.wMinute as f32 / 60.0;
        }
    }

    fn windows(&mut self, s: &mut Senses) {
        unsafe extern "system" fn each(w: HWND, out: LPARAM) -> BOOL {
            unsafe { (*(out.0 as *mut Vec<HWND>)).push(w) };
            TRUE
        }
        let mut all: Vec<HWND> = Vec::with_capacity(400);
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize));
        }
        s.windows.clear();
        for w in &all {
            if let Some(k) = self.consider(*w) {
                s.windows.push(k);
            }
        }
        SEEN.with(|k| *k.borrow_mut() = s.windows.iter().map(|w| w.id as isize).collect());
        if self.known.len() > 600 {
            self.known.retain(|k, _| all.iter().any(|w| w.0 as isize == *k));
        }
        let front = unsafe { GetForegroundWindow() }.0 as isize as u64;
        s.focus = s.windows.iter().any(|w| w.id == front).then_some(front);
        // For a moment after sleep there may be no screen at all.
        let screens = self.screens();
        if !screens.is_empty() {
            s.screens = screens;
        }
    }

    fn consider(&mut self, w: HWND) -> Option<Win> {
        unsafe {
            if !IsWindowVisible(w).as_bool() || IsIconic(w).as_bool() || self.own.contains(&w) {
                return None;
            }
            let ex = WINDOW_EX_STYLE(GetWindowLongW(w, GWL_EXSTYLE) as u32);
            if ex.contains(WS_EX_TOOLWINDOW) || ex.contains(WS_EX_TRANSPARENT) || ex.contains(WS_EX_NOACTIVATE) {
                return None;
            }
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(w, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
            if cloaked != 0 {
                return None;
            }
            let r = frame_of(w)?;
            if r.right - r.left < 120 || r.bottom - r.top < 60 {
                return None;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(w, Some(&mut pid));
            let k = self.known.entry(w.0 as isize).or_insert_with(|| Known { pid: 0, app: String::new(), shell: false });
            if k.pid != pid {
                *k = Known { pid, app: program(pid), shell: is_shell(w) };
            }
            if k.shell {
                return None;
            }
            let (app, terminal) = (k.app.clone(), TERMINALS.contains(&k.app.as_str()));
            Some(Win { id: w.0 as isize as u64, rect: self.unit(r), app, terminal })
        }
    }

    fn screens(&self) -> Vec<Screen> {
        unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
            unsafe { (*(out.0 as *mut Vec<HMONITOR>)).push(m) };
            TRUE
        }
        let mut all: Vec<HMONITOR> = Vec::new();
        unsafe {
            let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut all as *mut _ as isize));
        }
        all.into_iter()
            .filter_map(|m| {
                let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                unsafe { GetMonitorInfoW(m, &mut i) }.as_bool().then(|| {
                    let mut work = i.rcWork;
                    // A taskbar that hides itself leaves no floor, so keep one pixel.
                    if work.bottom == i.rcMonitor.bottom {
                        work.bottom -= 1;
                    }
                    Screen { full: self.unit(i.rcMonitor), work: self.unit(work) }
                })
            })
            .collect()
    }

    fn screen_taken(&self) -> bool {
        unsafe {
            if let Ok(q) = SHQueryUserNotificationState() {
                if matches!(q, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE) {
                    return true;
                }
            }
            let w = GetForegroundWindow();
            if w.is_invalid() || is_shell(w) || self.own.contains(&w) {
                return false;
            }
            covers_screen(w)
        }
    }
}

/// True for a window that fills its whole screen, but not for one that is only
/// maximised.
fn covers_screen(w: HWND) -> bool {
    let Some(r) = frame_of(w) else { return false };
    unsafe {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut i);
        let m = i.rcMonitor;
        let covers = r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
        let framed = WINDOW_STYLE(GetWindowLongW(w, GWL_STYLE) as u32).contains(WS_CAPTION);
        covers && !(framed && IsZoomed(w).as_bool())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test windows cannot be seen, clicked or focused.
    fn window(w: i32, h: i32) -> HWND {
        unsafe {
            let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            let hwnd = CreateWindowExW(ex, w!("STATIC"), w!(""), WS_POPUP, 0, 0, w, h, None, None, None, None).unwrap();
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA).unwrap();
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            hwnd
        }
    }

    #[test]
    fn only_a_window_over_the_whole_screen_counts_as_full_screen() {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            for (w, h, full) in [(w, h, true), (w, h - 60, false), (w - 1, h, false), (700, 500, false)] {
                let hwnd = window(w, h);
                assert_eq!(covers_screen(hwnd), full, "{w} by {h}");
                DestroyWindow(hwnd).unwrap();
            }
        }
    }
}
