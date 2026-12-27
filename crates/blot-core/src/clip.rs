use crate::ball::Look;
use crate::blot::{Blot, Shot};
use crate::ink::Mark;
use crate::math::*;
use crate::paint::{Canvas, Painter};
use crate::world::Ledge;
use std::collections::VecDeque;

pub const FPS: f32 = 25.0;
pub const SECONDS: f32 = 15.0;
const SIDE: usize = 420;
const ZOOM: f32 = 2.3;
const PAPER: [u8; 3] = [244, 243, 238];
const SHELF: [f32; 3] = [205.0, 204.0, 198.0];

#[derive(Clone)]
struct Moment {
    shot: Shot,
    marks: Vec<Mark>,
    ball: Option<Look>,
}

/// Remembers how Blot moved, never what was on the screen.
#[derive(Clone, Default)]
pub struct Recorder {
    past: VecDeque<Moment>,
    wait: f32,
}

impl Recorder {
    pub fn watch(&mut self, b: &Blot, dt: f32) {
        self.wait -= dt;
        while self.wait <= 0.0 {
            self.wait += 1.0 / FPS;
            self.past.push_back(Moment { shot: b.shot(), marks: b.marks.clone(), ball: b.ball_look() });
            if self.past.len() > (SECONDS * FPS) as usize {
                self.past.pop_front();
            }
        }
    }

    pub fn len(&self) -> usize {
        self.past.len()
    }

    pub fn is_empty(&self) -> bool {
        self.past.is_empty()
    }

    /// Redraws the remembered moments on plain paper as an animated GIF.
    pub fn gif(&self) -> Vec<u8> {
        let frames = self.frames();
        encode(&frames, SIDE, SIDE)
    }

    pub fn frames(&self) -> Vec<Vec<u32>> {
        let mut painter = Painter::default();
        let mut cam: Option<V2> = None;
        let mut out = Vec::with_capacity(self.past.len());
        let mut shelves: Vec<(Ledge, f32)> = Vec::new();
        for m in &self.past {
            let want = m.shot.frame.c - v(0.0, 14.0);
            let c = match cam {
                Some(c) => {
                    let d = want - c;
                    let slack = (d.len() - 16.0).max(0.0) / d.len().max(1.0);
                    let c = c + d * (slack * 0.35);
                    want - (want - c).clamp_len(44.0)
                }
                None => want,
            };
            cam = Some(c);
            for s in &mut shelves {
                s.1 -= 1.0 / FPS;
            }
            if let Some(l) = m.shot.ledge {
                match shelves.iter_mut().find(|s| s.0.win == l.win) {
                    Some(s) => *s = (l, 1.6),
                    None => shelves.push((l, 1.6)),
                }
            }
            shelves.retain(|s| s.1 > 0.0);

            let mut canvas = Canvas::default();
            canvas.reset((c.x * ZOOM) as i32 - SIDE as i32 / 2, (c.y * ZOOM) as i32 - SIDE as i32 / 2, SIDE, SIDE);
            painter.draw_marks(&m.marks, ZOOM, &mut canvas);
            if let Some(b) = &m.ball {
                b.paint_ground(ZOOM, &mut canvas);
            }
            painter.draw_into(&m.shot, ZOOM, &mut canvas);
            if let Some(b) = &m.ball {
                b.paint(ZOOM, &mut canvas);
            }
            for (i, p) in canvas.px.iter_mut().enumerate() {
                let at = v(
                    (canvas.x + (i % SIDE) as i32) as f32 / ZOOM,
                    (canvas.y + (i / SIDE) as i32) as f32 / ZOOM,
                );
                let mut back = [PAPER[0] as f32, PAPER[1] as f32, PAPER[2] as f32];
                for (l, left) in &shelves {
                    if at.x >= l.x0 && at.x <= l.x1 && at.y >= l.y {
                        let k = (1.0 - smooth(0.0, 46.0, at.y - l.y)) * smooth(0.0, 0.5, *left);
                        for n in 0..3 {
                            back[n] = lerp(back[n], SHELF[n], k);
                        }
                    }
                }
                let a = 1.0 - (*p >> 24) as f32 / 255.0;
                let ch = |n: u32, b: f32| ((((*p >> n) & 255) as f32 + b * a) as u32).min(255);
                *p = ch(16, back[0]) << 16 | ch(8, back[1]) << 8 | ch(0, back[2]);
            }
            out.push(canvas.px);
        }
        out
    }
}

/// Colours that look alike, kept as their true average.
#[derive(Clone, Copy)]
struct Shade {
    c: [f32; 3],
    /// Common colours count for more, but not so much that rare ones vanish.
    weight: f32,
}

fn shades(frames: &[Vec<u32>]) -> Vec<Shade> {
    let mut bins = vec![([0u64; 3], 0u64); 1 << 15];
    for f in frames.iter().step_by((frames.len() / 40).max(1)) {
        for p in f.iter().step_by(3) {
            let k = (p >> 19 & 31) << 10 | (p >> 11 & 31) << 5 | (p >> 3 & 31);
            let (sum, n) = &mut bins[k as usize];
            for (c, s) in sum.iter_mut().enumerate() {
                *s += (p >> (16 - 8 * c) & 255) as u64;
            }
            *n += 1;
        }
    }
    bins.iter()
        .filter(|b| b.1 > 0)
        .map(|(sum, n)| Shade { c: sum.map(|s| s as f32 / *n as f32), weight: (*n as f32).sqrt() })
        .collect()
}

fn middle(of: &[Shade]) -> [f32; 3] {
    let all: f32 = of.iter().map(|s| s.weight).sum();
    [0, 1, 2].map(|c| of.iter().map(|s| s.c[c] * s.weight).sum::<f32>() / all)
}

fn apart(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    (0..3).map(|n| (a[n] - b[n]).powi(2)).sum()
}

/// The backdrop fades from shelf to paper, so it has colours of its own.
const FADE: usize = 20;

fn fade_colour(i: usize) -> [u8; 3] {
    let t = i as f32 / (FADE - 1) as f32;
    [0, 1, 2].map(|c| lerp(SHELF[c], PAPER[c] as f32, t).round() as u8)
}

/// Splits the most uneven group of colours until there are enough groups, then
/// lets every colour move to the nearest group a few times.
fn palette(frames: &[Vec<u32>]) -> Vec<[u8; 3]> {
    const ROOM: usize = 255 - FADE;
    let mut all = shades(frames);
    // How uneven a group is, and along which channel.
    let spread = |b: &[Shade]| {
        let m = middle(b);
        (0..3)
            .map(|c| (b.iter().map(|s| (s.c[c] - m[c]).powi(2) * s.weight).sum::<f32>(), c))
            .max_by(|x, y| x.0.total_cmp(&y.0))
            .unwrap()
    };
    let mut groups = vec![(0..all.len(), spread(&all))];
    while groups.len() < ROOM {
        let Some(i) = (0..groups.len())
            .filter(|i| groups[*i].0.len() > 1)
            .max_by(|a, b| groups[*a].1 .0.total_cmp(&groups[*b].1 .0))
        else {
            break;
        };
        let (range, (_, c)) = groups.swap_remove(i);
        let part = &mut all[range.clone()];
        let m = middle(part)[c];
        part.sort_by(|a, b| a.c[c].total_cmp(&b.c[c]));
        let cut = part.iter().filter(|s| s.c[c] < m).count().clamp(1, part.len() - 1);
        for r in [range.start..range.start + cut, range.start + cut..range.end] {
            let s = spread(&all[r.clone()]);
            groups.push((r, s));
        }
    }
    let mut mid: Vec<[f32; 3]> = groups.iter().map(|g| middle(&all[g.0.clone()])).collect();
    for _ in 0..4 {
        let mut sum = vec![([0.0f32; 3], 0.0f32); mid.len()];
        for s in &all {
            let near = (0..mid.len()).min_by(|a, b| apart(&s.c, &mid[*a]).total_cmp(&apart(&s.c, &mid[*b]))).unwrap();
            (0..3).for_each(|c| sum[near].0[c] += s.c[c] * s.weight);
            sum[near].1 += s.weight;
        }
        for (m, (total, w)) in mid.iter_mut().zip(sum).filter(|(_, s)| s.1 > 0.0) {
            *m = total.map(|x| x / w);
        }
    }
    let mut out: Vec<[u8; 3]> = mid.iter().map(|m| m.map(|x| x.round() as u8)).collect();
    out.resize(ROOM, [0; 3]);
    out.extend((0..FADE).map(fade_colour));
    out
}

struct Colours {
    pal: Vec<[u8; 3]>,
    near: Vec<u16>,
}

impl Colours {
    fn new(frames: &[Vec<u32>]) -> Colours {
        Colours { pal: palette(frames), near: vec![u16::MAX; 1 << 21] }
    }

    fn index(&mut self, p: u32, x: usize, y: usize) -> u8 {
        let c = [(p >> 16 & 255) as i32, (p >> 8 & 255) as i32, (p & 255) as i32];
        if let Some(i) = Self::backdrop(c, x, y) {
            return i;
        }
        let k = ((p >> 17 & 127) << 14 | (p >> 9 & 127) << 7 | (p >> 1 & 127)) as usize;
        if self.near[k] == u16::MAX {
            let off = |q: &[u8; 3]| (0..3).map(|n| (c[n] - q[n] as i32).pow(2)).sum::<i32>();
            self.near[k] = (0..self.pal.len()).min_by_key(|i| off(&self.pal[*i])).unwrap() as u16;
        }
        self.near[k] as u8
    }

    /// Between two steps of the fade it scatters both in a fixed pattern, so no
    /// stripes show and nothing flickers from frame to frame.
    fn backdrop(c: [i32; 3], x: usize, y: usize) -> Option<u8> {
        const SCATTER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
        let t = (c[0] as f32 - SHELF[0]) / (PAPER[0] as f32 - SHELF[0]);
        let on = |n: usize| (c[n] as f32 - lerp(SHELF[n], PAPER[n] as f32, t)).abs() < 1.6;
        if !(0.0..=1.0).contains(&t) || !on(1) || !on(2) {
            return None;
        }
        let nudge = (SCATTER[y % 4][x % 4] as f32 + 0.5) / 16.0;
        let step = (t * (FADE - 1) as f32 + nudge) as usize;
        Some((255 - FADE + step.min(FADE - 1)) as u8)
    }
}

fn encode(frames: &[Vec<u32>], w: usize, h: usize) -> Vec<u8> {
    const CLEAR: u8 = 255;
    let mut colours = Colours::new(frames);
    let mut pal = colours.pal.clone();
    pal.resize(256, [0; 3]);

    let mut out = Vec::new();
    out.extend(b"GIF89a");
    out.extend((w as u16).to_le_bytes());
    out.extend((h as u16).to_le_bytes());
    out.extend([0xF7, 0, 0]);
    pal.iter().for_each(|c| out.extend(c));
    out.extend(b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\x00\x00\x00");

    let mut last: Vec<u8> = Vec::new();
    for f in frames {
        let now: Vec<u8> = f.iter().enumerate().map(|(i, p)| colours.index(*p, i % w, i / w)).collect();
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        if last.is_empty() {
            (x0, y0, x1, y1) = (0, 0, w - 1, h - 1);
        } else {
            for (i, (a, b)) in now.iter().zip(&last).enumerate() {
                if a != b {
                    let (x, y) = (i % w, i / w);
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                }
            }
            if x0 > x1 {
                (x0, y0, x1, y1) = (0, 0, 0, 0);
            }
        }
        let (bw, bh) = (x1 - x0 + 1, y1 - y0 + 1);
        let mut px = Vec::with_capacity(bw * bh);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let i = y * w + x;
                px.push(if !last.is_empty() && last[i] == now[i] { CLEAR } else { now[i] });
            }
        }
        let delay = (100.0 / FPS) as u16;
        out.extend([0x21, 0xF9, 4, 0b0000_0101]);
        out.extend(delay.to_le_bytes());
        out.extend([CLEAR, 0, 0x2C]);
        for n in [x0, y0, bw, bh] {
            out.extend((n as u16).to_le_bytes());
        }
        out.push(0);
        lzw(&px, &mut out);
        last = now;
    }
    out.push(0x3B);
    out
}

fn lzw(px: &[u8], out: &mut Vec<u8>) {
    out.push(8);
    let (clear, end) = (256u32, 257u32);
    let mut data: Vec<u8> = Vec::new();
    let (mut bits, mut have) = (0u32, 0u32);
    let mut width = 9;
    let mut next = 258u32;
    let mut table: Vec<u16> = vec![0; 4096 * 256];
    let mut put = |code: u32, width: u32, data: &mut Vec<u8>| {
        bits |= code << have;
        have += width;
        while have >= 8 {
            data.push(bits as u8);
            bits >>= 8;
            have -= 8;
        }
    };
    put(clear, width, &mut data);
    let mut run = px[0] as u32;
    for p in &px[1..] {
        let slot = run as usize * 256 + *p as usize;
        if table[slot] != 0 {
            run = table[slot] as u32;
            continue;
        }
        put(run, width, &mut data);
        if next < 4096 {
            table[slot] = next as u16;
            if next == 1 << width {
                width += 1;
            }
            next += 1;
        } else {
            put(clear, width, &mut data);
            table.fill(0);
            width = 9;
            next = 258;
        }
        run = *p as u32;
    }
    put(run, width, &mut data);
    put(end, width, &mut data);
    put(0, 7, &mut data);
    for part in data.chunks(255) {
        out.push(part.len() as u8);
        out.extend(part);
    }
    out.push(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes;
    use crate::world::{Screen, Senses, Win};
    use crate::{Food, Rect, Trick};

    /// How far the clip's colours are from the real ones, on average and at the
    /// worst thousandth, counting only pixels that are not plain paper.
    fn miss(frames: &[Vec<u32>]) -> (f32, f32) {
        let mut colours = Colours::new(frames);
        let mut off: Vec<f32> = Vec::new();
        for f in frames {
            for (i, p) in f.iter().enumerate().step_by(23) {
                let c = [(p >> 16 & 255) as f32, (p >> 8 & 255) as f32, (p & 255) as f32];
                if c == PAPER.map(|x| x as f32) {
                    continue;
                }
                let q = colours.index(*p, i % SIDE, i / SIDE) as usize;
                off.push(apart(&c, &colours.pal[q].map(|x| x as f32)).sqrt());
            }
        }
        off.sort_by(f32::total_cmp);
        (off.iter().sum::<f32>() / off.len() as f32, off[off.len() * 999 / 1000])
    }

    #[test]
    fn clips_keep_the_colours_of_every_shape() {
        let s = Senses {
            unix: 1.0e9,
            hour: 14.0,
            cursor: v(800.0, 250.0),
            windows: vec![Win { id: 1, rect: Rect::new(200.0, 400.0, 900.0, 800.0), app: "notes".into(), terminal: false }],
            screens: vec![Screen { full: Rect::new(0.0, 0.0, 1200.0, 960.0), work: Rect::new(0.0, 0.0, 1200.0, 912.0) }],
            ..Default::default()
        };
        let mut worst = (0.0f32, "");
        let mut rough = (0.0f32, "");
        for shape in shapes::all() {
            let mut b = Blot::wake(crate::Mind::new(5, s.unix), &s);
            b.wear(shape);
            let mut rec = Recorder::default();
            b.eat(Food::Picture, 1_000_000, b.position() + v(60.0, -40.0));
            for n in 0..150 {
                if n == 110 {
                    b.perform(Trick::Spin);
                }
                b.tick(1.0 / 60.0, &s);
                if n % 25 == 12 {
                    rec.watch(&b, 1.0 / FPS);
                }
            }
            let (mean, far) = miss(&rec.frames());
            if mean > worst.0 {
                worst = (mean, shape.name);
            }
            if far > rough.0 {
                rough = (far, shape.name);
            }
        }
        println!("mean {:.2} for {}, rare {:.2} for {}", worst.0, worst.1, rough.0, rough.1);
        assert!(worst.0 < 4.0, "{worst:?}");
        assert!(rough.0 < 26.0, "{rough:?}");
    }

    /// Every row of the fade must come out as bright as it went in.
    #[test]
    fn the_shelf_fades_without_stripes() {
        let rows = 120usize;
        let real = |y: usize| [0, 1, 2].map(|c| lerp(SHELF[c], PAPER[c] as f32, smooth(0.0, rows as f32, y as f32)) as u32);
        let frame: Vec<u32> = (0..rows).flat_map(|y| [real(y)[0] << 16 | real(y)[1] << 8 | real(y)[2]; 64]).collect();
        let mut colours = Colours::new(&[frame.clone()]);
        for y in 0..rows - 4 {
            let mean: f32 = (0..256)
                .map(|n| (n % 64, y + n / 64))
                .map(|(x, y)| {
                    let i = colours.index(frame[y * 64 + x], x, y);
                    colours.pal[i as usize][0] as f32
                })
                .sum::<f32>()
                / 256.0;
            let want = (y..y + 4).map(|y| real(y)[0] as f32).sum::<f32>() / 4.0;
            assert!((mean - want).abs() < 0.6, "row {y} is {mean} and should be {want}");
        }
    }
}
