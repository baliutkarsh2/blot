//! A window to read the diary in, and the small one that asks for a name.

use blot_core::diary::date_words;
use blot_core::{Diary, Page};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::*;

use crate::app::{post, Msg};

fn words(text: &str, font: &NSFont, color: &NSColor, after: f64) -> Retained<NSAttributedString> {
    let gap = NSMutableParagraphStyle::new();
    gap.setParagraphSpacing(after);
    gap.setLineSpacing(3.0);
    let (font, color, gap): (&AnyObject, &AnyObject, &AnyObject) = (font, color, &gap);
    let how = NSDictionary::from_slices(
        &[unsafe { NSFontAttributeName }, unsafe { NSForegroundColorAttributeName }, unsafe { NSParagraphStyleAttributeName }],
        &[font, color, gap],
    );
    unsafe { NSAttributedString::initWithString_attributes(NSAttributedString::alloc(), &NSString::from_str(text), Some(&how)) }
}

/// Today first and then back in time.
fn pages(d: &Diary) -> Vec<Page> {
    std::iter::once(d.today_page()).chain(d.pages.iter().rev().cloned()).collect()
}

pub fn open(mtm: MainThreadMarker, d: &Diary) -> Retained<NSWindow> {
    let size = NSSize::new(460.0, 560.0);
    let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Resizable;
    let w = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            NSRect::new(NSPoint::new(0.0, 0.0), size),
            style,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    unsafe { w.setReleasedWhenClosed(false) };
    w.setTitle(&NSString::from_str(&format!("{}'s diary", d.who())));
    let scroll = NSTextView::scrollableTextView(mtm);
    if let Some(text) = scroll.documentView().and_then(|v| v.downcast::<NSTextView>().ok()) {
        text.setEditable(false);
        text.setTextContainerInset(NSSize::new(26.0, 24.0));
        let (small, big) = (NSFont::boldSystemFontOfSize(12.0), NSFont::systemFontOfSize(15.0));
        if let Some(all) = unsafe { text.textStorage() } {
            for p in pages(d).iter().filter(|p| p.date > 0) {
                let (weekday, date) = date_words(p.date);
                all.appendAttributedString(&words(&format!("{weekday}, {date}\n"), &small, &NSColor::secondaryLabelColor(), 4.0));
                all.appendAttributedString(&words(&format!("{}\n", p.text.trim()), &big, &NSColor::labelColor(), 22.0));
            }
        }
    }
    w.setContentView(Some(&scroll));
    w.center();
    NSApplication::sharedApplication(mtm).activate();
    w.makeKeyAndOrderFront(None);
    w
}

/// Blocks until it is answered, so nothing may be borrowed here.
pub fn ask_name(mtm: MainThreadMarker, now: &str) {
    let before = NSWorkspace::sharedWorkspace().frontmostApplication();
    let a = NSAlert::new(mtm);
    a.setMessageText(ns_string!("What is its name?"));
    a.setInformativeText(ns_string!("It writes the name in its diary. Leave it empty and it is called Blot."));
    a.addButtonWithTitle(ns_string!("OK"));
    a.addButtonWithTitle(ns_string!("Cancel"));
    let field = NSTextField::textFieldWithString(&NSString::from_str(now), mtm);
    field.setFrame(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(230.0, 24.0)));
    a.setAccessoryView(Some(&field));
    a.window().setInitialFirstResponder(Some(&field));
    NSApplication::sharedApplication(mtm).activate();
    if a.runModal() == NSAlertFirstButtonReturn {
        post(Msg::Named(field.stringValue().to_string()));
    }
    // The keyboard goes back to whoever had it.
    if let Some(b) = before {
        b.activateWithOptions(NSApplicationActivationOptions::empty());
    }
}
