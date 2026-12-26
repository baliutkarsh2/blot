//! Accepts files dragged onto Blot and shows a clear label while they hover.

use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::sync::Mutex;

use blot_core::Food;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::*;

use crate::app::{post, Msg};

#[implement(IDropTarget)]
pub struct Mouth {
    hwnd: isize,
    helper: Option<AgileReference<IDropTargetHelper>>,
    food: Mutex<Option<Food>>,
}

impl Mouth {
    pub fn new(hwnd: HWND) -> Mouth {
        let helper = unsafe { CoCreateInstance::<_, IDropTargetHelper>(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) };
        Mouth {
            hwnd: hwnd.0 as isize,
            helper: helper.ok().and_then(|h| AgileReference::new(&h).ok()),
            food: Mutex::new(None),
        }
    }
    fn helper(&self) -> Option<IDropTargetHelper> {
        self.helper.as_ref()?.resolve().ok()
    }
}

fn hdrop() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

fn paths(data: &IDataObject) -> Vec<PathBuf> {
    unsafe {
        let Ok(mut m) = data.GetData(&hdrop()) else { return Vec::new() };
        let drop = HDROP(m.u.hGlobal.0);
        let n = DragQueryFileW(drop, u32::MAX, None);
        let mut out = Vec::with_capacity(n as usize);
        for i in 0..n {
            let len = DragQueryFileW(drop, i, None) as usize;
            let mut buf = vec![0u16; len + 1];
            DragQueryFileW(drop, i, Some(&mut buf));
            out.push(std::ffi::OsString::from_wide(&buf[..len]).into());
        }
        ReleaseStgMedium(&mut m);
        out
    }
}

/// Replaces the usual "Copy" label, which would be a lie, with what will happen.
fn label(data: &IDataObject) {
    unsafe {
        let text = |s: &str| {
            let mut t = [0u16; 260];
            for (to, from) in t.iter_mut().zip(s.encode_utf16()) {
                *to = from;
            }
            t
        };
        let d = DROPDESCRIPTION {
            r#type: DROPIMAGE_MOVE,
            szMessage: text("Feed to %1 (Recycle Bin)"),
            szInsert: text("Blot"),
        };
        let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, size_of::<DROPDESCRIPTION>()) else { return };
        let p = GlobalLock(mem) as *mut DROPDESCRIPTION;
        if p.is_null() {
            return;
        }
        p.write(d);
        let _ = GlobalUnlock(mem);
        let f = FORMATETC { cfFormat: RegisterClipboardFormatW(CFSTR_DROPDESCRIPTION) as u16, ..hdrop() };
        let mut m = STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, ..Default::default() };
        m.u.hGlobal = mem;
        if data.SetData(&f, &m, true).is_err() {
            let _ = GlobalFree(Some(mem));
        }
    }
}

#[allow(non_snake_case)]
impl IDropTarget_Impl for Mouth_Impl {
    fn DragEnter(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let Some(data) = data.as_ref() else { return Ok(()) };
        let found = paths(data);
        let food = found.first().map(|p| if p.is_dir() { Food::Folder } else { Food::from_name(&p.to_string_lossy()) });
        *self.food.lock().unwrap() = food;
        let e = if food.is_some() { DROPEFFECT_COPY } else { DROPEFFECT_NONE };
        unsafe { *effect = e };
        if let Some(f) = food {
            label(data);
            post(Msg::FoodNear(pt.x, pt.y, f));
        }
        if let Some(h) = self.helper() {
            unsafe {
                let _ = h.DragEnter(HWND(self.hwnd as *mut _), data, &POINT { x: pt.x, y: pt.y }, e);
            }
        }
        Ok(())
    }

    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let food = *self.food.lock().unwrap();
        let e = if food.is_some() { DROPEFFECT_COPY } else { DROPEFFECT_NONE };
        unsafe { *effect = e };
        if let Some(f) = food {
            post(Msg::FoodNear(pt.x, pt.y, f));
        }
        if let Some(h) = self.helper() {
            unsafe {
                let _ = h.DragOver(&POINT { x: pt.x, y: pt.y }, e);
            }
        }
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        if self.food.lock().unwrap().take().is_some() {
            post(Msg::FoodGone);
        }
        if let Some(h) = self.helper() {
            unsafe {
                let _ = h.DragLeave();
            }
        }
        Ok(())
    }

    fn Drop(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let food = self.food.lock().unwrap().take();
        // Copy tells the sender to leave the original alone. Blot moves it to the
        // bin itself, where it can be found again.
        let e = if food.is_some() { DROPEFFECT_COPY } else { DROPEFFECT_NONE };
        unsafe { *effect = e };
        let Some(data) = data.as_ref() else { return Ok(()) };
        if let Some(h) = self.helper() {
            unsafe {
                let _ = h.Drop(data, &POINT { x: pt.x, y: pt.y }, e);
            }
        }
        if food.is_some() {
            post(Msg::Dropped(pt.x, pt.y, paths(data)));
        }
        Ok(())
    }
}
