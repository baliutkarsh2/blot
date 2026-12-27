//! Where things are. macOS measures some things up from the bottom of the first
//! screen and others down from its top. Blot's world always goes down from the top.

use blot_core::paint::{bounds, Canvas, Painter};
use blot_core::{v, Blot, Mind, Rect, Screen, Senses, Win, V2};

/// Turns a box measured up from the bottom into one measured down from the top.
/// `tall` is the height of the first screen. The same sum turns it back.
pub fn flip(x: f64, y: f64, w: f64, h: f64, tall: f64) -> Rect {
    let top = tall - (y + h);
    Rect::new(x as f32, top as f32, (x + w) as f32, (top + h) as f32)
}

pub fn flip_point(x: f64, y: f64, tall: f64) -> V2 {
    v(x as f32, (tall - y) as f32)
}

/// Back to macOS. Left, bottom, width and height.
pub fn unflip(r: Rect, tall: f64) -> (f64, f64, f64, f64) {
    (r.x0 as f64, tall - r.y1 as f64, r.w() as f64, r.h() as f64)
}

/// The world stops under the menu bar, so Blot never climbs over it or the notch.
pub fn screen(full: Rect, visible: Rect) -> Screen {
    let full = Rect::new(full.x0, visible.y0.max(full.y0), full.x1, full.y1);
    let mut work = visible;
    // A hidden Dock leaves no floor, so keep one point.
    if work.y1 >= full.y1 {
        work.y1 = full.y1 - 1.0;
    }
    Screen { full, work }
}

/// One window as macOS describes it. There is no title here on purpose.
#[derive(Clone, Debug)]
pub struct Seen {
    pub id: u32,
    pub pid: i32,
    pub owner: String,
    pub layer: i32,
    pub alpha: f32,
    pub rect: Rect,
}

const TERMINALS: [&str; 11] =
    ["terminal", "iterm2", "iterm", "ghostty", "kitty", "alacritty", "wezterm", "wezterm-gui", "warp", "hyper", "tabby"];

/// Parts of macOS that draw windows but are not places to stand.
const FURNITURE: [&str; 11] = [
    "window server", "dock", "systemuiserver", "control center", "control centre", "notification center",
    "notification centre", "spotlight", "wallpaper", "windowmanager", "loginwindow",
];

/// Ordinary windows, floating palettes and dialogs. Menus and overlays sit higher.
const LAYERS: [i32; 3] = [0, 3, 8];

/// Keeps the windows Blot can live on, front to back.
pub fn windows(all: &[Seen], me: i32) -> Vec<Win> {
    all.iter()
        .filter(|w| w.pid != me && LAYERS.contains(&w.layer) && w.alpha > 0.1)
        .filter(|w| w.rect.w() >= 120.0 && w.rect.h() >= 60.0)
        .filter_map(|w| {
            let app = w.owner.to_lowercase();
            let terminal = TERMINALS.contains(&app.as_str());
            (!FURNITURE.contains(&app.as_str())).then_some(Win { id: w.id as u64, rect: w.rect, app, terminal })
        })
        .collect()
}

/// The front window of whichever app is in use.
pub fn focus(all: &[Seen], kept: &[Win], pid: Option<i32>) -> Option<u64> {
    let first = all.iter().find(|w| Some(w.pid) == pid && w.layer == 0)?;
    kept.iter().any(|w| w.id == first.id as u64).then_some(first.id as u64)
}

/// The panel is roomier than Blot and stays put while Blot moves inside it, since
/// moving a window every frame looks shaky. It follows only when Blot reaches the
/// edge, and always sits on whole points.
pub fn room(need: Rect, now: Option<Rect>, spare: f32) -> Rect {
    if let Some(r) = now {
        let fits = need.x0 >= r.x0 && need.y0 >= r.y0 && need.x1 <= r.x1 && need.y1 <= r.y1;
        let sensible = r.w() <= need.w() + spare * 4.0 && r.h() <= need.h() + spare * 4.0;
        if fits && sensible {
            return r;
        }
    }
    Rect::new((need.x0 - spare).floor(), (need.y0 - spare).floor(), (need.x1 + spare).ceil(), (need.y1 + spare).ceil())
}

/// macOS shows a panel on one screen only, the one that has the most of it. Most of
/// the room around Blot can be on the next screen while he is on this one, so the
/// panel ends where the screen with the middle of the picture does.
pub fn on_one_screen(need: Rect, room: Rect, screens: &[Rect]) -> Rect {
    let c = need.center();
    let Some(s) = screens.iter().find(|s| s.contains(c)).filter(|_| screens.len() > 1) else { return room };
    Rect::new(room.x0.max(s.x0), room.y0.max(s.y0), room.x1.min(s.x1), room.y1.min(s.y1))
}

/// The part of the world a picture covers.
pub fn covers(c: &Canvas, scale: f32) -> Rect {
    let k = 1.0 / scale;
    let (x, y) = (c.x as f32 * k, c.y as f32 * k);
    Rect::new(x, y, x + c.w as f32 * k, y + c.h as f32 * k)
}

/// The picture for the menu bar, drawn from the creature itself. `size` in pixels.
pub fn badge(size: usize) -> Canvas {
    let s = Senses { hour: 12.0, ..Default::default() };
    let mut b = Blot::wake(Mind::new(1, 0.0), &s);
    for _ in 0..240 {
        b.tick(1.0 / 60.0, &s);
    }
    let mut shot = b.shot();
    shot.shadow = 0.0;
    // Wide awake, facing you, with eyes big enough to see at this size.
    (shot.yaw, shot.face) = (0.0, 1.0);
    let p = &mut shot.pose;
    (p.turn, p.look_x, p.look_y) = (0.0, 0.0, 0.0);
    (p.open, p.squint, p.brow, p.eye) = (1.0, 0.0, 0.0, 1.15);
    let r = bounds(&shot);
    let k = size as f32 / r.w().max(r.h());
    let at = r.center() * k - v(size as f32, size as f32) * 0.5;
    let mut c = Canvas::default();
    c.reset(at.x.round() as i32, at.y.round() as i32, size, size);
    Painter::default().draw_into(&shot, k, &mut c);
    stamp(&mut c);
    c
}

/// Leaves one colour. macOS tints it to suit the bar, so only the shape matters.
/// The eyes are the one warm, bright part and stay open.
fn stamp(c: &mut Canvas) {
    for p in &mut c.px {
        let ch = |n: u32| (*p >> n & 255) as i32;
        let (a, r, g, b) = (ch(24), ch(16), ch(8), ch(0));
        let eye = a > 200 && r > 170 && g > 160 && r >= b;
        *p = if eye { 0 } else { (a as u32) << 24 };
    }
}

/// Tells apart what the mouse is doing from three plain facts, so that Blot
/// catches the pointer only when it should and lets everything else through.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hand {
    /// The drag counter when the button went down.
    began: Option<isize>,
    /// The counter while the button was up. He may look so late that the drag has begun.
    before: Option<isize>,
}

impl Hand {
    /// True while something is being dragged. `drags` goes up at each new drag.
    /// Counting means asking another program, so that waits until a button is down.
    pub fn dragging(&mut self, button: bool, drags: impl FnOnce() -> isize) -> bool {
        if !button {
            if self.began.take().is_some() {
                self.before = None;
            }
            return false;
        }
        let drags = drags();
        *self.began.get_or_insert(self.before.unwrap_or(drags)) != drags
    }

    /// Now and then while no button is down.
    pub fn rest(&mut self, drags: isize) {
        self.before = Some(drags);
    }
}

/// How fast the pointer goes, in points a second. It takes a moment to forget.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rush {
    last: Option<(V2, std::time::Instant)>,
    speed: f32,
}

impl Rush {
    pub fn follow(&mut self, p: V2, now: std::time::Instant) -> f32 {
        if let Some((q, then)) = self.last {
            let secs = now.duration_since(then).as_secs_f32().max(0.004);
            self.speed = (p.dist(q) / secs).max(self.speed * 0.02f32.powf(secs * 4.0));
        }
        self.last = Some((p, now));
        self.speed
    }
}

/// A little room around Blot, so that a file dropped a hair beside it still counts.
/// Anything further away belongs to whatever is under it.
/// The picture of the file covers him, so nobody can see exactly where he is.
pub const LIPS: f32 = 22.0;

pub fn on_body(p: V2, touches: impl Fn(V2) -> bool) -> bool {
    touches(p) || (0..12).any(|n| touches(p + v(LIPS, 0.0).rotate(n as f32 * std::f32::consts::TAU / 12.0)))
}

/// Time as Blot lives it. When someone sets the clock a year ahead, Blot has not
/// been alone for a year and must not forget its tricks.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clock {
    seen: Option<(f64, f64)>,
    off: f64,
}

impl Clock {
    /// `wall` is what the clock says and `steady` only ever counts up, also while
    /// the computer sleeps. Both in seconds.
    pub fn tell(&mut self, wall: f64, steady: f64) -> f64 {
        if let Some((w, s)) = self.seen {
            let jump = (wall - w) - (steady - s);
            if jump.abs() > 120.0 {
                self.off += jump;
            }
        }
        self.seen = Some((wall, steady));
        wall - self.off
    }
}

/// How long until the next look. Blot may be dozing at a few frames a second, but
/// a pointer close by has to be noticed in time to catch a click. With the button
/// down somebody may be bringing a file, and quick hands take a tenth of a second.
pub fn pace(wait: f32, pointer_away: f32, button: bool) -> f32 {
    if button {
        wait.min(1.0 / 60.0)
    } else if pointer_away < 160.0 {
        wait.min(1.0 / 30.0)
    } else {
        wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(id: u32, owner: &str, layer: i32, r: (f32, f32, f32, f32)) -> Seen {
        Seen { id, pid: id as i32 * 10, owner: owner.into(), layer, alpha: 1.0, rect: Rect::new(r.0, r.1, r.2, r.3) }
    }

    #[test]
    fn only_a_drop_on_blot_is_a_meal() {
        let s = Senses { hour: 12.0, ..Default::default() };
        let mut b = Blot::wake(Mind::new(1, 0.0), &s);
        (0..240).for_each(|_| b.tick(1.0 / 60.0, &s));
        let me = b.position();
        let on = |x: f32, y: f32| on_body(me + v(x, y), |p| b.touches(p));
        assert!(on(0.0, 0.0));
        let edge = (0..200).find(|n| !b.touches(me + v(*n as f32, 0.0))).unwrap() as f32;
        assert!(on(edge + LIPS * 0.5, 0.0));
        for far in [edge + LIPS + 2.0, 60.0, 74.0] {
            assert!(!on(far, 0.0) && !on(-far, 0.0), "{far}");
        }
    }

    #[test]
    fn a_clock_that_jumps_is_not_time_that_passed() {
        let mut c = Clock::default();
        assert_eq!(c.tell(1000.0, 5.0), 1000.0);
        assert_eq!(c.tell(1010.0, 15.0), 1010.0);
        // Eight hours of sleep are real.
        assert_eq!(c.tell(29_810.0, 28_815.0), 29_810.0);
        let year = 3.0e7;
        assert_eq!(c.tell(29_820.0 + year, 28_825.0), 29_820.0);
        assert_eq!(c.tell(29_830.0 + year, 28_835.0), 29_830.0);
        assert_eq!(c.tell(29_840.0, 28_845.0), 29_840.0);
        assert_eq!(c.tell(29_850.0 - year, 28_855.0), 29_850.0);
        // Small corrections go straight through.
        assert_eq!(c.tell(29_861.0 - year, 28_865.0), 29_861.0);
    }

    #[test]
    fn flipping_twice_changes_nothing() {
        let r = flip(100.0, 50.0, 300.0, 200.0, 982.0);
        assert_eq!((r.x0, r.y0, r.x1, r.y1), (100.0, 732.0, 400.0, 932.0));
        assert_eq!(unflip(r, 982.0), (100.0, 50.0, 300.0, 200.0));
        assert_eq!(flip_point(5.0, 982.0, 982.0), v(5.0, 0.0));
    }

    #[test]
    fn a_screen_above_the_first_has_negative_heights() {
        let r = flip(0.0, 982.0, 1920.0, 1080.0, 982.0);
        assert_eq!((r.y0, r.y1), (-1080.0, 0.0));
        let below = flip(0.0, -1080.0, 1920.0, 1080.0, 982.0);
        assert_eq!((below.y0, below.y1), (982.0, 2062.0));
    }

    /// He stands on the bottom of the upper screen, and most of his panel hangs into the lower one.
    #[test]
    fn a_panel_stays_on_the_screen_he_is_on() {
        let (low, up) = (Rect::new(0.0, 0.0, 1920.0, 1080.0), Rect::new(-200.0, -900.0, 1400.0, 0.0));
        let (him, wide) = (Rect::new(560.0, -95.0, 640.0, 5.0), Rect::new(410.0, -190.0, 790.0, 260.0));
        assert_eq!(on_one_screen(him, wide, &[low, up]), Rect::new(410.0, -190.0, 790.0, 0.0));
        let below = Rect::new(560.0, 5.0, 640.0, 105.0);
        assert_eq!(on_one_screen(below, wide, &[low, up]), Rect::new(410.0, 0.0, 790.0, 260.0));
        assert_eq!(on_one_screen(him, wide, &[low]), wide);
        assert_eq!(on_one_screen(him, wide, &[]), wide);
    }

    #[test]
    fn the_world_stops_under_the_menu_bar_and_on_the_dock() {
        let s = screen(Rect::new(0.0, 0.0, 1512.0, 982.0), Rect::new(0.0, 38.0, 1512.0, 912.0));
        assert_eq!((s.full.y0, s.full.y1, s.work.y1), (38.0, 982.0, 912.0));
        let hidden = screen(Rect::new(0.0, 0.0, 1512.0, 982.0), Rect::new(0.0, 38.0, 1512.0, 982.0));
        assert_eq!(hidden.work.y1, 981.0);
    }

    #[test]
    fn only_real_windows_are_kept_and_in_order() {
        let mut faint = seen(9, "Ghosty", 0, (0.0, 0.0, 500.0, 500.0));
        faint.alpha = 0.0;
        let all = [
            seen(1, "Window Server", 24, (0.0, 0.0, 1512.0, 38.0)),
            seen(2, "Terminal", 0, (100.0, 300.0, 900.0, 700.0)),
            seen(3, "Dock", 0, (0.0, 0.0, 1512.0, 982.0)),
            seen(4, "Blot", 0, (0.0, 0.0, 400.0, 400.0)),
            seen(5, "Safari", 0, (50.0, 200.0, 1000.0, 800.0)),
            seen(6, "Tiny", 0, (0.0, 0.0, 40.0, 40.0)),
            seen(7, "Overlay", 101, (0.0, 0.0, 1512.0, 982.0)),
            seen(8, "Palette", 3, (0.0, 0.0, 200.0, 200.0)),
            faint,
        ];
        let kept = windows(&all, 40);
        assert_eq!(kept.iter().map(|w| w.id).collect::<Vec<_>>(), [2, 5, 8]);
        assert!(kept[0].terminal && !kept[1].terminal);
        assert_eq!(focus(&all, &kept, Some(50)), Some(5));
        assert_eq!(focus(&all, &kept, Some(30)), None);
        assert_eq!(focus(&all, &kept, None), None);
    }

    #[test]
    fn edges_to_walk_on_come_out_right() {
        let all = [
            seen(2, "Terminal", 0, (300.0, 300.0, 500.0, 700.0)),
            seen(5, "Safari", 0, (100.0, 400.0, 900.0, 800.0)),
            seen(6, "Zoomed", 0, (0.0, 38.0, 1512.0, 912.0)),
        ];
        let s = Senses {
            windows: windows(&all, 0),
            screens: vec![screen(Rect::new(0.0, 0.0, 1512.0, 982.0), Rect::new(0.0, 38.0, 1512.0, 912.0))],
            ..Default::default()
        };
        let edges: Vec<_> = s.ledges().iter().map(|l| (l.win.unwrap(), l.x0, l.x1, l.y)).collect();
        assert_eq!(edges, [(2, 300.0, 500.0, 300.0), (5, 100.0, 300.0, 400.0), (5, 500.0, 900.0, 400.0)]);
        assert_eq!(s.floor(v(700.0, 900.0)).y, 912.0);
    }

    #[test]
    fn the_panel_stays_still_until_blot_reaches_its_edge() {
        let need = Rect::new(100.5, 100.5, 180.0, 190.0);
        let a = room(need, None, 120.0);
        assert_eq!((a.x0, a.y0, a.x1, a.y1), (-20.0, -20.0, 300.0, 310.0));
        assert_eq!(room(Rect::new(150.0, 120.0, 230.0, 210.0), Some(a), 120.0), a);
        let b = room(Rect::new(250.0, 120.0, 330.0, 210.0), Some(a), 120.0);
        assert!(b != a && b.x1 >= 330.0);
        // After something very large it shrinks again.
        let huge = Rect::new(-2000.0, -2000.0, 2000.0, 2000.0);
        assert!(room(need, Some(huge), 120.0).w() < 400.0);
    }

    #[test]
    fn sharp_screens_use_half_the_space() {
        let mut c = Canvas::default();
        c.reset(201, -40, 100, 60);
        let r = covers(&c, 2.0);
        assert_eq!((r.x0, r.y0, r.x1, r.y1), (100.5, -20.0, 150.5, 10.0));
    }

    #[test]
    fn a_drag_is_told_apart_from_a_click() {
        let mut h = Hand::default();
        assert!(!h.dragging(false, || 7));
        assert!(!h.dragging(true, || 7));
        assert!(h.dragging(true, || 8));
        assert!(h.dragging(true, || 8));
        assert!(!h.dragging(false, || 8));
        assert!(!h.dragging(true, || 8));
    }

    #[test]
    fn a_drag_that_began_while_he_dozed_is_still_a_drag() {
        let mut h = Hand::default();
        h.rest(7);
        assert!(h.dragging(true, || 8), "the first look comes after it began");
        assert!(!h.dragging(false, || 8));
        assert!(!h.dragging(true, || 8), "and the next press is only a press");
        h.dragging(false, || 8);
        h.rest(8);
        assert!(!h.dragging(true, || 8));
    }

    #[test]
    fn a_flick_is_fast_and_a_hand_that_stops_is_not() {
        let (mut r, start) = (Rush::default(), std::time::Instant::now());
        let at = |ms: u64| start + std::time::Duration::from_millis(ms);
        assert_eq!(r.follow(v(0.0, 0.0), at(0)), 0.0);
        assert!(r.follow(v(80.0, 0.0), at(16)) > 4000.0);
        assert!(r.follow(v(160.0, 0.0), at(32)) > 4000.0);
        let still = (3..30).map(|n| r.follow(v(160.0, 0.0), at(n * 16))).last().unwrap();
        assert!(still < 60.0, "{still}");
    }

    #[test]
    fn a_pointer_close_by_wakes_it_up() {
        assert_eq!(pace(0.125, 900.0, false), 0.125);
        assert!(pace(0.125, 900.0, true) < 0.017);
        assert!(pace(0.125, 50.0, false) < 0.034);
        assert!(pace(1.0 / 60.0, 50.0, false) < 0.017);
    }

    #[test]
    fn the_badge_fills_its_square_and_has_eyes() {
        let c = badge(54);
        let solid = c.px.iter().filter(|p| **p >> 24 > 200).count();
        assert!(solid > 700 && solid < 2300, "{solid}");
        assert!(c.px.iter().all(|p| p & 0xff_ffff == 0));
        // Going along the rows, clear pixels with solid ones on both sides.
        let eyes: usize = c
            .px
            .chunks(c.w)
            .map(|row| {
                let ink = |p: &u32| p >> 24 > 200;
                match (row.iter().position(ink), row.iter().rposition(ink)) {
                    (Some(a), Some(b)) => row[a..b].iter().filter(|p| **p == 0).count(),
                    _ => 0,
                }
            })
            .sum();
        assert!(eyes > 60, "{eyes}");
    }

    #[test]
    fn the_menu_bar_picture_keeps_the_eyes_open() {
        let mut c = Canvas::default();
        c.reset(0, 0, 4, 1);
        c.px = vec![0xff10_1440, 0xfffb_f6e7, 0x8008_0a20, 0xffd6_e0ff];
        stamp(&mut c);
        assert_eq!(c.px, [0xff00_0000, 0, 0x8000_0000, 0xff00_0000]);
    }
}
