use crate::beat::Music;
use crate::body::TALL;
use crate::math::*;

pub type WinId = u64;

#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub id: WinId,
    pub rect: Rect,
    /// Program name such as "windowsterminal". Never the window title.
    pub app: String,
    pub terminal: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub full: Rect,
    /// The part not covered by the taskbar.
    pub work: Rect,
}

/// Everything Blot is allowed to know about the computer.
#[derive(Clone, Debug, Default)]
pub struct Senses {
    pub unix: f64,
    /// Seconds since the computer started, by a clock nobody can change. 0 if
    /// there is none.
    pub up: f64,
    pub hour: f32,
    pub cursor: V2,
    pub button: bool,
    /// Something was pressed on the keyboard since the last look. Not what.
    pub typed: bool,
    /// Seconds since the person last did anything.
    pub idle: f32,
    /// The microphone is in use, so probably a call.
    pub mic: bool,
    /// The beat of what the computer is playing, worked out from its loudness.
    pub music: Option<Music>,
    pub focus: Option<WinId>,
    /// Front to back.
    pub windows: Vec<Win>,
    pub screens: Vec<Screen>,
}

pub const HEADROOM: f32 = TALL * 1.75;
pub const MIN_LEDGE: f32 = 46.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledge {
    pub win: Option<WinId>,
    pub x0: f32,
    pub x1: f32,
    pub y: f32,
}

impl Ledge {
    pub fn len(&self) -> f32 {
        self.x1 - self.x0
    }
    pub fn holds(&self, x: f32) -> bool {
        x >= self.x0 && x <= self.x1
    }
    pub fn clamp(&self, x: f32, margin: f32) -> f32 {
        let m = margin.min(self.len() * 0.5);
        x.clamp(self.x0 + m, self.x1 - m)
    }
}

impl Senses {
    pub fn win(&self, id: WinId) -> Option<&Win> {
        self.windows.iter().find(|w| w.id == id)
    }

    pub fn screen_at(&self, p: V2) -> Screen {
        let dist = |r: &Rect| {
            let dx = (r.x0 - p.x).max(p.x - r.x1).max(0.0);
            let dy = (r.y0 - p.y).max(p.y - r.y1).max(0.0);
            dx * dx + dy * dy
        };
        self.screens
            .iter()
            .min_by(|a, b| dist(&a.full).total_cmp(&dist(&b.full)))
            .copied()
            .unwrap_or(Screen {
                full: Rect::new(0.0, 0.0, 1280.0, 720.0),
                work: Rect::new(0.0, 0.0, 1280.0, 680.0),
            })
    }

    pub fn floor(&self, p: V2) -> Ledge {
        let w = self.screen_at(p).work;
        Ledge { win: None, x0: w.x0, x1: w.x1, y: w.y1 }
    }

    /// True when nothing continues past this side of the screen.
    pub fn is_wall(&self, screen: &Screen, side: f32, y: f32) -> bool {
        let x = if side > 0.0 { screen.full.x1 + 4.0 } else { screen.full.x0 - 4.0 };
        !self.screens.iter().any(|s| s.full.contains(v(x, y)))
    }

    /// The parts of a window's top edge that can be seen and have room to stand on.
    pub fn ledges_of(&self, index: usize, out: &mut Vec<Ledge>) {
        let win = &self.windows[index];
        let y = win.rect.y0;
        let screen = self.screen_at(v(win.rect.center().x, y));
        if y - HEADROOM < screen.full.y0 || y > screen.work.y1 - 12.0 {
            return;
        }
        let mut parts = vec![(win.rect.x0.max(screen.full.x0), win.rect.x1.min(screen.full.x1))];
        for front in &self.windows[..index] {
            let r = front.rect;
            if y < r.y0 || y >= r.y1 {
                continue;
            }
            let mut next = Vec::with_capacity(parts.len() + 1);
            for (a, b) in parts {
                if r.x1 <= a || r.x0 >= b {
                    next.push((a, b));
                    continue;
                }
                if r.x0 > a {
                    next.push((a, r.x0));
                }
                if r.x1 < b {
                    next.push((r.x1, b));
                }
            }
            parts = next;
        }
        for (x0, x1) in parts {
            if x1 - x0 >= MIN_LEDGE {
                out.push(Ledge { win: Some(win.id), x0, x1, y });
            }
        }
    }

    pub fn ledges(&self) -> Vec<Ledge> {
        let mut out = Vec::new();
        for i in 0..self.windows.len() {
            self.ledges_of(i, &mut out);
        }
        out
    }

    pub fn ledge_under(&self, id: WinId, x: f32) -> Option<Ledge> {
        let i = self.windows.iter().position(|w| w.id == id)?;
        let mut out = Vec::new();
        self.ledges_of(i, &mut out);
        out.into_iter().find(|l| x >= l.x0 - 6.0 && x <= l.x1 + 6.0)
    }

    /// The first thing a fall from `a` down to `b` would land on.
    pub fn landing(&self, a: V2, b: V2) -> Option<Ledge> {
        let mut best: Option<Ledge> = None;
        // Another screen may go on below the floor, and one step of a fast fall can end on it.
        let above = Some(self.floor(a)).filter(|f| a.y <= f.y + 0.5);
        for l in self.ledges().into_iter().chain([self.floor(b)]).chain(above) {
            let crosses = if l.win.is_some() { a.y <= l.y + 0.5 && b.y >= l.y } else { b.y >= l.y };
            if crosses && l.holds(b.x) && best.map_or(true, |k| l.y < k.y) {
                best = Some(l);
            }
        }
        best
    }

    /// The top of a window that crosses somebody this tall with their feet here, or
    /// the floor of the screen their head is still on.
    pub fn edge_across(&self, feet: V2, tall: f32) -> Option<Ledge> {
        let through = |l: &Ledge| l.y < feet.y && l.y > feet.y - tall && l.holds(feet.x);
        let head = v(feet.x, feet.y - tall);
        let above = Some(self.floor(head)).filter(|_| self.screen_at(head) != self.screen_at(feet));
        self.ledges().into_iter().chain(above).filter(through).max_by(|a, b| a.y.total_cmp(&b.y))
    }

    /// The front window under a point.
    pub fn window_at(&self, p: V2) -> Option<&Win> {
        self.windows.iter().find(|w| w.rect.contains(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(id: WinId, r: (f32, f32, f32, f32)) -> Win {
        Win { id, rect: Rect::new(r.0, r.1, r.2, r.3), app: String::new(), terminal: false }
    }
    fn senses(windows: Vec<Win>) -> Senses {
        Senses {
            windows,
            screens: vec![Screen {
                full: Rect::new(0.0, 0.0, 1536.0, 960.0),
                work: Rect::new(0.0, 0.0, 1536.0, 912.0),
            }],
            ..Default::default()
        }
    }

    #[test]
    fn a_front_window_hides_part_of_the_edge_behind_it() {
        let s = senses(vec![win(1, (300.0, 200.0, 500.0, 600.0)), win(2, (100.0, 300.0, 900.0, 700.0))]);
        let back: Vec<_> = s.ledges().into_iter().filter(|l| l.win == Some(2)).collect();
        assert_eq!(back.len(), 2);
        assert_eq!((back[0].x0, back[0].x1), (100.0, 300.0));
        assert_eq!((back[1].x0, back[1].x1), (500.0, 900.0));
    }

    #[test]
    fn a_maximised_window_has_no_ledge() {
        assert!(senses(vec![win(1, (0.0, 0.0, 1536.0, 912.0))]).ledges().is_empty());
    }

    #[test]
    fn a_covered_window_has_no_ledge() {
        let s = senses(vec![win(1, (0.0, 0.0, 1536.0, 912.0)), win(2, (100.0, 300.0, 900.0, 700.0))]);
        assert!(s.ledges().is_empty());
    }

    #[test]
    fn falling_lands_on_the_highest_edge_in_the_way() {
        let s = senses(vec![win(1, (100.0, 300.0, 900.0, 700.0)), win(2, (100.0, 500.0, 900.0, 800.0))]);
        let l = s.landing(v(200.0, 100.0), v(200.0, 900.0)).unwrap();
        assert_eq!(l.win, Some(1));
        let l = s.landing(v(1000.0, 100.0), v(1000.0, 950.0)).unwrap();
        assert_eq!((l.win, l.y), (None, 912.0));
    }
}
