//! Notices files that are carried past without getting in their way.
//!
//! Windows only says what is being dragged to the window right under the pointer.
//! So the air around Blot catches a drag just long enough to learn what it is, and
//! then lets go. From there Blot follows the pointer by itself, and whatever is let
//! go beside it lands on the window underneath.

use blot_core::Food;

/// How far away it notices something being carried.
pub const HALO: f32 = 74.0;
/// How far around its middle it keeps catching files, since a tail is thin.
pub const CLOSE: f32 = 58.0;
/// How far from its outline a file may be let go and still be meant for it.
/// The picture of the file covers him, so nobody can see exactly where he is.
pub const REACH: f32 = 22.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Load {
    #[default]
    Unknown,
    File(Food),
    /// Text, a picture from a page, or anything else it does not eat.
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Smell {
    Same,
    Near(Food),
    Gone,
}

#[derive(Default)]
pub struct Nose {
    load: Load,
    /// The pointer is over the window, which will say how the drag ends.
    inside: bool,
    following: bool,
}

impl Nose {
    pub fn over(&mut self, load: Load) {
        (self.load, self.inside) = (load, true);
    }

    /// The drag left the window. Says whether it is out of sight as well.
    pub fn left(&mut self) -> bool {
        self.inside = false;
        !self.following
    }

    pub fn dropped(&mut self) {
        *self = Nose::default();
    }

    /// Called once a frame with the state of the button and how far off the pointer is.
    pub fn follow(&mut self, button: bool, away: f32) -> Smell {
        let before = self.following;
        self.following = false;
        match self.load {
            Load::File(f) if button && away < HALO => {
                self.following = true;
                Smell::Near(f)
            }
            _ if before && !self.inside => Smell::Gone,
            _ => Smell::Same,
        }
    }

    pub fn has_file(&self) -> bool {
        matches!(self.load, Load::File(_))
    }

    /// Carrying something that is no file.
    pub fn puzzled(&self) -> bool {
        self.load == Load::Other && self.inside
    }

    pub fn button_is_up(&mut self) {
        self.load = Load::Unknown;
    }

    /// How much of the air around Blot should catch the drag, beyond its own body.
    pub fn net(&self) -> Option<f32> {
        match self.load {
            Load::Unknown => Some(HALO),
            Load::File(_) => Some(CLOSE),
            Load::Other => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PDF: Load = Load::File(Food::Pdf);

    #[test]
    fn it_makes_way_once_it_knows_what_is_carried() {
        let mut n = Nose::default();
        assert_eq!(n.net(), Some(HALO));
        n.over(PDF);
        assert_eq!(n.net(), Some(CLOSE));
        n.over(Load::Other);
        assert_eq!(n.net(), None, "text can be dropped right beside it");
        n.button_is_up();
        assert_eq!(n.net(), Some(HALO), "the next drag is a new one");
    }

    #[test]
    fn a_file_carried_past_is_followed_until_it_is_gone() {
        let mut n = Nose::default();
        n.over(PDF);
        assert_eq!(n.follow(true, 70.0), Smell::Near(Food::Pdf));
        assert!(!n.left(), "it made way, but the file is still close");
        assert_eq!(n.follow(true, 60.0), Smell::Near(Food::Pdf));
        assert_eq!(n.follow(true, 90.0), Smell::Gone);
        assert_eq!(n.follow(true, 95.0), Smell::Same);
        assert_eq!(n.follow(true, 50.0), Smell::Near(Food::Pdf), "and back again");
        assert_eq!(n.follow(false, 50.0), Smell::Gone, "let go beside it");
    }

    #[test]
    fn a_drop_on_it_never_closes_its_mouth_first() {
        let mut n = Nose::default();
        n.over(PDF);
        n.follow(true, 10.0);
        // The button is up, and the window is about to say it was a drop.
        assert_eq!(n.follow(false, 10.0), Smell::Same);
        n.dropped();
        assert_eq!(n.follow(false, 10.0), Smell::Same);

        // The drag was called off instead.
        n.over(PDF);
        n.follow(true, 10.0);
        assert!(!n.left());
        assert_eq!(n.follow(false, 10.0), Smell::Gone);
    }

    #[test]
    fn other_things_are_never_smelled() {
        let mut n = Nose::default();
        n.over(Load::Other);
        assert_eq!(n.follow(true, 10.0), Smell::Same);
        assert!(n.left());
    }
}
