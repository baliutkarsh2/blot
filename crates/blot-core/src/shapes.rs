//! Everyone Blot can turn into. To add one, write a few lines here and run
//! `blot-lab shapes` to see it.

use std::sync::OnceLock;

use crate::shape::Pattern::*;
use crate::shape::*;

const INK: u32 = 0x1d1a26;
const PINK: u32 = 0xf4a3b4;
const CREAM: u32 = 0xfff3df;
const WHITE: u32 = 0xf7f5f2;

pub fn all() -> &'static [Shape] {
    static ALL: OnceLock<Vec<Shape>> = OnceLock::new();
    ALL.get_or_init(make)
}

pub fn blot() -> &'static Shape {
    &all()[0]
}

pub fn named(name: &str) -> Option<&'static Shape> {
    all().iter().find(|s| s.name.eq_ignore_ascii_case(name))
}

fn cat_ears(inner: u32) -> Part {
    part(1.25, 15.5, 0.30, 12.5, 7.6, 1.5).inner(inner).mood(0.75).loose(0.1)
}
fn round_ears(r: f32, colour: u32, inner: u32) -> Part {
    part(1.3, 17.0, 0.75, 4.5, r, r).colour(colour).inner(inner).mood(0.45).layer(Layer::Back)
}
fn floppy_ears(colour: u32, len: f32) -> Part {
    part(1.35, 17.0, 1.75, len, 4.6, 6.2).curve(1.15).colour(colour).loose(0.9).mood(0.45).layer(Layer::Front)
}
fn horns(colour: u32, len: f32, r: f32, curve: f32) -> Part {
    part(0.95, 19.0, 0.55, len, r, 0.8).curve(curve).colour(colour).rings(5.0).loose(0.0)
}
/// A cone pointing out of the face and a little down.
fn beak(colour: u32, len: f32, r: f32) -> Part {
    part(0.0, -2.5, 2.05, len, r, r * 0.4).colour(colour).out(0.92).forward()
}
/// Held against the sides, and spread in the air.
fn folded_wings(colour: u32, tip: u32) -> Part {
    part(1.42, 4.0, 2.72, 20.0, 6.0, 2.0).bulge(1.8).curve(0.2).colour(colour).tip(tip, 0.62).loose(0.3).flap(0.45).rise(1.35).out(0.86)
}
fn wings(colour: u32, tip: u32, k: f32) -> [Part; 3] {
    let w = |y: f32, tilt: f32, len: f32| {
        part(1.5, y, tilt, len * k, 4.4 * k, 3.0 * k)
            .bulge(1.4 * k)
            .curve(-0.35)
            .colour(colour)
            .tip(tip, 0.72)
            .flap(0.5)
            .loose(0.35)
            .mood(0.35)
            .out(0.72)
            .layer(Layer::Back)
    };
    [w(3.0, 1.0, 23.0), w(0.0, 1.45, 20.0), w(-3.0, 1.95, 15.0)]
}
fn bug_wings(colour: u32) -> [Part; 2] {
    let w = |tilt: f32, len: f32| {
        part(0.7, 12.0, tilt, len, 3.0, 5.5).bulge(3.0).colour(colour).flap(0.45).loose(0.2).layer(Layer::Back)
    };
    [w(0.75, 19.0), w(1.35, 15.0)]
}
fn arms(colour: u32) -> Part {
    part(1.42, -1.0, 2.45, 11.0, 3.8, 3.4).colour(colour).loose(0.4).mood(0.25).out(0.9)
}
fn feelers(colour: u32, tip: u32, len: f32) -> Part {
    part(0.5, 21.0, 0.35, len, 1.1, 1.0).curve(0.7).colour(colour).tip(tip, 0.78).loose(0.9).mood(0.9).out(0.7)
}
fn antlers(colour: u32) -> [Part; 1] {
    [part(0.62, 20.0, 0.72, 21.0, 2.3, 1.2)
        .curve(-0.95)
        .colour(colour)
        .loose(0.0)
        .tines(&[(0.26, -0.75, 7.5), (0.52, 0.85, 7.5), (0.72, -0.9, 6.5)])]
}
/// Locks of hair over the crown and down one side.
fn mane(colours: &[u32]) -> Vec<Part> {
    colours
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let u = i as f32 / (colours.len() - 1).max(1) as f32;
            part(0.0, 23.0 - u * 13.0, -0.5 - u * 1.5, 14.0 + 3.0 * u, 5.0, 2.0)
                .curve(-1.1)
                .colour(*c)
                .loose(0.7)
                .out(0.3)
                .layer(Layer::Back)
        })
        .collect()
}
fn arm_row(colour: u32, tip: u32) -> Vec<Part> {
    [0.35, 0.95, 1.5]
        .into_iter()
        .map(|turn| {
            part(turn, -17.0, 1.9, 15.0, 5.0, 2.4)
                .curve(-0.9)
                .colour(colour)
                .tip(tip, 0.75)
                .loose(0.5)
                .mood(0.2)
                .layer(if turn < 1.0 { Layer::Front } else { Layer::Back })
        })
        .collect()
}

fn make() -> Vec<Shape> {
    use Pack::*;
    let mut a = Vec::new();

    // The original.
    let mut ink = Shape::new(Ink, "Blot", 0x141a4a);
    ink.build = Build { wide: 1.0, tall: 1.0, tip: 1.0, belly: 0.0, boxy: 0.0 };
    ink.gloss = 1.0;
    a.push(ink);

    // Home.
    let cat = |name, coat: u32| Shape::new(Home, name, coat).nose(2.3, 0xe77f8e).whiskers(0xb9b4bd).pitch(1.25);
    a.push(
        cat("Cat", 0xf09a45)
            .mark(Tiger(rgb(0xc86a23), 8.0))
            .belly(CREAM)
            .muzzle(CREAM)
            .part(cat_ears(PINK))
            .tail(tail(36.0, 4.4, 3.6, 0xf09a45).rings(0xc86a23, 5.0)),
    );
    a.push(
        cat("Midnight cat", 0x2a2733)
            .eyes(Eyes::Slit(rgb(0xf2d75c)))
            .part(cat_ears(0x6c4a63))
            .tail(tail(38.0, 4.0, 3.2, 0x2a2733)),
    );
    a.push(
        cat("Calico cat", WHITE)
            .ring(0x9b8c86)
            .mark(Spot(rgb(0xeb9a4b), -0.95, 15.0, 15.5))
            .mark(Spot(rgb(0x3a3038), 1.0, 14.0, 15.0))
            .mark(Spot(rgb(0xeb9a4b), 1.9, -7.0, 13.0))
            .mark(Spot(rgb(0x3a3038), -2.0, -4.0, 14.0))
            .mark(Spot(rgb(0xeb9a4b), 3.0, 8.0, 13.0))
            .part(cat_ears(PINK))
            .tail(tail(36.0, 4.4, 3.6, WHITE).rings(0xeb9a4b, 2.0).tip(0x3a3038, 0.7)),
    );
    a.push(
        cat("Siamese cat", 0xf1e2cb)
            .ring(0x8a6b58)
            .eyes(Eyes::Slit(rgb(0x8fd0f5)))
            .mark(Front(rgb(0x6d4c3f), 0.62, 0.0, 12.5))
            .feet(0x6d4c3f)
            .part(cat_ears(0xb98a7c).dipped(0x6d4c3f))
            .tail(tail(38.0, 3.6, 3.0, 0x6d4c3f)),
    );
    a.push(
        Shape::new(Home, "Puppy", 0xdba569)
            .belly(CREAM)
            .mark(Patch(rgb(0x9c6236), 1.05, 0.2))
            .mark(Blaze(rgb(CREAM), 0.14))
            .muzzle(CREAM)
            .muzzle_size(10.6, 7.8)
            .big_nose(3.8, INK)
            .part(floppy_ears(0x8f5830, 16.0))
            .tail(tail(21.0, 4.6, 3.0, 0xdba569).tip(CREAM, 0.65).hook(0.8))
            .pitch(0.95),
    );
    a.push(
        Shape::new(Home, "Dalmatian", WHITE)
            .ring(0x8d8a94)
            .mark(Dots(rgb(INK), 3.1, 10.5))
            .muzzle(0xffffff)
            .big_nose(3.6, INK)
            .part(floppy_ears(INK, 14.0))
            .tail(tail(27.0, 3.2, 1.6, WHITE).tip(INK, 0.7).hook(0.7))
            .pitch(0.9),
    );
    a.push(
        Shape::new(Home, "Husky", 0x5f6c7b)
            .mark(Front(rgb(WHITE), 0.95, -11.0, 15.0))
            .mark(Patch(rgb(WHITE), 1.22, 0.35))
            .mark(Blaze(rgb(0x5f6c7b), 0.13))
            .eyes(Eyes::Slit(rgb(0xa9dcff)))
            .ring(0x3b4552)
            .muzzle(0xffffff)
            .muzzle_size(10.0, 7.4)
            .big_nose(3.7, INK)
            .feet(WHITE)
            .part(part(1.1, 15.5, 0.16, 14.0, 7.2, 1.6).inner(0xf0dfe0).mood(0.7))
            .tail(tail(29.0, 5.4, 4.0, 0x5f6c7b).bushy(4.6, 0.55).tip(WHITE, 0.66).hook(1.55))
            .pitch(0.85),
    );
    a.push(
        Shape::new(Home, "Hamster", 0xf0ab62)
            .build(1.12, 0.86, 0.14)
            .mark(Front(rgb(CREAM), 0.95, -12.0, 11.5))
            .mark(Blaze(rgb(CREAM), 0.12))
            .muzzle(0xfffaf0)
            .muzzle_size(13.0, 7.4)
            .cheeks(0xffb9a0)
            .nose(2.0, 0xe07f86)
            .teeth(0.8)
            .part(round_ears(5.8, 0xf0ab62, PINK))
            .part(part(0.5, -12.0, 2.2, 5.0, 2.8, 2.6).colour(0xf7c9a0).out(0.95).layer(Layer::Front))
            .pitch(1.6),
    );
    a.push(
        Shape::new(Home, "Bunny", 0xf3e9e4)
            .ring(0xb39a94)
            .cheeks(0xf9c7cc)
            .nose(2.0, 0xe88c9a)
            .teeth(0.9)
            .part(part(0.8, 17.5, 0.16, 30.0, 4.8, 3.4).bulge(1.2).inner(PINK).loose(0.7).mood(1.35))
            .tail(tail(5.0, 7.0, 6.5, 0xffffff).hook(0.2))
            .gait(Gait::Hop)
            .pitch(1.5),
    );
    a.push(
        Shape::new(Home, "Mouse", 0xa9a6b4)
            .build(0.92, 0.9, 0.05)
            .belly(0xe4dfe8)
            .muzzle(0xe4dfe8)
            .muzzle_size(7.4, 5.4)
            .cheeks(0xf0a9b8)
            .nose(2.2, 0xe8748a)
            .whiskers(0x6f6b7c)
            .part(round_ears(9.4, 0xa9a6b4, PINK))
            .tail(tail(38.0, 1.8, 0.9, 0xe7a3ad))
            .pitch(1.8),
    );
    a.push(
        Shape::new(Home, "Parrot", 0x2fae5b)
            .mark(Front(rgb(0xf6d44b), 0.8, -15.0, 13.0))
            .mark(Patch(rgb(WHITE), 1.12, 0.0))
            .feet(0x6b6470)
            .part(part(0.0, 0.0, 1.8, 13.0, 6.2, 1.2).curve(1.25).colour(0x3a3440).out(0.9).forward())
            .part(part(0.0, 21.0, -0.75, 13.0, 3.4, 1.2).curve(-0.8).colour(0xe8503f).loose(0.6).mood(-0.6))
            .part(part(0.0, 22.5, -0.35, 13.0, 3.4, 1.2).curve(-0.8).colour(0xf08b3a).loose(0.6).mood(-0.6))
            .part(part(0.0, 23.0, 0.1, 11.0, 3.2, 1.2).curve(-0.8).colour(0xf6d44b).loose(0.6).mood(-0.6))
            .part(folded_wings(0x1f8f8f, 0x2c5fc4))
            .tail(tail(27.0, 4.0, 2.6, 0xe8503f).tip(0x2c5fc4, 0.6).hook(-0.25))
            .gait(Gait::Hop)
            .pitch(1.5),
    );

    // Farm.
    a.push(
        Shape::new(Farm, "Cow", WHITE)
            .ring(0x9a8f8f)
            .build(1.08, 0.98, 0.1)
            .mark(Spot(rgb(0x3b3035), -0.62, 9.0, 13.0))
            .mark(Spot(rgb(0x3b3035), 1.25, -7.0, 12.5))
            .mark(Spot(rgb(0x3b3035), 1.55, 17.0, 9.0))
            .mark(Spot(rgb(0x3b3035), 2.9, 4.0, 14.0))
            .mark(Spot(rgb(0x3b3035), -1.8, -8.0, 12.0))
            .snout(0xf3b3ae, 0xb9716f)
            .feet(0x5b4a4c)
            .part(horns(0xe8dcc0, 9.0, 3.0, -0.9))
            .part(part(1.4, 14.0, 1.5, 12.0, 3.6, 3.0).bulge(1.6).colour(0x3b3035).inner(PINK).mood(0.4))
            .tail(tail(30.0, 1.7, 1.4, WHITE).bushy(3.2, 0.94).tip(0x3b3035, 0.8).hook(0.7))
            .pitch(0.6),
    );
    a.push(
        Shape::new(Farm, "Pig", 0xf6aeb6)
            .ring(0xd07f8c)
            .build(1.1, 0.92, 0.12)
            .cheeks(0xee8296)
            .snout(0xf08c9c, 0xa94a5c)
            .feet(0xd9798a)
            .part(part(1.1, 16.5, 0.72, 12.0, 6.2, 1.8).curve(1.1).colour(0xee98a4).inner(0xdb7486).loose(0.4).mood(0.4))
            .tail(tail(21.0, 1.9, 1.5, 0xee8f9c).hook(2.7))
            .pitch(0.8),
    );
    a.push(
        Shape::new(Farm, "Sheep", 0xf6f1e8)
            .ring(0x2e272c)
            .build(1.06, 0.96, 0.05)
            .fluff(13.0, 3.0)
            .gloss(0.15)
            .mark(Wool(rgb(0xcbbfb2), 11.0))
            .mark(Front(rgb(0x4a4048), 0.62, -1.5, 14.0))
            .nose(2.2, 0xe39aa0)
            .feet(0x4a4048)
            .part(part(1.3, 6.0, 1.8, 11.0, 3.8, 3.0).out(1.02).colour(0x4a4048).inner(0xc98f95).loose(0.5).mood(0.5).layer(Layer::Front))
            .part(part(0.5, 18.0, 0.9, 5.0, 7.0, 6.4).colour(0xfaf6ee).loose(0.1).layer(Layer::Front))
            .part(part(0.0, 19.0, 0.0, 5.0, 8.6, 7.4).colour(0xfaf6ee).loose(0.1).layer(Layer::Front))
            .tail(tail(7.0, 6.0, 6.0, 0xf6f1e8).hook(0.2))
            .pitch(0.9),
    );
    a.push(
        Shape::new(Farm, "Chick", 0xffd94f)
            .ring(0xd89b1f)
            .build(0.98, 0.88, 0.05)
            .cheeks(0xff9f5c)
            .feet(0xf08a2c)
            .part(beak(0xf08a2c, 6.0, 4.0))
            .part(part(0.0, 20.5, -0.55, 8.0, 2.2, 1.0).curve(-0.9).colour(0xf7c935).loose(1.0))
            .part(part(0.0, 21.5, 0.0, 9.0, 2.4, 1.0).colour(0xffd94f).loose(1.0))
            .part(part(0.0, 20.5, 0.55, 8.0, 2.2, 1.0).curve(0.9).colour(0xf7c935).loose(1.0))
            .part(part(1.42, 1.0, 2.2, 11.0, 5.0, 2.4).colour(0xf7c935).loose(0.4).flap(0.5).rise(1.0).mood(-0.3).out(0.88))
            .tail(tail(8.0, 4.0, 1.4, 0xf7c935).hook(0.6))
            .gait(Gait::Hop)
            .pitch(2.0),
    );
    a.push(
        Shape::new(Farm, "Duck", 0xd9d3c8)
            .mark(Front(rgb(0x9a5a3c), 1.5, -11.0, 13.0))
            .mark(Cap(rgb(0x1f7a58), -2.5, -3.5))
            .mark(Belt(rgb(WHITE), -5.4, 1.7))
            .feet(0xf39a2d)
            .feet_wide(1.25)
            .part(part(0.0, -2.2, 1.85, 9.5, 2.7, 4.0).colour(0xf7b733).out(0.9).bill(6.4))
            .part(folded_wings(0xb9b0a3, 0x4a6cb8).tip(0x4a6cb8, 0.78))
            .tail(tail(15.0, 4.6, 1.6, 0x39343c).hook(1.9))
            .gait(Gait::Waddle)
            .pitch(1.3),
    );
    a.push(
        Shape::new(Farm, "Horse", 0xa9683c)
            .build(0.94, 1.12, 0.0)
            .eye_gap(1.18)
            .mark(Blaze(rgb(WHITE), 0.15))
            .muzzle(0xe3bd9c)
            .muzzle_size(11.6, 9.8)
            .nostrils(0x5b3526)
            .feet(0x3b2620)
            .part(part(0.95, 21.0, 0.1, 15.0, 5.2, 1.4).bulge(0.8).inner(0xe0a58c).mood(0.8))
            .parts([(23.0, 0.85), (15.0, 1.25), (6.0, 1.6), (-3.0, 1.9)].map(|(y, tilt)| {
                part(0.0, y, tilt, 13.0, 6.4, 1.6).curve(0.7).colour(0x3b2620).loose(0.6).out(0.78).trail()
            }))
            .part(part(0.0, 27.0, 0.7, 14.0, 4.4, 1.4).curve(1.9).colour(0x4d3126).loose(0.6).out(0.4).layer(Layer::Front))
            .part(part(0.0, 27.0, -0.5, 10.0, 4.0, 1.4).curve(-1.9).colour(0x3b2620).loose(0.6).out(0.4).layer(Layer::Front))
            .tail(tail(32.0, 4.5, 2.0, 0x3b2620).bushy(3.4, 0.5).hook(0.3))
            .pitch(0.75),
    );
    a.push(
        Shape::new(Farm, "Goat", 0xe9e2d6)
            .ring(0x95887c)
            .eyes(Eyes::Slit(rgb(0xf5dd8a)))
            .mark(Patch(rgb(0xb79a7c), 1.05, 0.3))
            .muzzle(0xffffff)
            .muzzle_size(9.2, 7.4)
            .nose(2.6, 0xc9827f)
            .feet(0x6d5f55)
            .part(horns(0x8f8172, 20.0, 3.4, -1.2).out(0.7))
            .part(part(1.35, 11.0, 1.7, 13.0, 3.8, 2.4).out(1.0).colour(0xcbb79e).inner(PINK).loose(0.5).mood(0.4).layer(Layer::Front))
            .part(part(0.0, -12.5, 3.1, 12.0, 4.2, 0.9).colour(0xcfc3b2).loose(0.8).layer(Layer::Front))
            .tail(tail(9.0, 4.4, 2.6, 0xe9e2d6).hook(1.4))
            .pitch(1.05),
    );
    a.push(
        Shape::new(Farm, "Rooster", 0xb84a26)
            .mark(Cap(rgb(0xf3b14a), -3.0, -4.0))
            .feet(0xf0a32c)
            .part(beak(0xf7d06a, 7.5, 4.0))
            .part(part(0.0, 21.0, -0.6, 9.0, 3.6, 2.8).colour(0xe23c37).loose(0.4))
            .part(part(0.0, 21.0, 0.6, 9.0, 3.6, 2.8).colour(0xe23c37).loose(0.4))
            .part(part(0.0, 22.5, 0.0, 10.0, 3.8, 3.0).colour(0xe23c37).loose(0.4))
            .part(part(0.14, -7.5, 3.0, 6.0, 2.2, 3.2).colour(0xe23c37).loose(0.7).layer(Layer::Front))
            .part(folded_wings(0x8f3a20, 0x1f5f58).tip(0x1f5f58, 0.78))
            .parts([(-1.0, 0.25, 0x17463f), (-5.0, 0.6, 0x1f6a5c), (-9.0, 0.95, 0x17463f)].map(|(y, tilt, c)| {
                part(0.0, y, tilt, 31.0, 4.8, 1.3).curve(2.1).colour(c).loose(0.4).trail()
            }))
            .tail(tail(28.0, 4.8, 1.3, 0x2c8a72).hook(-0.35))
            .gait(Gait::Waddle)
            .pitch(1.15),
    );

    // Woods.
    a.push(
        Shape::new(Woods, "Fox", 0xe8752f)
            .mark(Front(rgb(CREAM), 0.80, -13.0, 12.5))
            .muzzle(CREAM)
            .nose(2.7, INK)
            .feet(0x3a2a2c)
            .part(part(1.2, 15.0, 0.25, 16.0, 7.8, 1.3).inner(0x3a2a2c).mood(0.8))
            .tail(tail(36.0, 3.6, 2.0, 0xe8752f).bushy(8.0, 0.58).tip(CREAM, 0.74).hook(0.9))
            .pitch(1.15),
    );
    a.push(
        Shape::new(Woods, "Wolf", 0x565e6b)
            .mark(Front(rgb(0xc9ccd3), 0.85, -12.0, 14.0))
            .eyes(Eyes::Slit(rgb(0xf4cf62)))
            .muzzle(0xdfe1e6)
            .muzzle_size(10.2, 7.6)
            .big_nose(3.8, INK)
            .feet(0x8d95a1)
            .part(part(1.15, 15.0, 0.18, 17.0, 7.2, 1.3).inner(0x99909a).mood(0.8))
            .tail(tail(33.0, 4.4, 2.2, 0x565e6b).bushy(6.4, 0.55).tip(0x2f343d, 0.75).hook(0.45))
            .pitch(0.65),
    );
    a.push(
        Shape::new(Woods, "Bear", 0x8f5d3b)
            .build(1.12, 1.0, 0.1)
            .belly(0xc08c60)
            .muzzle(0xe0b588)
            .muzzle_size(10.6, 8.2)
            .big_nose(4.4, INK)
            .part(round_ears(7.0, 0x8f5d3b, 0xc99772))
            .part(arms(0x7d5033))
            .pitch(0.55),
    );
    a.push(
        Shape::new(Woods, "Deer", 0xbf7d48)
            .build(0.96, 1.02, 0.02)
            .mark(Dots(rgb(0xf7e7cf), 1.7, 9.0))
            .mark(Front(rgb(0xbf7d48), 1.15, 3.0, 17.0))
            .mark(Front(rgb(0xf3dfc2), 0.72, -16.0, 11.0))
            .muzzle(0xf7e9d3)
            .muzzle_size(9.0, 7.0)
            .big_nose(3.8, INK)
            .cheeks(0xe79a78)
            .feet(0x4b332a)
            .part(part(1.35, 15.0, 1.12, 15.0, 3.6, 1.4).bulge(2.4).colour(0xb06f3e).inner(PINK).mood(0.6))
            .parts(antlers(0x7d5c40))
            .tail(tail(9.0, 4.8, 3.4, 0xf7efe2).hook(1.2))
            .pitch(1.1),
    );
    a.push(
        Shape::new(Woods, "Raccoon", 0x8b8d98)
            .mark(Front(rgb(0xe9e8ec), 0.95, 1.0, 11.0))
            .mark(Patch(rgb(0x35333d), 1.12, 0.85))
            .mark(Blaze(rgb(0x8b8d98), 0.09))
            .muzzle(0xf4f2f4)
            .big_nose(3.2, INK)
            .feet(0x35333d)
            .part(part(1.2, 16.0, 0.4, 9.5, 7.0, 3.2).inner(0x3f3d48).mood(0.6))
            .tail(tail(35.0, 4.6, 3.4, 0x8b8d98).bushy(4.0, 0.55).rings(0x35333d, 5.0))
            .pitch(1.2),
    );
    a.push(
        Shape::new(Woods, "Hedgehog", 0x6a4c3a)
            .build(1.08, 0.9, 0.08)
            .gloss(0.2)
            .mark(Quills(rgb(0xc9a886), 5.2))
            .mark(Front(rgb(0xf3d9b4), 0.92, -7.0, 17.0))
            .muzzle(0xfae8cc)
            .muzzle_size(7.6, 5.8)
            .big_nose(3.6, INK)
            .cheeks(0xf0a08a)
            .feet(0xc99a74)
            .ruff(ruff(0x6a4c3a, 0xd9bd98, 1.0, 25.0).lumps(30.0, 10.0, 1.0).open(1.0))
            .part(part(0.95, 12.0, 0.9, 3.0, 4.6, 4.4).colour(0xd9ad82).inner(0xe79a8c).mood(0.4).layer(Layer::Front))
            .pitch(1.45),
    );
    a.push(
        Shape::new(Woods, "Owl", 0x8c6748)
            .build(1.02, 1.04, 0.0)
            .mark(Front(rgb(0xe6cfa9), 0.9, -15.0, 14.0))
            .mark(Dots(rgb(0x7a563a), 1.9, 7.5))
            .mark(Patch(rgb(0xf3e3c6), 1.5, 0.0))
            .eyes(Eyes::Slit(rgb(0xffd257)))
            .round_pupils()
            .eye_size(1.22)
            .feet(0xe7a13d)
            .part(part(0.0, -0.5, 2.25, 8.0, 3.4, 1.0).colour(0xe7a13d).out(0.9).forward())
            .part(part(0.95, 18.0, 0.62, 13.0, 5.0, 1.0).colour(0x6b4c33).mood(0.6).loose(0.1))
            .part(folded_wings(0x6f4f35, 0x553a27))
            .tail(tail(13.0, 5.0, 3.0, 0x6f4f35).hook(0.1))
            .gait(Gait::Waddle)
            .pitch(0.85),
    );
    a.push(
        Shape::new(Woods, "Squirrel", 0xc06a35)
            .build(0.92, 0.94, 0.05)
            .belly(CREAM)
            .muzzle(CREAM)
            .nose(2.1, 0x5a2f22)
            .teeth(0.9)
            .part(part(1.0, 17.0, 0.12, 13.0, 4.0, 1.0).inner(0xf0b48e).mood(0.6))
            .tail(tail(46.0, 5.0, 5.0, 0xc06a35).bushy(8.6, 0.7).tip(0xe79a5f, 0.62).hook(1.15))
            .gait(Gait::Hop)
            .pitch(1.6),
    );
    a.push(
        Shape::new(Woods, "Skunk", 0x2c2a33)
            .mark(Blaze(rgb(WHITE), 0.15))
            .mark(Saddle(rgb(WHITE), 0.36))
            .nose(2.6, 0xe58c9b)
            .cheeks(0x7d5566)
            .part(round_ears(5.4, 0x2c2a33, 0x8a6a78))
            .tail(tail(46.0, 5.0, 4.0, WHITE).bushy(8.4, 0.62).tip(0x2c2a33, 0.86).hook(1.05))
            .pitch(1.15),
    );
    a.push(
        Shape::new(Woods, "Badger", 0x74757f)
            .build(1.12, 0.9, 0.1)
            .mark(Dip(rgb(0x2c2a33), -15.0))
            .mark(Front(rgb(WHITE), 1.2, 6.0, 21.0))
            .mark(Bars(rgb(0x2c2a33), 5.0))
            .big_nose(4.0, INK)
            .feet(0x2c2a33)
            .part(part(1.2, 15.0, 0.75, 4.0, 4.8, 4.6).colour(0x2c2a33).tip(WHITE, 0.6).mood(0.45).layer(Layer::Back))
            .part(arms(0x2c2a33))
            .tail(tail(12.0, 5.4, 3.0, 0x74757f).tip(WHITE, 0.7).hook(0.6))
            .pitch(0.8),
    );
    a.push(
        Shape::new(Woods, "Bat", 0x64518a)
            .build(0.9, 0.84, 0.0)
            .mark(Front(rgb(0x9c86c4), 0.75, -13.0, 11.0))
            .cheeks(0xc98ab8)
            .nose(2.2, 0xf09aae)
            .teeth(0.6)
            .part(part(0.85, 13.0, 0.28, 18.0, 8.4, 1.4).inner(0xf0a9c4).mood(0.6))
            .part(part(1.45, 4.0, 1.28, 36.0, 1.0, 1.0).colour(0x46386a).flap(0.42).web().out(0.72).layer(Layer::Back))
            .no_feet()
            .hover(17.0)
            .pitch(1.9),
    );

    // Wild.
    a.push(
        Shape::new(Wild, "Lion", 0xeeb04f)
            .belly(CREAM)
            .muzzle(CREAM)
            .big_nose(3.7, 0x6d3b2b)
            .whiskers(0xc9b29a)
            .ruff(ruff(0xb9612a, 0x8c421d, 4.0, 27.0).lumps(15.0, 7.0, 0.35))
            .part(round_ears(5.2, 0xeeb04f, 0xb9612a).layer(Layer::Front))
            .tail(tail(36.0, 2.6, 2.0, 0xeeb04f).bushy(4.6, 0.95).tip(0x8c421d, 0.78))
            .pitch(0.55),
    );
    a.push(
        Shape::new(Wild, "Tiger", 0xf08a2e)
            .mark(Front(rgb(CREAM), 0.62, -14.0, 13.0))
            .mark(Tiger(rgb(0x2b2026), 8.4))
            .muzzle(CREAM)
            .big_nose(3.4, 0xd9727c)
            .whiskers(0xd6cfcf)
            .part(round_ears(6.2, 0xf08a2e, 0x2b2026).inner(CREAM))
            .tail(tail(38.0, 4.0, 3.6, 0xf08a2e).rings(0x2b2026, 6.0).tip(0x2b2026, 0.88))
            .pitch(0.6),
    );
    a.push(
        Shape::new(Wild, "Leopard", 0xf2c167)
            .mark(Rosettes(rgb(0x3b2a22), rgb(0xd9983f), 9.5))
            .mark(Front(rgb(CREAM), 0.58, -13.0, 13.0))
            .muzzle(CREAM)
            .big_nose(3.2, 0xb9605f)
            .whiskers(0xd6cfcf)
            .part(round_ears(5.6, 0xf2c167, 0x3b2a22))
            .tail(tail(40.0, 3.8, 3.4, 0xf2c167).rings(0x3b2a22, 7.0).tip(0x3b2a22, 0.86))
            .pitch(0.7),
    );
    a.push(
        Shape::new(Wild, "Elephant", 0x9aa7ba)
            .build(1.16, 1.0, 0.1)
            .belly(0xb6c0cf)
            .part(part(1.45, 9.0, 1.5, 11.0, 11.0, 13.0).colour(0x8c9aaf).inner(0xe7b4bd).loose(0.5).flap(0.10).mood(0.3).layer(Layer::Back))
            .tail(tail(29.0, 5.6, 3.4, 0x9aa7ba).root(Root::Trunk, -3.0))
            .part(part(0.42, -9.5, 2.3, 7.0, 2.0, 0.9).colour(0xfaf4e6).loose(0.0).layer(Layer::Front))
            .pitch(0.45),
    );
    a.push(
        Shape::new(Wild, "Giraffe", 0xf6d58c)
            .build(0.86, 1.24, 0.12)
            .mark(Tiles(rgb(0xc07c3c), 10.0))
            .mark(Front(rgb(0xf6d58c), 0.72, 2.0, 12.0))
            .muzzle(0xfbeacb)
            .nose(2.4, 0x9c6b45)
            .part(part(0.5, 28.0, 0.12, 9.0, 1.8, 1.6).colour(0xd9a55a).tip(0x6b4428, 0.7).loose(0.1))
            .part(part(1.35, 23.0, 1.35, 11.0, 3.2, 1.4).bulge(1.6).inner(PINK).mood(0.5))
            .tail(tail(26.0, 1.8, 1.4, 0xf6d58c).bushy(3.0, 0.95).tip(0x6b4428, 0.8).hook(0.6))
            .pitch(0.8),
    );
    a.push(
        Shape::new(Wild, "Zebra", WHITE)
            .ring(0x9a97a0)
            .build(0.98, 1.06, 0.02)
            .mark(Zebra(rgb(0x2b2a33), 3.6))
            .muzzle(0x4a4650)
            .feet(0x2b2a33)
            .part(part(1.05, 18.0, 0.2, 12.0, 4.6, 1.8).inner(0x4a4650).mood(0.8))
            .part(part(0.0, 24.0, -0.35, 9.0, 3.6, 2.4).colour(0x2b2a33).loose(0.4).layer(Layer::Back))
            .part(part(0.0, 24.0, 0.1, 10.0, 3.6, 2.4).colour(WHITE).loose(0.4).layer(Layer::Back))
            .part(part(0.0, 23.5, 0.55, 9.0, 3.6, 2.4).colour(0x2b2a33).loose(0.4).layer(Layer::Back))
            .tail(tail(28.0, 2.0, 1.6, WHITE).rings(0x2b2a33, 6.0).bushy(3.0, 0.95).tip(0x2b2a33, 0.8).hook(0.6))
            .pitch(0.85),
    );
    a.push(
        Shape::new(Wild, "Monkey", 0x8a5636)
            .mark(Front(rgb(0xf2cfa4), 0.70, -15.0, 11.0))
            .mark(Patch(rgb(0xf2cfa4), 1.35, 0.0))
            .mark(Front(rgb(0xf2cfa4), 0.72, -3.0, 9.0))
            .nose(2.0, 0x7c4a33)
            .part(round_ears(7.4, 0x8a5636, 0xf2cfa4).out(0.95).layer(Layer::Back))
            .part(arms(0x7a4a2d))
            .tail(tail(42.0, 2.6, 2.0, 0x8a5636).hook(1.5))
            .gait(Gait::Hop)
            .pitch(1.35),
    );
    a.push(
        Shape::new(Wild, "Hippo", 0x9d8fb0)
            .build(1.2, 0.9, 0.16)
            .belly(0xc9b3c6)
            .snout(0xb7a3c0, 0x6b5a7c)
            .teeth(1.1)
            .part(round_ears(4.0, 0x9d8fb0, PINK).layer(Layer::Front))
            .tail(tail(8.0, 3.0, 2.0, 0x9d8fb0).hook(0.8))
            .pitch(0.4),
    );
    a.push(
        Shape::new(Wild, "Rhino", 0x8f959c)
            .build(1.16, 0.92, 0.12)
            .muzzle(0xa6abb1)
            .part(part(0.0, -1.0, 0.25, 17.0, 4.6, 1.0).curve(-0.35).colour(0xe9e0cc).rings(3.0).loose(0.0).out(0.85).layer(Layer::Front))
            .part(part(0.0, 12.0, 0.1, 7.0, 3.0, 0.9).colour(0xe9e0cc).loose(0.0).out(0.6).layer(Layer::Front))
            .part(part(1.1, 17.0, 0.35, 9.0, 4.4, 1.8).inner(0xc9a6a6).mood(0.6))
            .tail(tail(12.0, 2.0, 1.4, 0x8f959c).hook(0.8))
            .pitch(0.45),
    );
    a.push(
        Shape::new(Wild, "Panda", WHITE)
            .build(1.1, 0.98, 0.1)
            .mark(Patch(rgb(0x2a2830), 1.12, 0.7))
            .mark(Dip(rgb(0x2a2830), -19.0))
            .big_nose(3.2, INK)
            .feet(0x2a2830)
            .part(round_ears(6.6, 0x2a2830, 0x4a4652))
            .part(arms(0x2a2830))
            .pitch(0.7),
    );
    a.push(
        Shape::new(Wild, "Koala", 0x9fa6b2)
            .belly(0xdfe2e8)
            .big_nose(5.6, 0x3a3842)
            .nose_tall()
            .part(round_ears(10.0, 0x9fa6b2, 0xf0dfe4).out(0.98))
            .part(arms(0x929aa7))
            .pitch(0.9),
    );
    a.push(
        Shape::new(Wild, "Red panda", 0xc4532b)
            .mark(Patch(rgb(0xf7e3cc), 1.18, 0.6))
            .mark(Dip(rgb(0x3a2224), -14.0))
            .muzzle(0xf7e9d8)
            .nose(2.6, INK)
            .feet(0x3a2224)
            .part(part(1.2, 16.0, 0.45, 9.5, 6.6, 2.4).colour(0xf7e3cc).inner(0x8c3a22).mood(0.7))
            .tail(tail(38.0, 4.8, 3.6, 0xc4532b).bushy(4.4, 0.55).rings(0xf0a672, 5.0))
            .pitch(1.2),
    );
    a.push(
        Shape::new(Wild, "Sloth", 0xa48d73)
            .mark(Front(rgb(0xead9bd), 0.95, 3.0, 13.0))
            .mark(Patch(rgb(0x6d5642), 0.98, 1.0))
            .big_nose(3.8, 0x3b2c28)
            .part(arms(0x96806a))
            .part(part(0.4, 21.0, 0.4, 8.0, 3.0, 1.0).curve(0.6).loose(0.5))
            .pitch(0.6),
    );
    a.push(
        Shape::new(Wild, "Crocodile", 0x5c9a4c)
            .build(1.08, 0.92, 0.12)
            .mark(Bands(rgb(0x4d8640), 6.0))
            .belly(0xe4e8b4)
            .muzzle(0x72b060)
            .teeth(1.3)
            .eyes(Eyes::Slit(rgb(0xf5e27a)))
            .part(part(0.0, 21.0, -0.5, 7.0, 3.6, 1.0).colour(0x3f7335).loose(0.0).layer(Layer::Back))
            .part(part(0.0, 23.0, 0.0, 8.0, 3.6, 1.0).colour(0x3f7335).loose(0.0).layer(Layer::Back))
            .part(part(0.0, 21.0, 0.5, 7.0, 3.6, 1.0).colour(0x3f7335).loose(0.0).layer(Layer::Back))
            .tail(tail(34.0, 8.5, 1.4, 0x5c9a4c).rings(0x4d8640, 6.0).hook(0.6))
            .pitch(0.6),
    );
    a.push(
        Shape::new(Wild, "Kangaroo", 0xc98d5e)
            .build(0.98, 1.08, 0.18)
            .mark(Front(rgb(0xf1dcc0), 0.7, -15.0, 11.5))
            .muzzle(0xe5bf98)
            .big_nose(3.0, INK)
            .part(part(0.95, 20.0, 0.22, 18.0, 4.6, 1.8).bulge(1.0).inner(PINK).loose(0.4).mood(0.9))
            .part(arms(0xbb7f51))
            .tail(tail(36.0, 7.0, 2.2, 0xc98d5e).hook(0.35))
            .gait(Gait::Hop)
            .pitch(0.95),
    );

    // Water.
    a.push(
        Shape::new(Water, "Penguin", 0x2c3550)
            .mark(Front(rgb(WHITE), 0.86, -9.0, 17.0))
            .cheeks(0xf7b84a)
            .feet(0xf39a2d)
            .part(beak(0xf39a2d, 6.0, 3.6))
            .part(part(1.45, 3.0, 2.45, 17.0, 4.0, 2.4).colour(0x232b43).loose(0.3).flap(0.3).mood(-0.4).out(0.95))
            .gait(Gait::Waddle)
            .pitch(1.2),
    );
    a.push(
        Shape::new(Water, "Polar bear", 0xf4f6f8)
            .ring(0x93a1b0)
            .build(1.12, 1.0, 0.1)
            .muzzle(0xffffff)
            .big_nose(4.2, INK)
            .part(round_ears(5.6, 0xf4f6f8, 0xc5d3e0))
            .part(arms(0xe6ebf0))
            .pitch(0.5),
    );
    a.push(
        Shape::new(Water, "Seal", 0x8fa3b8)
            .build(1.14, 0.84, 0.12)
            .mark(Dots(rgb(0x7389a0), 2.0, 9.0))
            .mark(Front(rgb(0xd5dfe8), 0.7, -13.0, 11.0))
            .muzzle(0xdfe7ee)
            .big_nose(3.2, INK)
            .whiskers(0xdfe7ee)
            .no_feet()
            .part(part(1.4, -14.0, 2.0, 15.0, 5.0, 2.6).colour(0x7f94ab).loose(0.3).out(0.85))
            .tail(tail(17.0, 7.0, 5.0, 0x8fa3b8).hook(1.0))
            .gait(Gait::Hop)
            .pitch(0.9),
    );
    a.push(
        Shape::new(Water, "Octopus", 0xe0607e)
            .build(1.02, 1.0, -0.2)
            .mark(Dots(rgb(0xf08ba2), 2.2, 9.0))
            .cheeks(0xf7a6b6)
            .no_feet()
            .parts(arm_row(0xe0607e, 0xf7b3c1))
            .gait(Gait::Glide)
            .pitch(1.1),
    );
    let frills = |tilt: f32, y: f32| {
        part(1.4, y, tilt, 15.0, 2.6, 1.6).curve(-0.4).colour(0xe8638c).tip(0xf59ab6, 0.6).loose(0.8).mood(0.5).out(0.85).layer(Layer::Back)
    };
    a.push(
        Shape::new(Water, "Axolotl", 0xf9bccb)
            .ring(0xd58aa0)
            .build(1.08, 0.9, 0.05)
            .cheeks(0xf28fa9)
            .parts([frills(0.7, 14.0), frills(1.15, 10.0), frills(1.6, 6.0)])
            .tail(tail(27.0, 6.6, 1.6, 0xf9bccb).hook(0.6))
            .pitch(1.5),
    );
    a.push(
        Shape::new(Water, "Shark", 0x6d8aa6)
            .mark(Front(rgb(0xf0f4f7), 0.85, -13.0, 14.0))
            .teeth(1.4)
            .no_feet()
            .part(part(0.0, 21.0, -0.2, 17.0, 7.5, 1.0).curve(-0.7).colour(0x5b7894).loose(0.1).layer(Layer::Back))
            .part(part(1.4, -8.0, 1.95, 16.0, 5.0, 1.4).colour(0x5b7894).loose(0.3).mood(0.3))
            .tail(tail(25.0, 5.5, 1.6, 0x6d8aa6).hook(1.7))
            .gait(Gait::Glide)
            .pitch(0.7),
    );
    a.push(
        Shape::new(Water, "Whale", 0x3f78b8)
            .build(1.24, 0.84, 0.14)
            .mark(Dip(rgb(0xe6f0f6), -11.0))
            .no_feet()
            .cheeks(0x7fb0de)
            .part(part(1.4, -12.0, 2.0, 15.0, 5.0, 2.0).colour(0x356aa6).loose(0.3))
            .part(part(0.0, 19.0, -0.5, 13.0, 2.0, 2.8).curve(-1.4).colour(0xaee0f5).loose(0.9))
            .part(part(0.0, 19.0, 0.5, 13.0, 2.0, 2.8).curve(1.4).colour(0xaee0f5).loose(0.9))
            .tail(tail(23.0, 6.5, 5.0, 0x3f78b8).hook(1.6))
            .gait(Gait::Glide)
            .pitch(0.4),
    );
    a.push(
        Shape::new(Water, "Frog", 0x6cc04a)
            .build(1.14, 0.82, 0.08)
            .mark(Front(rgb(0xe9f2b8), 0.86, -14.0, 11.0))
            .mark(Dots(rgb(0x57a639), 2.0, 11.0))
            .cheeks(0xf2a07b)
            .eyes_on_top()
            .feet_wide(1.3)
            .gait(Gait::Hop)
            .pitch(0.8),
    );
    a.push(
        Shape::new(Water, "Turtle", 0x8fc26a)
            .build(0.98, 0.94, 0.0)
            .mark(Front(rgb(0xf1e3a8), 0.74, -14.0, 11.0))
            .cheeks(0xe8a878)
            .ruff(ruff(0x8a6a3e, 0x5e4526, -5.0, 28.0).lumps(9.0, 2.0, 0.0))
            .part(arms(0x7fb35b))
            .pitch(0.7),
    );
    a.push(
        Shape::new(Water, "Crab", 0xe4523b)
            .build(1.24, 0.74, 0.06)
            .mark(Dots(rgb(0xf27d63), 1.8, 9.0))
            .cheeks(0xf59a7f)
            .part(part(1.45, -2.0, 0.95, 13.0, 3.0, 3.0).colour(0xd34630).curve(-0.7).loose(0.3).mood(0.6).out(0.98))
            .part(part(1.45, 8.0, 0.25, 7.0, 6.0, 5.0).colour(0xe4523b).loose(0.4).mood(0.6).out(1.35))
            .part(part(1.4, -15.0, 1.9, 10.0, 2.4, 1.4).colour(0xc93f2b).loose(0.2).out(0.95).layer(Layer::Back))
            .part(part(1.4, -11.0, 1.7, 11.0, 2.4, 1.4).colour(0xc93f2b).loose(0.2).out(0.95).layer(Layer::Back))
            .pitch(1.4),
    );

    // Tiny.
    a.push(
        Shape::new(Tiny, "Bee", 0xffcb3d)
            .build(1.0, 0.9, 0.0)
            .mark(Bands(rgb(0x33272a), 13.0))
            .mark(Front(rgb(0xffcb3d), 0.95, 6.0, 12.0))
            .cheeks(0xff9a5a)
            .part(feelers(0x33272a, 0x33272a, 12.0))
            .parts(bug_wings(0xe3f2fb))
            .tail(tail(9.0, 3.0, 0.7, 0x33272a).hook(0.4))
            .no_feet()
            .hover(14.0)
            .pitch(1.9),
    );
    a.push(
        Shape::new(Tiny, "Ladybird", 0xe23a34)
            .build(1.12, 0.84, 0.02)
            .mark(Dots(rgb(0x2a2228), 3.4, 13.0))
            .mark(Front(rgb(0x2a2228), 0.92, 4.0, 13.0))
            .feet(0x2a2228)
            .part(feelers(0x2a2228, 0x2a2228, 11.0))
            .pitch(1.8),
    );
    a.push(
        Shape::new(Tiny, "Snail", 0xe8c9a2)
            .build(0.96, 0.9, 0.1)
            .ring(0xb48f68)
            .cheeks(0xf0a48c)
            .no_feet()
            .part(feelers(0xe8c9a2, 0xc99a70, 14.0))
            .ruff(ruff(0xd0745a, 0x9c4a3c, 4.0, 22.0).back(1.0).swirl())
            .tail(tail(13.0, 7.0, 2.0, 0xe8c9a2).hook(0.1).root(Root::Tail, -18.0))
            .gait(Gait::Glide)
            .pitch(1.2),
    );
    let flutter = |y: f32, tilt: f32, len: f32, r: f32, c: u32, t: u32| {
        part(1.5, y, tilt, len, 4.0, r).bulge(3.0).colour(c).tip(t, 0.7).flap(0.4).loose(0.2).out(0.55).layer(Layer::Back)
    };
    a.push(
        Shape::new(Tiny, "Butterfly", 0x4a3f63)
            .build(0.84, 0.92, 0.0)
            .cheeks(0xa07bb8)
            .part(feelers(0x4a3f63, 0xf6c25b, 14.0))
            .parts([
                flutter(6.0, 0.85, 26.0, 9.0, 0xf08a3c, 0xf6d06a),
                flutter(-4.0, 1.75, 20.0, 7.5, 0xe0597a, 0xf6b0b8),
            ])
            .no_feet()
            .hover(16.0)
            .pitch(1.7),
    );

    // Myth.
    a.push(
        Shape::new(Myth, "Unicorn", 0xfaf5fb)
            .ring(0xb9a3cc)
            .build(0.98, 1.04, 0.0)
            .muzzle(0xfde6ee)
            .cheeks(0xf9bdd3)
            .feet(0xd9b8ea)
            .part(part(0.0, 21.0, 0.08, 23.0, 3.6, 0.7).colour(0xf7cf63).rings(6.0).loose(0.0).out(0.4).layer(Layer::Front))
            .part(part(1.05, 17.5, 0.22, 11.0, 4.4, 1.5).inner(PINK).mood(0.8))
            .parts(mane(&[0xf58fb4, 0xf9c46b, 0x8fd9a8, 0x86bdf2, 0xb79af0]))
            .tail(tail(38.0, 5.0, 2.4, 0xf58fb4).bushy(4.6, 0.5).rings(0x9fc4f7, 3.0).tip(0xb79af0, 0.74).hook(0.9))
            .pitch(1.25),
    );
    a.push(
        Shape::new(Myth, "Dragon", 0x2f9c93)
            .build(1.06, 1.0, 0.1)
            .mark(Front(rgb(0xf4d58c), 0.62, -14.0, 14.0))
            .mark(Dots(rgb(0x278279), 1.8, 8.0))
            .muzzle(0x49b3a8)
            .eyes(Eyes::Slit(rgb(0xffd75e)))
            .teeth(0.8)
            .part(horns(0xf1dfb8, 15.0, 3.2, -0.6))
            .part(part(0.0, 23.0, 0.0, 7.0, 3.2, 0.9).colour(0xe2703f).loose(0.0).layer(Layer::Back))
            .parts(wings(0x237a73, 0xe2703f, 1.0))
            .tail(tail(38.0, 6.6, 2.0, 0x2f9c93).bushy(4.6, 0.94).tip(0xe2703f, 0.84))
            .pitch(0.7),
    );
    a.push(
        Shape::new(Myth, "Phoenix", 0xf0522f)
            .mark(Fade(rgb(0xffc247)))
            .mark(Patch(rgb(0xffe39a), 1.1, 0.0))
            .feet(0xe08a1e)
            .part(beak(0xffc247, 7.0, 4.0))
            .part(part(0.0, 21.0, -0.5, 14.0, 3.6, 1.0).curve(-0.6).colour(0xffc247).loose(0.8).mood(-0.4))
            .part(part(0.0, 23.0, 0.0, 17.0, 3.8, 1.0).colour(0xff8a2c).loose(0.8))
            .part(part(0.0, 21.0, 0.5, 14.0, 3.6, 1.0).curve(0.6).colour(0xffc247).loose(0.8).mood(0.4))
            .parts(wings(0xe03a2a, 0xffc247, 1.12))
            .tail(tail(44.0, 4.4, 2.0, 0xf0522f).bushy(4.0, 0.8).tip(0xffc247, 0.62).hook(0.7))
            .hover(13.0)
            .pitch(1.1),
    );
    let plume = |tilt: f32| {
        part(0.0, -12.0, tilt, 38.0, 3.0, 2.0).curve(-tilt * 0.55).bulge(5.0).colour(0xfaf3ea).tip(0xe8604c, 0.74).loose(0.55).out(0.2).layer(Layer::Back)
    };
    a.push(
        Shape::new(Myth, "Kitsune", 0xfaf3ea)
            .ring(0xc48f84)
            .mark(Blaze(rgb(0xe8604c), 0.10))
            .mark(Front(rgb(0xfaf3ea), 0.5, -4.0, 9.0))
            .nose(2.5, 0x5a2f2f)
            .cheeks(0xf3a79a)
            .part(part(1.2, 15.0, 0.25, 17.0, 7.6, 1.3).inner(0xe8604c).mood(0.8))
            .parts([plume(-1.35), plume(-0.85), plume(0.85), plume(1.35)])
            .tail(tail(36.0, 3.0, 2.0, 0xfaf3ea).bushy(6.0, 0.6).tip(0xe8604c, 0.72))
            .pitch(1.2),
    );
    a.push(
        Shape::new(Myth, "Jackalope", 0xb98d62)
            .belly(0xf1e2cb)
            .muzzle(0xf1e2cb)
            .nose(2.1, 0xe08a8a)
            .teeth(0.9)
            .part(part(1.0, 17.0, 0.75, 25.0, 4.6, 2.6).bulge(1.2).inner(PINK).loose(0.7).mood(0.9))
            .parts(antlers(0x6e4f38))
            .tail(tail(6.0, 6.0, 5.5, 0xf1e2cb).hook(0.2))
            .gait(Gait::Hop)
            .pitch(1.4),
    );
    a.push(
        Shape::new(Myth, "Yeti", 0xe6f1f7)
            .build(1.14, 1.06, 0.08)
            .fluff(17.0, 2.2)
            .mark(Front(rgb(0x7fa8c4), 0.72, 2.0, 12.0))
            .teeth(0.9)
            .feet(0x7fa8c4)
            .part(horns(0x5f7488, 9.0, 3.0, -0.5))
            .part(arms(0xd8e7f0).out(0.98))
            .pitch(0.45),
    );
    a.push(
        Shape::new(Myth, "Griffin", 0xc9924f)
            .mark(Cap(rgb(0xf6efe2), -3.0, -3.0))
            .feet(0xe7a13d)
            .part(beak(0xe7a13d, 8.0, 4.4))
            .part(part(1.0, 18.0, 0.35, 11.0, 4.4, 1.2).colour(0xe5d8c0).mood(0.7))
            .parts(wings(0x9c6a35, 0xf6efe2, 1.05))
            .tail(tail(36.0, 2.8, 2.0, 0xc9924f).bushy(4.4, 0.95).tip(0x7a4f28, 0.8))
            .pitch(0.8),
    );

    // Odd, and entirely our own.
    let wisp = |turn: f32| part(turn, -18.0, 2.9, 9.0, 6.2, 3.2).loose(0.9).out(0.8);
    a.push(
        Shape::new(Odd, "Ghost", 0xe9ecfb)
            .ring(0x9aa0c8)
            .build(0.98, 0.98, -0.1)
            .mark(Fade(rgb(0xb9c2ee)))
            .cheeks(0xd9bdf0)
            .no_feet()
            .parts([wisp(0.0), wisp(1.0)])
            .part(arms(0xdfe4fa))
            .hover(13.0)
            .pitch(1.3),
    );
    a.push(
        Shape::new(Odd, "Robot", 0xb7c3cf)
            .build(1.02, 0.94, -0.1)
            .boxy(0.95)
            .gloss(1.0)
            .mark(Front(rgb(0x26313f), 0.86, 4.0, 11.5))
            .eyes(Eyes::Glow(rgb(0x7ff0e0)))
            .feet(0x6f7f90)
            .part(part(0.0, 21.0, 0.0, 13.0, 1.4, 1.4).colour(0x6f7f90).tip(0xff6b5c, 0.8).loose(0.5).bulge(0.0))
            .part(part(0.0, 33.0, 0.0, 0.5, 3.0, 3.0).colour(0xff6b5c).loose(1.5))
            .part(part(1.5, 3.0, 1.57, 3.5, 4.6, 4.6).colour(0x8b9bab).loose(0.0).out(1.0))
            .part(arms(0x8b9bab).out(1.0))
            .pitch(1.0),
    );
    a.push(
        Shape::new(Odd, "Moonling", 0x8f86d8)
            .build(0.96, 1.04, -0.18)
            .mark(Stars(rgb(0xe9e4ff)))
            .eye_size(1.2)
            .cheeks(0xc3a2ee)
            .part(part(0.42, 21.0, 0.35, 15.0, 1.4, 1.2).curve(0.5).colour(0x8f86d8).loose(1.0).mood(0.8))
            .part(part(0.62, 33.0, 0.3, 1.0, 3.6, 3.6).colour(0xf7e58a).loose(1.6).out(2.2))
            .part(arms(0x7f76c9))
            .pitch(1.6),
    );
    a.push(
        Shape::new(Odd, "Puffcap", 0xf5e8d3)
            .ring(0xb99f80)
            .build(0.88, 0.92, 0.1)
            .cheeks(0xf4b49c)
            .hat(Hat { colour: rgb(0x2f8f8a), spots: Some(rgb(0xf7e9b8)), y: 13.0, wide: 32.0, tall: 20.0 })
            .part(arms(0xeadbc2))
            .pitch(1.2),
    );
    a.push(
        Shape::new(Odd, "Cactus", 0x4f9e5e)
            .build(0.86, 1.12, -0.1)
            .mark(Ribs(rgb(0x3b8049), 4.0))
            .feet(0xc4714a)
            .cheeks(0x86c98a)
            .part(part(1.45, 0.0, 1.35, 13.0, 4.6, 4.2).curve(-1.7).colour(0x4f9e5e).loose(0.2).mood(0.5).out(0.9))
            .part(part(0.0, 25.0, -0.7, 5.0, 3.4, 2.6).colour(0xf06c93).loose(0.3).layer(Layer::Front))
            .part(part(0.0, 25.0, 0.7, 5.0, 3.4, 2.6).colour(0xf06c93).loose(0.3).layer(Layer::Front))
            .part(part(0.0, 25.0, 0.0, 6.0, 3.4, 2.6).colour(0xf58fae).loose(0.3).layer(Layer::Front))
            .pitch(0.95),
    );
    a.push(
        Shape::new(Odd, "Pumpkin", 0xee7f27)
            .build(1.2, 0.86, -0.1)
            .mark(Ribs(rgb(0xc45d14), 3.4))
            .eyes(Eyes::Glow(rgb(0xffe27a)))
            .teeth(1.0)
            .feet(0x5f8a3d)
            .part(part(0.0, 19.0, 0.25, 10.0, 3.8, 2.6).curve(0.8).colour(0x5f8a3d).loose(0.2).layer(Layer::Front))
            .part(part(0.0, 21.0, 1.2, 12.0, 1.6, 3.8).curve(0.7).colour(0x6fa347).loose(0.6).layer(Layer::Front))
            .pitch(0.75),
    );
    a.push(
        Shape::new(Odd, "Nimbus", 0xe8eef8)
            .ring(0x9fb0cc)
            .build(1.22, 0.8, -0.1)
            .fluff(10.0, 4.2)
            .mark(Fade(rgb(0xb4c4e2)))
            .cheeks(0xf4b9cb)
            .no_feet()
            .part(part(0.0, -19.0, 2.8, 12.0, 3.0, 0.8).curve(0.8).colour(0xffd65c).loose(0.3).layer(Layer::Back))
            .hover(18.0)
            .pitch(1.4),
    );
    a.push(
        Shape::new(Odd, "Ember", 0xff7a2f)
            .pointed(0.9)
            .build(0.98, 1.02, 0.05)
            .mark(Fade(rgb(0xffd45e)))
            .cheeks(0xffb24f)
            .part(part(0.8, 15.0, 0.15, 17.0, 5.6, 0.9).curve(-0.7).loose(1.0).mood(0.4))
            .part(part(0.0, 21.0, 0.0, 21.0, 6.0, 0.9).loose(1.2).layer(Layer::Front))
            .hover(6.0)
            .pitch(1.25),
    );
    a.push(
        Shape::new(Odd, "Sprout", 0xa6cf62)
            .build(1.02, 0.9, 0.08)
            .cheeks(0xf0b56b)
            .feet(0x8a6a45)
            .part(part(0.0, 20.0, 0.0, 9.0, 1.5, 1.4).colour(0x5f9a3e).loose(0.5))
            .part(part(0.0, 28.0, 0.95, 14.0, 1.6, 0.8).bulge(4.2).curve(0.4).colour(0x6fbf4a).loose(0.9).mood(0.8))
            .part(part(0.0, 28.0, -0.95, 14.0, 1.6, 0.8).bulge(4.2).curve(-0.4).colour(0x82cf58).loose(0.9).mood(-0.8))
            .pitch(1.55),
    );
    a.push(
        Shape::new(Odd, "Gloam", 0x2a2350)
            .build(1.0, 1.02, 0.02)
            .pointed(0.6)
            .mark(Stars(rgb(0xfff1c4)))
            .mark(Fade(rgb(0x6a3f8f)))
            .eyes(Eyes::Glow(rgb(0xffe08a)))
            .no_feet()
            .parts([wisp(0.0), wisp(1.0)])
            .part(part(1.1, 15.0, 0.4, 16.0, 6.0, 1.0).curve(-0.5).loose(0.4).mood(0.7))
            .tail(tail(36.0, 5.0, 1.4, 0x6a3f8f).hook(1.1))
            .hover(10.0)
            .pitch(0.75),
    );
    a.push(
        Shape::new(Odd, "Peeper", 0xb0467e)
            .build(1.04, 0.96, 0.04)
            .eyes(Eyes::One)
            .mark(Dots(rgb(0xc9659a), 2.6, 10.0))
            .teeth(0.8)
            .part(part(0.0, 21.0, 0.1, 9.0, 3.4, 1.0).curve(0.6).colour(0xf5dfa8).rings(3.0).loose(0.0))
            .part(arms(0x9c3a6d))
            .tail(tail(30.0, 5.0, 1.8, 0xb0467e).tip(0xf5dfa8, 0.82))
            .pitch(0.85),
    );
    a.push(
        Shape::new(Odd, "Grumble", 0x8b8d8a)
            .build(1.14, 0.9, 0.02)
            .boxy(0.5)
            .gloss(0.2)
            .mark(Tiles(rgb(0x9b9d99), 13.0))
            .mark(Cap(rgb(0x6f9c4e), 15.0, -3.0))
            .eyes(Eyes::Glow(rgb(0xffb35c)))
            .part(arms(0x7c7e7b).out(1.0))
            .part(part(0.0, 22.0, 0.3, 9.0, 1.2, 1.0).colour(0x5b8a3d).tip(0xf7f0f5, 0.7).loose(0.8))
            .pitch(0.4),
    );
    a.push(
        Shape::new(Odd, "Snowfolk", 0xf3f7fc)
            .ring(0x92a6bd)
            .build(1.08, 1.02, 0.12)
            .cheeks(0xf6bcc4)
            .part(part(0.0, -1.5, 1.75, 11.0, 2.4, 0.7).colour(0xf08a35).rings(4.0).loose(0.0).out(0.85).layer(Layer::Front))
            .hat(Hat { colour: rgb(0x4568b8), spots: Some(rgb(0xf3f7fc)), y: 19.0, wide: 20.0, tall: 13.0 })
            .part(part(1.45, 0.0, 1.0, 15.0, 1.4, 1.0).colour(0x6b4c38).loose(0.2).mood(0.6))
            .pitch(1.05),
    );
    a
}
