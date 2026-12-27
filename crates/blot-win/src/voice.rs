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

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::Interface;
    use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
    use windows::Win32::System::Com::*;

    /// Needs a speaker, so it is run by hand. It is turned down until nobody would
    /// hear it, and then Windows is asked what it plays.
    #[test]
    #[ignore]
    fn windows_really_plays_him() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let out = all.GetDefaultAudioEndpoint(eRender, eConsole).unwrap();
            let man: IAudioSessionManager2 = out.Activate(CLSCTX_ALL, None).unwrap();
            let mine: ISimpleAudioVolume = man.GetSimpleAudioVolume(None, 0).unwrap();
            let before = (mine.GetMasterVolume().unwrap(), mine.GetMute().unwrap().as_bool());
            println!("volume was {before:?}");
            mine.SetMasterVolume(0.02, std::ptr::null()).unwrap();
            let meter: IAudioMeterInformation = man.GetAudioSessionControl(None, 0).unwrap().cast().unwrap();
            let mut v = Voice::default();
            for s in [Sound::Slurp, Sound::Crunch, Sound::Gulp, Sound::Burp, Sound::Boing, Sound::Aha, Sound::Purr] {
                v.say(s, 1.0);
                let mut top = 0f32;
                for _ in 0..60 {
                    std::thread::sleep(std::time::Duration::from_millis(12));
                    top = top.max(meter.GetPeakValue().unwrap());
                }
                println!("{s:?} {top:.4}");
                assert!(top > 0.0005, "{s:?} makes no sound");
            }
            mine.SetMasterVolume(before.0, std::ptr::null()).unwrap();
        }
    }
}
