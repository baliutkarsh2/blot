//! The diary as a small notebook, a page a day, and the small window that asks for
//! a name. The buttons are real ones, so the keyboard and VoiceOver work the way
//! they do elsewhere.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::time::Instant;

use block2::RcBlock;
use blot_core::diary::date_words;
use blot_core::paint::{Canvas, Painter};
use blot_core::{v, Act, Blot, Diary, Page, Rect, Trick, V2};
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{define_class, msg_send, sel, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::*;
use objc2_core_graphics::*;
use objc2_core_text::{kCTForegroundColorFromContextAttributeName, CTLine};
use objc2_foundation::*;
use objc2_quartz_core::*;

use crate::app::{post, Msg};
use crate::leaf::{self, Hand, Key, Look, Paper, Pen, Sheet, Swipe, DARK, LIGHT};
use crate::leaf::{EDGE, FEET, HIGH, KNOBS, PAGE_H, PAGE_W, STILL, WIDE, ZOOM};
use crate::{panel, place};

thread_local!(static BOOK: RefCell<Option<Book>> = const { RefCell::new(None) });

/// Does nothing while the book is already in use, which is also how it stays out
/// of the way when macOS calls back in the middle of something.
fn with<T>(f: impl FnOnce(&mut Book) -> T) -> Option<T> {
    BOOK.with(|b| b.try_borrow_mut().ok()?.as_mut().map(f))
}

fn colour(c: u32, alpha: f64) -> Retained<NSColor> {
    let ch = |n: u32| (c >> n & 255) as f64 / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(ch(16), ch(8), ch(0), alpha)
}

fn text(s: &str, font: &NSFont, ink: &NSColor) -> Retained<NSAttributedString> {
    let (font, ink): (&AnyObject, &AnyObject) = (font, ink);
    let how = NSDictionary::from_slices(&[unsafe { NSFontAttributeName }, unsafe { NSForegroundColorAttributeName }], &[font, ink]);
    unsafe { NSAttributedString::initWithString_attributes(NSAttributedString::alloc(), &NSString::from_str(s), Some(&how)) }
}

// The handwriting.

const BOLD: &str = "Noteworthy-Bold";
const LIGHTER: &str = "Noteworthy-Light";

fn font(name: &str, size: f64) -> Retained<NSFont> {
    NSFont::fontWithName_size(&NSString::from_str(name), size).unwrap_or_else(|| NSFont::systemFontOfSize(size))
}

struct Quill {
    fonts: [Retained<NSFont>; 4],
    k: f64,
}

impl Quill {
    fn new(k: f32) -> Quill {
        let k = k as f64;
        Quill { fonts: [font(BOLD, 27.0 * k), font(LIGHTER, 20.0 * k), font(LIGHTER, 16.0 * k), font(LIGHTER, 14.0 * k)], k }
    }

    fn line(&self, s: &str, hand: Hand) -> CFRetained<CTLine> {
        let font: &AnyObject = &self.fonts[hand as usize];
        let yes = NSNumber::new_bool(true);
        // The colour is the one the page is being written with.
        let own: &NSString = unsafe { &*(kCTForegroundColorFromContextAttributeName as *const CFString).cast() };
        let how = NSDictionary::from_slices(&[unsafe { NSFontAttributeName }, own], &[font, &yes]);
        unsafe {
            let s = NSAttributedString::initWithString_attributes(NSAttributedString::alloc(), &NSString::from_str(s), Some(&how));
            // These two are the same thing under different names.
            CTLine::with_attributed_string(&*Retained::as_ptr(&s).cast::<CFAttributedString>())
        }
    }
}

impl Pen for Quill {
    fn wide(&self, s: &str, hand: Hand) -> f32 {
        let none = std::ptr::null_mut();
        (unsafe { self.line(s, hand).typographic_bounds(none, none, none) } / self.k) as f32
    }

    fn write(&self, on: &mut Sheet, s: &str, x: f32, y: f32, hand: Hand, ink: u32) {
        let (w, h) = (on.c.w, on.c.h);
        let Some(space) = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })) else { return };
        let layout = CGImageAlphaInfo::NoneSkipFirst.0 | CGImageByteOrderInfo::Order32Little.0;
        let page = unsafe { CGBitmapContextCreate(on.c.px.as_mut_ptr().cast(), w, h, 8, w * 4, Some(&space), layout) };
        let page = page.as_deref();
        let ch = |n: u32| (ink >> n & 255) as f64 / 255.0;
        CGContext::set_should_smooth_fonts(page, false);
        CGContext::set_rgb_fill_color(page, ch(16), ch(8), ch(0), 1.0);
        // Counted up from the bottom.
        CGContext::set_text_position(page, x as f64 * self.k, h as f64 - (y as f64 * self.k).round());
        if let Some(p) = page {
            unsafe { self.line(s, hand).draw(p) };
        }
    }
}

// The window.

struct Face {
    look: Cell<Look>,
    hot: Cell<bool>,
    zoom: f32,
}

fn label(zoom: f32) -> Retained<NSFont> {
    NSFont::systemFontOfSize_weight(13.0 * zoom as f64, unsafe { NSFontWeightSemibold })
}

define_class!(
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "BlotKnob"]
    #[ivars = Face]
    struct Knob;

    impl Knob {
        #[unsafe(method(wantsUpdateLayer))]
        fn wants_update_layer(&self) -> bool {
            false
        }
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _: NSRect) {
            let (l, hot) = (self.ivars().look.get(), self.ivars().hot.get());
            let (on, down) = (self.isEnabled(), self.isHighlighted());
            if on {
                let face = if down { l.margin } else if hot { l.hover } else { l.button };
                colour(face, if hot || down || l.dark { 1.0 } else { 0.82 }).setFill();
                self.outline().fill();
            }
            let ink = colour(if on { l.on_cover } else { l.faint }, 1.0);
            let s = text(&self.title().to_string(), &label(self.ivars().zoom), &ink);
            let (all, size) = (self.bounds().size, s.size());
            s.drawAtPoint(NSPoint::new((all.width - size.width) / 2.0, (all.height - size.height) / 2.0));
        }
        #[unsafe(method(drawFocusRingMask))]
        fn draw_focus_ring_mask(&self) {
            self.outline().fill();
        }
        #[unsafe(method(focusRingMaskBounds))]
        fn focus_ring_mask_bounds(&self) -> NSRect {
            self.bounds()
        }
        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _: &NSEvent) {
            self.warm(true);
        }
        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _: &NSEvent) {
            self.warm(false);
        }
    }
);

impl Knob {
    fn new(mtm: MainThreadMarker, tag: isize, look: Look, zoom: f32, frame: NSRect, target: &AnyObject) -> Retained<Knob> {
        let face = Face { look: Cell::new(look), hot: Cell::new(false), zoom };
        let k: Retained<Knob> = unsafe { msg_send![super(Knob::alloc(mtm).set_ivars(face)), initWithFrame: frame] };
        k.setButtonType(NSButtonType::MomentaryChange);
        k.setBordered(false);
        k.setTag(tag);
        unsafe {
            k.setTarget(Some(target));
            k.setAction(Some(sel!(press:)));
            let when = NSTrackingAreaOptions::MouseEnteredAndExited
                | NSTrackingAreaOptions::ActiveAlways
                | NSTrackingAreaOptions::InVisibleRect;
            let me: &AnyObject = &k;
            let area = NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), NSRect::ZERO, when, Some(me), None);
            k.addTrackingArea(&area);
        }
        k
    }

    fn outline(&self) -> Retained<NSBezierPath> {
        let (r, round) = (self.bounds(), 10.0 * self.ivars().zoom as f64);
        let r = NSRect::new(NSPoint::new(2.0, 2.0), NSSize::new(r.size.width - 4.0, r.size.height - 4.0));
        NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(r, round, round)
    }

    fn warm(&self, hot: bool) {
        self.ivars().hot.set(hot);
        self.redraw();
    }

    fn say(&self, s: &str) {
        self.setTitle(&NSString::from_str(s));
        self.redraw();
    }

    fn redraw(&self) {
        NSView::setNeedsDisplay(self, true);
    }
}

define_class!(
    /// The page is a view of its own, so that VoiceOver can go to it.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "BlotLeaf"]
    struct Leaf;

    impl Leaf {
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, e: &NSEvent) {
            let p = self.convertPoint_fromView(e.locationInWindow(), None);
            with(|b| {
                b.focus_page();
                b.poke(b.under(p));
            });
        }
        #[unsafe(method(viewDidChangeBackingProperties))]
        fn sharpness_changed(&self) {
            with(|b| b.refit());
        }
        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn light_changed(&self) {
            with(|b| b.refit());
        }
    }
);

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "BlotBook"]
    struct Cover;

    unsafe impl NSObjectProtocol for Cover {}

    impl Cover {
        #[unsafe(method(frame:))]
        fn frame_due(&self, _: &CADisplayLink) {
            with(|b| b.step());
        }
        #[unsafe(method(press:))]
        fn press(&self, from: &NSControl) {
            press(from.tag());
        }
        #[unsafe(method(keyDown:))]
        fn key_down(&self, e: &NSEvent) {
            let c = e.charactersIgnoringModifiers().and_then(|s| s.to_string().chars().next());
            let plain = !e.modifierFlags().intersects(NSEventModifierFlags::Command | NSEventModifierFlags::Control);
            match c.filter(|_| plain).and_then(leaf::key) {
                Some(k) => on_key(k),
                None => unsafe { msg_send![super(self), keyDown: e] },
            }
        }
        #[unsafe(method(performKeyEquivalent:))]
        fn perform_key_equivalent(&self, e: &NSEvent) -> bool {
            let others = NSEventModifierFlags::Shift | NSEventModifierFlags::Option | NSEventModifierFlags::Control;
            let save = e.modifierFlags() & (others | NSEventModifierFlags::Command) == NSEventModifierFlags::Command
                && e.charactersIgnoringModifiers().is_some_and(|s| s.to_string() == "s");
            let save = save && with(|b| !b.asking) == Some(true);
            if save {
                press(leaf::SAVE);
            }
            save || unsafe { msg_send![super(self), performKeyEquivalent: e] }
        }
        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, e: &NSEvent) {
            let (dx, dy) = (e.scrollingDeltaX() as f32, e.scrollingDeltaY() as f32);
            // The page goes on gliding after the fingers are gone. That is not another swipe.
            if e.momentumPhase().is_empty() {
                let phase = e.phase();
                with(|b| b.scroll(phase.contains(NSEventPhase::Began), phase.is_empty(), dx, dy));
            }
        }
        #[unsafe(method(swipeWithEvent:))]
        fn swipe(&self, e: &NSEvent) {
            let dx = e.deltaX();
            if dx != 0.0 {
                with(|b| b.turn(if dx > 0.0 { -1 } else { 1 }));
            }
        }
    }

    unsafe impl NSWindowDelegate for Cover {
        #[unsafe(method(windowWillClose:))]
        fn will_close(&self, _: &NSNotification) {
            shut();
        }
        #[unsafe(method(windowDidChangeOcclusionState:))]
        fn covered(&self, _: &NSNotification) {
            with(|b| b.pace());
        }
        #[unsafe(method(windowDidBecomeKey:))]
        fn in_front(&self, _: &NSNotification) {
            with(|b| b.pace());
        }
        #[unsafe(method(windowDidResignKey:))]
        fn behind(&self, _: &NSNotification) {
            with(|b| b.pace());
        }
    }

    unsafe impl NSControlTextEditingDelegate for Cover {
        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn typing(&self, _: &NSControl, _: &NSTextView, what: Sel) -> bool {
            let stop = what == sel!(cancelOperation:);
            if stop {
                with(|b| b.ask_now(false));
            }
            stop
        }
    }

    unsafe impl NSTextFieldDelegate for Cover {}
);

fn on_key(k: Key) {
    match k {
        Key::Close => close(),
        Key::Rename => press(leaf::NAME),
        // macOS leaves pressing a button to the space bar. This one does both.
        Key::Press => {
            let on = with(|b| b.win.firstResponder()).flatten().and_then(|r| r.downcast::<Knob>().ok());
            if let Some(k) = on {
                unsafe { k.performClick(None) };
            }
        }
        Key::Turn(n) => drop(with(|b| b.turn(n))),
        Key::First => drop(with(|b| b.go(0))),
        Key::Last => drop(with(|b| b.go(b.pages.len() - 1))),
    }
}

fn press(tag: isize) {
    match tag {
        leaf::EARLIER => drop(with(|b| b.turn(-1))),
        leaf::LATER => drop(with(|b| b.turn(1))),
        leaf::NAME => drop(with(|b| b.ask_now(true))),
        leaf::KEEP => {
            let name = with(|b| {
                let name = b.typed.stringValue().to_string();
                b.ask_now(false);
                name
            });
            if let Some(name) = name {
                post(Msg::Named(name));
            }
        }
        leaf::SAVE => match with(|b| b.saved.clone()).flatten() {
            Some(path) => {
                if let Some(u) = NSURL::from_file_path(&path) {
                    NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[u]));
                }
            }
            None => drop(with(|b| b.save())),
        },
        _ => {}
    }
}

struct Book {
    win: Retained<NSWindow>,
    leaf: Retained<Leaf>,
    knobs: Vec<Retained<Knob>>,
    ask: Retained<NSTextField>,
    typed: Retained<NSTextField>,
    link: Retained<CADisplayLink>,
    /// The page without Blot on it.
    still: Retained<CALayer>,
    /// The lower half of the page, and him in it.
    stage: Retained<CALayer>,
    him: Retained<CALayer>,
    look: Look,
    /// Points for every point, less than one on a small screen.
    zoom: f32,
    /// Pixels in a point.
    sharp: f32,
    pages: Vec<Page>,
    at: usize,
    name: String,
    asking: bool,
    saved: Option<PathBuf>,
    failed: bool,
    blot: Blot,
    turn: usize,
    since: Instant,
    last: Instant,
    frames: u64,
    swipe: Swipe,
    notched: Option<Instant>,
    painter: Painter,
    canvas: Canvas,
    folder: PathBuf,
    /// Who had the keyboard before.
    before: Option<Retained<NSRunningApplication>>,
}

/// Opens at today, next to `near`, which is counted down from the top of a screen
/// this `tall`. Nothing may be borrowed here.
pub fn open(mtm: MainThreadMarker, near: V2, tall: f64, diary: &Diary, folder: PathBuf) {
    keys(mtm);
    if BOOK.with(|b| b.borrow().is_none()) {
        let b = Book::new(mtm, near, tall, diary, folder);
        BOOK.with(|c| *c.borrow_mut() = Some(b));
    }
    let Some(win) = with(|b| b.win.clone()) else { return };
    with(|b| b.read(diary));
    come_forward(mtm);
    win.makeKeyAndOrderFront(None);
    with(|b| {
        b.focus_page();
        b.pace();
    });
}

pub fn close() {
    if let Some(win) = with(|b| b.win.clone()) {
        win.close();
    }
}

/// The window is on its way out, so everything that belongs to it stops.
fn shut() {
    let Some(b) = BOOK.with(|b| b.try_borrow_mut().ok().and_then(|mut b| b.take())) else { return };
    b.link.invalidate();
    let app = NSApplication::sharedApplication(b.win.mtm());
    let other = app.windows().iter().any(|w| *w != *b.win && w.isVisible() && w.styleMask().contains(NSWindowStyleMask::Titled));
    if app.isActive() && !other {
        if let Some(a) = &b.before {
            a.activateWithOptions(NSApplicationActivationOptions::empty());
        }
    }
    // The window is still busy closing and should not lose its last owner here.
    let rest = Cell::new(Some(b));
    let block = RcBlock::new(move || drop(rest.take()));
    unsafe { NSRunLoop::mainRunLoop().performBlock(&block) };
}

/// The name changed, so today's page may say something about it.
pub fn renamed(diary: &Diary) {
    with(|b| b.read(diary));
}

/// Copying, pasting and closing with the keyboard come from the menu bar, also in
/// an app that never shows one.
fn keys(mtm: MainThreadMarker) {
    let app = NSApplication::sharedApplication(mtm);
    if app.mainMenu().is_some() {
        return;
    }
    let (bar, edit, top) = (NSMenu::new(mtm), NSMenu::new(mtm), NSMenuItem::new(mtm));
    let all = [
        ("Undo", sel!(undo:), "z"),
        ("Redo", sel!(redo:), "Z"),
        ("Cut", sel!(cut:), "x"),
        ("Copy", sel!(copy:), "c"),
        ("Paste", sel!(paste:), "v"),
        ("Select All", sel!(selectAll:), "a"),
        ("Close", sel!(performClose:), "w"),
    ];
    for (name, what, key) in all {
        let (name, key) = (NSString::from_str(name), NSString::from_str(key));
        unsafe { edit.addItemWithTitle_action_keyEquivalent(&name, Some(what), &key) };
    }
    top.setSubmenu(Some(&edit));
    bar.addItem(&top);
    app.setMainMenu(Some(&bar));
}

/// The newer way only asks, and macOS says no unless the last click was on Blot.
#[allow(deprecated)]
fn come_forward(mtm: MainThreadMarker) {
    NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
}

fn look(view: &NSView) -> Look {
    let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
    let best = view.effectiveAppearance().bestMatchFromAppearancesWithNames(&NSArray::from_slice(&[light, dark]));
    if best.is_some_and(|b| *b == *dark) { DARK } else { LIGHT }
}

fn quietly(f: impl FnOnce()) {
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    f();
    CATransaction::commit();
}

impl Book {
    fn new(mtm: MainThreadMarker, near: V2, tall: f64, diary: &Diary, folder: PathBuf) -> Book {
        let before = NSWorkspace::sharedWorkspace().frontmostApplication();
        let before = before.filter(|a| a.processIdentifier() != std::process::id() as i32);
        let down = |r: NSRect| place::flip(r.origin.x, r.origin.y, r.size.width, r.size.height, tall);
        let far = |r: Rect| v(near.x.clamp(r.x0, r.x1), near.y.clamp(r.y0, r.y1)).dist(near);
        let screens: Vec<Rect> = NSScreen::screens(mtm).iter().map(|s| down(s.visibleFrame())).collect();
        let work = screens.into_iter().min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or(Rect::new(0.0, 25.0, 1280.0, 720.0));

        let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable;
        let zero = NSRect::new(NSPoint::ZERO, NSSize::new(WIDE as f64, HIGH as f64));
        let bar = NSWindow::frameRectForContentRect_styleMask(zero, style, mtm).size.height as f32 - HIGH;
        let zoom = leaf::roomy(work.h() - bar);
        let (w, h) = (WIDE * zoom, HIGH * zoom);
        let size = NSRect::new(NSPoint::ZERO, NSSize::new(w as f64, h as f64));
        let win = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(mtm), size, style, NSBackingStoreType::Buffered, false)
        };
        unsafe { win.setReleasedWhenClosed(false) };
        win.setTitlebarAppearsTransparent(true);
        win.setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::None);
        win.setCollectionBehavior(NSWindowCollectionBehavior::MoveToActiveSpace);
        let at = leaf::beside(near, w, h + bar, work);
        win.setFrameTopLeftPoint(NSPoint::new(at.x as f64, tall - at.y as f64));

        let cover: Retained<Cover> = unsafe { msg_send![Cover::alloc(mtm), initWithFrame: size] };
        cover.setWantsLayer(true);
        let leaf: Retained<Leaf> = unsafe { msg_send![Leaf::alloc(mtm), initWithFrame: size] };
        leaf.setWantsLayer(true);
        leaf.setFocusRingType(NSFocusRingType::None);
        leaf.setAccessibilityElement(true);
        leaf.setAccessibilityRole(Some(unsafe { NSAccessibilityStaticTextRole }));
        let (still, stage, him) = (CALayer::new(), CALayer::new(), CALayer::new());
        stage.setMasksToBounds(true);
        stage.addSublayer(&him);
        if let Some(l) = leaf.layer() {
            l.addSublayer(&still);
            l.addSublayer(&stage);
        }
        cover.addSubview(&leaf);

        // Views count up from the bottom.
        let up = |r: Rect| {
            let at = NSPoint::new((r.x0 * zoom) as f64, ((HIGH - r.y1) * zoom) as f64);
            NSRect::new(at, NSSize::new((r.w() * zoom) as f64, (r.h() * zoom) as f64))
        };
        let look = look(&cover);
        let target: &AnyObject = &cover;
        let knobs: Vec<_> = KNOBS.iter().map(|(tag, r)| Knob::new(mtm, *tag, look, zoom, up(*r), target)).collect();
        let ask = NSTextField::labelWithString(ns_string!("My name is"), mtm);
        ask.setFont(Some(&label(zoom)));
        ask.setFrame(up(leaf::ASK));
        let typed = NSTextField::textFieldWithString(ns_string!(""), mtm);
        typed.setFont(Some(&font(LIGHTER, 17.0 * zoom as f64)));
        typed.setBordered(false);
        typed.setDrawsBackground(false);
        typed.setFocusRingType(NSFocusRingType::None);
        typed.setAccessibilityLabel(Some(ns_string!("My name is")));
        typed.setFrame(up(leaf::TYPED));
        typed.setTag(leaf::KEEP);
        unsafe {
            typed.setTarget(Some(target));
            typed.setAction(Some(sel!(press:)));
            typed.setDelegate(Some(ProtocolObject::from_ref(&*cover)));
        }
        if let Some(c) = typed.cell() {
            // Only Return keeps the name. Clicking elsewhere does not.
            c.setSendsActionOnEndEditing(false);
            c.setScrollable(true);
        }
        knobs.iter().for_each(|k| cover.addSubview(k));
        cover.addSubview(&ask);
        cover.addSubview(&typed);
        win.setContentView(Some(&cover));
        win.setDelegate(Some(ProtocolObject::from_ref(&*cover)));
        win.setInitialFirstResponder(Some(&leaf));

        let link = unsafe { leaf.displayLinkWithTarget_selector(&cover, sel!(frame:)) };
        link.setPaused(true);
        unsafe { link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes) };

        let (today, now) = (diary.today_page(), Instant::now());
        let b = Book {
            sharp: win.backingScaleFactor() as f32,
            win,
            leaf,
            knobs,
            ask,
            typed,
            link,
            still,
            stage,
            him,
            look,
            zoom,
            at: 0,
            blot: leaf::actor(&today),
            pages: vec![today],
            name: String::new(),
            asking: false,
            saved: None,
            failed: false,
            turn: 0,
            since: now,
            last: now,
            frames: 0,
            swipe: Swipe::default(),
            notched: None,
            painter: Painter::default(),
            canvas: Canvas::default(),
            folder,
            before,
        };
        b.dress();
        b
    }

    /// Takes in the whole diary and shows the page of today.
    fn read(&mut self, diary: &Diary) {
        self.name = diary.who().into();
        self.pages.clone_from(&diary.pages);
        self.pages.push(diary.today_page());
        self.at = self.pages.len() - 1;
        self.ask(false);
        self.show_page(false);
    }

    /// Colours everything that is not a picture.
    fn dress(&self) {
        let l = self.look;
        self.win.setBackgroundColor(Some(&colour(l.cover, 1.0)));
        self.ask.setTextColor(Some(&colour(l.on_cover, 1.0)));
        self.typed.setTextColor(Some(&colour(l.ink, 1.0)));
        for k in &self.knobs {
            k.ivars().look.set(l);
            k.redraw();
        }
    }

    /// The light, the screen or how sharp it is may have changed.
    fn refit(&mut self) {
        let (l, sharp) = (look(&self.leaf), self.win.backingScaleFactor() as f32);
        #[cfg(feature = "puppet")]
        let sharp = SHARP.get().unwrap_or(sharp);
        if (l, sharp) != (self.look, self.sharp) {
            (self.look, self.sharp) = (l, sharp);
            self.dress();
            self.draw();
        }
    }

    /// Nothing moves while nobody can see it, and behind other windows it takes
    /// things slowly.
    fn pace(&self) {
        let fps = if self.win.isKeyWindow() { 30.0 } else { 10.0 };
        self.link.setPreferredFrameRateRange(CAFrameRateRange { minimum: fps, maximum: fps, preferred: fps });
        self.link.setPaused(!self.win.occlusionState().contains(NSWindowOcclusionState::Visible));
    }

    fn k(&self) -> f32 {
        self.zoom * self.sharp
    }

    /// From a place in the window to one on the page.
    fn under(&self, p: NSPoint) -> V2 {
        v(p.x as f32 / self.zoom, HIGH - p.y as f32 / self.zoom) - v(EDGE, EDGE)
    }

    fn page(&self) -> &Page {
        &self.pages[self.at]
    }

    fn focus_page(&self) {
        self.win.makeFirstResponder(Some(&self.leaf));
    }

    fn turn(&mut self, by: i32) {
        self.go(self.at.saturating_add_signed(by as isize).min(self.pages.len() - 1));
    }

    fn go(&mut self, to: usize) {
        if to != self.at && !self.asking {
            self.at = to;
            self.show_page(true);
        }
    }

    /// Only fingers have a beginning and an end. A wheel does not.
    fn scroll(&mut self, began: bool, wheel: bool, dx: f32, dy: f32) {
        let by = if wheel {
            Swipe::notch(self.notched.map_or(9.0, |t| t.elapsed().as_secs_f32()), dx, dy)
        } else {
            self.swipe.moved(began, dx, dy)
        };
        if by != 0 {
            self.notched = Some(Instant::now());
            self.turn(by);
        }
    }

    fn show_page(&mut self, turned: bool) {
        (self.saved, self.failed) = (None, false);
        self.blot = leaf::actor(self.page());
        (self.turn, self.since) = (0, Instant::now());
        self.win.setTitle(&NSString::from_str(&leaf::owner(&self.name)));
        let words = NSString::from_str(&leaf::aloud(self.page()));
        unsafe { self.leaf.setAccessibilityValue(Some(&words)) };
        if turned {
            self.read_out(&words);
        }
        for (i, there) in [(0, self.at > 0), (1, self.at + 1 < self.pages.len())] {
            let k: &NSResponder = &self.knobs[i];
            // Whoever holds on to a button that goes away is put back on the page.
            if !there && self.win.firstResponder().is_some_and(|r| *r == *k) {
                self.focus_page();
            }
            self.knobs[i].setEnabled(there);
        }
        self.labels();
        if turned && !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion() {
            if let Some(l) = self.leaf.layer() {
                let fade = CATransition::new();
                fade.setType(unsafe { kCATransitionFade });
                fade.setDuration(0.16);
                l.addAnimation_forKey(&fade, Some(ns_string!("turn")));
            }
        }
        self.draw();
    }

    /// VoiceOver reads a new page by itself.
    fn read_out(&self, words: &NSString) {
        let words: &AnyObject = words;
        let info = NSDictionary::from_slices(&[unsafe { NSAccessibilityAnnouncementKey }], &[words]);
        let win: &AnyObject = &self.win;
        unsafe { NSAccessibilityPostNotificationWithUserInfo(win, NSAccessibilityAnnouncementRequestedNotification, Some(&info)) };
    }

    fn labels(&self) {
        let words = [
            "Earlier",
            "Later",
            if self.name == "Blot" { "Name me" } else { "Rename me" },
            match () {
                _ if self.saved.is_some() => "Saved, show me",
                _ if self.failed => "Couldn’t save it",
                _ => "Save as picture",
            },
            "That is me",
        ];
        self.knobs.iter().zip(words).for_each(|(k, s)| k.say(s));
    }

    fn ask_now(&mut self, asking: bool) {
        self.ask(asking);
        self.draw();
    }

    /// Swaps the buttons for a line to write a name on, or back.
    fn ask(&mut self, asking: bool) {
        self.asking = asking;
        if asking {
            self.typed.setStringValue(&NSString::from_str(if self.name == "Blot" { "" } else { &self.name }));
        } else {
            self.focus_page();
        }
        for (k, (tag, _)) in self.knobs.iter().zip(KNOBS) {
            k.warm(false);
            k.setHidden((tag == leaf::KEEP) != asking);
        }
        self.ask.setHidden(!asking);
        self.typed.setHidden(!asking);
        if asking {
            self.win.makeFirstResponder(Some(&self.typed));
        }
    }

    fn draw(&mut self) {
        let (k, sharp) = (self.k(), self.sharp as f64);
        let paper = Paper { page: self.page(), name: &self.name, so_far: self.at + 1 == self.pages.len(), look: self.look };
        let sheet = leaf::spread(&Quill::new(k), &paper, self.asking, k);
        let picture = panel::image(&sheet.c);
        let z = self.zoom as f64;
        let (w, h) = (sheet.c.w as f64 / sharp, sheet.c.h as f64 / sharp);
        quietly(|| {
            self.still.setFrame(CGRect::new(CGPoint::new(0.0, HIGH as f64 * z - h), CGSize::new(w, h)));
            self.still.setContentsScale(sharp);
            unsafe { self.still.setContents(picture.as_deref().map(|p| p.as_ref())) };
            let at = CGPoint::new(EDGE as f64 * z, (HIGH - EDGE - PAGE_H) as f64 * z);
            self.stage.setFrame(CGRect::new(at, CGSize::new(PAGE_W as f64 * z, (PAGE_H - STILL) as f64 * z)));
        });
        self.put_blot();
    }

    fn put_blot(&mut self) {
        let (k, sharp) = (self.k(), self.sharp as f64);
        self.painter.draw(&self.blot.shot(), k * ZOOM, &mut self.canvas);
        let picture = panel::image(&self.canvas);
        let c = &self.canvas;
        // Whole pixels from the top left of the window, so that he never blurs.
        let feet = (v(EDGE, EDGE) + FEET) * k;
        let (x, y) = ((feet.x.round() + c.x as f32) as f64 / sharp, (feet.y.round() + c.y as f32) as f64 / sharp);
        let (w, h) = (c.w as f64 / sharp, c.h as f64 / sharp);
        let z = self.zoom as f64;
        let at = CGPoint::new(x - EDGE as f64 * z, (EDGE + PAGE_H) as f64 * z - y - h);
        quietly(|| {
            self.him.setFrame(CGRect::new(at, CGSize::new(w, h)));
            self.him.setContentsScale(sharp);
            unsafe { self.him.setContents(picture.as_deref().map(|p| p.as_ref())) };
        });
    }

    fn step(&mut self) {
        self.frames += 1;
        let dt = self.last.elapsed().as_secs_f32().min(0.1);
        self.last = Instant::now();
        let mut senses = leaf::stage();
        senses.unix += self.since.elapsed().as_secs_f64();
        senses.cursor = (self.under(self.win.mouseLocationOutsideOfEventStream()) - FEET) * (1.0 / ZOOM);
        let acts = leaf::part(self.page().scene);
        let (_, secs) = acts[self.turn % acts.len()];
        if self.since.elapsed().as_secs_f32() > secs {
            self.turn += 1;
            self.since = Instant::now();
            self.blot.strike(acts[self.turn % acts.len()].0);
        }
        for part in [dt.min(0.034), (dt - 0.034).min(0.034), dt - 0.068] {
            if part > 0.0 {
                self.blot.tick(part, &senses);
                self.blot.events();
            }
            // It stays where it was drawn.
            if self.blot.act.is_idle() {
                self.blot.act = leaf::FOREVER;
            }
        }
        self.put_blot();
    }

    fn poke(&mut self, at: V2) {
        if at.dist(FEET - v(0.0, 32.0)) < 50.0 {
            self.blot.strike(Act::Do { trick: Trick::Hop, mini: false });
            self.turn = leaf::part(self.page().scene).len() - 1;
            self.since = Instant::now();
        }
    }

    /// Draws the page once more, larger and with nothing around it, on a thread of
    /// its own.
    fn save(&self) {
        let (page, name, look, folder) = (self.page().clone(), self.name.clone(), self.look, self.folder.clone());
        std::thread::spawn(move || {
            autoreleasepool(|_| {
                let (date, path) = (page.date, keep(&page, &name, look, &folder));
                let block = RcBlock::new(move || saved(date, path.clone()));
                unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&block) };
            });
        });
    }
}

fn saved(date: i32, path: Option<PathBuf>) {
    with(|b| {
        // Somebody may have turned the page in the meantime.
        if b.page().date == date {
            (b.failed, b.saved) = (path.is_none(), path);
            b.labels();
        }
    });
}

/// Writes a page down as a picture and says where it is.
fn keep(page: &Page, name: &str, look: Look, folder: &Path) -> Option<PathBuf> {
    let paper = Paper { page, name, so_far: false, look };
    let sheet = leaf::print(&Quill::new(leaf::PRINT), &paper, leaf::PRINT);
    let when = NSDateFormatter::new();
    when.setDateFormat(Some(ns_string!("HH.mm.ss")));
    let (day, date) = date_words(page.date);
    let file = format!("Diary, {day} {date} ({}).png", when.stringFromDate(&NSDate::now()));
    std::fs::create_dir_all(folder).ok()?;
    let (part, path) = (folder.join(format!("{file}.part")), folder.join(file));
    std::fs::write(&part, png(&sheet.c)?).ok()?;
    std::fs::rename(&part, &path).ok()?;
    Some(path)
}

fn png(c: &Canvas) -> Option<Vec<u8>> {
    let r = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &*panel::image(c)?);
    Some(unsafe { r.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?.to_vec())
}

#[cfg(feature = "puppet")]
thread_local!(static SHARP: Cell<Option<f32>> = const { Cell::new(None) });

/// Draws it as if the screen had this many pixels in a point.
#[cfg(feature = "puppet")]
pub fn sharpen(k: Option<f32>) {
    SHARP.set(k);
    with(|b| b.refit());
}

#[cfg(feature = "puppet")]
pub fn tell() -> String {
    let said = with(|b| {
        let r = b.win.frame();
        format!(
            "page {} of {} dark {} key {} asking {} saved {:?} frames {} paused {} sharp {} at {:.0} {:.0} {:.0} {:.0} title {}",
            b.at + 1,
            b.pages.len(),
            b.look.dark,
            b.win.isKeyWindow(),
            b.asking,
            b.saved,
            b.frames,
            b.link.isPaused(),
            b.sharp,
            r.origin.x,
            r.origin.y,
            r.size.width,
            r.size.height,
            b.win.title(),
        )
    });
    said.unwrap_or("closed".into())
}

/// Blocks until it is answered, so nothing may be borrowed here.
pub fn ask_name(mtm: MainThreadMarker, now: &str) {
    let before = NSWorkspace::sharedWorkspace().frontmostApplication();
    keys(mtm);
    let a = NSAlert::new(mtm);
    a.setMessageText(ns_string!("What’s his name?"));
    a.setInformativeText(ns_string!("He’ll use it in his diary. Leave it empty and he’s just Blot."));
    a.addButtonWithTitle(ns_string!("OK"));
    a.addButtonWithTitle(ns_string!("Cancel"));
    let field = NSTextField::textFieldWithString(&NSString::from_str(now), mtm);
    field.setFrame(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(230.0, 24.0)));
    a.setAccessoryView(Some(&field));
    a.window().setInitialFirstResponder(Some(&field));
    come_forward(mtm);
    if a.runModal() == NSAlertFirstButtonReturn {
        post(Msg::Named(field.stringValue().to_string()));
    }
    // The keyboard goes back to whoever had it.
    if let Some(b) = before {
        b.activateWithOptions(NSApplicationActivationOptions::empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every entry has to fit on the lines at every size, in the real handwriting.
    #[test]
    fn every_page_fits_its_lines() {
        for k in [1.0, 2.0, leaf::PRINT] {
            let pen = Quill::new(k);
            let mut small = 0;
            for seed in 0..300 {
                let p = Diary::sample(seed);
                let (hand, lines) = leaf::written(&pen, &p.text);
                small += (hand == Hand::Small) as u32;
                assert!(lines.len() <= leaf::LINES, "{k} {} {}", lines.len(), p.text);
            }
            println!("{small} of 300 pages are written smaller at {k}");
        }
    }

    #[test]
    fn a_saved_page_is_a_real_picture() {
        let dir = std::env::temp_dir().join("BlotTestPage");
        let t = Instant::now();
        let path = keep(&Diary::sample(4), "Pip", LIGHT, &dir).unwrap();
        println!("saved in {:?} as {path:?}", t.elapsed());
        let bytes = std::fs::read(&path).unwrap();
        let side = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as f32;
        assert!(bytes.starts_with(b"\x89PNG") && (side(16), side(20)) == (PAGE_W * leaf::PRINT, PAGE_H * leaf::PRINT));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_handwriting_is_on_this_mac() {
        for (f, hand) in Quill::new(1.0).fonts.iter().zip([BOLD, LIGHTER, LIGHTER, LIGHTER]) {
            assert_eq!(f.fontName().to_string(), hand);
        }
    }
}
