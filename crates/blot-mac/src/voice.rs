//! A few soft sounds, off unless asked for.

use std::collections::HashMap;

use blot_core::{sound, Sound};
use objc2::rc::Retained;
use objc2::AnyThread;
use objc2_app_kit::NSSound;
use objc2_foundation::NSData;

#[derive(Default)]
pub struct Voice {
    made: HashMap<(Sound, u64), Option<Retained<NSSound>>>,
    turn: u64,
}

impl Voice {
    pub fn say(&mut self, s: Sound) {
        self.turn = (self.turn + 1) % 4;
        let turn = self.turn;
        if self.made.values().flatten().any(|n| n.isPlaying()) {
            return;
        }
        let made = self.made.entry((s, turn)).or_insert_with(|| {
            let wav = NSData::with_bytes(&sound::wav(s, turn * 7919 + 1));
            NSSound::initWithData(NSSound::alloc(), &wav)
        });
        if let Some(n) = made {
            n.play();
        }
    }
}
