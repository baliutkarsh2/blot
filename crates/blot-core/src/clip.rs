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
            self.past.push_back(Moment { shot: b.shot(), marks: b.marks.clone() });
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
            painter.draw_into(&m.shot, ZOOM, &mut canvas);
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

fn palette(frames: &[Vec<u32>]) -> Vec<[u8; 3]> {
    let mut count = vec![0u32; 1 << 15];
    for f in frames.iter().step_by((frames.len() / 24).max(1)) {
        for p in f.iter().step_by(3) {
            let k = (p >> 19 & 31) << 10 | (p >> 11 & 31) << 5 | (p >> 3 & 31);
            count[k as usize] += 1;
        }
    }
    let all: Vec<([u8; 3], u32)> = count
        .iter()
        .enumerate()
        .filter(|(_, n)| **n > 0)
        .map(|(k, n)| ([(k >> 10 & 31) as u8, (k >> 5 & 31) as u8, (k & 31) as u8], (*n as f32).sqrt() as u32 + 1))
        .collect();
    let mut boxes = vec![all];
    while boxes.len() < 254 {
        let spread = |b: &Vec<([u8; 3], u32)>| {
            (0..3)
                .map(|c| {
                    let lo = b.iter().map(|x| x.0[c]).min().unwrap_or(0);
                    let hi = b.iter().map(|x| x.0[c]).max().unwrap_or(0);
                    (hi - lo, c)
                })
                .max()
                .unwrap()
        };
        let Some((i, c)) = boxes
            .iter()
            .enumerate()
            .filter(|(_, b)| b.len() > 1)
            .max_by_key(|(_, b)| spread(b).0 as u64 * 64 + b.iter().map(|x| x.1 as u64).sum::<u64>() / 8)
            .map(|(i, b)| (i, spread(b).1))
        else {
            break;
        };
        let mut b = boxes.swap_remove(i);
        b.sort_by_key(|x| x.0[c]);
        let half: u32 = b.iter().map(|x| x.1).sum::<u32>() / 2;
        let mut seen = 0;
        let cut = b.iter().position(|x| { seen += x.1; seen >= half }).unwrap_or(0).clamp(0, b.len() - 2) + 1;
        let rest = b.split_off(cut);
        boxes.push(b);
        boxes.push(rest);
    }
    let mut out: Vec<[u8; 3]> = boxes
        .iter()
        .map(|b| {
            let n: u32 = b.iter().map(|x| x.1).sum::<u32>().max(1);
            let mean = |c: usize| (b.iter().map(|x| x.0[c] as u32 * x.1).sum::<u32>() / n * 255 / 31) as u8;
            [mean(0), mean(1), mean(2)]
        })
        .collect();
    out.push(PAPER);
    out
}

fn encode(frames: &[Vec<u32>], w: usize, h: usize) -> Vec<u8> {
    const CLEAR: u8 = 255;
    let mut pal = palette(frames);
    pal.resize(256, [0; 3]);
    let mut near = vec![u16::MAX; 1 << 18];
    let mut index = |p: u32| -> u8 {
        let k = ((p >> 18 & 63) << 12 | (p >> 10 & 63) << 6 | (p >> 2 & 63)) as usize;
        if near[k] == u16::MAX {
            let c = [(p >> 16 & 255) as i32, (p >> 8 & 255) as i32, (p & 255) as i32];
            let best = (0..255)
                .min_by_key(|i| {
                    let q = pal[*i];
                    (0..3).map(|n| (c[n] - q[n] as i32).pow(2)).sum::<i32>()
                })
                .unwrap();
            near[k] = best as u16;
        }
        near[k] as u8
    };

    let mut out = Vec::new();
    out.extend(b"GIF89a");
    out.extend((w as u16).to_le_bytes());
    out.extend((h as u16).to_le_bytes());
    out.extend([0xF7, 0, 0]);
    pal.iter().for_each(|c| out.extend(c));
    out.extend(b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\x00\x00\x00");

    let mut last: Vec<u8> = Vec::new();
    for f in frames {
        let now: Vec<u8> = f.iter().map(|p| index(*p)).collect();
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
