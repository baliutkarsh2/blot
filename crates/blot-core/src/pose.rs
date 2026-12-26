use crate::math::*;

macro_rules! pose {
    ($($name:ident: $rest:expr, $hz:expr, $damp:expr;)*) => {
        /// What the body is trying to look like. Physics decides how it gets there.
        #[derive(Clone, Copy, Debug)]
        pub struct Pose { $(pub $name: f32,)* }

        impl Default for Pose {
            fn default() -> Pose { Pose { $($name: $rest,)* } }
        }

        impl Pose {
            pub fn mix(&self, o: &Pose, t: f32) -> Pose {
                Pose { $($name: lerp(self.$name, o.$name, t),)* }
            }
        }

        #[derive(Clone, Copy, Debug)]
        pub struct PoseSprings { $(pub $name: Spring,)* }

        impl PoseSprings {
            pub fn at(p: &Pose) -> PoseSprings {
                PoseSprings { $($name: Spring::at(p.$name),)* }
            }
            pub fn step(&mut self, target: &Pose, dt: f32) {
                $(self.$name.step(target.$name, $hz, $damp, dt);)*
            }
            pub fn now(&self) -> Pose {
                Pose { $($name: self.$name.x,)* }
            }
        }
    };
}

pose! {
    // body
    wide: 1.0, 4.2, 0.42;
    tall: 1.0, 4.2, 0.42;
    lean: 0.0, 3.4, 0.55;
    bend: 0.0, 3.0, 0.45;
    tip: 0.55, 4.0, 0.6;
    belly: 0.18, 2.4, 0.5;
    lift: 0.0, 6.0, 0.7;
    // curl
    curl_a: 0.15, 3.2, 0.4;
    curl_k: 0.44, 2.8, 0.38;
    curl_len: 1.0, 4.0, 0.5;
    // eyes
    open: 1.0, 13.0, 0.9;
    squint: 0.0, 9.0, 0.9;
    brow: 0.0, 7.0, 0.8;
    eye: 1.0, 7.0, 0.6;
    pupil: 1.0, 6.0, 0.6;
    look_x: 0.0, 15.0, 1.0;
    look_y: 0.0, 15.0, 1.0;
    turn: 0.0, 4.5, 0.75;
    face_y: 0.0, 5.0, 0.7;
    // mouth
    gape: 0.0, 6.5, 0.6;
    mouth: 0.0, 9.0, 0.9;
    smile: 0.6, 7.0, 0.7;
}
