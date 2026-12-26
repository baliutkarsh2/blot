//! Draws the app icon from the creature itself, so the two always match.

use blot_core::paint::{bounds, Canvas, Painter};
use blot_core::*;
use std::path::Path;

use crate::sheet::Film;

const SIZES: [usize; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

/// One picture as unmultiplied RGBA rows, top first.
fn portrait(size: usize) -> Vec<[u8; 4]> {
    let mut f = Film::new();
    f.b.mind.joy = 1.0;
    f.s.cursor = f.b.position() + v(4.0, -6.0);
    f.run(0.8);
    let mut pose = f.b.shot().pose;
    (pose.turn, pose.look_x, pose.look_y, pose.lean, pose.bend) = (-0.22, -0.1, -0.12, 0.0, 0.0);
    (pose.curl_a, pose.curl_k, pose.curl_len) = (-0.10, 0.60, 1.15);
    (pose.smile, pose.mouth, pose.open, pose.squint) = (1.0, 1.0, 1.0, 0.0);
    for _ in 0..240 {
        f.b.body.step(&pose, 1.0 / 60.0);
    }
    let mut shot = f.b.shot();
    shot.pose = pose;
    shot.yaw = -0.22;
    shot.shadow = 0.0;
    if size <= 32 {
        // Small sizes keep only what can still be seen.
        shot.pose.eye *= 1.06;
        shot.pose.pupil *= 0.9;
        shot.pose.mouth = 0.0;
        shot.pose.smile = 0.0;
    }
    let r = bounds(&shot);
    let side = (r.x1 - r.x0).max(r.y1 - r.y0) - 2.0;
    let over = if size < 64 { 8 } else { 3 };
    let big = size * over;
    let scale = big as f32 / side;
    let c = v(r.x0 + r.x1, r.y0 + r.y1) * 0.5 * scale;
    let mut canvas = Canvas::default();
    canvas.reset((c.x - big as f32 / 2.0) as i32, (c.y - big as f32 / 2.0) as i32, big, big);
    Painter::default().draw_into(&shot, scale, &mut canvas);
    let mut out = Vec::with_capacity(size * size);
    for y in 0..size {
        for x in 0..size {
            let mut sum = [0u32; 4];
            for j in 0..over {
                for i in 0..over {
                    let p = canvas.px[(y * over + j) * big + x * over + i];
                    for (k, s) in sum.iter_mut().enumerate() {
                        *s += p >> (24 - 8 * k) & 255;
                    }
                }
            }
            let a = sum[0].max(1);
            let ch = |k: usize| (sum[k] * 255 / a).min(255) as u8;
            out.push([ch(1), ch(2), ch(3), (sum[0] / (over * over) as u32) as u8]);
        }
    }
    out
}

fn png(size: usize, px: &[[u8; 4]]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, size as u32, size as u32);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    let mut w = e.write_header().unwrap();
    w.write_image_data(px.as_flattened()).unwrap();
    w.finish().unwrap();
    out
}

fn bitmap(size: usize, px: &[[u8; 4]]) -> Vec<u8> {
    let mask = size.div_ceil(32) * 4 * size;
    let mut b = Vec::new();
    b.extend(40u32.to_le_bytes());
    b.extend((size as i32).to_le_bytes());
    b.extend((size as i32 * 2).to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(32u16.to_le_bytes());
    b.extend([0u8; 24]);
    for row in px.chunks(size).rev() {
        for p in row {
            b.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    b.resize(b.len() + mask, 0);
    b
}

pub fn run(folder: &str) {
    let out = Path::new(folder);
    std::fs::create_dir_all(out).unwrap();
    let pictures: Vec<(usize, Vec<u8>)> = SIZES
        .iter()
        .map(|&n| {
            let px = portrait(n);
            (n, if n == 256 { png(n, &px) } else { bitmap(n, &px) })
        })
        .collect();
    let mut ico = vec![0, 0, 1, 0, SIZES.len() as u8, 0];
    let mut at = 6 + 16 * SIZES.len();
    for (n, data) in &pictures {
        ico.extend([*n as u8, *n as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((data.len() as u32).to_le_bytes());
        ico.extend((at as u32).to_le_bytes());
        at += data.len();
    }
    pictures.iter().for_each(|(_, d)| ico.extend(d));
    std::fs::write(out.join("blot.ico"), ico).unwrap();
    std::fs::write(out.join("blot.png"), png(512, &portrait(512))).unwrap();
}
