//! Pictures of the ball, alone and with somebody to play with.

use crate::sheet::{desk, Film, Grid, DARK, LIGHT};
use blot_core::ball::Ball;
use blot_core::paint::Canvas;
use blot_core::*;
use std::path::Path;

fn over(c: &Canvas, back: impl Fn(V2) -> [u8; 3]) -> Vec<[u8; 3]> {
    let at = |i: usize| v((c.x + (i % c.w) as i32) as f32, (c.y + (i / c.w) as i32) as f32);
    c.px.iter()
        .enumerate()
        .map(|(i, p)| {
            let (a, b) = (255 - (p >> 24), back(at(i)));
            let ch = |n: u32, b: u8| (((p >> n) & 255) + b as u32 * a / 255).min(255) as u8;
            [ch(16, b[0]), ch(8, b[1]), ch(0, b[2])]
        })
        .collect()
}

/// Every side of it, large and at the size it has on a desktop.
fn looks(out: &Path) {
    let s = desk();
    let mut g = Grid::new((180, 180), 8, 4);
    for n in 0..32 {
        let scale = [6.0, 1.5][n / 8 % 2];
        let mut b = Ball::new(v(600.0, 912.0 - ball::SIZE), 1);
        b.let_go(&s);
        for _ in 0..60 {
            b.tick(0.02, &s, None);
        }
        b.show_side(n as f32 * 0.8, (n / 8) as f32 * 1.7 + n as f32 * 0.35);
        let look = b.look();
        let mut c = Canvas::default();
        c.reset((600.0 * scale) as i32 - 90, (901.0 * scale) as i32 - 90, 180, 180);
        look.paint_ground(scale, &mut c);
        look.paint(scale, &mut c);
        let back = if n < 16 { LIGHT } else { DARK };
        g.put(n, &over(&c, |_| back));
    }
    g.save(&out.join("ball.png"));
}

/// One hard throw at a wall and the floor, a picture for every frame.
fn bounce(out: &Path) {
    let s = desk();
    let mut g = Grid::new((150, 150), 10, 5);
    let mut b = Ball::new(v(1100.0, 760.0), 1);
    b.strike(v(900.0, 1100.0), &s);
    for n in 0..50 {
        b.tick(1.0 / 60.0, &s, None);
        let look = b.look();
        let mut c = Canvas::default();
        let at = b.pos * 2.4;
        c.reset(at.x as i32 - 75, at.y as i32 - 75, 150, 150);
        look.paint_ground(2.4, &mut c);
        look.paint(2.4, &mut c);
        let back = if n / 10 % 2 == 0 { LIGHT } else { DARK };
        let wall = |p: V2| if p.y > 912.0 * 2.4 || p.x > 1200.0 * 2.4 { back.map(|x| x / 4 * 3 + 20) } else { back };
        g.put(n, &over(&c, wall));
    }
    g.save(&out.join("bounce.png"));
}

/// One creature at one game, a picture every tenth of a second.
fn film(shape: &'static Shape, game: Game, secs: f32, dark: bool, out: &Path) {
    let mut f = Film::new();
    f.s.windows.clear();
    f.s.cursor = v(420.0, 780.0);
    f.run(3.0);
    f.b.wear(shape);
    f.b.mind.energy = 1.0;
    f.b.mind.play[game as usize] = 1.0e4;
    f.run(0.5);
    f.b.take_out_ball(&f.s.clone());
    let n = (secs * 10.0) as usize;
    let mut g = Grid::new((230, 170), 10, n.div_ceil(10));
    let mut acts = String::new();
    for i in 0..n {
        f.s.idle = 1.0;
        for _ in 0..6 {
            f.step();
        }
        let at = v(f.b.position().x, 912.0 - 48.0);
        g.put(i, &f.frame(1.15, 230, 170, at, if dark { DARK } else { LIGHT }));
        let act = format!("{:?}", f.b.act);
        if !acts.ends_with(&act) {
            acts += &format!(" {i}:{act}");
        }
    }
    let name = format!("play_{}_{game:?}.png", shape.name).to_lowercase().replace(' ', "_");
    g.save(&out.join(&name));
    println!("{name}{acts}");
}

/// Tired after a short game, a picture every third of a second.
fn tired(shape: &'static Shape, dark: bool, out: &Path) {
    let mut f = Film::new();
    f.s.windows.clear();
    f.b.wear(shape);
    f.s.cursor = v(1000.0, 200.0);
    f.run(3.0);
    f.b.take_out_ball(&f.s.clone());
    let mut g = Grid::new((300, 200), 8, 8);
    for i in 0..64 {
        f.s.idle = 1.0;
        for _ in 0..18 {
            f.step();
        }
        if i == 18 {
            f.b.mind.energy = 0.05;
        }
        let p = f.b.position();
        g.put(i, &f.frame(1.1, 300, 200, p - v(0.0, 10.0), if dark { DARK } else { LIGHT }));
    }
    g.save(&out.join(format!("tired_{}.png", shape.name).to_lowercase()));
}

/// Very different bodies. Round, long, hovering, tall and wide.
const CAST: [&str; 9] = ["Blot", "Cat", "Bee", "Ghost", "Penguin", "Frog", "Snail", "Unicorn", "Crab"];

pub fn run(args: &[String]) {
    let which = args.first().map_or("all", |s| s);
    let out = Path::new(args.get(1).map_or("out", |s| s));
    std::fs::create_dir_all(out).unwrap();
    if which == "all" || which == "look" {
        looks(out);
    }
    if which == "all" || which == "bounce" {
        bounce(out);
    }
    if which == "names" {
        for s in shapes::all() {
            println!("{}\t{}\t{}\t{:?}", s.name, s.build.wide, s.hover, s.gait);
        }
    }
    if which == "tired" {
        for (i, name) in ["Blot", "Cat"].iter().enumerate() {
            let shape = shapes::all().iter().find(|s| s.name == *name).unwrap();
            tired(shape, i == 1, out);
        }
    }
    if which == "play" {
        let wanted: Vec<&str> = args.iter().skip(2).map(|s| s.as_str()).collect();
        for (i, name) in CAST.iter().enumerate() {
            if !wanted.is_empty() && !wanted.contains(name) {
                continue;
            }
            let Some(shape) = shapes::all().iter().find(|s| s.name == *name) else { continue };
            for game in Game::ALL {
                film(shape, game, 8.0, i % 2 == 1, out);
            }
        }
    }
}
