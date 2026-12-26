pub mod blot;
pub mod body;
pub mod clip;
pub mod ink;
pub mod math;
pub mod mind;
pub mod paint;
pub mod pose;
pub mod sound;
pub mod world;

pub use blot::{Act, Blot, Event, On, Prank, Shot, Sound};
pub use math::{v, Rect, V2};
pub use mind::{Food, Mind, Trick, FOODS, TRICKS};
pub use world::{Screen, Senses, Win, WinId};
