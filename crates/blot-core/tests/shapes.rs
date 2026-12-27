use blot_core::paint::{Canvas, Painter};
use blot_core::*;

#[test]
fn every_name_is_used_once() {
    let mut names: Vec<_> = shapes::all().iter().map(|s| s.name.to_lowercase()).collect();
    let n = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), n);
}

#[test]
fn nothing_is_cut_off_at_the_edge() {
    let s = Senses::default();
    for shape in shapes::all() {
        let mut b = Blot::hatch(1, &s);
        b.wear(shape);
        let (mut painter, mut c) = (Painter::default(), Canvas::default());
        for frame in 0..240 {
            b.tick(1.0 / 60.0, &s);
            if frame % 60 != 59 {
                continue;
            }
            painter.draw(&b.shot(), 1.25, &mut c);
            let solid = |p: u32| p >> 24 > 128;
            let sides = (0..c.h).any(|y| solid(c.px[y * c.w]) || solid(c.px[y * c.w + c.w - 1]));
            let ends = (0..c.w).any(|x| solid(c.px[x]) || solid(c.px[(c.h - 1) * c.w + x]));
            assert!(!sides && !ends, "{} is cut off", shape.name);
        }
    }
}

#[test]
fn drawing_only_a_corner_never_fails() {
    let s = Senses::default();
    for shape in shapes::all() {
        let mut b = Blot::hatch(1, &s);
        b.wear(shape);
        b.tick(1.0 / 60.0, &s);
        let (mut painter, mut c) = (Painter::default(), Canvas::default());
        let shot = b.shot();
        painter.draw(&shot, 1.25, &mut c);
        let (x, y, w, h) = (c.x, c.y, c.w as i32, c.h as i32);
        for (dx, dy) in [(0, 0), (w - 8, 0), (0, h - 8), (w - 8, h - 8), (-60, 0), (w + 20, h + 20)] {
            c.reset(x + dx, y + dy, 24, 24);
            painter.draw_into(&shot, 1.25, &mut c);
        }
    }
}
