//! New creatures made out of old ones. A recipe names four of them. The first
//! gives the body, the second what is on its head, the third the tail and the
//! wings and the fourth the coat, as in `tiger+bunny+dragon+bee`.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, OnceLock};

use crate::coat::Pelt;
use crate::limb::mix;
use crate::math::*;
use crate::sail::{Held, Sail};
use crate::shape::*;
use crate::shapes;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Body,
    Head,
    Tail,
    Coat,
}

pub const ROLES: [Role; 4] = [Role::Body, Role::Head, Role::Tail, Role::Coat];

/// Places in `shapes::all()`, in the order of `ROLES`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Recipe(pub [usize; 4]);

fn plain(name: &str) -> impl Iterator<Item = char> + '_ {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase)
}

impl Recipe {
    /// Capital letters, spaces and dashes make no difference.
    pub fn parse(text: &str) -> Option<Recipe> {
        let mut found = [0; 4];
        let mut words = text.split('+');
        for slot in &mut found {
            let word = words.next()?;
            *slot = shapes::all().iter().position(|s| plain(s.name).eq(plain(word)))?;
        }
        words.next().is_none().then_some(Recipe(found))
    }

    /// The recipe in something people pass around, which can also be a whole link
    /// with the recipe after its # sign.
    pub fn find(text: &str) -> Option<Recipe> {
        let text = text.rsplit('#').next()?.trim();
        if text.len() > 400 {
            return None;
        }
        let (mut plain, mut i) = (Vec::new(), 0);
        while let Some(b) = text.as_bytes().get(i) {
            let code = text.get(i + 1..i + 3).filter(|_| *b == b'%').and_then(|c| u8::from_str_radix(c, 16).ok());
            plain.push(code.unwrap_or(*b));
            i += if code.is_some() { 3 } else { 1 };
        }
        Recipe::parse(&String::from_utf8_lossy(&plain))
    }

    /// Four that are likely to look good together. The same `seed` gives the same one.
    pub fn random(seed: u32) -> Recipe {
        let mut dice = Rng::new((seed as u64) << 1);
        let n = shapes::all().len();
        let mut pick = |role: Role| loop {
            let i = (dice.next() % n as u64) as usize;
            if i > 0 && gives(role, i) {
                return i;
            }
        };
        loop {
            let r = Recipe(ROLES.map(&mut pick));
            if r.is_tasteful() {
                return r;
            }
        }
    }

    pub fn of(self, role: Role) -> &'static Shape {
        &shapes::all()[self.0[role as usize]]
    }

    /// The creature itself. The same recipe always gives the same one.
    pub fn shape(self) -> &'static Shape {
        static MADE: OnceLock<Mutex<HashMap<Recipe, &'static Shape>>> = OnceLock::new();
        if self.0.iter().all(|i| *i == self.0[0]) {
            return self.of(Role::Body);
        }
        let mut made = MADE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
        made.entry(self).or_insert_with(|| {
            let mut s = Box::leak(Box::new(self.build()));
            if let Some(line) = Recipe::line_eyes(s) {
                let mut lined = s.clone();
                lined.look.ring = Some(line);
                s = Box::leak(Box::new(lined));
            }
            s
        })
    }
}

/// The recipe as people write it, which is also the name of the creature it makes.
impl fmt::Display for Recipe {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let words = ROLES.map(|r| self.of(r).name.to_lowercase().replace(' ', "-"));
        f.write_str(&words.join("+"))
    }
}

// Taking creatures apart

/// Which part of a creature something belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    /// The face, the clothes and everything it could not do without.
    Body,
    Arm,
    Wing,
    Head,
    Tail,
}

fn place_of_part(owner: &Shape, p: &Part) -> Place {
    let high = p.y / owner.build.tall;
    let detail = p.layer == Layer::Front && p.turn == 0.0 && p.len < 4.0 && p.r0 < 1.9 && p.y < 15.0;
    match () {
        // A mane is short and tail feathers are long.
        _ if p.trail && p.len < 20.0 => Place::Head,
        _ if p.trail => Place::Tail,
        _ if p.forward || detail => Place::Body,
        _ if p.inner.is_some() => Place::Head,
        _ if p.r0 > 9.0 => Place::Body,
        _ if p.flap > 0.0 => Place::Wing,
        _ if high >= 11.5 || owner.name == "Axolotl" => Place::Head,
        _ if p.turn >= 1.3 && p.len >= 5.0 && high > -6.0 && p.colour.is_some() => Place::Arm,
        _ => Place::Body,
    }
}

fn place_of_sail(owner: &Shape, f: &Sail) -> Place {
    match f.held() {
        _ if f.is_own() => Place::Body,
        Held::OnTail => Place::Tail,
        Held::Pair if f.is_wing() => Place::Wing,
        Held::Pair if f.front => Place::Arm,
        Held::Pair => Place::Head,
        Held::Trails => match owner.name {
            "Shark" | "Dragon" | "Crocodile" => Place::Tail,
            "Snail" => Place::Body,
            "Unicorn" => Place::Head,
            _ if f.height() > 10.0 => Place::Head,
            _ => Place::Tail,
        },
        Held::Middle if f.front && matches!(owner.name, "Flowerpot" | "Lantern") => Place::Body,
        Held::Middle if f.height() > 12.0 => Place::Head,
        Held::Middle if f.front => Place::Body,
        Held::Middle => Place::Tail,
    }
}

/// A mane belongs to the head. Spines and shells belong with the tail.
fn is_mane(r: &Ruff) -> bool {
    r.back == 0.0 && r.open < 0.5
}

/// Whether the creature at this place has anything to give for a role.
pub fn gives(role: Role, i: usize) -> bool {
    let s = &shapes::all()[i];
    let some = |place: Place| s.parts.iter().any(|p| place_of_part(s, p) == place) || s.sails.iter().any(|f| place_of_sail(s, f) == place);
    match role {
        Role::Body | Role::Coat => true,
        Role::Head => s.is_ink() || some(Place::Head) || s.ruff.as_ref().is_some_and(is_mane),
        Role::Tail => {
            some(Place::Tail) || some(Place::Wing) || s.ruff.is_some_and(|r| !is_mane(&r)) || s.tail.is_some_and(|t| t.root == Root::Tail)
        }
    }
}

// Colours

fn bright(c: C3) -> f32 {
    c[0] * 0.3 + c[1] * 0.6 + c[2] * 0.1
}

fn apart(a: C3, b: C3) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

/// The same colour, this much brighter or darker.
fn shade(c: C3, k: f32) -> C3 {
    if k <= 1.0 {
        c.map(|x| x * k)
    } else {
        mix(c, [1.0; 3], clamp01((k - 1.0) * bright(c) / (1.0 - bright(c)).max(0.05)))
    }
}

/// Moves colours from one coat to another. Shades of the old coat become the same
/// shades of the new one. Anything else is typical of its owner and stays.
struct Dye {
    from: C3,
    to: C3,
    same: bool,
}

impl Dye {
    fn new(from: &Shape, to: &Shape) -> Dye {
        Dye { from: from.coat, to: to.coat, same: from.name == to.name }
    }

    fn follows(&self, c: C3) -> bool {
        let hue = |c: C3| c.map(|x| x / c[0].max(c[1]).max(c[2]).max(0.05));
        let k = bright(c) / bright(self.from).max(0.01);
        apart(c, self.from) < 0.12 || apart(hue(c), hue(self.from)) < 0.17 && (0.5..1.7).contains(&k) && bright(self.from) > 0.15
    }

    fn on(&self, c: C3) -> C3 {
        if self.same || !self.follows(c) {
            return c;
        }
        shade(self.to, (bright(c) / bright(self.from).max(0.02)).clamp(0.5, 1.8))
    }

    /// For ears, which should look grown and not glued on. Black ones stay black.
    fn ear(&self, c: C3, accent: Option<C3>) -> C3 {
        if self.same || self.follows(c) {
            return self.on(c);
        }
        if bright(c) < 0.24 && bright(self.to) > 0.3 {
            return c;
        }
        accent.unwrap_or_else(|| shade(self.to, (bright(c) / bright(self.from)).clamp(0.55, 1.4)))
    }

    /// Stripes and tips that would vanish on the new colour get darker or paler.
    fn seen(&self, c: C3, on: C3) -> C3 {
        let c = self.on(c);
        if self.same || apart(c, on) > 0.2 {
            return c;
        }
        if bright(on) > 0.35 { shade(on, 0.6) } else { mix(on, [1.0; 3], 0.45) }
    }
}

/// The colour that stands out most from the coat, if it has markings.
fn accent(s: &Shape) -> Option<C3> {
    use Pattern::*;
    s.patterns.iter().find_map(|p| match *p {
        Tiger(c, _) | Zebra(c, _) | Bands(c, _) | Dots(c, ..) | Rosettes(c, ..) | Spot(c, ..) | Tiles(c, _) | Bars(c, _) | Cap(c, ..) | Dip(c, _) => {
            Some(c).filter(|c| apart(*c, s.coat) > 0.3)
        }
        _ => None,
    })
}

/// Markings keep their distance from the top and bottom of a taller or flatter body.
fn stretched(p: &Pattern, k: f32) -> Pattern {
    use Pattern::*;
    match *p {
        Front(c, w, y, h) => Front(c, w, y * k, h * k),
        Cap(c, y, dip) => Cap(c, y * k, dip * k),
        Dip(c, y) => Dip(c, y * k),
        Belt(c, y, h) => Belt(c, y * k, h),
        Spot(c, a, y, r) => Spot(c, a, y * k, r),
        p => p,
    }
}

/// A dark visor for lit eyes, or a dial. It goes with the face and not the coat.
fn plate(s: &Shape) -> Option<Pattern> {
    let lit = matches!(s.look.eyes, Eyes::Glow(_));
    let dial = s.name == "Dingle";
    s.patterns.iter().copied().find(|p| matches!(*p, Pattern::Front(_, _, y, _) if y > -2.0 && (lit || dial)))
}

// Putting one together

/// How high the head really reaches, with any lumps on it.
fn crown(s: &Shape) -> f32 {
    let lumps = s.parts.iter().filter(|p| p.r0 > 9.0 && p.y > 8.0).map(|p| p.y + p.r0 * 0.75);
    lumps.fold(s.top(), f32::max)
}

/// From a place on one body to the same place on another.
struct Fit<'a> {
    from: &'a Shape,
    to: &'a Shape,
    same: bool,
    tall: f32,
    wide: f32,
}

impl<'a> Fit<'a> {
    fn new(from: &'a Shape, to: &'a Shape) -> Fit<'a> {
        Fit {
            from,
            to,
            same: from.name == to.name,
            tall: to.build.tall / from.build.tall,
            wide: to.build.wide / from.build.wide,
        }
    }

    fn height(&self, y: f32) -> f32 {
        if self.same {
            y
        } else if y > 6.0 {
            lerp(y * self.tall, y / self.from.top() * crown(self.to), smooth(6.0, 14.0, y))
        } else {
            y * self.tall
        }
    }

    /// What to do to a distance from the middle at this height, given that it is
    /// a share of how wide the body is there.
    fn reach(&self, y: f32) -> f32 {
        if self.same {
            return 1.0;
        }
        let here = self.to.half_width(self.height(y)).max(4.0);
        let there = self.from.half_width(y).max(4.0);
        // On lumps and pointed heads there may be nothing left at that height.
        (there * self.wide * 0.82 / here).max(1.0)
    }

    /// Eyes on top of the head need room, so hats and horns sit higher there.
    fn over_eyes(&self, y: f32) -> f32 {
        if self.same || y < 10.0 { 0.0 } else { self.to.look.eye_lift.max(0.0) * 0.4 }
    }

    fn part(&self, p: &Part) -> Part {
        let up = if p.turn < 0.3 { self.over_eyes(p.y) } else { 0.0 };
        Part { y: self.height(p.y) + up, out: p.out * self.reach(p.y), ..*p }
    }

    fn sail(&self, f: &Sail) -> Sail {
        if self.same {
            return f.clone();
        }
        let y = f.height();
        let round = f.held() == Held::Middle && f.front;
        // Hats, shells and other things as big as the body grow with it.
        let size = if round || f.span() > 38.0 { ((self.wide + self.tall) * 0.5).clamp(0.72, 1.35) } else { 1.0 };
        let out = if f.held() == Held::Trails { self.wide } else { self.reach(y) };
        let up = if round { self.over_eyes(y) } else { 0.0 };
        f.clone().moved(self.height(y) + up, out, size)
    }
}

impl Recipe {
    fn is_tasteful(self) -> bool {
        let [body, head, tail, coat] = self.0;
        body != head && body != tail && head != tail && body != coat
    }

    /// Puts one together from its parts. `shape` remembers what it made and this does not.
    pub fn build(self) -> Shape {
        let [body, head, tail, coat] = ROLES.map(|r| self.of(r));
        let mut s = Shape { name: Box::leak(self.to_string().into_boxed_str()), ..body.clone() };
        if s.is_ink() {
            (s.pack, s.build.tip) = (Pack::Odd, 0.55);
        }
        let new_coat = coat.name != body.name;
        let mark = accent(coat);

        // The coat.
        let k = body.build.tall / coat.build.tall;
        s.coat = coat.coat;
        s.gloss = coat.gloss;
        s.fluff = coat.fluff;
        s.patterns = coat.patterns.iter().map(|p| if new_coat { stretched(p, k) } else { *p }).collect();
        if new_coat {
            s.patterns.extend(plate(body).map(|p| match p {
                Pattern::Front(c, w, y, h) if bright(c) < 0.1 => Pattern::Front(mix(c, coat.coat, 0.12), w, y, h),
                p => p,
            }));
            self.colour_face(&mut s, body, coat);
        }

        // Everything that sticks out, one owner after another so that each keeps
        // its own order.
        let has = |s: &Shape, place: Place, part: bool| {
            if part {
                s.parts.iter().any(|p| !p.web && place_of_part(s, p) == place)
            } else {
                s.sails.iter().any(|f| place_of_sail(s, f) == place) || s.parts.iter().any(|p| p.web)
            }
        };
        let folded = has(tail, Place::Wing, true);
        let wings = folded || has(tail, Place::Wing, false);
        let wanted = |owner: &Shape, place: Place, is_part: bool| match place {
            Place::Body => owner.name == body.name,
            Place::Head => owner.name == head.name,
            Place::Tail => owner.name == tail.name,
            // Folded wings lie where the arms are.
            Place::Arm => owner.name == body.name && (!folded || owner.name == tail.name),
            // A bird keeps its wings and so does anything that needs them to fly.
            Place::Wing => owner.name == tail.name || owner.name == body.name && if is_part { !folded } else { !wings && body.hover > 0.0 },
        };
        (s.parts, s.sails) = (Vec::new(), Vec::new());
        let mut owners = vec![tail, body, head];
        owners.dedup_by_key(|o| o.name);
        if owners.len() == 3 && owners[0].name == owners[2].name {
            owners.pop();
        }
        for owner in owners {
            let (fit, dye) = (Fit::new(owner, body), Dye::new(owner, coat));
            for p in &owner.parts {
                let place = place_of_part(owner, p);
                if wanted(owner, place, !p.web) {
                    let mut p = fit.part(p);
                    self.colour_part(&mut p, place, owner, coat, &dye, mark);
                    s.parts.push(p);
                }
            }
            for f in &owner.sails {
                if owner.name == "Rhino" && owner.name != body.name && owner.name == head.name {
                    // The horn moves up from the nose, which stays as it was.
                    s.sails.push(f.clone().moved(body.top() * 0.62, 1.0, 0.95));
                } else if wanted(owner, place_of_sail(owner, f), false) {
                    s.sails.push(fit.sail(f).dyed(|c| dye.on(c)));
                }
            }
        }
        if head.is_ink() && !body.is_ink() {
            // The curl of the original.
            let y = crown(body) - 3.0;
            s.parts.push(part(0.0, y, 0.12, 23.0, 7.0, 1.3).curve(1.9).loose(0.8).mood(0.5).out(0.0));
        }

        // The tail, and the collar.
        let (fit, dye) = (Fit::new(tail, body), Dye::new(tail, coat));
        let trunk = body.tail.filter(|t| t.root == Root::Trunk);
        s.tail = tail.tail.filter(|t| t.root == Root::Tail || tail.name == body.name).map(|t| {
            let colour = dye.on(t.colour);
            Tail {
                y: fit.height(t.y),
                colour,
                tip: t.tip.map(|(c, from)| (dye.seen(c, colour), from)),
                rings: t.rings.map(|(c, n)| (dye.seen(c, colour), n)),
                ..t
            }
        });
        if let (Some(t), true) = (trunk, tail.name != body.name) {
            let colour = Dye::new(body, coat).on(t.colour);
            if s.tail.is_none() {
                s.tail = Some(Tail { colour, ..t });
            } else {
                // Only one part can have real physics and the tail has it.
                s.parts.push(Part { colour: Some(colour), ..part(0.0, t.y, 2.7, 25.0, t.r0, t.r1).curve(-1.5).forward().loose(0.5) });
            }
        }
        let collar = |from: &'static Shape| {
            let (fit, dye) = (Fit::new(from, body), Dye::new(from, coat));
            from.ruff.map(|r| Ruff { colour: dye.on(r.colour), edge: dye.on(r.edge), y: fit.height(r.y), r: r.r * (fit.wide + fit.tall) * 0.5, ..r })
        };
        s.ruff = collar(tail).filter(|r| !is_mane(r)).or_else(|| collar(head).filter(is_mane));
        s
    }

    /// Pale eyes on a pale face need a line around them.
    fn line_eyes(made: &'static Shape) -> Option<C3> {
        let l = &made.look;
        let c = Pelt::new(made).plain(v(9.6 * l.eye_gap, 5.0 + l.eye_lift));
        (l.ring.is_none() && l.eyes == Eyes::Pale && bright(c) > 0.62).then(|| shade(c, 0.55))
    }

    /// The face stays the same and takes on the colours around it.
    fn colour_face(self, s: &mut Shape, body: &Shape, coat: &Shape) {
        let belly = coat.patterns.iter().find_map(|p| match *p {
            Pattern::Front(c, _, y, _) if y < -6.0 => Some(c),
            _ => None,
        });
        let l = &mut s.look;
        l.ring = coat.look.ring;
        l.muzzle = l.muzzle.map(|_| coat.look.muzzle.or(belly).unwrap_or_else(|| mix(coat.coat, [1.0, 0.95, 0.87], 0.5)));
        let around = l.muzzle.or(belly).unwrap_or(coat.coat);
        l.cheeks = coat.look.cheeks.or(l.cheeks.map(|_| mix(coat.coat, [0.95, 0.5, 0.58], 0.5)));
        let clear = |c: C3| if apart(c, around) > 0.25 { c } else if bright(around) > 0.3 { shade(around, 0.3) } else { mix(around, [1.0, 0.75, 0.8], 0.6) };
        l.nose = match l.nose {
            Nose::Heart(w, c) => Nose::Heart(w, clear(c)),
            Nose::Oval(w, c) => Nose::Oval(w, clear(c)),
            Nose::Nostrils(_) => Nose::Nostrils(shade(around, 0.35)),
            n => n,
        };
        l.whiskers = l.whiskers.map(|c| if apart(c, coat.coat) > 0.25 { c } else { clear(coat.coat) });
        if let Eyes::Slit(c) = l.eyes {
            if apart(c, coat.coat) < 0.3 && l.ring.is_none() {
                l.ring = Some(shade(coat.coat, 0.45));
            }
        }
        if plate(body).is_some() {
            l.ring = None;
        }
        // Birds have feet that go with their beak.
        let beak = |f: C3| body.parts.iter().any(|p| p.forward && p.colour.is_some_and(|c| apart(c, f) < 0.12));
        s.feet = body.feet.map(|f| if beak(f) { f } else { coat.feet.unwrap_or_else(|| shade(coat.coat, 0.75)) });
    }

    fn colour_part(self, p: &mut Part, place: Place, owner: &Shape, coat: &Shape, dye: &Dye, mark: Option<C3>) {
        if dye.same {
            return;
        }
        let nostril = place == Place::Body && p.layer == Layer::Front && p.len < 1.0 && p.r0 < 2.0;
        p.colour = p.colour.map(|c| match place {
            Place::Head if p.inner.is_some() => dye.ear(c, mark),
            // Arms like its own feet become arms like the new feet.
            Place::Arm if owner.feet == Some(c) => coat.feet.unwrap_or(coat.coat),
            Place::Arm => dye.ear(c, None),
            _ if nostril && owner.look.muzzle.is_some() => shade(coat.look.muzzle.unwrap_or(coat.coat), 0.35),
            _ => dye.on(c),
        });
        let on = p.colour.unwrap_or(coat.coat);
        p.inner = p.inner.map(|c| dye.seen(c, on));
        p.dipped = p.dipped.map(|c| dye.seen(c, on));
        p.tip = p.tip.map(|(c, from)| (dye.on(c), from));
    }
}

// Words

fn of_a(s: &Shape) -> String {
    format!("{} {}", if "AEIO".contains(&s.name[..1]) { "an" } else { "a" }, s.name)
}

/// What people would call the thing it has on its head.
fn on_head(s: &Shape, collar: bool) -> &'static str {
    match s.name {
        "Lion" if collar => "ears",
        "Rhino" => "horn",
        "Blot" => "curl",
        "Cow" | "Goat" | "Dragon" | "Yeti" | "Giraffe" => "horns",
        "Deer" | "Jackalope" => "antlers",
        "Unicorn" | "Narwhal" => "horn",
        "Lion" | "Horse" | "Zebra" => "mane",
        "Parrot" | "Rooster" | "Peacock" | "Phoenix" | "Chameleon" | "Loch monster" => "crest",
        "Chick" | "Sloth" => "hair",
        "Bee" | "Ladybird" | "Butterfly" | "Caterpillar" | "Moonling" | "Robot" => "feelers",
        "Snail" => "horns",
        "Axolotl" => "frills",
        "Whale" => "spout",
        "Inkcap" => "cap",
        "Flurry" => "hat",
        "Cactus" => "flower",
        "Flowerpot" => "leaves",
        "Pumpkin" => "stalk",
        "Cinder" => "flames",
        "Geode" => "crystals",
        "Dingle" => "bells",
        "Lantern" => "handle",
        "Tussock" => "grass",
        _ => "ears",
    }
}

fn behind(s: &Shape) -> &'static str {
    match s.name {
        "Turtle" | "Snail" => "shell",
        "Hedgehog" => "spines",
        "Loch monster" => "humps",
        "Penguin" => "flippers",
        "Kitsune" => "tails",
        "Bat" | "Bee" | "Butterfly" | "Dragon" | "Griffin" | "Phoenix" | "Parrot" | "Owl" | "Duck" | "Chick" => "wings",
        _ => "tail",
    }
}

impl Recipe {
    /// One line in plain words, like Tiger with the ears of a Bunny.
    pub fn describe(self) -> String {
        let [body, head, tail, coat] = ROLES.map(|r| self.of(r));
        let collar = tail.ruff.is_some_and(|r| !is_mane(&r));
        let mut bits = Vec::new();
        let mut without = Vec::new();
        for (role, from, what) in [(Role::Head, head, on_head(head, collar)), (Role::Tail, tail, behind(tail)), (Role::Coat, coat, "coat")] {
            if from.name == body.name {
                continue;
            }
            if gives(role, self.0[role as usize]) {
                bits.push(format!("the {what} of {}", of_a(from)));
            } else if gives(role, self.0[0]) {
                without.push(if role == Role::Head { on_head(body, false) } else { behind(body) });
            }
        }
        let list = |all: &[String]| match all {
            [] => String::new(),
            [one] => one.clone(),
            [most @ .., last] => format!("{} and {last}", most.join(", ")),
        };
        let mut out = body.name.to_string();
        if !bits.is_empty() {
            out += &format!(" with {}", list(&bits));
        }
        if !without.is_empty() {
            let bare: Vec<String> = without.iter().map(|w| w.to_string()).collect();
            out += &format!("{} without the {}", if bits.is_empty() { "" } else { " but" }, list(&bare));
        }
        out
    }
}
