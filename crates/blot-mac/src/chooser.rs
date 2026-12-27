//! The window in which he becomes somebody else. macOS draws the buttons, the
//! search field and the scroll bar, and `sheet.rs` decides everything else. All of
//! it is thrown away when the window closes, so it costs nothing the rest of the time.

mod draw;
#[cfg(feature = "puppet")]
pub mod strings;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use block2::RcBlock;
use blot_core::{v, Rect, Shape, V2};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{define_class, msg_send, sel, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::CGImage;
use objc2_foundation::*;
use objc2_quartz_core::{CADisplayLink, CAFrameRateRange};

use crate::app::{self, Msg};
use crate::sheet::{self, Key, Pace, Page, Sheet, Spot, Todo, BUTTONS};
use crate::sticker::Desk;
use crate::{panel, place};

/// Time in one frame that may go into pictures nobody has seen yet.
const HURRY: Duration = Duration::from_millis(5);

thread_local!(static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) });

/// What macOS made. Calling any of it can lead straight back into this file, so
/// that is only done while `OPEN` is not borrowed.
struct Parts {
    win: Retained<Stage>,
    host: Retained<Host>,
    bar: Retained<NSToolbar>,
    scroll: Retained<NSScrollView>,
    grid: Retained<Board>,
    bench: Retained<Board>,
    words: Retained<NSTextField>,
    buttons: [Retained<NSButton>; 3],
    link: Retained<CADisplayLink>,
    /// Whoever had the keyboard before.
    before: Option<Retained<NSRunningApplication>>,
}

/// A finished picture, its place in pixels, counted from the feet, and how many
/// of those go into a point.
struct Picture {
    image: CFRetained<CGImage>,
    at: (i32, i32),
    k: f32,
}

struct Open {
    parts: Rc<Parts>,
    sheet: Sheet,
    desk: Desk,
    pics: Vec<Option<Picture>>,
    /// Pixels in a point.
    k: f32,
    dark: bool,
    last: Instant,
    pace: Pace,
    search: Option<Retained<NSSearchField>>,
    knobs: Option<Retained<NSArray>>,
    /// Where the pointer was on the screen the last time it counted.
    hand: NSPoint,
    #[cfg(feature = "puppet")]
    cost: strings::Cost,
}

thread_local! {
    /// When the window was asked to come forward, and how often since.
    static CALLED: Cell<Option<(Instant, u64)>> = const { Cell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Open) -> R) -> Option<R> {
    OPEN.with(|o| o.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Changes something and then does whatever follows from it.
fn change(f: impl FnOnce(&mut Sheet)) {
    if with(|o| f(&mut o.sheet)).is_some() {
        finish();
        wake();
    }
}

fn wake() {
    if let Some(link) = with(|o| o.parts.link.clone()) {
        link.setPaused(false);
    }
}

fn later(f: impl FnOnce() + 'static) {
    let f = Cell::new(Some(f));
    let block = RcBlock::new(move || {
        if let Some(f) = f.take() {
            f();
        }
    });
    unsafe { NSRunLoop::mainRunLoop().performBlock(&block) };
}

fn ns(r: Rect) -> NSRect {
    NSRect::new(NSPoint::new(r.x0 as f64, r.y0 as f64), NSSize::new(r.w() as f64, r.h() as f64))
}
fn point(p: NSPoint) -> V2 {
    v(p.x as f32, p.y as f32)
}

define_class!(
    #[unsafe(super(NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[name = "BlotStage"]
    struct Stage;

    impl Stage {
        /// Whatever nobody else wanted. The search field passes its arrows on by itself.
        #[unsafe(method(keyDown:))]
        fn key_down(&self, e: &NSEvent) {
            let mixing = with(|o| o.sheet.page == Page::Mix).unwrap_or(false);
            let key = match e.keyCode() {
                123 => Key::Left,
                124 => Key::Right,
                125 => Key::Down,
                126 => Key::Up,
                115 => Key::Home,
                119 => Key::End,
                116 => Key::PageUp,
                121 => Key::PageDown,
                36 | 76 => Key::Enter,
                49 if mixing => Key::Enter,
                48 if mixing && e.modifierFlags().contains(NSEventModifierFlags::Shift) => Key::BackTab,
                48 if mixing => Key::Tab,
                53 => Key::Escape,
                _ => return if mixing { unsafe { msg_send![super(self), keyDown: e] } } else { type_on(self, e) },
            };
            hand_moved();
            change(|s| s.key(key));
        }
        /// There is no menu bar to do this for an app without a Dock icon.
        #[unsafe(method(performKeyEquivalent:))]
        fn perform_key_equivalent(&self, e: &NSEvent) -> bool {
            command(self, e) || unsafe { msg_send![super(self), performKeyEquivalent: e] }
        }
    }
);

fn command(w: &Stage, e: &NSEvent) -> bool {
    let (held, other) = (e.modifierFlags(), NSEventModifierFlags::Option | NSEventModifierFlags::Control);
    if !held.contains(NSEventModifierFlags::Command) || held.intersects(other) {
        return false;
    }
    let c = e.charactersIgnoringModifiers().map(|c| c.to_string()).unwrap_or_default();
    let typing = w.firstResponder().is_some_and(|r| r.downcast::<NSText>().is_ok());
    let mixing = with(|o| o.sheet.page == Page::Mix).unwrap_or(false);
    let act = match &*c {
        "w" => {
            w.performClose(None);
            return true;
        }
        "f" => return !mixing && w.makeFirstResponder(field().as_deref().map(|f| f.as_ref())),
        "c" if mixing => {
            change(|s| s.act(Spot::Copy));
            return true;
        }
        "v" if mixing => {
            change(|s| s.act(Spot::Paste));
            return true;
        }
        "c" => sel!(copy:),
        "v" => sel!(paste:),
        "x" => sel!(cut:),
        "a" => sel!(selectAll:),
        _ => return false,
    };
    typing && unsafe { NSApplication::sharedApplication(w.mtm()).sendAction_to_from(act, None, Some(w)) }
}

fn field() -> Option<Retained<NSSearchField>> {
    with(|o| o.search.clone())?
}

/// Letters belong in the search field, wherever the keyboard was.
fn type_on(w: &Stage, e: &NSEvent) {
    let Some(f) = field() else { return };
    w.makeFirstResponder(Some(&f));
    if let Some(editor) = f.currentEditor() {
        editor.setSelectedRange(NSRange::new(editor.string().length(), 0));
        editor.keyDown(e);
    }
}

define_class!(
    /// The page with everyone on it, or the mixer.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "BlotBoard"]
    #[ivars = Page]
    struct Board;

    impl Board {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, dirty: NSRect) {
            with(|o| o.draw(*self.ivars(), dirty));
        }
        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, e: &NSEvent) {
            self.point_at(e);
        }
        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, e: &NSEvent) {
            self.point_at(e);
        }
        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, e: &NSEvent) {
            self.point_at(e);
        }
        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _: &NSEvent) {
            change(|s| if !s.keys { s.point(None) });
        }
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, e: &NSEvent) {
            let p = self.place(e);
            change(|s| s.press(p));
        }
        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, e: &NSEvent) {
            let p = self.place(e);
            change(|s| s.release(p));
        }
        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, e: &NSEvent) {
            // A trackpad counts in points and a wheel in notches.
            let far = e.scrollingDeltaY() as f32 / if e.hasPreciseScrollingDeltas() { 40.0 } else { 1.0 };
            let mut took = false;
            if *self.ivars() == Page::Mix && e.momentumPhase().is_empty() {
                change(|s| took = s.wheel(far));
            }
            if !took {
                unsafe { msg_send![super(self), scrollWheel: e] }
            }
        }
        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn appearance_changed(&self) {
            restyle();
        }
        #[unsafe(method(viewDidChangeBackingProperties))]
        fn sharpness_changed(&self) {
            restyle();
        }
        #[unsafe(method_id(accessibilityChildren))]
        fn accessibility_children(&self) -> Option<Retained<NSArray>> {
            let own: Option<Retained<NSArray>> = unsafe { msg_send![super(self), accessibilityChildren] };
            match (own, self.knobs()) {
                (Some(own), Some(knobs)) => Some(own.arrayByAddingObjectsFromArray(&knobs)),
                (own, knobs) => knobs.or(own),
            }
        }
    }
);

impl Board {
    fn new(mtm: MainThreadMarker, page: Page) -> Retained<Board> {
        let zero = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(100.0, 100.0));
        let this = Board::alloc(mtm).set_ivars(page);
        let b: Retained<Board> = unsafe { msg_send![super(this), initWithFrame: zero] };
        let how = NSTrackingAreaOptions::MouseMoved
            | NSTrackingAreaOptions::MouseEnteredAndExited
            | NSTrackingAreaOptions::ActiveInActiveApp
            | NSTrackingAreaOptions::InVisibleRect;
        let area = unsafe { NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), zero, how, Some(&b), None) };
        b.addTrackingArea(&area);
        b.setAccessibilityElement(true);
        b.setAccessibilityRole(Some(unsafe { NSAccessibilityGroupRole }));
        b.setAccessibilityLabel(Some(if page == Page::Mix { ns_string!("Mixer") } else { ns_string!("Everyone") }));
        b
    }

    fn place(&self, e: &NSEvent) -> V2 {
        point(self.convertPoint_fromView(e.locationInWindow(), None))
    }

    fn point_at(&self, e: &NSEvent) {
        let p = self.place(e);
        if hand_moved() {
            change(|s| s.point(Some(p)));
        }
    }

    /// One for everything that can be pressed. They stay the same until something
    /// moves, so whoever is listening does not lose their place.
    fn knobs(&self) -> Option<Retained<NSArray>> {
        let ready = with(|o| o.knobs.clone())?;
        if ready.is_some() {
            return ready;
        }
        // These are counted up from the bottom, even though the page goes down from the top.
        let tall = self.bounds().size.height as f32;
        let made: Vec<Retained<AnyObject>> = with(|o| o.sheet.knobs())?
            .into_iter()
            .map(|(spot, r, name, chosen)| {
                let k: Retained<Knob> = unsafe { msg_send![super(Knob::alloc().set_ivars(spot)), init] };
                k.setAccessibilityRole(Some(unsafe { NSAccessibilityButtonRole }));
                k.setAccessibilityLabel(Some(&NSString::from_str(&name)));
                k.setAccessibilitySelected(chosen);
                unsafe { k.setAccessibilityParent(Some(self)) };
                k.setAccessibilityFrameInParentSpace(ns(Rect::new(r.x0, tall - r.y1, r.x1, tall - r.y0)));
                k.into()
            })
            .collect();
        let made = NSArray::from_retained_slice(&made);
        with(|o| o.knobs = Some(made.clone()));
        Some(made)
    }
}

define_class!(
    /// What VoiceOver finds in place of a drawing.
    #[unsafe(super(NSAccessibilityElement))]
    #[name = "BlotSpot"]
    #[ivars = Spot]
    struct Knob;

    impl Knob {
        #[unsafe(method(accessibilityPerformPress))]
        fn perform_press(&self) -> bool {
            let spot = *self.ivars();
            later(move || change(|s| s.act(spot)));
            true
        }
    }
);

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "BlotHost"]
    struct Host;

    unsafe impl NSObjectProtocol for Host {}

    unsafe impl NSWindowDelegate for Host {
        #[unsafe(method(windowDidResize:))]
        fn resized(&self, _: &NSNotification) {
            measure();
        }
        #[unsafe(method(windowDidChangeOcclusionState:))]
        fn covered(&self, _: &NSNotification) {
            wake();
        }
        #[unsafe(method(windowDidBecomeKey:))]
        fn became_key(&self, _: &NSNotification) {
            wake();
        }
        #[unsafe(method(windowWillClose:))]
        fn closing(&self, _: &NSNotification) {
            closing();
        }
    }

    unsafe impl NSToolbarDelegate for Host {
        #[unsafe(method_id(toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:))]
        fn item(&self, _: &NSToolbar, id: &NSString, _: bool) -> Option<Retained<NSToolbarItem>> {
            self.make_item(id)
        }
        #[unsafe(method_id(toolbarDefaultItemIdentifiers:))]
        fn usual_items(&self, _: &NSToolbar) -> Retained<NSArray<NSString>> {
            NSArray::new()
        }
        #[unsafe(method_id(toolbarAllowedItemIdentifiers:))]
        fn allowed_items(&self, _: &NSToolbar) -> Retained<NSArray<NSString>> {
            let all: Vec<_> = [BACK, MIX, SURPRISE, FIND].map(NSString::from_str).into();
            let space = unsafe { NSToolbarFlexibleSpaceItemIdentifier };
            NSArray::from_retained_slice(&all).arrayByAddingObject(space)
        }
    }

    unsafe impl NSControlTextEditingDelegate for Host {
        #[unsafe(method(controlTextDidChange:))]
        fn text_changed(&self, _: &NSNotification) {
            typed();
        }
        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn command(&self, _: &NSControl, _: &NSTextView, what: Sel) -> bool {
            obey(what)
        }
    }
    unsafe impl NSTextFieldDelegate for Host {}
    unsafe impl NSSearchFieldDelegate for Host {}

    impl Host {
        /// Every button carries the place of what it does in `BUTTONS`.
        #[unsafe(method(press:))]
        fn press(&self, from: &AnyObject) {
            let tag: NSInteger = unsafe { msg_send![from, tag] };
            if let Some(spot) = BUTTONS.get(tag as usize) {
                change(|s| s.act(*spot));
            }
        }
        #[unsafe(method(typed:))]
        fn typed(&self, _: &AnyObject) {
            typed();
        }
        #[unsafe(method(scrolled:))]
        fn scrolled(&self, _: &NSNotification) {
            scrolled();
        }
        #[unsafe(method(frame:))]
        fn frame(&self, _: &CADisplayLink) {
            frame();
        }
    }
);

/// The search field has the keyboard, and most of its keys belong to the page.
fn obey(what: Sel) -> bool {
    let keys = [
        (sel!(moveLeft:), Key::Left),
        (sel!(moveRight:), Key::Right),
        (sel!(moveUp:), Key::Up),
        (sel!(moveDown:), Key::Down),
        (sel!(scrollToBeginningOfDocument:), Key::Home),
        (sel!(scrollToEndOfDocument:), Key::End),
        (sel!(scrollPageUp:), Key::PageUp),
        (sel!(scrollPageDown:), Key::PageDown),
        (sel!(insertNewline:), Key::Enter),
        (sel!(cancelOperation:), Key::Escape),
    ];
    let Some((_, key)) = keys.into_iter().find(|k| k.0 == what) else { return false };
    hand_moved();
    change(|s| s.key(key));
    true
}

const BACK: &str = "back";
const MIX: &str = "mix";
const SURPRISE: &str = "surprise";
const FIND: &str = "find";

fn tag(spot: Spot) -> NSInteger {
    BUTTONS.iter().position(|b| *b == spot).unwrap_or(0) as NSInteger
}

fn symbol(name: &str, says: &str) -> Option<Retained<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), Some(&NSString::from_str(says)))
}

impl Host {
    fn make_item(&self, id: &NSString) -> Option<Retained<NSToolbarItem>> {
        let mtm = self.mtm();
        let (spot, name) = match &*id.to_string() {
            BACK => (Spot::Back, "Back"),
            MIX => (Spot::Mix, "Mix your own"),
            SURPRISE => (Spot::Surprise, "Surprise me"),
            FIND => {
                let i = NSSearchToolbarItem::initWithItemIdentifier(NSSearchToolbarItem::alloc(mtm), id);
                i.setPreferredWidthForSearchField(170.0);
                let f = i.searchField();
                unsafe {
                    f.setDelegate(Some(ProtocolObject::from_ref(self)));
                    f.setTarget(Some(self));
                    f.setAction(Some(sel!(typed:)));
                }
                with(|o| o.search = Some(f));
                return Some(i.into_super());
            }
            _ => return None,
        };
        let i = NSToolbarItem::initWithItemIdentifier(NSToolbarItem::alloc(mtm), id);
        let label = NSString::from_str(name);
        i.setLabel(&label);
        i.setBordered(true);
        i.setTag(tag(spot));
        unsafe {
            i.setTarget(Some(self));
            i.setAction(Some(sel!(press:)));
        }
        if spot == Spot::Back {
            i.setNavigational(true);
            i.setToolTip(Some(&label));
            i.setImage(symbol("chevron.left", name).as_deref());
        } else {
            i.setTitle(&label);
        }
        Some(i)
    }
}

/// Opens it close to him, or brings the one that is open to the front. Everything
/// here counts down from the top of the first screen, which is `tall` points high.
pub fn open(mtm: MainThreadMarker, worn: &'static Shape, near: V2, work: Rect, tall: f64) {
    if let Some(p) = with(|o| o.parts.clone()) {
        return come_forward(&p);
    }
    let size = sheet::size(work);
    let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Resizable;
    let win: Retained<Stage> = unsafe {
        msg_send![
            Stage::alloc(mtm),
            initWithContentRect: ns(Rect::new(0.0, 0.0, size.x, size.y)),
            styleMask: style,
            backing: NSBackingStoreType::Buffered,
            defer: false,
        ]
    };
    let host: Retained<Host> = unsafe { msg_send![Host::alloc(mtm), init] };
    unsafe { win.setReleasedWhenClosed(false) };
    win.setRestorable(false);
    win.setTabbingMode(NSWindowTabbingMode::Disallowed);
    win.setCollectionBehavior(NSWindowCollectionBehavior::MoveToActiveSpace | NSWindowCollectionBehavior::FullScreenAuxiliary);
    win.setDelegate(Some(ProtocolObject::from_ref(&*host)));

    let bar = NSToolbar::initWithIdentifier(NSToolbar::alloc(mtm), ns_string!("chooser"));
    bar.setDelegate(Some(ProtocolObject::from_ref(&*host)));
    bar.setDisplayMode(NSToolbarDisplayMode::IconOnly);
    bar.setAllowsUserCustomization(false);
    win.setToolbarStyle(NSWindowToolbarStyle::Unified);
    win.setToolbar(Some(&bar));

    let (grid, bench) = (Board::new(mtm, Page::All), Board::new(mtm, Page::Mix));
    let scroll = NSScrollView::new(mtm);
    scroll.setHasVerticalScroller(true);
    scroll.setDrawsBackground(false);
    scroll.setDocumentView(Some(&grid));
    let clip = scroll.contentView();
    clip.setPostsBoundsChangedNotifications(true);
    unsafe {
        let name = NSViewBoundsDidChangeNotification;
        NSNotificationCenter::defaultCenter().addObserver_selector_name_object(&host, sel!(scrolled:), Some(name), Some(&clip));
    }
    let words = NSTextField::wrappingLabelWithString(ns_string!(""), mtm);
    words.setFont(Some(&NSFont::systemFontOfSize(14.0)));
    words.setAlignment(NSTextAlignment::Center);
    words.setSelectable(false);
    let button = |name: &str, picture: &str, spot: Spot| {
        let i = symbol(picture, name).unwrap_or_default();
        let b = unsafe { NSButton::buttonWithTitle_image_target_action(&NSString::from_str(name), &i, Some(&host), Some(sel!(press:)), mtm) };
        b.setControlSize(NSControlSize::Large);
        b.setTag(tag(spot));
        bench.addSubview(&b);
        b
    };
    let buttons = [
        button("Roll the dice", "dice", Spot::Dice),
        button("Copy recipe", "doc.on.doc", Spot::Copy),
        button("Paste recipe", "doc.on.clipboard", Spot::Paste),
    ];
    bench.addSubview(&words);
    if let Some(all) = win.contentView() {
        let fill = NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable;
        for page in [&**scroll, &**bench] {
            page.setFrame(all.bounds());
            page.setAutoresizingMask(fill);
            all.addSubview(page);
        }
    }

    let link = unsafe { win.displayLinkWithTarget_selector(&host, sel!(frame:)) };
    link.setPaused(true);
    unsafe { link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes) };
    let me = NSRunningApplication::currentApplication();
    let before = NSWorkspace::sharedWorkspace().frontmostApplication().filter(|b| *b != me);
    let parts = Rc::new(Parts { win, host, bar, scroll, grid, bench, words, buttons, link, before });
    let sheet = Sheet::new(worn);
    let open = Open {
        parts: parts.clone(),
        sheet,
        desk: Desk::default(),
        pics: Vec::new(),
        k: 1.0,
        dark: false,
        last: Instant::now(),
        pace: Pace::Still,
        search: None,
        knobs: None,
        hand: NSEvent::mouseLocation(),
        #[cfg(feature = "puppet")]
        cost: strings::Cost::default(),
    };
    OPEN.with(|o| *o.borrow_mut() = Some(open));
    restyle();
    finish();
    parts.win.setContentMinSize(NSSize::new(sheet::LEAST.x as f64, sheet::LEAST.y as f64));
    parts.win.setContentSize(NSSize::new(size.x as f64, size.y as f64));
    measure();
    change(Sheet::arrive);
    let whole = parts.win.frame().size;
    let at = sheet::beside(near, whole.width as f32, whole.height as f32, work);
    let (x, y, ..) = place::unflip(Rect::new(at.x, at.y, at.x + whole.width as f32, at.y + whole.height as f32), tall);
    parts.win.setFrameOrigin(NSPoint::new(x, y));
    come_forward(&parts);
    wake();
}

/// macOS may leave the keyboard where it was, but nobody should have to look for the window.
fn come_forward(p: &Parts) {
    CALLED.set(Some((Instant::now(), 0)));
    NSApplication::sharedApplication(p.win.mtm()).activate();
    p.win.makeKeyAndOrderFront(None);
    p.win.orderFrontRegardless();
}

/// Right after a menu macOS sometimes forgets who was meant to have the keyboard,
/// so it is asked again, but not for long.
pub fn insist() {
    let Some((since, asked)) = CALLED.get() else { return };
    let Some(p) = with(|o| o.parts.clone()) else { return CALLED.set(None) };
    let app = NSApplication::sharedApplication(p.win.mtm());
    if app.isActive() && p.win.isKeyWindow() || asked == 4 {
        CALLED.set(None);
    } else if since.elapsed() > Duration::from_millis(200 + 250 * asked) {
        CALLED.set(Some((since, asked + 1)));
        #[allow(deprecated)]
        app.activateIgnoringOtherApps(true);
        p.win.makeKeyAndOrderFront(None);
    }
}

/// Somebody else has decided what he is.
pub fn worn(s: &'static Shape) {
    if with(|o| o.sheet.wears(s)).is_some() {
        later(|| change(|_| {}));
    }
}

/// Wears what was mixed a moment ago. For when there will be no other moment.
pub fn hurry() {
    change(Sheet::wear_now);
}

fn closing() {
    hurry();
    let Some(open) = OPEN.with(|o| o.borrow_mut().take()) else { return };
    let p = open.parts.clone();
    p.link.invalidate();
    unsafe { NSNotificationCenter::defaultCenter().removeObserver(&p.host) };
    let app = NSApplication::sharedApplication(p.win.mtm());
    let mine = app.isActive() && app.windows().iter().all(|w| *w == **p.win || !w.isVisible() || !w.canBecomeKeyWindow());
    if let Some(b) = p.before.as_ref().filter(|b| mine && !b.isTerminated()) {
        // The keyboard goes back to whoever had it.
        app.yieldActivationToApplication(b);
        b.activateFromApplication_options(&NSRunningApplication::currentApplication(), NSApplicationActivationOptions::empty());
    }
    // The window is still busy closing, so it is let go a moment later.
    later(move || drop((open, p)));
}

/// Takes in the size the window has now.
fn measure() {
    let Some(p) = with(|o| o.parts.clone()) else { return };
    let (wide, all) = (p.scroll.contentSize().width, p.bench.frame().size);
    change(|s| s.resize(wide as f32, v(all.width as f32, all.height as f32)));
}

/// Pictures depend on how sharp the screen is and a little on the background.
fn restyle() {
    let Some(p) = with(|o| o.parts.clone()) else { return };
    let names = unsafe { [NSAppearanceNameAqua, NSAppearanceNameDarkAqua] };
    let best = p.bench.effectiveAppearance().bestMatchFromAppearancesWithNames(&NSArray::from_slice(&names));
    let dark = best.is_some_and(|b| &*b == names[1]);
    let k = p.win.backingScaleFactor() as f32;
    with(|o| {
        if (o.k, o.dark) != (k, dark) {
            (o.k, o.dark) = (k, dark);
            o.sheet.forget();
        }
    });
    p.grid.setNeedsDisplay(true);
    p.bench.setNeedsDisplay(true);
    wake();
}

/// macOS also says the pointer came by when only the page moved below it. That
/// must not take away what somebody just picked with the keys.
fn hand_moved() -> bool {
    let p = NSEvent::mouseLocation();
    with(|o| std::mem::replace(&mut o.hand, p) != p || !o.sheet.keys).unwrap_or(false)
}

fn typed() {
    if let Some(text) = field().map(|f| f.stringValue().to_string()) {
        hand_moved();
        change(|s| s.find(&text));
    }
}

/// The pointer is over someone else after the page has moved below it.
fn scrolled() {
    let Some(p) = with(|o| o.parts.clone()) else { return };
    let seen = p.scroll.contentView().bounds();
    let at = point(p.grid.convertPoint_fromView(p.win.mouseLocationOutsideOfEventStream(), None));
    let over = p.win.isKeyWindow() && Rect::new(seen.min().x as f32, seen.min().y as f32, seen.max().x as f32, seen.max().y as f32).contains(at);
    change(|s| {
        s.scroll = seen.origin.y as f32;
        if s.page != Page::Mix && !s.keys {
            s.point(over.then_some(at));
        }
    });
}

/// Does what the last change left to be done.
fn finish() {
    let Some((p, todo)) = with(|o| (o.parts.clone(), std::mem::take(&mut o.sheet.todo))) else { return };
    let Todo { wear, copy, paste, page, layout, clear, scroll, words, touched, close } = todo;
    if let Some(s) = wear {
        app::tell(Msg::Wear(s));
    }
    if let Some(text) = copy {
        let board = NSPasteboard::generalPasteboard();
        board.clearContents();
        let done = board.setString_forType(&NSString::from_str(&text), unsafe { NSPasteboardTypeString });
        change(|s| s.copied(done));
    }
    if paste {
        let text = NSPasteboard::generalPasteboard().stringForType(unsafe { NSPasteboardTypeString }).map(|t| t.to_string());
        change(|s| s.pasted(text.as_deref()));
    }
    if page {
        turn_page(&p);
    }
    if clear {
        if let Some(f) = field().filter(|f| f.stringValue().length() > 0) {
            f.setStringValue(ns_string!(""));
        }
    }
    if layout || page {
        lay_down(&p);
    }
    if let Some(y) = scroll {
        let clip = p.scroll.contentView();
        clip.scrollToPoint(NSPoint::new(0.0, y as f64));
        p.scroll.reflectScrolledClipView(&clip);
    }
    if words || page {
        if let Some(text) = with(|o| o.sheet.words()) {
            p.words.setStringValue(&NSString::from_str(&text));
        }
    }
    for (board, r) in with(|o| touched.iter().filter_map(|s| o.around(*s)).collect::<Vec<_>>()).unwrap_or_default() {
        (if board == Page::Mix { &p.bench } else { &p.grid }).setNeedsDisplayInRect(r);
    }
    if close {
        p.win.close();
    }
}

fn turn_page(p: &Parts) {
    let Some((page, title)) = with(|o| (o.sheet.page, o.sheet.title())) else { return };
    p.win.setTitle(&NSString::from_str(title));
    p.scroll.setHidden(page == Page::Mix);
    p.bench.setHidden(page != Page::Mix);
    let space = unsafe { NSToolbarFlexibleSpaceItemIdentifier }.to_string();
    let want: &[&str] = match page {
        Page::All => &[&space, MIX, SURPRISE, FIND],
        Page::Mix => &[BACK, &space],
        Page::Pick(_) => &[BACK, &space, FIND],
    };
    let ids = || p.bar.items().iter().map(|i| i.itemIdentifier().to_string()).collect::<Vec<_>>();
    for (n, _) in ids().iter().enumerate().rev().filter(|(_, id)| !want.contains(&id.as_str())) {
        p.bar.removeItemAtIndex(n as NSInteger);
    }
    for (n, id) in want.iter().enumerate() {
        if ids().get(n).map(String::as_str) != Some(id) {
            p.bar.insertItemWithItemIdentifier_atIndex(&NSString::from_str(id), n as NSInteger);
        }
    }
    let first = field().filter(|_| page != Page::Mix);
    p.win.makeFirstResponder(first.as_deref().map(|f| f.as_ref()));
}

/// Gives everything the place it should have.
fn lay_down(p: &Parts) {
    let Some((tall, at)) = with(|o| {
        o.knobs = None;
        (o.sheet.grid.tall, o.sheet.places())
    }) else {
        return;
    };
    let seen = p.scroll.contentSize();
    p.grid.setFrameSize(NSSize::new(seen.width, (tall as f64).max(seen.height)));
    for (b, r) in p.buttons.iter().zip(at.buttons) {
        b.setFrame(ns(r));
    }
    p.words.setFrame(ns(at.words));
    p.grid.setNeedsDisplay(true);
    p.bench.setNeedsDisplay(true);
}

fn frame() {
    let Some(p) = with(|o| o.parts.clone()) else { return };
    let seen = p.win.occlusionState().contains(NSWindowOcclusionState::Visible);
    let active = NSApplication::sharedApplication(p.win.mtm()).isActive();
    let Some((changed, pace, first)) = with(|o| o.frame(seen, active)) else { return };
    for (board, r) in changed {
        (if board == Page::Mix { &p.bench } else { &p.grid }).setNeedsDisplayInRect(r);
    }
    if first {
        let (minimum, maximum, preferred) = if pace == Pace::Full { (30.0, 60.0, 60.0) } else { (8.0, 15.0, 12.0) };
        p.link.setPreferredFrameRateRange(CAFrameRateRange { minimum, maximum, preferred });
    }
    p.link.setPaused(pace == Pace::Still);
    finish();
}

impl Open {
    /// Lives one moment. Gives back what has to be drawn, how soon the next moment
    /// should come and whether that is a change.
    fn frame(&mut self, seen: bool, active: bool) -> (Vec<(Page, NSRect)>, Pace, bool) {
        let since = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        let mut changed = self.sheet.tick(if since > 0.25 { 0.016 } else { since });
        if seen {
            changed.iter().for_each(|i| self.paint(*i));
            while let Some(i) = self.sheet.unmade().filter(|_| self.last.elapsed() < HURRY) {
                self.paint(i);
                changed.push(i);
            }
        }
        let pace = match self.sheet.pace() {
            _ if seen && self.sheet.unmade().is_some() => Pace::Full,
            _ if !seen && !self.sheet.waiting() => Pace::Still,
            // Nobody needs the mixer to breathe while they work in another app.
            Pace::Slow if !active && !self.sheet.waiting() => Pace::Still,
            pace => pace,
        };
        let page = if self.sheet.page == Page::Mix { Page::Mix } else { Page::All };
        let rects = changed.iter().filter_map(|i| Some((page, ns(self.sheet.room(*i)?.grow(3.0))))).collect();
        (rects, pace, std::mem::replace(&mut self.pace, pace) != pace && pace != Pace::Still)
    }

    fn paint(&mut self, i: usize) {
        let start = Instant::now();
        let k = self.sheet.paint(i, self.k, self.dark, &mut self.desk);
        let c = &self.desk.out;
        if self.pics.len() <= i {
            self.pics.resize_with(i + 1, || None);
        }
        self.pics[i] = panel::image(c).map(|image| Picture { image, at: (c.x, c.y), k });
        let _spent = start.elapsed();
        #[cfg(feature = "puppet")]
        self.cost.add(i >= sheet::reel(4), _spent);
    }

    /// The part of a page that shows something that can be pressed.
    fn around(&self, spot: Spot) -> Option<(Page, NSRect)> {
        let at = self.sheet.places();
        Some(match spot {
            Spot::Tile(who) => (Page::All, ns(self.sheet.rect(who)?)),
            Spot::Reel(n) | Spot::Step(n, _) => (Page::Mix, ns(at.reels[n].grow(5.0))),
            Spot::Dice => (Page::Mix, ns(at.buttons[0].grow(6.0))),
            Spot::Copy => (Page::Mix, ns(at.buttons[1].grow(6.0))),
            Spot::Paste => (Page::Mix, ns(at.buttons[2].grow(6.0))),
            _ => return None,
        })
    }
}
