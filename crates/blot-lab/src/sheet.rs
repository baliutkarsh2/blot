use blot_core::mind::T;
use blot_core::paint::{Canvas, Painter};
use blot_core::*;
use std::path::Path;

pub fn desk() -> Senses {
    Senses {
        unix: 1.0e9,
        hour: 14.0,
        cursor: v(560.0, 420.0),
        focus: Some(1),
        windows: vec![Win { id: 1, rect: Rect::new(200.0, 400.0, 900.0, 800.0), app: "notes".into(), terminal: false }],
        screens: vec![Screen { full: Rect::new(0.0, 0.0, 1200.0, 960.0), work: Rect::new(0.0, 0.0, 1200.0, 912.0) }],
        ..Default::default()
    }
}

pub struct Film {
    pub s: Senses,
    pub b: Blot,
    pub painter: Painter,
}

impl Film {
    pub fn new() -> Film {
        let mut s = desk();
        let mut mind = Mind::new(5, s.unix);
        mind.joy = 0.9;
        mind.bed = Some(mind::Bed { app: "notes".into(), along: 0.5, x: 500.0 });
        s.cursor = v(800.0, 250.0);
        let b = Blot::wake(mind, &s);
        let mut f = Film { s, b, painter: Painter::default() };
        f.run(4.0);
        f
    }
    pub fn run(&mut self, secs: f32) {
        for _ in 0..(secs * 60.0) as usize {
            self.step();
        }
    }
    pub fn step(&mut self) {
        self.s.unix += 1.0 / 60.0;
        self.b.tick(1.0 / 60.0, &self.s);
        self.b.events();
    }
    /// One picture of the area around it, on a backdrop.
    pub fn frame(&mut self, scale: f32, w: usize, h: usize, center: V2, back: [u8; 3]) -> Vec<[u8; 3]> {
        let mut c = Canvas::default();
        let x = (center.x * scale) as i32 - w as i32 / 2;
        let y = (center.y * scale) as i32 - h as i32 / 2;
        c.reset(x, y, w, h);
        let marks = self.b.marks.clone();
        self.painter.draw_marks(&marks, scale, &mut c);
        let shot = self.b.shot();
        let ball = self.b.ball_look();
        if let Some(ball) = &ball {
            ball.paint_ground(scale, &mut c);
        }
        self.painter.draw_into(&shot, scale, &mut c);
        if let Some(ball) = &ball {
            ball.paint(scale, &mut c);
        }
        c.px.iter()
            .enumerate()
            .map(|(i, p)| {
                let wy = (y + (i / w) as i32) as f32 / scale;
                let wx = (x + (i % w) as i32) as f32 / scale;
                let line = self.s.windows.iter().any(|q| q.rect.contains(v(wx, wy)));
                let shade = if line { 0.88 } else { 1.0 };
                let a = 255 - (p >> 24);
                let ch = |n: u32, b: u8| (((p >> n) & 255) + (b as f32 * shade) as u32 * a / 255).min(255) as u8;
                [ch(16, back[0]), ch(8, back[1]), ch(0, back[2])]
            })
            .collect()
    }
}

pub fn save_png(path: &Path, w: usize, h: usize, px: &[[u8; 3]]) {
    let f = std::fs::File::create(path).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), w as u32, h as u32);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    let mut w = e.write_header().unwrap();
    let flat: Vec<u8> = px.iter().flatten().copied().collect();
    w.write_image_data(&flat).unwrap();
}

pub struct Grid {
    pub cell: (usize, usize),
    pub cols: usize,
    pub rows: usize,
    pub px: Vec<[u8; 3]>,
}

impl Grid {
    pub fn new(cell: (usize, usize), cols: usize, rows: usize) -> Grid {
        Grid { cell, cols, rows, px: vec![[255; 3]; cell.0 * cols * cell.1 * rows] }
    }
    pub fn put(&mut self, n: usize, tile: &[[u8; 3]]) {
        let (cx, cy) = (n % self.cols, n / self.cols);
        for y in 0..self.cell.1 {
            for x in 0..self.cell.0 {
                let to = (cy * self.cell.1 + y) * self.cell.0 * self.cols + cx * self.cell.0 + x;
                self.px[to] = tile[y * self.cell.0 + x];
            }
        }
    }
    pub fn save(&self, path: &Path) {
        save_png(path, self.cell.0 * self.cols, self.cell.1 * self.rows, &self.px);
    }
}

pub const LIGHT: [u8; 3] = [244, 243, 238];
pub const DARK: [u8; 3] = [24, 26, 32];

fn strip(name: &str, out: &Path, secs: f32, back: [u8; 3], setup: impl FnOnce(&mut Film), mut each: impl FnMut(&mut Film, f32)) {
    let mut f = Film::new();
    setup(&mut f);
    let (cols, rows) = (8, 4);
    let n = cols * rows;
    let mut g = Grid::new((200, 200), cols, rows);
    let every = secs / n as f32;
    let mut t = 0.0;
    for i in 0..n {
        while t < every * i as f32 {
            each(&mut f, t);
            f.step();
            t += 1.0 / 60.0;
        }
        let p = f.b.position();
        let tile = f.frame(1.7, 200, 200, p - v(0.0, 8.0), back);
        g.put(i, &tile);
    }
    g.save(&out.join(format!("{name}.png")));
    println!("{name}");
}

pub fn run(args: &[String]) {
    let which = args.first().cloned().unwrap_or("all".into());
    let out = args.get(1).cloned().unwrap_or("out".into());
    let out = Path::new(&out);
    std::fs::create_dir_all(out).unwrap();
    let want = |n: &str| which == "all" || which == n;

    for (i, t) in TRICKS.iter().enumerate().take(T) {
        let name = format!("{t:?}").to_lowercase();
        if want(&name) {
            let back = if i % 2 == 0 { LIGHT } else { DARK };
            strip(&name, out, blot::trick_time(*t) + 0.3, back, |f| f.b.perform(*t), |_, _| {});
        }
    }
    if want("walk") {
        strip("walk", out, 2.4, LIGHT, |f| f.b.walk_to(760.0), |_, _| {});
    }
    if want("sleep") {
        strip("sleep", out, 9.0, DARK, |f| f.b.nap(), |_, _| {});
    }
    if want("peek") {
        strip("peek", out, 8.4, LIGHT, |f| { f.b.try_peek(); }, |_, _| {});
    }
    if want("eat") {
        strip("eat", out, 4.2, LIGHT, |f| {
            let p = f.b.position();
            f.b.eat(Food::Pdf, 3_000_000, p + v(70.0, -40.0));
        }, |_, _| {});
    }
    if want("smell") {
        strip("smell", out, 2.0, DARK, |_| {}, |f, t| {
            let p = f.b.position();
            f.b.food_near(Some((p + v(150.0 - t * 60.0, -30.0), Food::Picture)));
        });
    }
    if want("burp") {
        strip("burp", out, 1.8, LIGHT, |f| f.b.burp(Food::Sheet), |_, _| {});
    }
    if want("fall") {
        strip("fall", out, 3.6, LIGHT, |f| f.s.windows.clear(), |_, _| {});
    }
    if want("pet") {
        strip("pet", out, 2.4, DARK, |_| {}, |f, t| {
            let p = f.b.position();
            f.s.cursor = if t < 1.4 { p + v((t * 14.0).sin() * 16.0, -14.0) } else { v(900.0, 200.0) };
        });
    }
    if want("held") {
        strip("held", out, 3.2, LIGHT, |f| {
            f.s.cursor = f.b.position() - v(0.0, 10.0);
            f.step();
            f.s.button = true;
            let c = f.s.cursor;
            f.b.button_down(c);
        }, |f, t| {
            if t < 1.5 {
                f.s.cursor += v((t * 6.0).cos() * 9.0, if t < 0.5 { -5.0 } else { 0.0 });
            } else if t < 1.62 {
                f.s.cursor += v(22.0, -9.0);
            } else {
                f.s.button = false;
            }
        });
    }
    if want("wall") {
        strip("wall", out, 3.4, LIGHT, |f| {
            f.s.windows.clear();
            f.s.cursor = f.b.position() - v(0.0, 10.0);
            f.step();
            f.s.button = true;
            let c = f.s.cursor;
            f.b.button_down(c);
        }, |f, t| {
            if t < 0.5 {
                f.s.cursor += v(6.0, -5.0);
            } else if t < 0.65 {
                f.s.cursor += v(26.0, -9.0);
            } else {
                f.s.button = false;
            }
        });
    }
    if want("climb") {
        strip("climb", out, 16.0, LIGHT, |f| {
            f.s.windows.clear();
            f.run(5.0);
            let s = f.s.clone();
            f.b.climb(&s);
        }, |_, _| {});
    }
    if want("prints") {
        strip("prints", out, 14.0, LIGHT, |f| {
            let s = f.s.clone();
            f.b.prank(Prank::Prints, &s);
        }, |_, _| {});
    }
    if want("hatch") {
        let s = desk();
        let mut f = Film { b: Blot::hatch(3, &s), s, painter: Painter::default() };
        f.s.windows.clear();
        let mut g = Grid::new((200, 200), 8, 4);
        for i in 0..32 {
            for _ in 0..16 {
                f.step();
            }
            let p = f.b.position();
            let tile = f.frame(1.7, 200, 200, p, LIGHT);
            g.put(i, &tile);
        }
        g.save(&out.join("hatch.png"));
        println!("hatch");
    }
    if want("moods") {
        moods(out);
    }
}

fn moods(out: &Path) {
    let mut g = Grid::new((260, 260), 6, 3);
    let mut n = 0;
    let mut shoot = |f: &mut Film, back: [u8; 3]| {
        let p = f.b.position();
        let tile = f.frame(2.6, 260, 260, p - v(0.0, 8.0), back);
        g.put(n, &tile);
        n += 1;
    };
    for joy in [1.0, 0.5, 0.0] {
        let mut f = Film::new();
        f.b.mind.joy = joy;
        f.b.act = Act::Rest { dur: 60.0 };
        f.run(1.5);
        shoot(&mut f, LIGHT);
        shoot(&mut f, DARK);
    }
    let acts = [Act::Glare, Act::Plot, Act::Stare, Act::Caught, Act::Innocent, Act::Refuse, Act::Hesitate, Act::Yawn];
    for (i, act) in acts.into_iter().enumerate() {
        let mut f = Film::new();
        f.b.act = act;
        f.run(if act == Act::Stare { 5.0 } else { 0.7 });
        shoot(&mut f, if i % 2 == 0 { LIGHT } else { DARK });
    }
    for foods in [&[Food::Picture][..], &[Food::Sheet, Food::Pdf], &[Food::Code, Food::Video, Food::Music], &[Food::Slides, Food::Text]] {
        let mut f = Film::new();
        for k in foods {
            for _ in 0..4 {
                f.b.mind.fed(*k, 1_000_000);
            }
        }
        f.b.mind.joy = 1.0;
        f.b.act = Act::Rest { dur: 60.0 };
        f.run(1.0);
        shoot(&mut f, LIGHT);
    }
    g.save(&out.join("moods.png"));
    println!("moods");
}

/// A fifteen second film touching most of what it does.
pub fn clip(out: &str, name: &str) {
    let out = Path::new(out);
    std::fs::create_dir_all(out).unwrap();
    let mut f = Film::new();
    f.b.wear(shapes::named(name).unwrap_or_else(|| panic!("no shape called {name}")));
    let mut rec = clip::Recorder::default();
    f.s.cursor = v(640.0, 330.0);
    let mut t = 0.0f32;
    while t < clip::SECONDS {
        let hit = |m: f32| t >= m && t - 1.0 / 60.0 < m;
        if hit(0.4) {
            f.b.perform(Trick::Flip);
        }
        if hit(2.0) {
            f.b.perform(Trick::Split);
        }
        if hit(5.0) {
            let p = f.b.position();
            f.b.eat(Food::Picture, 9_000_000, p + v(64.0, -34.0));
        }
        if hit(9.2) {
            f.s.windows.clear();
        }
        if hit(12.4) {
            f.b.perform(Trick::Wave);
        }
        f.step();
        rec.watch(&f.b, 1.0 / 60.0);
        t += 1.0 / 60.0;
    }
    let start = std::time::Instant::now();
    let gif = rec.gif();
    println!("{} frames, {} KB, {:.1}s to make", rec.len(), gif.len() / 1024, start.elapsed().as_secs_f32());
    std::fs::write(out.join(format!("clip-{}.gif", name.to_lowercase())), gif).unwrap();
}

pub fn sounds(out: &str) {
    let out = Path::new(out);
    std::fs::create_dir_all(out).unwrap();
    use Sound::*;
    for s in [Plop, Boing, Slurp, Crunch, Gulp, Burp, Tap, Purr, Aha, Pop] {
        let pcm = sound::samples(s, 3);
        let peak = pcm.iter().map(|x| x.unsigned_abs()).max().unwrap();
        println!("{s:?} {:.2}s peak {:.2}", pcm.len() as f32 / 32000.0, peak as f32 / 32767.0);
        std::fs::write(out.join(format!("{s:?}.wav").to_lowercase()), sound::wav(s, 3)).unwrap();
    }
}

pub fn speed(names: &[String]) {
    let mut f = Film::new();
    for food in [Food::Pdf, Food::Picture, Food::Code] {
        f.b.mind.fed(food, 1_000_000);
    }
    f.b.walk_to(760.0);
    let n = 600;
    let start = std::time::Instant::now();
    for _ in 0..n {
        f.step();
    }
    let think = start.elapsed().as_secs_f32() * 1000.0 / n as f32;
    let mut c = Canvas::default();
    for scale in [1.0, 1.25, 2.0] {
        let shot = f.b.shot();
        let start = std::time::Instant::now();
        for _ in 0..n {
            f.painter.draw(&shot, scale, &mut c);
        }
        let draw = start.elapsed().as_secs_f32() * 1000.0 / n as f32;
        println!("scale {scale}: think {think:.3} ms, draw {draw:.3} ms, {}x{}", c.w, c.h);
    }
    if !names.is_empty() {
        return speed_of(&mut f, names);
    }
    // Every shape at the size of a common laptop screen, slowest first.
    let mut all: Vec<(f32, &str)> = shapes::all()
        .iter()
        .map(|shape| {
            f.b.wear(shape);
            f.step();
            let best = best_draw(&mut f, 1.25, &mut c);
            (best, shape.name)
        })
        .collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mean = all.iter().map(|a| a.0).sum::<f32>() / all.len() as f32;
    println!("shapes at 1.25: mean {mean:.3} ms");
    for (ms, name) in all.iter().take(10) {
        println!("  {ms:.3} ms {name}");
    }
    let ink = all.iter().find(|a| a.1 == "Blot").unwrap().0;
    println!("  {ink:.3} ms Blot");
}

/// The fastest of many single drawings, so other programs matter less.
fn best_draw(f: &mut Film, scale: f32, c: &mut Canvas) -> f32 {
    let shot = f.b.shot();
    let one = |_| {
        let start = std::time::Instant::now();
        f.painter.draw(&shot, scale, c);
        start.elapsed().as_secs_f32() * 1000.0
    };
    (0..200).map(one).fold(f32::MAX, f32::min)
}

/// How many times longer than Blot each takes. The two are drawn in turns, so the
/// answer holds on a busy machine.
fn speed_of(f: &mut Film, names: &[String]) {
    let mut c = Canvas::default();
    for shape in names.iter().filter_map(|n| shapes::named(n)) {
        let times = [1.25, 2.0].map(|scale| times_blot(f, shape, scale, &mut c));
        println!("{:<12} {:.2} times Blot at 1.25, {:.2} at 2", shape.name, times[0], times[1]);
        if std::env::var("PARTS").is_ok() {
            let cut = |change: fn(&mut Shape)| -> &'static Shape {
                let mut s = shape.clone();
                change(&mut s);
                Box::leak(Box::new(s))
            };
            for (what, s) in [
                ("no sails", cut(|s| s.sails.clear())),
                ("no sails, parts, ruff", cut(|s| (s.sails.clear(), s.parts.clear(), s.ruff = None).2)),
                ("no tail either", cut(|s| (s.sails.clear(), s.parts.clear(), s.ruff = None, s.tail = None).3)),
                ("plain coat only", cut(|s| (s.sails.clear(), s.parts.clear(), s.ruff = None, s.tail = None, s.patterns.clear()).4)),
            ] {
                let t = [1.25, 2.0].map(|scale| times_blot(f, s, scale, &mut c));
                println!("    {what:<24} {:.2} {:.2}  {}x{}", t[0], t[1], c.w, c.h);
            }
        }
    }
}

fn times_blot(f: &mut Film, shape: &'static Shape, scale: f32, c: &mut Canvas) -> f32 {
    let mut took = |f: &mut Film, shape: &'static Shape| {
        f.b.wear(shape);
        let shot = f.b.shot();
        let start = std::time::Instant::now();
        f.painter.draw(&shot, scale, c);
        start.elapsed().as_secs_f32()
    };
    let mut all: Vec<f32> = (0..160)
        .map(|_| {
            let ink = took(f, shapes::blot());
            took(f, shape) / ink
        })
        .collect();
    all.sort_by(f32::total_cmp);
    all[all.len() / 2]
}
