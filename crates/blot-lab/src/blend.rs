//! Sheets of mixed creatures. `mix 7` draws a hundred random ones, `mix head Tiger`
//! puts everyone's ears on a tiger, and tail, coat and body work the same way.

use blot_core::mix::{gives, Recipe, ROLES};
use blot_core::*;
use std::path::Path;

use crate::cast::film;
use crate::sheet::{Grid, DARK, LIGHT};

pub fn run(args: &[String]) {
    let first = args.first().map_or("1", |s| s);
    let role = ROLES.iter().position(|r| format!("{r:?}").eq_ignore_ascii_case(first));
    let recipes: Vec<Recipe> = match role {
        Some(r) => {
            let on = args.get(1).map_or("Tiger", |s| s);
            let on = shapes::all().iter().position(|s| s.name.eq_ignore_ascii_case(on)).expect("nobody by that name");
            (0..shapes::all().len()).filter(|i| gives(ROLES[r], *i)).map(|i| Recipe(std::array::from_fn(|k| if k == r { i } else { on }))).collect()
        }
        None => {
            let seed: u32 = first.parse().expect("a number or body, head, tail or coat");
            (0..100).map(|n| Recipe::random(seed * 1000 + n)).collect()
        }
    };
    let cols = 10;
    let mut g = Grid::new((176, 176), cols, recipes.len().div_ceil(cols));
    for (n, r) in recipes.iter().enumerate() {
        let mut f = film(r.shape());
        f.s.cursor = f.b.position() + if n % 3 == 2 { v(-90.0, -10.0) } else { v(-20.0, -20.0) };
        f.run(0.9);
        let at = f.b.position() + v(0.0, -9.0);
        let back = if (n / cols + n) % 2 == 0 { LIGHT } else { DARK };
        let tile = f.frame(1.35, 176, 176, at, back);
        g.put(n, &tile);
        println!("{} {}: {r}, {}", n / cols + 1, n % cols + 1, r.describe());
    }
    std::fs::create_dir_all("out").unwrap();
    g.save(Path::new("out/mix.png"));
}
