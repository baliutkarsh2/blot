//! Getting through everything a laptop does. Messages about sleep, locks and
//! screens can go missing, so none of them is trusted for long.

use std::process::Command;
use std::time::Duration;

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::Recovery::*;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const HOTKEY: i32 = 1;
/// Ctrl and Alt together type letters on many keyboards, so it uses neither.
pub const HOTKEY_NAME: &str = "Win+Shift+K";

/// Longer than this between two moments means the computer slept.
const GAP: u64 = 5_000;
/// A crash sooner than this after starting would only happen again.
const SETTLED: u64 = 60_000;

fn now() -> u64 {
    unsafe { GetTickCount64() }
}

pub struct Awake {
    window: HWND,
    screen: Option<HPOWERNOTIFY>,
    pub screen_off: bool,
    pub locked: bool,
    /// False when another program already has the shortcut.
    pub has_key: bool,
    lived: u64,
    checked: u64,
}

impl Awake {
    pub fn new(window: HWND) -> Awake {
        unsafe {
            let _ = WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION);
            let _ = RegisterSuspendResumeNotification(HANDLE(window.0), DEVICE_NOTIFY_WINDOW_HANDLE);
        }
        let mut a = Awake { window, screen: None, screen_off: false, locked: false, has_key: false, lived: now(), checked: 0 };
        a.check();
        a.keys();
        a
    }

    /// Asks again how things are. Windows answers a new request about the screen
    /// with a message that says what it is doing right now.
    pub fn check(&mut self) {
        self.checked = now();
        self.locked = session_away();
        unsafe {
            if let Some(old) = self.screen.take() {
                let _ = UnregisterPowerSettingNotification(old);
            }
            self.screen =
                RegisterPowerSettingNotification(HANDLE(self.window.0), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE).ok();
        }
    }

    pub fn keys(&mut self) {
        unsafe {
            let _ = UnregisterHotKey(Some(self.window), HOTKEY);
            self.has_key = RegisterHotKey(Some(self.window), HOTKEY, MOD_WIN | MOD_SHIFT | MOD_NOREPEAT, b'K' as u32).is_ok();
        }
    }

    /// Called once every moment. True if a long time has gone by since the last.
    pub fn slept(&mut self) -> bool {
        let gap = now().saturating_sub(self.lived);
        self.lived = now();
        gap > GAP
    }

    /// True while there is nobody to see it. Someone at the keyboard is a good
    /// reason to doubt that.
    pub fn nobody_there(&mut self) -> bool {
        let every = if idle() < Duration::from_secs(3) { 2_000 } else { 30_000 };
        if (self.screen_off || self.locked) && now().saturating_sub(self.checked) > every {
            self.check();
        }
        self.screen_off || self.locked
    }
}

fn idle() -> Duration {
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        let _ = GetLastInputInfo(&mut last);
    }
    Duration::from_millis((now() as u32).wrapping_sub(last.dwTime) as u64)
}

/// Locked, or somebody else is using the computer.
fn session_away() -> bool {
    unsafe {
        let (mut p, mut size) = (PWSTR::null(), 0u32);
        if WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut p, &mut size).is_err() {
            return false;
        }
        let mut away = false;
        if size as usize >= size_of::<WTSINFOEXW>() {
            let info = &*(p.0 as *const WTSINFOEXW);
            if info.Level == 1 {
                let one = info.Data.WTSInfoExLevel1;
                away = one.SessionState != WTSActive || one.SessionFlags as u32 == WTS_SESSIONSTATE_LOCK;
            }
        }
        WTSFreeMemory(p.0.cast());
        away
    }
}

/// Asks Windows to open Blot again after a crash. Starting the computer is left
/// to the startup entry, which people can turn off.
pub fn insure() {
    let began = now();
    unsafe {
        let _ = RegisterApplicationRestart(w!("--again"), RESTART_NO_REBOOT);
    }
    std::panic::set_hook(Box::new(move |why| {
        let home = crate::store::Store::open().home;
        let _ = std::fs::write(home.join("trouble.txt"), format!("Blot {} stopped\n{why}\n", env!("CARGO_PKG_VERSION")));
        start_again(began);
    }));
}

/// Opens a new copy that waits for this one to be gone.
pub fn start_again(began: u64) -> bool {
    now().saturating_sub(began) > SETTLED
        && std::env::current_exe().is_ok_and(|me| Command::new(me).arg("--again").spawn().is_ok())
}

pub fn began() -> u64 {
    now()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_gap_is_a_sleep_and_a_short_one_is_not() {
        let mut a = Awake { window: HWND::default(), screen: None, screen_off: false, locked: false, has_key: false, lived: now(), checked: 0 };
        assert!(!a.slept());
        a.lived -= 1_500;
        assert!(!a.slept());
        a.lived -= 9_000;
        assert!(a.slept());
        assert!(!a.slept());
    }

    #[test]
    fn a_crash_right_after_starting_is_not_repeated() {
        assert!(!start_again(now()));
    }
}
