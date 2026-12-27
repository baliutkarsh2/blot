//! A see-through panel that never takes the keyboard. Blot is drawn into a layer
//! that slides around inside it.

use std::cell::Cell;
use std::path::PathBuf;

use blot_core::paint::Canvas;
use blot_core::{Food, Rect, V2};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, ProtocolObject};
use objc2::{define_class, msg_send, ClassType, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::*;
use objc2_core_graphics::*;
use objc2_foundation::*;
use objc2_quartz_core::{CALayer, CATransaction};

use crate::app::{self, post, Msg};
use crate::{place, trash};

/// Room to move before the panel has to follow, in points.
const SPARE: f32 = 150.0;

define_class!(
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "BlotPanel"]
    struct Quiet;

    impl Quiet {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            false
        }
        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main(&self) -> bool {
            false
        }
    }
);

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "BlotView"]
    pub struct Skin;

    unsafe impl NSObjectProtocol for Skin {}

    impl Skin {
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _: Option<&NSEvent>) -> bool {
            true
        }
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, e: &NSEvent) {
            if e.modifierFlags().contains(NSEventModifierFlags::Control) {
                app::open_menu();
            } else {
                post(Msg::Press(app::pointer()));
            }
        }
        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _: &NSEvent) {
            post(Msg::Release);
        }
        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, _: &NSEvent) {
            app::open_menu();
        }
        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, _: &NSEvent) {
            post(Msg::Scrolled);
        }
    }

    unsafe impl NSDraggingDestination for Skin {
        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, d: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            hover(d)
        }
        #[unsafe(method(draggingUpdated:))]
        fn dragging_updated(&self, d: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            hover(d)
        }
        #[unsafe(method(draggingExited:))]
        fn dragging_exited(&self, _: Option<&ProtocolObject<dyn NSDraggingInfo>>) {
            post(Msg::FoodGone);
        }
        #[unsafe(method(performDragOperation:))]
        fn perform_drag_operation(&self, d: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            // This is only asked after he said yes, and he may have moved since then.
            let paths = files(d);
            let at = app::mouth().map(|m| m.0).filter(|_| !paths.is_empty());
            let took = at.is_some();
            post(at.map_or(Msg::FoodGone, |p| Msg::Dropped(p, paths)));
            took
        }
    }
);

thread_local! {
    /// The drag seen last and what it tastes of, so a file is looked at only once
    /// however long it hovers.
    static SMELT: Cell<(isize, Option<Food>)> = const { Cell::new((-1, None)) };
}

fn smell(d: &ProtocolObject<dyn NSDraggingInfo>) -> Option<Food> {
    let drag = d.draggingPasteboard().changeCount();
    let (last, food) = SMELT.get();
    if last == drag {
        return food;
    }
    let paths = files(d);
    let food = (!paths.is_empty()).then(|| trash::taste(&paths));
    SMELT.set((drag, food));
    food
}

fn hover(d: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
    let (Some(food), Some((at, on))) = (smell(d), app::mouth()) else {
        post(Msg::FoodGone);
        return NSDragOperation::None;
    };
    if !on {
        return NSDragOperation::None;
    }
    post(Msg::FoodNear(at, food));
    // Neither of these asks the sender to do anything to the original. Blot moves
    // it to the Trash itself, where it can be found again.
    let offered = d.draggingSourceOperationMask();
    if offered.contains(NSDragOperation::Generic) {
        NSDragOperation::Generic
    } else {
        offered & NSDragOperation::Copy
    }
}

fn files(d: &ProtocolObject<dyn NSDraggingInfo>) -> Vec<PathBuf> {
    let kinds: Retained<NSArray<AnyClass>> = NSArray::from_slice(&[NSURL::class()]);
    let yes = NSNumber::new_bool(true);
    let only: Retained<NSDictionary<NSString, objc2::runtime::AnyObject>> =
        NSDictionary::from_slices(&[unsafe { NSPasteboardURLReadingFileURLsOnlyKey }], &[yes.as_ref()]);
    let found = unsafe { d.draggingPasteboard().readObjectsForClasses_options(&kinds, Some(&only)) };
    let Some(found) = found else { return Vec::new() };
    found.iter().filter_map(|o| o.downcast::<NSURL>().ok()?.to_file_path()).collect()
}

/// Turns a finished picture into one macOS can show.
pub fn image(c: &Canvas) -> Option<CFRetained<CGImage>> {
    // Every Mac that can run this keeps the bytes of a pixel in the order that is named below.
    let bytes = unsafe { std::slice::from_raw_parts(c.px.as_ptr().cast::<u8>(), c.px.len() * 4) };
    let data = CGDataProvider::with_cf_data(Some(&CFData::from_bytes(bytes)))?;
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
    let layout = CGBitmapInfo(CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0);
    unsafe {
        CGImage::new(
            c.w,
            c.h,
            8,
            32,
            c.w * 4,
            Some(&space),
            layout,
            Some(&data),
            std::ptr::null(),
            false,
            CGColorRenderingIntent::RenderingIntentDefault,
        )
    }
}

/// Where the screens are. Empty if a panel may lie across several of them.
fn frames(mtm: MainThreadMarker, tall: f64) -> Vec<Rect> {
    if !NSScreen::screensHaveSeparateSpaces(mtm) {
        return Vec::new();
    }
    let down = |r: NSRect| place::flip(r.origin.x, r.origin.y, r.size.width, r.size.height, tall);
    NSScreen::screens(mtm).iter().map(|s| down(s.frame())).collect()
}

pub struct Panel {
    win: Retained<Quiet>,
    pub view: Retained<Skin>,
    ink: Retained<CALayer>,
    room: Option<Rect>,
    visible: bool,
    catching: bool,
}

impl Panel {
    pub fn new(mtm: MainThreadMarker, eats: bool) -> Panel {
        let zero = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(10.0, 10.0));
        let win: Retained<Quiet> = unsafe {
            msg_send![
                Quiet::alloc(mtm),
                initWithContentRect: zero,
                styleMask: NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
                backing: NSBackingStoreType::Buffered,
                defer: false,
            ]
        };
        win.setOpaque(false);
        win.setBackgroundColor(Some(&NSColor::clearColor()));
        win.setHasShadow(false);
        win.setHidesOnDeactivate(false);
        win.setMovable(false);
        win.setIgnoresMouseEvents(true);
        win.setAnimationBehavior(NSWindowAnimationBehavior::None);
        win.setLevel(NSStatusWindowLevel);
        win.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle
                | NSWindowCollectionBehavior::FullScreenNone,
        );
        unsafe { win.setReleasedWhenClosed(false) };

        let view: Retained<Skin> = unsafe { msg_send![Skin::alloc(mtm), initWithFrame: zero] };
        view.setWantsLayer(true);
        let ink = CALayer::new();
        if let Some(l) = view.layer() {
            l.addSublayer(&ink);
        }
        if eats {
            view.registerForDraggedTypes(&NSArray::from_slice(&[unsafe { NSPasteboardTypeFileURL }]));
        }
        win.setContentView(Some(&view));
        Panel { win, view, ink, room: None, visible: false, catching: false }
    }

    /// `at` is where he is, or whatever else is in the picture.
    pub fn show(&mut self, c: &Canvas, scale: f32, tall: f64, at: V2) {
        let need = place::covers(c, scale);
        let room = place::room(need, self.room, SPARE);
        let picture = image(c);
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.room = Some(room);
        let room = place::on_one_screen(at, room, &frames(self.win.mtm(), tall));
        // macOS moves the panel by itself when a screen changes, so the place it
        // really has is what counts.
        let (now, (x, y, w, h)) = (self.win.frame(), place::unflip(room, tall));
        let off = [now.origin.x - x, now.origin.y - y, now.size.width - w, now.size.height - h];
        if off.iter().any(|d| d.abs() > 0.6) {
            self.win.setFrame_display(NSRect::new(NSPoint::new(x, y), NSSize::new(w, h)), false);
        }
        // Layers go up from the bottom of the panel.
        let at = CGPoint::new((need.x0 - room.x0) as f64, (room.y1 - need.y1) as f64);
        self.ink.setFrame(CGRect::new(at, CGSize::new(need.w() as f64, need.h() as f64)));
        self.ink.setContentsScale(scale as f64);
        unsafe { self.ink.setContents(picture.as_deref().map(|p| p.as_ref())) };
        CATransaction::commit();
        if !self.visible {
            self.visible = true;
            self.win.orderFrontRegardless();
        }
    }

    pub fn hide(&mut self) {
        if self.visible {
            self.visible = false;
            self.win.orderOut(None);
        }
    }

    /// Everything goes through to the app below unless Blot wants it.
    pub fn catch(&mut self, on: bool) {
        if self.catching != on {
            self.catching = on;
            self.win.setIgnoresMouseEvents(!on);
        }
    }

    pub fn catching(&self) -> bool {
        self.catching
    }

    pub fn to_front(&self) {
        self.win.setLevel(NSStatusWindowLevel);
        if self.visible {
            self.win.orderFrontRegardless();
        }
    }

    pub fn just_behind(&self, id: u64) {
        self.win.setLevel(NSNormalWindowLevel);
        if self.visible {
            self.win.orderWindow_relativeTo(NSWindowOrderingMode::Below, id as isize);
        }
    }
}

