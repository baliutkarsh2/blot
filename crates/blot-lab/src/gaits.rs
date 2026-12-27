//! Film strips of how shapes move, one row each.

use blot_core::*;
use std::path::Path;

use crate::sheet::{Film, Grid, DARK, LIGHT};

const COLS: usize = 16;

/// `gaits walk fox bunny` or `gaits turn cat dragon`. Each row is one shape.
pub fn run(args: &[String]) {
    let out = Path::new("out");
    std::fs::create_dir_all(out).unwrap();
    let what = args.first().map_or("walk", |s| s);
    let named: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    let names = if named.is_empty() { vec!["Blot", "Duck", "Bunny", "Snail", "Bee", "Phoenix"] } else { named };
    let (secs, wide) = match what {
        "turn" => (1.9, 150),
        "sleep" => (5.0, 150),
        "prints" => (9.0, 260),
        _ => (1.1, 150),
    };
    let mut g = Grid::new((wide, 150), COLS, names.len());
    for (row, name) in names.iter().enumerate() {
        let shape = shapes::named(name).unwrap_or_else(|| panic!("no shape called {name}"));
        let mut f = Film::new();
        // For a change of shape, each row starts as whoever the row above became.
        match (what, row) {
            ("turn", 0) => {}
            ("turn", _) => f.b.wear(shapes::named(names[row - 1]).unwrap()),
            _ => f.b.wear(shape),
        }
        f.run(1.5);
        match what {
            "turn" => f.b.turn_into(shape),
            "sleep" => f.b.nap(),
            "prints" => {
                let s = f.s.clone();
                f.b.prank(Prank::Prints, &s);
                while !matches!(f.b.act, Act::Cross { .. }) {
                    f.step();
                }
            }
            _ => {
                f.b.walk_to(840.0);
                f.run(1.0);
            }
        }
        // The camera stands still for a walk, so the path can be judged too.
        let mut at = f.b.position();
        let steps = (secs * 60.0) as usize / COLS;
        for i in 0..COLS {
            let p = f.b.position();
            at = if what == "walk" { v(p.x, at.y) } else { p };
            let tile = f.frame(1.35, wide, 150, at + v(0.0, -8.0), if row % 2 == 0 { LIGHT } else { DARK });
            g.put(row * COLS + i, &tile);
            f.run(steps as f32 / 60.0 + 0.001);
        }
    }
    g.save(&out.join(format!("gaits-{what}.png")));
}
