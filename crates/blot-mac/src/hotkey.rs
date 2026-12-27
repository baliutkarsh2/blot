//! One shortcut, Control Option B, saves the last fifteen seconds. macOS calls
//! back for that one combination and Blot never sees any other key.

use std::ffi::c_void;

const fn code(s: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*s)
}

#[repr(C)]
struct HotKeyId {
    signature: u32,
    id: u32,
}

#[repr(C)]
struct EventType {
    class: u32,
    kind: u32,
}

type Handler = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(
        target: *mut c_void,
        handler: Handler,
        count: usize,
        types: *const EventType,
        data: *mut c_void,
        out: *mut *mut c_void,
    ) -> i32;
    fn RegisterEventHotKey(
        key: u32,
        modifiers: u32,
        id: HotKeyId,
        target: *mut c_void,
        options: u32,
        out: *mut *mut c_void,
    ) -> i32;
}

const B: u32 = 0x0b;
const CONTROL: u32 = 1 << 12;
const OPTION: u32 = 1 << 11;
const HOT_KEY_PRESSED: u32 = 5;

unsafe extern "C" fn pressed(_: *mut c_void, _: *mut c_void, _: *mut c_void) -> i32 {
    crate::app::post(crate::app::Msg::Pick(crate::menu::Pick::Clip));
    0
}

/// Stays registered until the app quits. Fails quietly if another app has it.
/// VoiceOver begins its own shortcuts with these keys, so it goes first.
pub fn listen() {
    if objc2_app_kit::NSWorkspace::sharedWorkspace().isVoiceOverEnabled() {
        return;
    }
    unsafe {
        let target = GetApplicationEventTarget();
        let kind = EventType { class: code(b"keyb"), kind: HOT_KEY_PRESSED };
        let (mut handler, mut key) = (std::ptr::null_mut(), std::ptr::null_mut());
        if InstallEventHandler(target, pressed, 1, &kind, std::ptr::null_mut(), &mut handler) == 0 {
            let id = HotKeyId { signature: code(b"Blot"), id: 1 };
            RegisterEventHotKey(B, CONTROL | OPTION, id, target, 0, &mut key);
        }
    }
}
