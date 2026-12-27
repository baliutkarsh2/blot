//! Lets another program direct him, one line of text at a time. It says where the
//! windows and the pointer are and what he should do, and gets back pictures of him
//! with nothing behind them. Made for films.

use blot_core::paint::{Canvas, Painter};
use blot_core::*;
use std::collections::BTreeMap;
use std::io::{BufRead, Write};

struct Actor {
    b: Blot,
    s: Senses,
    heard: Vec<String>,
}

fn senses(w: f32, h: f32, floor: f32) -> Senses {
    Senses {
        unix: 1.0e9,
        hour: 14.0,
        cursor: v(w * 0.5, 0.0),
        screens: vec![Screen { full: Rect::new(0.0, 0.0, w, h), work: Rect::new(0.0, 0.0, w, floor) }],
        ..Default::default()
    }
}

/// Names of more than one word are written with a `_` between them.
fn shape(name: &str) -> &'static Shape {
    shapes::named(&name.replace('_', " ")).unwrap_or_else(|| panic!("nobody is called {name}"))
}

/// Reads orders until there are no more. Every actor has a name and `as NAME`
/// says who is meant. `draw SCALE` answers with one line of facts, then the pixels.
pub fn run() {
    let (mut cast, mut now): (BTreeMap<String, Actor>, String) = (BTreeMap::new(), "him".into());
    let mut set = senses(480.0, 270.0, 250.0);
    let (mut painter, mut c) = (Painter::default(), Canvas::default());
    let mut out = std::io::BufWriter::with_capacity(1 << 20, std::io::stdout().lock());
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let w: Vec<&str> = line.split_whitespace().collect();
        let n = |i: usize| w.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
        let Some(order) = w.first() else { continue };
        match *order {
            "stage" => {
                set = senses(n(1), n(2), n(3));
                cast.clear();
                continue;
            }
            "names" => {
                let all: Vec<&str> = shapes::all().iter().map(|s| s.name).collect();
                writeln!(out, "{}", all.join(",")).unwrap();
                out.flush().unwrap();
                continue;
            }
            // A name, a shape, a seed and where he stands.
            "enter" => {
                let mut mind = Mind::new(n(3) as u64, set.unix);
                mind.joy = 0.9;
                let mut b = Blot::wake(mind, &set);
                b.wear(shape(w[2]));
                b.drop_in(v(n(4), n(5)));
                b.marks.clear();
                now = w[1].into();
                cast.insert(now.clone(), Actor { b, s: set.clone(), heard: Vec::new() });
                continue;
            }
            "hatch" => {
                now = w[1].into();
                cast.insert(now.clone(), Actor { b: Blot::hatch(n(2) as u64, &set), s: set.clone(), heard: Vec::new() });
                continue;
            }
            "as" => {
                now = w[1].into();
                continue;
            }
            "leave" => {
                cast.remove(w[1]);
                continue;
            }
            _ => {}
        }
        let a = cast.get_mut(&now).unwrap_or_else(|| panic!("{now} is not on the stage"));
        match *order {
            // An id, a box and the program, front to back.
            "windows" => {
                a.s.windows = w[1..]
                    .chunks(6)
                    .map(|q| {
                        let f = |i: usize| q[i].parse().unwrap();
                        Win { id: q[0].parse().unwrap(), rect: Rect::new(f(1), f(2), f(3), f(4)), app: q[5].into(), terminal: false }
                    })
                    .collect();
                a.s.focus = a.s.windows.first().map(|w| w.id);
            }
            // A floor of his own, from one side to the other.
            "floor" => a.s.screens = vec![Screen { full: Rect::new(n(1), n(3) - 900.0, n(2), n(3) + 40.0), work: Rect::new(n(1), n(3) - 900.0, n(2), n(3)) }],
            "cursor" => a.s.cursor = v(n(1), n(2)),
            "press" => {
                a.s.button = true;
                a.b.button_down(a.s.cursor);
            }
            "release" => {
                a.s.button = false;
                a.b.button_up();
            }
            "hour" => a.s.hour = n(1),
            "idle" => a.s.idle = n(1),
            "typed" => a.s.typed = true,
            "music" => a.s.music = (w.len() > 2).then(|| Music { beats: n(1), period: n(2), power: n(3) }),
            "do" => a.b.perform(TRICKS.into_iter().find(|t| format!("{t:?}").eq_ignore_ascii_case(w[1])).unwrap()),
            "wear" => a.b.wear(shape(w[1])),
            "turn" => a.b.turn_into(shape(w[1])),
            "near" => a.b.food_near(Some((v(n(2), n(3)), Food::from_name(w[1])))),
            "gone" => a.b.food_near(None),
            "eat" => a.b.eat(Food::from_name(w[1]), n(2) as u64, v(n(3), n(4))),
            "tap" => a.b.tapped(),
            "walk" => a.b.walk_to(n(1)),
            "rest" => a.b.strike(Act::Rest { dur: n(1) }),
            "glare" => a.b.strike(Act::Glare),
            "yawn" => a.b.strike(Act::Yawn),
            "stare" => a.b.strike(Act::Stare),
            "nap" => a.b.nap(),
            "dance" if a.b.act != Act::Dance => a.b.dance(),
            "dance" => {}
            "focus" => a.b.focus(n(1), &a.s.clone()),
            "climb" => a.b.climb(&a.s.clone()),
            "ball" => a.b.take_out_ball(&a.s.clone()),
            "throw" => a.b.throw_ball(v(n(1), n(2)), &a.s.clone()),
            "clean" => a.b.marks.clear(),
            "at" => a.b.drop_in(v(n(1), n(2))),
            "tick" => {
                let dt = n(1);
                a.s.unix += dt as f64;
                a.b.tick(dt, &a.s);
                a.s.typed = false;
                for e in a.b.events() {
                    match e {
                        Event::Sound(s) => a.heard.push(format!("{s:?}:{}", a.b.shape().pitch)),
                        Event::Restore => a.heard.push("Restore:1".into()),
                        Event::Save => {}
                    }
                }
            }
            // The scale, and how much room to leave around him in points.
            "draw" => {
                let (k, room) = (n(1), n(2).max(6.0));
                let shot = a.b.shot();
                let ball = a.b.ball_look();
                let mut r = paint::bounds(&shot);
                if let Some(b) = a.b.ball() {
                    let p = b.shown();
                    r = Rect::new(r.x0.min(p.x - 40.0), r.y0.min(p.y - 40.0), r.x1.max(p.x + 40.0), r.y1.max(p.y + 40.0));
                }
                if let Some(m) = paint::marks_bounds(&a.b.marks) {
                    r = Rect::new(r.x0.min(m.x0), r.y0.min(m.y0), r.x1.max(m.x1), r.y1.max(m.y1));
                }
                let full = a.s.screens[0].full;
                let r = Rect::new((r.x0 - room).max(full.x0 - 80.0), (r.y0 - room).max(full.y0 - 80.0), (r.x1 + room).min(full.x1 + 80.0), (r.y1 + room).min(full.y1 + 80.0));
                let (x, y) = ((r.x0 * k).floor() as i32, (r.y0 * k).floor() as i32);
                let (pw, ph) = (((r.x1 - r.x0) * k).max(1.0) as usize + 1, ((r.y1 - r.y0) * k).max(1.0) as usize + 1);
                c.reset(x, y, pw, ph);
                let marks = a.b.marks.clone();
                painter.draw_marks(&marks, k, &mut c);
                ball.iter().for_each(|b| b.paint_ground(k, &mut c));
                painter.draw_into(&shot, k, &mut c);
                ball.iter().for_each(|b| b.paint(k, &mut c));
                let p = a.b.position();
                let b = paint::bounds(&shot);
                let act = format!("{:?}", a.b.act);
                let act = act.split([' ', '{', '(']).next().unwrap();
                let on = format!("{:?}", a.b.on).replace(' ', "");
                let heard = if a.heard.is_empty() { "-".into() } else { a.heard.join(",") };
                a.heard.clear();
                let undo = a.b.undo_left();
                let ball = a.b.ball().map_or("-".into(), |b| format!("{},{}", b.shown().x, b.shown().y));
                writeln!(out, "{x} {y} {pw} {ph} {} {} {} {} {act} {on} {undo} {heard} {} {ball}", p.x, p.y, b.y0, b.y1, a.b.behind().map_or(-1, |w| w as i64)).unwrap();
                for p in &c.px {
                    out.write_all(&p.to_le_bytes()).unwrap();
                }
                out.flush().unwrap();
            }
            _ => panic!("nobody knows what {line} means"),
        }
    }
}
