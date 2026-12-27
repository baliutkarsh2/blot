//! The panel his words appear in. A click on it counts as a click on him.

use blot_core::paint::Canvas;
use blot_core::talk::{self, Shown, Spot, Words};
use blot_core::{Rect, V2};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::*;
use objc2_core_foundation::{CGFloat, CGPoint};
use objc2_core_graphics::*;
use objc2_foundation::*;

use crate::panel::Panel;

pub struct Bubble {
    panel: Panel,
    canvas: Canvas,
    words: Words,
    /// What the words were written from.
    of: (String, f32),
    spot: Spot,
    drawn: Option<(Rect, f32, i32)>,
    /// Where it is, in points.
    pub place: Option<Rect>,
}

impl Bubble {
    pub fn new(mtm: MainThreadMarker) -> Bubble {
        Bubble {
            panel: Panel::new(mtm, false),
            canvas: Canvas::default(),
            words: Words::default(),
            of: Default::default(),
            spot: Spot::default(),
            drawn: None,
            place: None,
        }
    }

    /// `him` and `room` are in pixels.
    pub fn draw(&mut self, shown: Option<Shown>, him: Option<Rect>, room: Rect, k: f32, tall: f64) {
        let (Some(shown), Some(him)) = (shown, him) else { return self.hide() };
        if self.of.0 != shown.text || self.of.1 != k {
            self.words = write(&talk::lines(shown.text), k as f64);
            self.of = (shown.text.into(), k);
            self.drawn = None;
        }
        let him = self.spot.follow(him, k);
        let now = (him, shown.up, shown.time.map_or(-1, |t| (t * 200.0) as i32));
        if self.drawn == Some(now) {
            return;
        }
        self.drawn = Some(now);
        talk::draw(&self.words, &shown, &mut self.spot, him, room, k, &mut self.canvas);
        self.panel.show(&self.canvas, k, tall, him.center() * (1.0 / k));
        self.place = talk::outline(&self.canvas).map(|r| Rect::new(r.x0 / k, r.y0 / k, r.x1 / k, r.y1 / k));
    }

    pub fn touches(&self, p: V2) -> bool {
        self.place.is_some_and(|r| r.contains(p))
    }

    /// A file on its way to somewhere never stops at his words, and scrolling goes
    /// to the page below. A press that began on them is a click.
    pub fn catch(&mut self, p: V2, button: bool, scrolls: bool) {
        self.panel.catch(!scrolls && self.touches(p) && (!button || self.panel.catching()));
    }

    pub fn hide(&mut self) {
        self.panel.hide();
        self.spot = Spot::default();
        (self.drawn, self.place) = (None, None);
    }

    pub fn raise(&self) {
        self.panel.to_front();
    }
}

/// Lets macOS write the words, in black on nothing, and keeps how black it got.
fn write(lines: &[&str], k: f64) -> Words {
    let font = unsafe { NSFont::systemFontOfSize_weight(13.5 * k as CGFloat, NSFontWeightSemibold) };
    let (font, ink): (&AnyObject, &AnyObject) = (&font, &NSColor::blackColor());
    let how = NSDictionary::from_slices(&[unsafe { NSFontAttributeName }, unsafe { NSForegroundColorAttributeName }], &[font, ink]);
    let made: Vec<Retained<NSAttributedString>> = lines
        .iter()
        .map(|l| unsafe { NSAttributedString::initWithString_attributes(NSAttributedString::alloc(), &NSString::from_str(l), Some(&how)) })
        .collect();
    let sizes: Vec<_> = made.iter().map(|l| l.size()).collect();
    let w = sizes.iter().map(|s| s.width).fold(1.0, f64::max).ceil() as usize;
    let row = sizes.iter().map(|s| s.height).fold(1.0, f64::max).ceil() as usize;
    let h = row * lines.len();
    let mut px = vec![0u8; w * h * 4];
    let Some(space) = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })) else { return Words::default() };
    let page = unsafe {
        CGBitmapContextCreate(px.as_mut_ptr().cast(), w, h, 8, w * 4, Some(&space), CGImageAlphaInfo::PremultipliedLast.0)
    };
    let Some(page) = page else { return Words::default() };
    let before = NSGraphicsContext::currentContext();
    NSGraphicsContext::setCurrentContext(Some(&NSGraphicsContext::graphicsContextWithCGContext_flipped(&page, false)));
    for (i, l) in made.iter().enumerate() {
        // Counted up from the bottom.
        l.drawAtPoint(CGPoint::new((w as f64 - sizes[i].width) / 2.0, (row * (lines.len() - 1 - i)) as f64));
    }
    NSGraphicsContext::setCurrentContext(before.as_deref());
    drop(page);
    Words { w, h, ink: px.chunks_exact(4).map(|p| p[3]).collect() }
}
