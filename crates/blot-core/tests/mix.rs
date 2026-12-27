//! Creatures made out of other creatures.

use blot_core::math::Rng;
use blot_core::mix::{Recipe, Role, ROLES};
use blot_core::paint::{Canvas, Painter};
use blot_core::*;

fn everyone() -> std::ops::Range<usize> {
    0..shapes::all().len()
}

/// Lets it live for a moment and gives back its last picture.
fn picture(shape: &'static Shape, ticks: usize, tricks: &[mind::Trick]) -> Canvas {
    let s = Senses::default();
    let mut b = Blot::wake(Mind::new(1, s.unix), &s);
    b.wear(shape);
    b.act = Act::Rest { dur: 60.0 };
    let (mut painter, mut c) = (Painter::default(), Canvas::default());
    let mut look = |b: &Blot| {
        painter.draw(&b.shot(), 1.0, &mut c);
        let solid = |p: u32| p >> 24 > 128;
        let sides = (0..c.h).any(|y| solid(c.px[y * c.w]) || solid(c.px[y * c.w + c.w - 1]));
        let ends = (0..c.w).any(|x| solid(c.px[x]) || solid(c.px[(c.h - 1) * c.w + x]));
        assert!(!sides && !ends, "{} is cut off", shape.name);
        assert!(c.px.iter().filter(|p| solid(**p)).count() > 900, "{} cannot be seen", shape.name);
    };
    for _ in 0..ticks {
        b.tick(1.0 / 60.0, &s);
    }
    look(&b);
    for t in tricks {
        b.perform(*t);
        for _ in 0..40 {
            b.tick(1.0 / 60.0, &s);
        }
        look(&b);
    }
    c
}

/// Shares the work between a few threads.
fn each(recipes: Vec<Recipe>, check: impl Fn(Recipe) + Sync) {
    std::thread::scope(|on| {
        for part in recipes.chunks(recipes.len().div_ceil(4)) {
            on.spawn(|| part.iter().for_each(|r| check(*r)));
        }
    });
}

#[test]
fn everyone_works_in_every_role() {
    let fox = everyone().find(|i| shapes::all()[*i].name == "Fox").unwrap();
    let mut all = Vec::new();
    for role in ROLES {
        for i in everyone() {
            let mut r = [fox; 4];
            r[role as usize] = i;
            all.push(Recipe(r));
        }
    }
    assert_eq!(all.len(), everyone().len() * 4);
    each(all, |r| {
        picture(r.shape(), 40, &[mind::Trick::Spin, mind::Trick::Puddle]);
    });
}

#[test]
fn thousands_of_random_ones_can_be_drawn() {
    let any = |n: usize| {
        let mut dice = Rng::new(n as u64 * 2);
        Recipe([0; 4].map(|_| (dice.next() % everyone().len() as u64) as usize))
    };
    let all = (0..3000).map(|n| if n % 2 == 0 { any(n) } else { Recipe::random(n as u32) }).collect();
    each(all, |r| {
        picture(r.shape(), 12, &[]);
        assert!(r.describe().len() < 140, "{}", r.describe());
    });
}

#[test]
fn four_times_the_same_is_the_original() {
    for i in everyone() {
        let shape = &shapes::all()[i];
        assert!(std::ptr::eq(Recipe([i; 4]).shape(), shape));
        assert_eq!(Recipe([i; 4]).describe(), shape.name);
        if shape.is_ink() {
            continue;
        }
        let made = Recipe([i; 4]).build();
        assert_eq!(Shape { name: shape.name, ..made.clone() }, *shape);
        let made: &'static Shape = Box::leak(Box::new(made));
        assert!(picture(made, 20, &[]).px == picture(shape, 20, &[]).px, "{} looks different", shape.name);
    }
}

#[test]
fn a_recipe_can_be_written_in_many_ways() {
    let r = Recipe::parse("tiger+bunny+dragon+bee").unwrap();
    assert_eq!(ROLES.map(|role| r.of(role).name), ["Tiger", "Bunny", "Dragon", "Bee"]);
    assert_eq!(r.of(Role::Tail).name, "Dragon");
    for text in ["Tiger+BUNNY+dragon+Bee", " tiger + bunny + dragon + bee \r\n", "TIGER +bunny+Dragon+ bee"] {
        assert_eq!(Recipe::parse(text), Some(r), "{text}");
    }
    let long = Recipe::parse("Midnight Cat+red panda+Loch-Monster+polar_bear").unwrap();
    assert_eq!(long.to_string(), "midnight-cat+red-panda+loch-monster+polar-bear");
    for i in everyone() {
        let r = Recipe([i, 1, 2, everyone().len() - 1 - i]);
        assert_eq!(Recipe::parse(&r.to_string()), Some(r));
    }
}

#[test]
fn a_link_carries_a_recipe() {
    let r = Recipe::parse("midnight cat+bunny+dragon+bee");
    for text in ["#midnight-cat+bunny+dragon+bee", "https://example.com/play?x=1#midnight-cat+bunny+dragon+bee", "midnight%20cat%2Bbunny%2bdragon+bee", " Midnight Cat+Bunny+Dragon+Bee\n"] {
        assert_eq!(Recipe::find(text), r, "{text}");
    }
    for text in ["", "#", "%", "%2", "%zz", "#%2B%2B%2B", "%é+%ff+%F0%9F+bee", "https://example.com/"] {
        assert_eq!(Recipe::find(text), None, "{text}");
    }
}

#[test]
fn nonsense_is_turned_down() {
    for text in ["", "+", "+++", "tiger", "tiger+bunny", "tiger+bunny+dragon", "tiger+bunny+dragon+bee+cat", "tiger+bunny+dragon+mothman", "tiger++dragon+bee", "🐯+🐰+🐲+🐝", "tiger bunny dragon bee", "https://example.com/#a+b+c+d"] {
        assert_eq!(Recipe::parse(text), None, "{text}");
        assert!(shapes::named(text).is_none_or(|s| s.name == "Tiger"));
    }
    assert_eq!(Recipe::parse(&"tiger+".repeat(100_000)), None);
}

#[test]
fn a_saved_one_comes_back() {
    let r = Recipe::parse("fox+unicorn+peacock+cow").unwrap();
    let name = r.shape().name;
    assert_eq!(name, "fox+unicorn+peacock+cow");
    assert!(std::ptr::eq(shapes::named(name).unwrap(), r.shape()));
    assert!(std::ptr::eq(shapes::named(&name.to_uppercase()).unwrap(), r.shape()));
}

#[test]
fn the_words_say_what_it_is() {
    let say = |t: &str| Recipe::parse(t).unwrap().describe();
    assert_eq!(say("tiger+bunny+tiger+tiger"), "Tiger with the ears of a Bunny");
    assert_eq!(say("tiger+bunny+dragon+bee"), "Tiger with the ears of a Bunny, the wings of a Dragon and the coat of a Bee");
    assert_eq!(say("cat+elephant+cat+owl"), "Cat with the ears of an Elephant and the coat of an Owl");
    assert_eq!(say("cat+cat+panda+cat"), "Cat without the tail");
    assert_eq!(say("cat+frog+fox+cat"), "Cat with the tail of a Fox but without the ears");
}

#[test]
fn the_dice_are_fair_and_repeatable() {
    let rolls: Vec<Recipe> = (0..300).map(Recipe::random).collect();
    assert!(rolls.iter().enumerate().all(|(i, r)| *r == Recipe::random(i as u32)));
    let mut different = rolls.clone();
    different.sort_by_key(|r| r.0);
    different.dedup();
    assert_eq!(different.len(), rolls.len());
}
