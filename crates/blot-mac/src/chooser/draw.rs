//! What the two pages look like. Colours come from macOS, so dark mode and the
//! colour people picked in System Settings just work.

use blot_core::mix::ROLES;
use blot_core::{shapes, v, Rect, V2};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::AnyThread;
use objc2_app_kit::*;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGContext;
use objc2_foundation::*;

use super::{ns, Open};
use crate::sheet::{arrows, part, reel, Page, Spot, ART_H, SIDE};

struct Ink<'a> {
    size: f64,
    bold: bool,
    colour: &'a NSColor,
    middle: bool,
}

fn write(s: &str, ink: Ink) -> Retained<NSAttributedString> {
    let how = NSMutableParagraphStyle::new();
    how.setAlignment(if ink.middle { NSTextAlignment::Center } else { NSTextAlignment::Left });
    how.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    let weight = unsafe { if ink.bold { NSFontWeightSemibold } else { NSFontWeightRegular } };
    let font = NSFont::systemFontOfSize_weight(ink.size, weight);
    let (font, colour, how): (&AnyObject, &AnyObject, &AnyObject) = (&font, ink.colour, &how);
    let all = NSDictionary::from_slices(
        &[unsafe { NSFontAttributeName }, unsafe { NSForegroundColorAttributeName }, unsafe { NSParagraphStyleAttributeName }],
        &[font, colour, how],
    );
    unsafe { NSAttributedString::initWithString_attributes(NSAttributedString::alloc(), &NSString::from_str(s), Some(&all)) }
}

/// Writes one line in the middle of the height of `r`.
fn line(text: &NSAttributedString, r: Rect) {
    let tall = text.size().height;
    let mut r = ns(r);
    r.origin.y += ((r.size.height - tall) / 2.0).round();
    r.size.height = tall;
    text.drawInRect(r);
}

fn pill(r: Rect, round: f64, colour: &NSColor) {
    colour.setFill();
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(ns(r), round, round).fill();
}

/// Around whatever the keyboard is on.
fn ring(r: Rect, round: f64) {
    NSColor::keyboardFocusIndicatorColor().setStroke();
    let path = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(ns(r), round, round);
    path.setLineWidth(3.0);
    path.stroke();
}

fn chevron(at: V2, way: f64, colour: &NSColor) {
    let path = NSBezierPath::bezierPath();
    let (x, y) = (at.x as f64, at.y as f64);
    path.moveToPoint(NSPoint::new(x - 2.5 * way, y - 5.0));
    path.lineToPoint(NSPoint::new(x + 2.5 * way, y));
    path.lineToPoint(NSPoint::new(x - 2.5 * way, y + 5.0));
    path.setLineWidth(2.0);
    path.setLineCapStyle(NSLineCapStyle::Round);
    path.setLineJoinStyle(NSLineJoinStyle::Round);
    colour.setStroke();
    path.stroke();
}

fn touch(a: Rect, b: NSRect) -> bool {
    let (x0, y0) = (b.origin.x as f32, b.origin.y as f32);
    a.x0 < x0 + b.size.width as f32 && a.x1 > x0 && a.y0 < y0 + b.size.height as f32 && a.y1 > y0
}

impl Open {
    pub(super) fn draw(&self, board: Page, dirty: NSRect) {
        if board == Page::Mix {
            self.draw_mixer(dirty);
        } else {
            self.draw_everyone(dirty);
        }
    }

    fn draw_everyone(&self, dirty: NSRect) {
        let (s, soft, strong) = (&self.sheet, NSColor::secondaryLabelColor(), NSColor::labelColor());
        for (name, y) in &s.grid.headings {
            let r = Rect::new(SIDE + 6.0, y + 10.0, SIDE + 200.0, y + 30.0);
            if touch(r, dirty) {
                line(&write(name, Ink { size: 13.0, bold: true, colour: &soft, middle: false }), r);
            }
        }
        if s.grid.tiles.is_empty() {
            let r = Rect::new(SIDE, 110.0, (dirty.origin.x + dirty.size.width) as f32 - SIDE, 140.0);
            line(&write("Nobody has a name like that.", Ink { size: 14.0, bold: false, colour: &soft, middle: true }), r);
        }
        for t in s.grid.tiles.iter().filter(|t| touch(t.rect, dirty)) {
            let r = t.rect;
            let (hot, chosen) = (s.hot == Spot::Tile(t.who), s.chosen() == Some(t.who));
            self.stamp(t.who, Rect::new(r.x0, r.y0, r.x1, r.y0 + ART_H));
            let label = Rect::new(r.x0 + 3.0, r.y0 + ART_H, r.x1 - 3.0, r.y0 + ART_H + 19.0);
            let on = NSColor::alternateSelectedControlTextColor();
            let colour = if chosen { &on } else if hot { &strong } else { &soft };
            let text = write(shapes::all()[t.who].name, Ink { size: 12.0, bold: chosen, colour, middle: true });
            if chosen {
                let half = (text.size().width as f32 * 0.5 + 9.0).min(label.w() * 0.5);
                let mid = label.center().x;
                pill(Rect::new(mid - half, label.y0, mid + half, label.y1), 9.5, &NSColor::controlAccentColor());
            }
            line(&text, label);
            if hot && s.keys {
                ring(Rect::new(r.x0 + 4.0, r.y0 + 1.5, r.x1 - 4.0, r.y1 - 2.5), 12.0);
            }
        }
    }

    fn draw_mixer(&self, dirty: NSRect) {
        let (s, soft, strong) = (&self.sheet, NSColor::secondaryLabelColor(), NSColor::labelColor());
        let at = s.places();
        if touch(at.model, dirty) {
            self.stamp(reel(4), Rect::new(0.0, 0.0, 9999.0, at.words.y0));
        }
        for (n, r) in at.reels.into_iter().enumerate().filter(|(_, r)| touch(*r, dirty)) {
            let hot = matches!(s.hot, Spot::Reel(m) | Spot::Step(m, _) if m == n);
            let card = if hot { NSColor::tertiarySystemFillColor() } else { NSColor::quaternarySystemFillColor() };
            pill(r, 12.0, &card);
            line(&write(part(n), Ink { size: 11.0, bold: true, colour: &soft, middle: true }), Rect::new(r.x0, r.y0 + 6.0, r.x1, r.y0 + 22.0));
            self.stamp(reel(n), Rect::new(r.x0, r.y0 + 20.0, r.x1, r.y1 - 20.0));
            let name = Rect::new(r.x0 + 6.0, r.y1 - 25.0, r.x1 - 6.0, r.y1 - 7.0);
            line(&write(s.recipe.of(ROLES[n]).name, Ink { size: 12.0, bold: false, colour: &strong, middle: true }), name);
            for (way, a) in arrows(r).into_iter().enumerate() {
                let lit = s.hot == Spot::Step(n, way == 1);
                let mid = v(a.center().x + if way == 1 { -2.0 } else { 2.0 }, a.center().y);
                chevron(mid, if way == 1 { 1.0 } else { -1.0 }, if lit { &strong } else { &soft });
            }
            if hot && s.keys {
                ring(r.grow(1.0), 13.0);
            }
        }
        for (b, spot) in at.buttons.into_iter().zip([Spot::Dice, Spot::Copy, Spot::Paste]) {
            if s.keys && s.hot == spot {
                ring(b.grow(2.0), 9.0);
            }
        }
    }

    /// Puts down a picture with its feet in place, on whole pixels.
    fn stamp(&self, i: usize, clip: Rect) {
        let Some(p) = self.pics.get(i).and_then(|p| p.as_ref()) else { return };
        let Some(page) = NSGraphicsContext::currentContext().map(|c| c.CGContext()) else { return };
        let (page, k, feet) = (Some(&*page), p.k as f64, self.sheet.feet(i) * p.k);
        let (w, h) = (objc2_core_graphics::CGImage::width(Some(&p.image)), objc2_core_graphics::CGImage::height(Some(&p.image)));
        let (w, h) = (w as f64 / k, h as f64 / k);
        let (x, y) = ((feet.x.round() as i32 + p.at.0) as f64 / k, (feet.y.round() as i32 + p.at.1) as f64 / k);
        CGContext::save_g_state(page);
        CGContext::clip_to_rect(page, ns(clip));
        // Pictures go up from the bottom and the page goes down from the top.
        CGContext::translate_ctm(page, x, y + h);
        CGContext::scale_ctm(page, 1.0, -1.0);
        CGContext::draw_image(page, CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(w, h)), Some(&p.image));
        CGContext::restore_g_state(page);
    }
}
