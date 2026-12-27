//! Pictures of every shape, to judge them side by side.

use blot_core::*;
use std::path::Path;

use crate::sheet::{Film, Grid, DARK, LIGHT};

pub fn film(shape: &'static Shape) -> Film {
    let mut f = Film::new();
    f.b.wear(shape);
    f.run(1.2);
    f
}

/// `shapes` draws everyone, `shapes farm` one pack from close up, and
/// `shapes fox tiger` draws those in many moments.
pub fn run(names: &[String]) {
    let out = Path::new("out");
    std::fs::create_dir_all(out).unwrap();
    if names.is_empty() {
        everyone(&out.join("shapes.png"));
        return;
    }
    if let Some(pack) = PACKS.iter().find(|p| p.name().eq_ignore_ascii_case(&names[0])) {
        close_up(*pack, &out.join("pack.png"));
        return;
    }
    let picked: Vec<_> = names.iter().map(|n| shapes::named(n).unwrap_or_else(|| panic!("no shape called {n}"))).collect();
    let mut g = Grid::new((190, 190), 9, picked.len());
    for (row, shape) in picked.iter().enumerate() {
        moments(&mut g, row * 9, shape);
    }
    g.save(&out.join("moments.png"));
}

fn everyone(path: &Path) {
    let all = shapes::all();
    let cols = 10;
    let mut g = Grid::new((176, 176), cols, all.len().div_ceil(cols));
    for (n, shape) in all.iter().enumerate() {
        let mut f = film(shape);
        f.s.cursor = f.b.position() + v(-30.0, -20.0);
        f.run(0.6);
        let at = f.b.position() + v(0.0, -9.0);
        let back = if (n / cols + n) % 2 == 0 { LIGHT } else { DARK };
        let tile = f.frame(1.5, 176, 176, at, back);
        g.put(n, &tile);
    }
    g.save(path);
}

fn close_up(pack: Pack, path: &Path) {
    let all: Vec<_> = shapes::all().iter().filter(|s| s.pack == pack).collect();
    let mut g = Grid::new((300, 280), 6, all.len().div_ceil(6));
    for (n, shape) in all.iter().enumerate() {
        let mut f = film(shape);
        f.s.cursor = f.b.position() + v(if n % 3 == 0 { 2.0 } else { -40.0 }, -14.0);
        f.run(0.6);
        let at = f.b.position() + v(0.0, -8.0);
        let tile = f.frame(2.6, 300, 280, at, if (n / 6 + n) % 2 == 0 { LIGHT } else { DARK });
        g.put(n, &tile);
    }
    g.save(path);
}

fn moments(g: &mut Grid, from: usize, shape: &'static Shape) {
    let mut shoot = |n: usize, f: &mut Film| {
        let at = f.b.position() + v(0.0, -8.0);
        let back = if n % 2 == 0 { LIGHT } else { DARK };
        let tile = f.frame(1.6, 190, 190, at, back);
        g.put(from + n, &tile);
    };
    let mut f = film(shape);
    f.s.cursor = f.b.position() + v(3.0, -4.0);
    f.run(0.7);
    shoot(0, &mut f);
    let mut f = film(shape);
    f.b.walk_to(760.0);
    f.run(2.2);
    shoot(1, &mut f);
    let mut f = film(shape);
    f.b.mind.joy = 0.0;
    f.run(1.4);
    shoot(2, &mut f);
    let mut f = film(shape);
    f.b.eat(Food::Pdf, 2_000_000, f.b.position() + v(60.0, -40.0));
    f.run(0.6);
    shoot(3, &mut f);
    let mut f = film(shape);
    f.b.nap();
    f.run(5.0);
    shoot(4, &mut f);
    for (n, trick, t) in [(5, Trick::Spin, 0.45), (6, Trick::Puddle, 0.85), (7, Trick::Hop, 0.62)] {
        let mut f = film(shape);
        f.b.perform(trick);
        f.run(t);
        shoot(n, &mut f);
    }
    let mut f = film(shape);
    f.s.windows.clear();
    f.run(0.75);
    shoot(8, &mut f);
}
