//! Ink can be drawn as anything. A shape says how the same soft body looks and
//! moves as something else. Feelings, tricks and memory stay exactly the same.
//!
//! Places on the body use a turn around it, where 0 faces you and positive is to
//! the right, and a height, where 0 is its middle and up is positive.

use crate::math::*;
use crate::sail::Sail;

pub type C3 = [f32; 3];

pub const fn rgb(hex: u32) -> C3 {
    [(hex >> 16 & 255) as f32 / 255.0, (hex >> 8 & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0]
}

/// How the resting body is proportioned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
    pub wide: f32,
    pub tall: f32,
    /// How much of the drop's point is left. 0 is round on top.
    pub tip: f32,
    pub belly: f32,
    /// 0 is round, 1 is nearly square.
    pub boxy: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pattern {
    /// Oval at the front. Half width as an angle, middle height, half height.
    Front(C3, f32, f32, f32),
    /// Around each eye. Size, and how far it slants down and out.
    Patch(C3, f32, f32),
    /// Down the face through both eyes, this wide.
    Bars(C3, f32),
    /// From the crown down the middle of the forehead to the nose.
    Blaze(C3, f32),
    /// Down the middle of the back.
    Saddle(C3, f32),
    /// Everything above a height, dipping by some amount at the front.
    Cap(C3, f32, f32),
    /// Everything below a height.
    Dip(C3, f32),
    /// A collar at a height, this thick each way.
    Belt(C3, f32, f32),
    /// Tapering in from the sides.
    Tiger(C3, f32),
    /// Up and down.
    Zebra(C3, f32),
    /// Right round, at this spacing.
    Bands(C3, f32),
    /// Dots. Size, spacing.
    Dots(C3, f32, f32),
    /// Broken rings with a darker middle.
    Rosettes(C3, C3, f32),
    /// Big soft patches covering this share.
    Patches(C3, f32, f32),
    /// One uneven patch. How far round, how high, how big.
    Spot(C3, f32, f32, f32),
    /// Tiles with pale gaps, like a giraffe.
    Tiles(C3, f32),
    /// Curls of wool, with this colour between them.
    Wool(C3, f32),
    /// Pale ends of spines.
    Quills(C3, f32),
    /// Slow ribs from top to bottom.
    Ribs(C3, f32),
    /// Twinkling specks.
    Stars(C3),
    /// Fades to this towards the bottom.
    Fade(C3),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Eyes {
    /// Pale with a dark pupil, like Blot.
    Pale,
    /// Pale with an upright slit.
    Slit(C3),
    /// Small, dark and shiny.
    Button,
    /// One big one in the middle.
    One,
    /// Lit from inside.
    Glow(C3),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Nose {
    None,
    /// Width and colour.
    Heart(f32, C3),
    Oval(f32, C3),
    /// Pig style, with its colour and the colour of the holes.
    Snout(C3, C3),
    /// Just two holes, for a long face.
    Nostrils(C3),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub eyes: Eyes,
    /// Drawn around pale eyes so they show on a pale coat.
    pub ring: Option<C3>,
    pub eye_size: f32,
    pub eye_gap: f32,
    pub eye_lift: f32,
    /// Coloured eyes with round pupils instead of slits.
    pub round: bool,
    /// Nose height compared to its width.
    pub nose_tall: f32,
    pub nose: Nose,
    pub muzzle: Option<C3>,
    /// Half its width and half its height.
    pub muzzle_size: V2,
    pub cheeks: Option<C3>,
    pub whiskers: Option<C3>,
    pub teeth: Option<f32>,
}

/// Something that sticks out. Ears, horns, wings, fins, spikes, leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub turn: f32,
    pub y: f32,
    /// How far out from the middle it starts, where 1 is the surface.
    pub out: f32,
    /// Angle from straight up, leaning away from the body.
    pub tilt: f32,
    pub curve: f32,
    pub len: f32,
    pub r0: f32,
    pub r1: f32,
    /// Extra thickness in the middle.
    pub bulge: f32,
    /// None makes it grow out of the body in the same colour.
    pub colour: Option<C3>,
    pub tip: Option<(C3, f32)>,
    pub rings: f32,
    /// Smaller copy in front, like the inside of an ear.
    pub inner: Option<C3>,
    /// The end is this colour and it melts into the coat at the root.
    pub dipped: Option<C3>,
    /// How much it lags and flops.
    pub loose: f32,
    /// How much it lifts and drops with the mood.
    pub mood: f32,
    pub flap: f32,
    /// How far it swings up when in the air.
    pub rise: f32,
    /// Points out of the face, towards you.
    pub forward: bool,
    /// Half the width of a flat bill. 0 makes it a plain cone.
    pub wide: f32,
    /// Skin stretched between long fingers.
    pub web: bool,
    /// Grows where the tail does and follows it round.
    pub trail: bool,
    /// Smaller points growing out of it. How far along, the angle and the length.
    pub tines: &'static [(f32, f32, f32)],
    pub pair: bool,
    pub layer: Layer,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Layer {
    /// In front or behind depending on which way it is turned.
    Turn,
    Back,
    Front,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Root {
    /// The curl on top of its head.
    Top,
    Tail,
    Trunk,
}

/// The one long part with real physics. It says what the creature feels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tail {
    pub root: Root,
    pub y: f32,
    pub len: f32,
    pub r0: f32,
    pub r1: f32,
    pub bulge: f32,
    /// Where along it the bulge sits.
    pub bulge_at: f32,
    pub colour: C3,
    pub tip: Option<(C3, f32)>,
    pub rings: Option<(C3, f32)>,
    /// How hard it bends back up.
    pub hook: f32,
}

/// A collar behind the head. Manes, spines, petals, wool, shells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ruff {
    pub colour: C3,
    pub edge: C3,
    pub y: f32,
    pub r: f32,
    pub lumps: f32,
    pub deep: f32,
    /// 0 is round lumps, 1 is points.
    pub sharp: f32,
    /// How much shorter it is under the chin.
    pub open: f32,
    /// Pushed towards the tail end, like a shell.
    pub back: f32,
    pub swirl: bool,
}

/// Sits over the top of the head.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hat {
    pub colour: C3,
    pub spots: Option<C3>,
    pub y: f32,
    pub wide: f32,
    pub tall: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gait {
    Step,
    Waddle,
    Hop,
    Glide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pack {
    Ink,
    Home,
    Farm,
    Woods,
    Wild,
    Water,
    Tiny,
    Myth,
    Odd,
}

pub const PACKS: [Pack; 9] =
    [Pack::Ink, Pack::Home, Pack::Farm, Pack::Woods, Pack::Wild, Pack::Water, Pack::Tiny, Pack::Myth, Pack::Odd];

impl Pack {
    pub fn name(self) -> &'static str {
        match self {
            Pack::Ink => "Ink",
            Pack::Home => "Home",
            Pack::Farm => "Farm",
            Pack::Woods => "Woods",
            Pack::Wild => "Wild",
            Pack::Water => "Water",
            Pack::Tiny => "Tiny",
            Pack::Myth => "Myth",
            Pack::Odd => "Odd",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub name: &'static str,
    pub pack: Pack,
    pub build: Build,
    pub coat: C3,
    pub patterns: Vec<Pattern>,
    pub gloss: f32,
    /// Bumps around the edge of the body itself. How many, how deep.
    pub fluff: (f32, f32),
    pub feet: Option<C3>,
    /// How broad each foot is.
    pub feet_size: f32,
    pub look: Look,
    pub parts: Vec<Part>,
    pub sails: Vec<Sail>,
    pub tail: Option<Tail>,
    pub ruff: Option<Ruff>,
    pub hat: Option<Hat>,
    pub gait: Gait,
    pub hover: f32,
    /// Higher is squeakier.
    pub pitch: f32,
}

impl Shape {
    pub fn is_ink(&self) -> bool {
        self.pack == Pack::Ink
    }

    pub fn new(pack: Pack, name: &'static str, coat: u32) -> Shape {
        Shape {
            name,
            pack,
            build: Build { wide: 1.0, tall: 1.0, tip: 0.12, belly: 0.0, boxy: 0.12 },
            coat: rgb(coat),
            patterns: Vec::new(),
            gloss: 0.7,
            fluff: (0.0, 0.0),
            feet: Some(rgb(coat)),
            feet_size: 1.0,
            look: Look {
                eyes: Eyes::Pale,
                ring: None,
                eye_size: 1.0,
                eye_gap: 1.0,
                eye_lift: 0.0,
                round: false,
                nose_tall: 0.72,
                nose: Nose::None,
                muzzle: None,
                muzzle_size: v(9.6, 6.8),
                cheeks: None,
                whiskers: None,
                teeth: None,
            },
            parts: Vec::new(),
            sails: Vec::new(),
            tail: None,
            ruff: None,
            hat: None,
            gait: Gait::Step,
            hover: 0.0,
            pitch: 1.0,
        }
    }

    // Short words for building one, so a whole creature fits on a few lines.

    pub fn build(mut self, wide: f32, tall: f32, belly: f32) -> Shape {
        (self.build.wide, self.build.tall, self.build.belly) = (wide, tall, belly);
        self
    }
    pub fn boxy(mut self, k: f32) -> Shape {
        self.build.boxy = k;
        self
    }
    pub fn pointed(mut self, k: f32) -> Shape {
        self.build.tip = k;
        self
    }
    pub fn mark(mut self, p: Pattern) -> Shape {
        self.patterns.push(p);
        self
    }
    pub fn belly(self, c: u32) -> Shape {
        self.mark(Pattern::Front(rgb(c), 0.72, -14.0, 13.0))
    }
    pub fn feet(mut self, c: u32) -> Shape {
        self.feet = Some(rgb(c));
        self
    }
    pub fn no_feet(mut self) -> Shape {
        self.feet = None;
        self
    }
    pub fn feet_wide(mut self, k: f32) -> Shape {
        self.feet_size = k;
        self
    }
    pub fn nose_tall(mut self) -> Shape {
        self.look.nose_tall = 1.25;
        self
    }
    /// Bulging up over the top of the head, like a frog.
    pub fn eyes_on_top(mut self) -> Shape {
        (self.look.eye_lift, self.look.eye_gap) = (11.0, 1.0);
        self.part(part(0.5, 14.0, 0.1, 2.0, 9.4, 9.4).out(0.62).loose(0.0))
    }
    pub fn gloss(mut self, k: f32) -> Shape {
        self.gloss = k;
        self
    }
    pub fn fluff(mut self, n: f32, deep: f32) -> Shape {
        self.fluff = (n, deep);
        self
    }
    pub fn eyes(mut self, e: Eyes) -> Shape {
        self.look.eyes = e;
        self
    }
    pub fn round_pupils(mut self) -> Shape {
        self.look.round = true;
        self
    }
    pub fn eye_size(mut self, k: f32) -> Shape {
        self.look.eye_size = k;
        self
    }
    pub fn eye_gap(mut self, k: f32) -> Shape {
        self.look.eye_gap = k;
        self
    }
    pub fn ring(mut self, c: u32) -> Shape {
        self.look.ring = Some(rgb(c));
        self
    }
    pub fn nose(mut self, w: f32, c: u32) -> Shape {
        self.look.nose = Nose::Heart(w, rgb(c));
        self
    }
    pub fn big_nose(mut self, w: f32, c: u32) -> Shape {
        self.look.nose = Nose::Oval(w, rgb(c));
        self
    }
    pub fn snout(mut self, c: u32, holes: u32) -> Shape {
        self.look.nose = Nose::Snout(rgb(c), rgb(holes));
        self
    }
    pub fn muzzle(mut self, c: u32) -> Shape {
        self.look.muzzle = Some(rgb(c));
        self
    }
    pub fn muzzle_size(mut self, wide: f32, tall: f32) -> Shape {
        self.look.muzzle_size = v(wide, tall);
        self
    }
    pub fn nostrils(mut self, c: u32) -> Shape {
        self.look.nose = Nose::Nostrils(rgb(c));
        self
    }
    pub fn eye_lift(mut self, k: f32) -> Shape {
        self.look.eye_lift = k;
        self
    }
    pub fn cheeks(mut self, c: u32) -> Shape {
        self.look.cheeks = Some(rgb(c));
        self
    }
    pub fn whiskers(mut self, c: u32) -> Shape {
        self.look.whiskers = Some(rgb(c));
        self
    }
    pub fn teeth(mut self, k: f32) -> Shape {
        self.look.teeth = Some(k);
        self
    }
    pub fn part(mut self, p: Part) -> Shape {
        self.parts.push(p);
        self
    }
    pub fn parts(mut self, p: impl IntoIterator<Item = Part>) -> Shape {
        self.parts.extend(p);
        self
    }
    pub fn sail(mut self, s: Sail) -> Shape {
        self.sails.push(s);
        self
    }
    pub fn sails(mut self, s: impl IntoIterator<Item = Sail>) -> Shape {
        self.sails.extend(s);
        self
    }
    pub fn tail(mut self, t: Tail) -> Shape {
        self.tail = Some(t);
        self
    }
    pub fn ruff(mut self, r: Ruff) -> Shape {
        self.ruff = Some(r);
        self
    }
    pub fn hat(mut self, h: Hat) -> Shape {
        self.hat = Some(h);
        self
    }
    pub fn gait(mut self, g: Gait) -> Shape {
        self.gait = g;
        self
    }
    pub fn hover(mut self, h: f32) -> Shape {
        self.hover = h;
        self.gait = Gait::Glide;
        self
    }
    pub fn pitch(mut self, k: f32) -> Shape {
        self.pitch = k;
        self
    }

    /// Height of the top of the head.
    pub fn top(&self) -> f32 {
        24.5 * self.build.tall
    }

    /// Half the width of the resting body at a height.
    pub fn half_width(&self, y: f32) -> f32 {
        let u = clamp01((y / self.build.tall + 24.5) / 49.0);
        let a = (1.0 - 2.0 * u).clamp(-1.0, 1.0).acos();
        let round = a.sin().powf(1.0 - 0.45 * self.build.boxy);
        let pinch = 1.0 - self.build.tip * 0.55 * 0.5 * smooth(0.5, 1.0, u);
        27.0 * self.build.wide * round * pinch * (1.0 + (0.18 + self.build.belly) * (0.62 - u) * 1.15)
    }
}

/// A pair of something on the head, `turn` round from the front.
pub fn part(turn: f32, y: f32, tilt: f32, len: f32, r0: f32, r1: f32) -> Part {
    Part {
        turn,
        y,
        out: 0.8,
        tilt,
        curve: 0.0,
        len,
        r0,
        r1,
        bulge: 0.0,
        colour: None,
        tip: None,
        rings: 0.0,
        inner: None,
        dipped: None,
        loose: 0.15,
        mood: 0.0,
        flap: 0.0,
        rise: 0.0,
        forward: false,
        wide: 0.0,
        web: false,
        trail: false,
        tines: &[],
        pair: turn != 0.0,
        layer: Layer::Turn,
    }
}

impl Part {
    pub fn colour(mut self, c: u32) -> Part {
        self.colour = Some(rgb(c));
        self
    }
    pub fn tip(mut self, c: u32, from: f32) -> Part {
        self.tip = Some((rgb(c), from));
        self
    }
    pub fn inner(mut self, c: u32) -> Part {
        self.inner = Some(rgb(c));
        self
    }
    pub fn dipped(mut self, c: u32) -> Part {
        self.dipped = Some(rgb(c));
        self
    }
    pub fn curve(mut self, k: f32) -> Part {
        self.curve = k;
        self
    }
    pub fn bulge(mut self, k: f32) -> Part {
        self.bulge = k;
        self
    }
    pub fn rings(mut self, n: f32) -> Part {
        self.rings = n;
        self
    }
    pub fn loose(mut self, k: f32) -> Part {
        self.loose = k;
        self
    }
    pub fn mood(mut self, k: f32) -> Part {
        self.mood = k;
        self
    }
    pub fn flap(mut self, k: f32) -> Part {
        self.flap = k;
        self
    }
    pub fn rise(mut self, k: f32) -> Part {
        self.rise = k;
        self
    }
    pub fn forward(mut self) -> Part {
        (self.forward, self.loose, self.layer) = (true, 0.0, Layer::Front);
        self
    }
    pub fn bill(mut self, half: f32) -> Part {
        self.wide = half;
        self.forward()
    }
    pub fn web(mut self) -> Part {
        self.web = true;
        self
    }
    pub fn trail(mut self) -> Part {
        (self.trail, self.pair, self.layer) = (true, false, Layer::Back);
        self
    }
    pub fn tines(mut self, t: &'static [(f32, f32, f32)]) -> Part {
        self.tines = t;
        self
    }
    pub fn out(mut self, k: f32) -> Part {
        self.out = k;
        self
    }
    pub fn layer(mut self, l: Layer) -> Part {
        self.layer = l;
        self
    }
    pub fn single(mut self) -> Part {
        self.pair = false;
        self
    }
}

pub fn ruff(colour: u32, edge: u32, y: f32, r: f32) -> Ruff {
    Ruff { colour: rgb(colour), edge: rgb(edge), y, r, lumps: 0.0, deep: 0.0, sharp: 0.0, open: 0.0, back: 0.0, swirl: false }
}

impl Ruff {
    pub fn open(mut self, k: f32) -> Ruff {
        self.open = k;
        self
    }
    pub fn lumps(mut self, n: f32, deep: f32, sharp: f32) -> Ruff {
        (self.lumps, self.deep, self.sharp) = (n, deep, sharp);
        self
    }
    pub fn back(mut self, k: f32) -> Ruff {
        self.back = k;
        self
    }
    pub fn swirl(mut self) -> Ruff {
        self.swirl = true;
        self
    }
}

pub fn tail(len: f32, r0: f32, r1: f32, colour: u32) -> Tail {
    Tail {
        root: Root::Tail,
        y: -9.0,
        len,
        r0,
        r1,
        bulge: 0.0,
        bulge_at: 0.5,
        colour: rgb(colour),
        tip: None,
        rings: None,
        hook: 1.0,
    }
}

impl Tail {
    pub fn tip(mut self, c: u32, from: f32) -> Tail {
        self.tip = Some((rgb(c), from));
        self
    }
    pub fn bushy(mut self, k: f32, at: f32) -> Tail {
        (self.bulge, self.bulge_at) = (k, at);
        self
    }
    pub fn rings(mut self, c: u32, n: f32) -> Tail {
        self.rings = Some((rgb(c), n));
        self
    }
    pub fn hook(mut self, k: f32) -> Tail {
        self.hook = k;
        self
    }
    pub fn root(mut self, r: Root, y: f32) -> Tail {
        (self.root, self.y) = (r, y);
        self
    }
}
