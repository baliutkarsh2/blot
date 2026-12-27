//! The right-click menu and the small icon by the clock.

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const TRAY: u32 = WM_APP + 1;
pub const TICK: usize = 1;

pub enum Item {
    Note(String),
    Do(u32, String),
    Check(u32, String, bool),
    Line,
    More(String, Vec<Item>),
}

fn fill(menu: HMENU, items: &[Item]) -> Result<()> {
    let safe = |s: &str| HSTRING::from(s.replace('&', "&&"));
    unsafe {
        for i in items {
            match i {
                Item::Note(s) => AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, &safe(s))?,
                Item::Do(id, s) => AppendMenuW(menu, MF_STRING, *id as usize, &safe(s))?,
                Item::Check(id, s, on) => {
                    AppendMenuW(menu, MF_STRING | if *on { MF_CHECKED } else { MF_UNCHECKED }, *id as usize, &safe(s))?
                }
                Item::Line => AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null())?,
                Item::More(s, inner) => {
                    let sub = CreatePopupMenu()?;
                    fill(sub, inner)?;
                    AppendMenuW(menu, MF_POPUP, sub.0 as usize, &safe(s))?;
                }
            }
        }
    }
    Ok(())
}

/// Shows the menu and returns the choice, or 0. Blocks, but `owner` keeps
/// getting timer ticks so Blot stays alive behind it.
pub fn choose(owner: HWND, items: &[Item]) -> u32 {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return 0 };
        if fill(menu, items).is_err() {
            let _ = DestroyMenu(menu);
            return 0;
        }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        // A menu only closes on an outside click if its owner is in front, so
        // borrow that for a moment and hand it straight back.
        let before = GetForegroundWindow();
        let _ = SetForegroundWindow(owner);
        SetTimer(Some(owner), TICK, 16, None);
        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, None, owner, None);
        let _ = KillTimer(Some(owner), TICK);
        if !before.is_invalid() && GetForegroundWindow() == owner {
            let _ = SetForegroundWindow(before);
        }
        let _ = DestroyMenu(menu);
        picked.0 as u32
    }
}

/// Lets the menu follow the dark theme. Windows has no public call for this, so
/// if the private one ever goes away the menu is simply light.
pub fn follow_theme() {
    theme(1);
}

/// 1 follows Windows, 2 is always dark and 3 is always light.
pub fn theme(mode: i32) {
    unsafe {
        let Ok(lib) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return };
        let find = |n: usize| GetProcAddress(lib, PCSTR(n as *const u8));
        if let (Some(set), Some(refresh), Some(flush)) = (find(135), find(104), find(136)) {
            let set: extern "system" fn(i32) -> i32 = std::mem::transmute(set);
            let refresh: extern "system" fn() = std::mem::transmute(refresh);
            let flush: extern "system" fn() = std::mem::transmute(flush);
            set(mode);
            // Menus keep their old colours until told otherwise.
            refresh();
            flush();
        }
    }
}

pub struct Tray {
    owner: HWND,
    icon: HICON,
    /// False until the taskbar has taken the icon. At login it may not be up yet.
    pub there: bool,
    /// What the person calls it.
    pub name: String,
}

impl Tray {
    pub fn new(owner: HWND) -> Tray {
        let icon = unsafe {
            let me = GetModuleHandleW(None).unwrap_or_default();
            small_icon(me.into())
        };
        let mut t = Tray { owner, icon, there: false, name: "Blot".into() };
        t.keep();
        t
    }

    pub fn owner(&self) -> HWND {
        self.owner
    }

    fn data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.owner, uID: 1, ..Default::default() }
    }

    /// Makes sure the icon is there, whether or not it was before.
    pub fn keep(&mut self) {
        let mut d = self.data();
        d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
        d.uCallbackMessage = TRAY;
        d.hIcon = self.icon;
        put(&mut d.szTip, &self.name);
        unsafe {
            self.there = Shell_NotifyIconW(NIM_MODIFY, &d).as_bool();
            if !self.there {
                self.there = Shell_NotifyIconW(NIM_ADD, &d).as_bool();
                d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                let _ = Shell_NotifyIconW(NIM_SETVERSION, &d);
            }
        }
    }

    /// Only used to answer something the person just asked for.
    pub fn tell(&self, text: &str) {
        let mut d = self.data();
        d.uFlags = NIF_INFO;
        d.dwInfoFlags = NIIF_USER | NIIF_NOSOUND | NIIF_RESPECT_QUIET_TIME;
        d.hBalloonIcon = self.icon;
        put(&mut d.szInfoTitle, &self.name);
        put(&mut d.szInfo, text);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &d);
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data());
        }
    }
}

fn put(to: &mut [u16], s: &str) {
    let room = to.len() - 1;
    for (t, c) in to.iter_mut().take(room).zip(s.encode_utf16()) {
        *t = c;
    }
}

pub(crate) unsafe fn small_icon(me: HINSTANCE) -> HICON {
    unsafe {
        let size = GetSystemMetrics(SM_CXSMICON);
        LoadImageW(Some(me), PCWSTR(1 as *const u16), IMAGE_ICON, size, size, LR_DEFAULTCOLOR)
            .map(|h| HICON(h.0))
            .unwrap_or_default()
    }
}
