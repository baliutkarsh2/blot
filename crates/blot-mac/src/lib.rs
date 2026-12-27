//! Blot on the Mac. The first files are plain decisions that can be tested on any
//! computer. The rest talks to macOS.

pub mod leaf;
pub mod menu;
pub mod place;
pub mod rules;
pub mod sheet;
pub mod sticker;
pub mod store;
pub mod tune;

#[cfg(target_os = "macos")]
pub mod app;
#[cfg(target_os = "macos")]
pub mod book;
#[cfg(target_os = "macos")]
pub mod bubble;
#[cfg(target_os = "macos")]
pub mod chooser;
#[cfg(target_os = "macos")]
pub mod ears;
#[cfg(target_os = "macos")]
pub mod eyes;
#[cfg(target_os = "macos")]
pub mod hotkey;
#[cfg(target_os = "macos")]
pub mod panel;
#[cfg(all(target_os = "macos", feature = "puppet"))]
pub mod puppet;
#[cfg(target_os = "macos")]
pub mod toy;
#[cfg(target_os = "macos")]
pub mod trash;
#[cfg(target_os = "macos")]
pub mod voice;
