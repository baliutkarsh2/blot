//! Film strips of Blot keeping someone company, one row for each creature.

use blot_core::*;
use std::path::Path;

use crate::sheet::{Film, Grid, DARK, LIGHT};

const CAST: [&str; 12] =
    ["Blot", "Cat", "Snail", "Bee", "Ghost", "Octopus", "Elephant", "Dragon", "Penguin", "Robot", "Jellyfish", "Bunny"];

/// `company dance 118 fox bunny`, `company focus`, `company cheer`, `company type 6`.
/// `FROM`, `EVERY` and `COLS` choose which moments are shown.
pub fn run(args: &[String]) {
    let out = Path::new("out");
    std::fs::create_dir_all(out).unwrap();
    let what = args.first().map_or("dance", |s| s);
    let number: f32 = args.get(1).and_then(|n| n.parse().ok()).unwrap_or(116.0);
    let named: Vec<&str> = args.iter().skip(1).filter(|n| n.parse::<f32>().is_err()).map(String::as_str).collect();
    let steps = what == "steps";
    let names = if steps { vec![*named.first().unwrap_or(&"Blot"); blot::dance::MOVES] } else if named.is_empty() { CAST.to_vec() } else { named };
    let what = if steps { "dance" } else { what };
    let set = |key: &str, usual: f32| std::env::var(key).ok().and_then(|x| x.parse().ok()).unwrap_or(usual);
    let period = 60.0 / number.max(1.0);
    let (from, every) = match what {
        "dance" => (4.0 * period, period / 4.0),
        "type" => (4.0, 1.0 / 24.0),
        "cheer" => (0.0, 0.3),
        _ => (0.0, 0.25),
    };
    let (from, every, cols) = (set("FROM", from), set("EVERY", every), set("COLS", 16.0) as usize);
    let (wide, high) = if what == "dance" { (130, 140) } else { (170, 140) };
    let big = set("BIG", 1.0);
    let (wide, high) = ((wide as f32 * big) as usize, (high as f32 * big) as usize);
    let mut g = Grid::new((wide, high), cols, names.len());
    for (row, name) in names.iter().enumerate() {
        let shape = shapes::named(name).unwrap_or_else(|| panic!("no shape called {name}"));
        let mut f = Film::new();
        f.b.wear(shape);
        f.b.mind.seed = 5 + row as u64 + set("SEED", 0.0) as u64;
        f.b.act = Act::Rest { dur: 60.0 };
        f.s.cursor = v(500.0, 130.0);
        f.run(1.5);
        let mut music = Music { beats: 0.0, period, power: set("POWER", 0.7) };
        match what {
            "dance" if steps => f.b.rehearse(Some(row)),
            "dance" => f.b.dance(),
            "focus" => f.b.focus(set("LONG", 1500.0), &f.s.clone()),
            "cheer" => {
                f.b.focus(9.0, &f.s.clone());
                while f.b.act != Act::Cheer {
                    f.step();
                }
            }
            _ => {}
        }
        if what == "type" {
            f.s.cursor = v(800.0, 250.0);
        }
        let at = f.b.position();
        let mut t = 0.0;
        let mut keys = 0.0;
        let mut shown = 0;
        let mut side = 0.0;
        while shown < cols {
            if t + 1e-4 >= from + shown as f32 * every {
                let center = if what == "dance" || what == "type" { v(at.x, at.y - 14.0) } else { v(at.x + f.b.shot().pot.map_or(side, |p| p.dx) * 0.42, at.y - set("UP", 14.0)) };
                side = f.b.shot().pot.map_or(side, |p| p.dx);
                let tile = f.frame(1.35 * big, wide, high, center, if row % 2 == 0 { LIGHT } else { DARK });
                g.put(row * cols + shown, &tile);
                shown += 1;
                continue;
            }
            if what == "dance" {
                music = music.later(1.0 / 60.0);
                f.s.music = (t < set("STOP", 1e9)).then_some(music);
            }
            if what == "type" {
                keys += number.min(30.0) / 60.0;
                f.s.typed = keys >= 1.0;
                keys = keys.fract();
            }
            f.step();
            t += 1.0 / 60.0;
        }
        println!("{name} ends with {:?}", f.b.act);
    }
    let file = out.join(format!("company-{}{}.png", if steps { "steps" } else { what }, std::env::var("NAME").map_or(String::new(), |n| format!("-{n}"))));
    g.save(&file);
    println!("{}", file.display());
}
