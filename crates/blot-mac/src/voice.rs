//! His sounds.

use std::collections::HashMap;

/// Seconds of a noise that have been heard before the next one may cut it off. A
/// speaker that was asleep takes a moment, and until then nothing has been heard.
const HEARD: f64 = 0.12;

use blot_core::{sound, Sound};
use objc2::rc::Retained;
use objc2::AnyThread;
use objc2_app_kit::NSSound;
use objc2_foundation::NSData;

#[derive(Default)]
pub struct Voice {
    made: HashMap<(Sound, u64), Option<Retained<NSSound>>>,
    turn: u64,
    pitch: f32,
    /// How many sounds macOS took and how many it did not.
    pub played: [u32; 2],
}

impl Voice {
    pub fn say(&mut self, s: Sound, pitch: f32) {
        self.turn = (self.turn + 1) % 4;
        let turn = self.turn;
        for n in self.made.values().flatten().filter(|n| n.isPlaying()) {
            // What happens now matters more than the end of the last noise, except for a tap.
            if s == Sound::Tap {
                return;
            }
            if n.currentTime() > HEARD || pitch != self.pitch {
                n.stop();
            }
        }
        if pitch != self.pitch {
            self.made.clear();
            self.pitch = pitch;
        }
        let made = self.made.entry((s, turn)).or_insert_with(|| {
            let wav = NSData::with_bytes(&sound::wav_at(s, turn * 7919 + 1, pitch));
            NSSound::initWithData(NSSound::alloc(), &wav)
        });
        if let Some(n) = made {
            self.played[!n.play() as usize] += 1;
        }
    }
}
