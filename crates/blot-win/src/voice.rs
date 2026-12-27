//! His sounds.

use std::collections::HashMap;

use blot_core::{sound, Sound};
use windows::core::*;
use windows::Win32::Media::Audio::*;

#[derive(Default)]
pub struct Voice {
    // Windows reads straight from these while a sound plays, so they are kept.
    made: HashMap<(Sound, u64), Vec<u8>>,
    turn: u64,
    pitch: f32,
}

impl Voice {
    pub fn say(&mut self, s: Sound, pitch: f32) {
        if pitch != self.pitch {
            self.hush();
            self.made.clear();
            self.pitch = pitch;
        }
        self.turn = (self.turn + 1) % 4;
        let turn = self.turn;
        // What happens now matters more than the end of the last noise, except for a tap.
        let wait = if s == Sound::Tap { SND_NOSTOP } else { SND_FLAGS(0) };
        let wav = self.made.entry((s, turn)).or_insert_with(|| sound::wav_at(s, turn * 7919 + 1, pitch));
        unsafe {
            let _ = PlaySoundW(PCWSTR(wav.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT | wait);
        }
    }

    fn hush(&self) {
        unsafe {
            let _ = PlaySoundW(PCWSTR::null(), None, SND_FLAGS(0));
        }
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        self.hush();
    }
}
