//! Flat pieces with a drawn outline. Butterfly wings, tail flukes, shells, manes,
//! antlers and hats. Points are drawn with the root at 0, 0, x away from the body
//! and y up. Writing a point twice makes a sharp corner.

use crate::blot::Shot;
use crate::limb::{beside, catmull, facing, lit, melted, mix, Limb};
use crate::math::*;
use crate::paint::{Canvas, Px};
use crate::shape::{rgb, C3};

#[derive(Clone, Debug, PartialEq)]
pub struct Sail {
    outline: Vec<V2>,
    turn: f32,
    y: f32,
    out: f32,
    tilt: f32,
    size: f32,
    colour: C3,
    edge: Option<(C3, f32)>,
    core: Option<(C3, f32)>,
    band: Option<(C3, f32, f32)>,
    spots: Vec<(f32, f32, f32)>,
    spot_colour: C3,
    spot_middle: Option<C3>,
    veins: Vec<V2>,
    /// How far in from the edge it curves away.
    puff: f32,
    alpha: f32,
    flap: f32,
    loose: f32,
    mood: f32,
    pair: bool,
    /// Always leans towards the tail, whichever way the creature faces.
    trails: bool,
    on_tail: bool,
    /// Goes all the way round, so it stays put when the creature turns.
    round: bool,
    /// Gone while the mouth is wide open.
    shy: bool,
    /// Dangles under it in the air, and is tucked away on the ground.
    hangs: bool,
    pub front: bool,
}

pub fn sail(points: &[(f32, f32)], colour: u32) -> Sail {
    let n = points.len();
    let at = |i: usize| v(points[i % n].0, points[i % n].1);
    let mut outline = Vec::new();
    for i in 0..n {
        let q = [at(i + n - 1), at(i), at(i + 1), at(i + 2)];
        let long = q[1].dist(q[2]);
        if long < 1e-3 {
            continue;
        }
        // Straight stretches need few points and tight bends need more.
        let bend = catmull(&q, 0.5).dist(q[1].lerp(q[2], 0.5)).max(catmull(&q, 0.25).dist(q[1].lerp(q[2], 0.25)));
        let steps = (bend / 0.05).sqrt().ceil().max(long / 14.0).clamp(1.0, 7.0) as usize;
        outline.extend((0..steps).map(|k| catmull(&q, k as f32 / steps as f32)));
    }
    Sail {
        outline,
        turn: 0.0,
        y: 0.0,
        out: 0.0,
        tilt: 0.0,
        size: 1.0,
        colour: rgb(colour),
        edge: None,
        core: None,
        band: None,
        spots: Vec::new(),
        spot_colour: [1.0; 3],
        spot_middle: None,
        veins: Vec::new(),
        puff: 3.0,
        alpha: 1.0,
        flap: 0.0,
        loose: 0.2,
        mood: 0.0,
        pair: false,
        trails: false,
        on_tail: false,
        round: false,
        shy: false,
        hangs: false,
        front: false,
    }
}

impl Sail {
    /// One on each side, `turn` round from the front.
    pub fn pair(mut self, turn: f32, y: f32, out: f32) -> Sail {
        (self.turn, self.y, self.out, self.pair) = (turn, y, out, true);
        self
    }
    /// In the middle.
    pub fn middle(mut self, y: f32) -> Sail {
        self.y = y;
        self
    }
    /// On the side the tail is on.
    pub fn trailing(mut self, x: f32, y: f32) -> Sail {
        (self.out, self.y, self.trails) = (x, y, true);
        self
    }
    /// At the end of the tail, with y pointing the way the tail points.
    pub fn on_tail(mut self) -> Sail {
        self.on_tail = true;
        self
    }
    pub fn round(mut self) -> Sail {
        self.round = true;
        self
    }
    pub fn shy(mut self) -> Sail {
        self.shy = true;
        self
    }
    pub fn hangs(mut self) -> Sail {
        self.hangs = true;
        self
    }
    pub fn in_front(mut self) -> Sail {
        self.front = true;
        self
    }
    pub fn tilt(mut self, a: f32) -> Sail {
        self.tilt = a;
        self
    }
    pub fn size(mut self, k: f32) -> Sail {
        self.size = k;
        self
    }
    /// Another colour along the edge, this wide.
    pub fn edge(mut self, c: u32, w: f32) -> Sail {
        self.edge = Some((rgb(c), w));
        self
    }
    /// Another colour near the root, reaching this far.
    pub fn core(mut self, c: u32, r: f32) -> Sail {
        self.core = Some((rgb(c), r));
        self
    }
    /// Another colour between two heights.
    pub fn band(mut self, c: u32, from: f32, to: f32) -> Sail {
        self.band = Some((rgb(c), from, to));
        self
    }
    pub fn spots(mut self, c: u32, s: &[(f32, f32, f32)]) -> Sail {
        (self.spot_colour, self.spots) = (rgb(c), s.to_vec());
        self
    }
    /// A darker middle for each spot, like the eye on a peacock's feather.
    pub fn spot_middle(mut self, c: u32) -> Sail {
        self.spot_middle = Some(rgb(c));
        self
    }
    /// Darker lines running from the root to these points.
    pub fn veins(mut self, to: &[(f32, f32)]) -> Sail {
        self.veins = to.iter().map(|p| v(p.0, p.1)).collect();
        self
    }
    pub fn puff(mut self, k: f32) -> Sail {
        self.puff = k;
        self
    }
    pub fn clear(mut self, alpha: f32) -> Sail {
        self.alpha = alpha;
        self
    }
    pub fn flap(mut self, k: f32) -> Sail {
        self.flap = k;
        self
    }
    pub fn loose(mut self, k: f32) -> Sail {
        self.loose = k;
        self
    }
    pub fn mood(mut self, k: f32) -> Sail {
        self.mood = k;
        self
    }

    /// Worn on the head, so the eyes show in front of it.
    pub fn is_hat(&self) -> bool {
        self.front && self.round && self.y > 8.0
    }

    /// Where the root is, and which way its own x and y point on the screen.
    fn stand(&self, s: &Shot, tail: Option<&Limb>, side: f32) -> Option<[V2; 3]> {
        let face = facing(s);
        let droop = clamp01((s.pose.curl_a - 0.15) * 1.1) - clamp01(0.15 - s.pose.curl_a) * 0.8;
        let beat = s.beat.sin() * self.flap * lerp(0.14, 1.0, s.air);
        let sway = s.sway.dot(s.frame.ax.norm()) * self.loose * 0.045;
        if self.on_tail {
            let t = tail?;
            let along = (t.p[t.n - 1] - t.p[t.n - 3]).norm();
            let k = self.size * clamp01(s.pose.curl_len * 1.4) * (s.frame.ax.len() * s.frame.ay.len()).sqrt().clamp(0.45, 1.3);
            let across = v(-along.y, along.x) * -s.side;
            let y = along.rotate(self.tilt * s.side);
            return Some([t.p[t.n - 1], across.rotate(self.tilt * s.side) * k, y * k]);
        }
        // Something on its front goes out of sight when it turns its back.
        let shown = if self.front && !self.pair && !self.round { smooth(0.05, 0.45, face.cos()) } else { 1.0 };
        if shown <= 0.0 {
            return None;
        }
        let (x, wide) = if self.pair {
            let sin = (self.turn * side + face).sin();
            let open = sin / self.turn.sin().abs().max(0.2);
            (sin * s.shape.half_width(self.y).max(4.0) * self.out, open.clamp(-1.15, 1.15))
        } else if self.trails {
            (self.out * s.side, s.side)
        } else {
            (if self.round { 0.0 } else { face.sin() * s.shape.half_width(self.y).max(4.0) * 0.8 }, 1.0)
        };
        let a = self.tilt + self.mood * droop + beat * 0.55;
        let wide = wide * shown;
        let size = self.size * if self.hangs { smooth(0.2, 0.9, s.air) } else { 1.0 };
        if size < 0.05 {
            return None;
        }
        let ax = v(a.cos() * wide, -a.sin()) * (size * (1.0 - beat.abs() * 0.55));
        let ay = v(a.sin() * wide, a.cos()) * size;
        let turn = |q: V2| (s.frame.ax * q.x + s.frame.ay * q.y).rotate(sway);
        Some([s.frame.to_world(v(x, self.y)), turn(ax), turn(ay)])
    }

    fn sides(&self) -> &'static [f32] {
        if self.pair {
            &[-1.0, 1.0]
        } else {
            &[1.0]
        }
    }
}

fn tail_of<'a>(s: &Shot, limbs: &'a [Limb]) -> Option<&'a Limb> {
    limbs.first().filter(|_| s.shape.tail.is_some())
}

pub fn sail_bounds(s: &Shot, limbs: &[Limb]) -> Option<Rect> {
    let mut all: Option<Rect> = None;
    for f in &s.shape.sails {
        for side in f.sides() {
            let Some([o, x, y]) = f.stand(s, tail_of(s, limbs), *side) else { continue };
            for q in &f.outline {
                let p = o + x * q.x + y * q.y;
                all.get_or_insert(Rect::empty_at(p)).include(p, 3.0);
            }
        }
    }
    all
}

/// Whether a point is on one of them, or closer than `grip`.
pub fn touches_sail(s: &Shot, limbs: &[Limb], p: V2, grip: f32) -> bool {
    s.shape.sails.iter().any(|f| {
        f.sides().iter().any(|side| {
            let Some([o, x, y]) = f.stand(s, tail_of(s, limbs), *side) else { return false };
            let edge = |i: usize| o + x * f.outline[i].x + y * f.outline[i].y;
            let mut a = edge(f.outline.len() - 1);
            let mut inside = false;
            for i in 0..f.outline.len() {
                let b = edge(i);
                let ab = b - a;
                if (p - a - ab * clamp01((p - a).dot(ab) / ab.dot(ab).max(1e-4))).len() < grip {
                    return true;
                }
                inside ^= (a.y > p.y) != (b.y > p.y) && p.x < ab.x * (p.y - a.y) / ab.y + a.x;
                a = b;
            }
            inside
        })
    })
}

/// `hidden` says which pixels something solid will cover later, by their place
/// among the distances to the body.
pub fn paint_sails(s: &Shot, limbs: &[Limb], pick: fn(&Sail) -> bool, line: C3, scale: f32, hidden: impl Fn(usize) -> bool, out: &mut Canvas) {
    for f in s.shape.sails.iter().filter(|f| pick(f) && !(f.shy && s.pose.gape > 0.12)) {
        for side in f.sides() {
            if let Some(stand) = f.stand(s, tail_of(s, limbs), *side) {
                paint(s, f, stand, line, scale, &hidden, out);
            }
        }
    }
}

const FAR: f32 = 1.0e9;
/// Pixels are measured in blocks this long.
const BLOCK: usize = 8;

/// Squared distance to the outline for every pixel close to it, which piece of the
/// outline that is, and which pixels are inside.
struct Edges {
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
    /// Blocks in a row, which may run a little past its end.
    blocks: usize,
    near: Vec<[f32; BLOCK]>,
    piece: Vec<[u32; BLOCK]>,
    inside: Vec<bool>,
}

impl Edges {
    fn new(edge: &[V2], reach: f32, scale: f32, hidden: &impl Fn(usize) -> bool, out: &Canvas) -> Edges {
        let mut room = Rect::empty_at(edge[0]);
        edge.iter().for_each(|p| room.include(*p, 2.0));
        let k = 1.0 / scale;
        let col = |x: f32| ((x * scale).floor() as i32 - out.x).clamp(0, out.w as i32) as usize;
        let row = |y: f32| ((y * scale).floor() as i32 - out.y).clamp(0, out.h as i32) as usize;
        let (x0, y0) = (col(room.x0), row(room.y0));
        let (w, h) = (col(room.x1 + k) - x0, row(room.y1 + k) - y0);
        let blocks = w.div_ceil(BLOCK);
        let size = blocks * h;
        let mut e = Edges { x0, y0, w, h, blocks, near: vec![[FAR; BLOCK]; size], piece: vec![[0; BLOCK]; size], inside: vec![false; w * h] };
        if w * h == 0 {
            return e;
        }
        let left = (x0 as i32 + out.x) as f32 + 0.5;
        let across: Vec<[f32; BLOCK]> = (0..blocks).map(|b| std::array::from_fn(|n| (left + (b * BLOCK + n) as f32) * k)).collect();
        let shown = |x: usize, y: usize| !hidden(beside(out.w, x, y));
        let open: Vec<bool> = (y0..y0 + h).flat_map(|y| (0..blocks).map(move |b| (x0 + b * BLOCK..(x0 + (b + 1) * BLOCK).min(out.w)).any(|x| shown(x, y)))).collect();
        // The block a place is in, or the nearest one.
        let block = |x: f32| (((x * scale - left) * (1.0 / BLOCK as f32)).max(0.0) as usize).min(blocks);
        let mut a = edge[edge.len() - 1];
        for (n, &b) in edge.iter().enumerate() {
            let ab = b - a;
            let long = 1.0 / ab.dot(ab).max(1e-4);
            let steep = if ab.y.abs() < 1e-3 { 0.0 } else { 1.0 / ab.y };
            for y in row(a.y.min(b.y) - reach).max(y0)..row(a.y.max(b.y) + reach + k).min(y0 + h) {
                let wy = ((y as i32 + out.y) as f32 + 0.5) * k - a.y;
                // Only the stretch of this row that the piece can reach.
                let (p, q) = if steep == 0.0 { (0.0, 1.0) } else { (clamp01((wy - reach) * steep), clamp01((wy + reach) * steep)) };
                let (p, q) = (a.x + ab.x * p, a.x + ab.x * q);
                let (from, to) = (block(p.min(q) - reach - k), (block(p.max(q) + reach + k) + 1).min(blocks));
                for b in from..to {
                    let at = (y - y0) * blocks + b;
                    if !open[at] {
                        continue;
                    }
                    let (near, piece, px) = (&mut e.near[at], &mut e.piece[at], &across[b]);
                    for i in 0..BLOCK {
                        let wx = px[i] - a.x;
                        let u = ((wx * ab.x + wy * ab.y) * long).max(0.0).min(1.0);
                        let (ox, oy) = (wx - ab.x * u, wy - ab.y * u);
                        let d = ox * ox + oy * oy;
                        let closer = d < near[i];
                        near[i] = if closer { d } else { near[i] };
                        piece[i] = if closer { n as u32 } else { piece[i] };
                    }
                }
            }
            // Everything to the right of a crossing swaps sides.
            for y in row(a.y.min(b.y) - k).max(y0)..row(a.y.max(b.y) + k + k).min(y0 + h) {
                let py = ((y as i32 + out.y) as f32 + 0.5) * k;
                if (a.y > py) != (b.y > py) {
                    let x = ((ab.x * (py - a.y) / ab.y + a.x) * scale - 0.5).ceil() as i32 - out.x - x0 as i32;
                    if x < w as i32 {
                        e.inside[(y - y0) * w + x.max(0) as usize] ^= true;
                    }
                }
            }
            a = b;
        }
        for line in e.inside.chunks_mut(w.max(1)) {
            let mut on = false;
            for slot in line {
                on ^= *slot;
                *slot = on;
            }
        }
        e
    }

    /// Every pixel in it. Its column and row, the squared distance, the nearest
    /// piece and whether it is inside.
    fn pixels(&self) -> impl Iterator<Item = (usize, usize, f32, usize, bool)> + '_ {
        (0..self.h).flat_map(move |y| {
            let (near, piece) = (self.near[y * self.blocks..].as_flattened(), self.piece[y * self.blocks..].as_flattened());
            let inside = &self.inside[y * self.w..][..self.w];
            let row = inside.iter().zip(near).zip(piece).enumerate();
            row.map(move |(x, ((inside, near), piece))| (self.x0 + x, self.y0 + y, *near, *piece as usize, *inside))
        })
    }
}

fn paint(s: &Shot, f: &Sail, [o, x, y]: [V2; 3], line: C3, scale: f32, hidden: &impl Fn(usize) -> bool, out: &mut Canvas) {
    let det = x.x * y.y - x.y * y.x;
    if det.abs() < 1e-3 {
        return;
    }
    let edge: Vec<V2> = f.outline.iter().map(|q| o + x * q.x + y * q.y).collect();
    let size = det.abs().sqrt();
    // Further in than this, nothing depends on the distance.
    let reach = (f.puff.max(f.edge.map_or(0.0, |e| e.1 + 0.6)) * size).max(2.0) + 0.1;
    let edges = Edges::new(&edge, reach, scale, hidden, out);
    for (col, row, near, piece, inside) in edges.pixels() {
        if !inside && near > 4.0 || hidden(beside(out.w, col, row)) {
            continue;
        }
        let i = row * out.w + col;
        let far = near.min(reach * reach).sqrt();
        let d = if inside { -far } else { far };
        let halo = clamp01(1.55 - d) * clamp01(d * scale + 1.0) * 0.62 * lerp(0.6, 1.0, f.alpha);
        if halo > 0.0 {
            Px::flat(line, halo).onto(&mut out.px[i]);
        }
        let cov = clamp01(0.5 - d * scale) * f.alpha;
        if cov <= 0.0 {
            continue;
        }
        let p = v((col as i32 + out.x) as f32 + 0.5, (row as i32 + out.y) as f32 + 0.5) * (1.0 / scale);
        let w = p - o;
        let q = v((w.x * y.y - w.y * y.x) / det, (x.x * w.y - x.y * w.x) / det);
        let k = 1.0 - clamp01(-d / (f.puff * size).max(0.5));
        let mut normal = V2::ZERO;
        if k > 0.0 {
            let (a, b) = (edge[(piece + edge.len() - 1) % edge.len()], edge[piece]);
            let ab = b - a;
            let off = p - a - ab * clamp01((p - a).dot(ab) / ab.dot(ab).max(1e-4));
            normal = off.norm() * (if inside { -1.0 } else { 1.0 } * k * k.sqrt() * 0.85);
        }
        let nz = (1.0 - normal.dot(normal).min(0.97)).sqrt();
        let c = lit(melted(s, f.dye(q, d, size, scale)), normal.x, normal.y, nz, s.shape.gloss);
        Px::flat(c, cov).onto(&mut out.px[i]);
    }
}

impl Sail {
    /// The colour at a spot on it. `d` is how far outside the edge that is.
    fn dye(&self, q: V2, d: f32, size: f32, scale: f32) -> C3 {
        let mut c = self.colour;
        if let Some((k, r)) = self.core {
            c = mix(k, c, smooth(r * 0.55, r, q.len()));
        }
        if let Some((k, from, to)) = self.band {
            c = mix(c, k, smooth(from - 0.5, from + 0.5, q.y) * smooth(to + 0.5, to - 0.5, q.y));
        }
        for to in &self.veins {
            let u = clamp01(q.dot(*to) / to.dot(*to));
            let off = (q - *to * u).len() * size;
            if off > 1.1 {
                continue;
            }
            c = mix(c, c.map(|k| k * 0.62), (1.0 - smooth(0.25, 1.1, off)) * 0.75);
        }
        if let Some((k, wide)) = self.edge {
            c = mix(c, k, smooth(-wide - 0.6, -wide + 0.6, d / size));
        }
        for (x, y, r) in &self.spots {
            let off = (q - v(*x, *y)).len();
            if off > r + 1.0 / (size * scale) {
                continue;
            }
            c = mix(c, self.spot_colour, clamp01(0.5 - (off - r) * size * scale));
            if let Some(m) = self.spot_middle {
                c = mix(c, m, clamp01(0.5 - (off - r * 0.55) * size * scale));
            }
        }
        c
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Held {
    Pair,
    Trails,
    Middle,
    OnTail,
}

/// What the mixer needs to put one on another body.
impl Sail {
    pub fn held(&self) -> Held {
        match (self.on_tail, self.pair, self.trails) {
            (true, ..) => Held::OnTail,
            (_, true, _) => Held::Pair,
            (_, _, true) => Held::Trails,
            _ => Held::Middle,
        }
    }
    pub fn is_wing(&self) -> bool {
        self.pair && !self.front && (self.flap > 0.6 || self.alpha < 1.0)
    }
    /// Part of the face or the clothes, or hanging under it.
    pub fn is_own(&self) -> bool {
        self.shy || self.hangs
    }
    pub fn height(&self) -> f32 {
        self.y
    }
    /// How far it reaches from its root to either side.
    pub fn span(&self) -> f32 {
        self.outline.iter().map(|p| p.x.abs()).fold(0.0, f32::max) * self.size
    }
    /// At another height, with its distance from the middle and its size times these.
    pub fn moved(mut self, y: f32, out: f32, size: f32) -> Sail {
        (self.y, self.out, self.size) = (y, self.out * out, self.size * size);
        self
    }
    pub fn dyed(mut self, dye: impl Fn(C3) -> C3) -> Sail {
        self.colour = dye(self.colour);
        self.spot_colour = dye(self.spot_colour);
        self.spot_middle = self.spot_middle.map(&dye);
        self.edge = self.edge.map(|e| (dye(e.0), e.1));
        self.core = self.core.map(|e| (dye(e.0), e.1));
        self.band = self.band.map(|e| (dye(e.0), e.1, e.2));
        self
    }
}
