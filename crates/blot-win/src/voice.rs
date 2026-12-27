//! His sounds. Windows can take most of a second to get a speaker going, so one
//! stream is kept ready while something is going on and everything is mixed into it.

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use blot_core::{sound, Sound};
use windows::core::Result;
use windows::Win32::Foundation::{CloseHandle, E_FAIL, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

/// A stream that is never closed would keep the computer from going to sleep.
const LINGER: Duration = Duration::from_secs(8);
/// How often the speaker is asked for again while it is needed.
const AGAIN: Duration = Duration::from_secs(1);
/// Samples in which a noise dies away when the next one comes.
const FADE: f32 = 1_600.0;

enum Ask {
    Ready,
    Play { pcm: Arc<Vec<i16>>, meek: bool },
}

#[derive(Default)]
pub struct Voice {
    made: HashMap<(Sound, u64), Arc<Vec<i16>>>,
    turn: u64,
    pitch: f32,
    to: Option<Sender<Ask>>,
    asked: Option<Instant>,
}

impl Voice {
    pub fn say(&mut self, s: Sound, pitch: f32) {
        if pitch != self.pitch {
            self.made.clear();
            self.pitch = pitch;
        }
        self.turn = (self.turn + 1) % 4;
        let turn = self.turn;
        let pcm = self.made.entry((s, turn)).or_insert_with(|| Arc::new(sound::samples_at(s, turn * 7919 + 1, pitch)));
        let pcm = pcm.clone();
        self.ask(Ask::Play { pcm, meek: s == Sound::Tap });
    }

    /// He may have something to say in a moment.
    pub fn ready(&mut self) {
        if self.asked.is_none_or(|t| t.elapsed() > AGAIN) {
            self.ask(Ask::Ready);
        }
    }

    fn ask(&mut self, ask: Ask) {
        self.asked = Some(Instant::now());
        let to = self.to.get_or_insert_with(|| {
            let (to, asks) = channel();
            let _ = std::thread::Builder::new().name("voice".into()).spawn(move || speak(&asks));
            to
        });
        if to.send(ask).is_err() {
            self.to = None;
        }
    }
}

struct Line {
    pcm: Arc<Vec<i16>>,
    at: usize,
    fade: Option<f32>,
}

#[derive(Default)]
struct Mix {
    lines: Vec<Line>,
}

impl Mix {
    fn take(&mut self, ask: Ask) {
        let Ask::Play { pcm, meek } = ask else { return };
        // What happens now matters more than the end of the last noise, except for a tap.
        if meek && self.lines.iter().any(|l| l.fade.is_none()) {
            return;
        }
        self.lines.iter_mut().for_each(|l| l.fade = l.fade.or(Some(1.0)));
        self.lines.push(Line { pcm, at: 0, fade: None });
    }

    /// The speaker was slow to start. Only the latest noise still fits what he does.
    fn catch_up(&mut self) {
        self.lines.retain(|l| l.fade.is_none());
    }

    fn fill(&mut self, out: &mut [i16]) {
        for o in out {
            let mut sum = 0.0;
            for l in &mut self.lines {
                sum += l.pcm.get(l.at).map_or(0.0, |x| *x as f32) * l.fade.unwrap_or(1.0);
                l.at += 1;
                l.fade = l.fade.map(|f| (f - 1.0 / FADE).max(0.0));
            }
            *o = sum.clamp(-32_000.0, 32_000.0) as i16;
        }
        self.lines.retain(|l| l.at < l.pcm.len() && l.fade != Some(0.0));
    }
}

fn speak(asks: &Receiver<Ask>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    while let Ok(ask) = asks.recv() {
        let mut mix = Mix::default();
        mix.take(ask);
        // Without a speaker, or when it is unplugged, the next noise tries again.
        let _ = play(asks, &mut mix);
    }
}

struct Bell(HANDLE);
impl Drop for Bell {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn play(asks: &Receiver<Ask>, mix: &mut Mix) -> Result<()> {
    let rate = sound::RATE as u32;
    let shape = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 1,
        nSamplesPerSec: rate,
        nAvgBytesPerSec: rate * 2,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let how = AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let client: IAudioClient = all.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, how, 500_000, 0, &shape, None)?;
        let bell = Bell(CreateEventW(None, false, false, None)?);
        client.SetEventHandle(bell.0)?;
        let (room, pen): (u32, IAudioRenderClient) = (client.GetBufferSize()?, client.GetService()?);
        pen.GetBuffer(room)?;
        pen.ReleaseBuffer(room, AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)?;
        client.Start()?;
        let (mut busy, mut going) = (Instant::now(), false);
        loop {
            if WaitForSingleObject(bell.0, 2_000) != WAIT_OBJECT_0 {
                return Err(E_FAIL.into());
            }
            loop {
                match asks.try_recv() {
                    Ok(ask) => {
                        mix.take(ask);
                        busy = Instant::now();
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return client.Stop(),
                }
            }
            let free = room - client.GetCurrentPadding()?;
            if free > 0 {
                if !going {
                    going = true;
                    mix.catch_up();
                }
                let to = pen.GetBuffer(free)?.cast::<i16>();
                mix.fill(std::slice::from_raw_parts_mut(to, free as usize));
                pen.ReleaseBuffer(free, 0)?;
            }
            if !mix.lines.is_empty() {
                busy = Instant::now();
            } else if busy.elapsed() > LINGER {
                return client.Stop();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::Interface;
    use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;

    fn noise(n: usize, meek: bool) -> Ask {
        Ask::Play { pcm: Arc::new(vec![10_000; n]), meek }
    }

    #[test]
    fn a_new_noise_fades_the_last_one_and_a_tap_waits() {
        let (mut mix, mut out) = (Mix::default(), vec![0; 100]);
        mix.take(noise(5_000, false));
        mix.fill(&mut out);
        assert_eq!((out[0], out[99]), (10_000, 10_000));
        mix.take(noise(100, true));
        assert_eq!(mix.lines.len(), 1, "a tap doesn't talk over anything");
        mix.take(noise(5_000, false));
        let mut out = vec![0; 2_000];
        mix.fill(&mut out);
        assert!(out[0] > 19_000 && out[1_900] == 10_000, "{} and then {}", out[0], out[1_900]);
        mix.fill(&mut vec![0; 4_000]);
        assert!(mix.lines.is_empty());
    }

    #[test]
    fn a_slow_speaker_starts_with_the_latest_noise() {
        let mut mix = Mix::default();
        (0..4).for_each(|n| mix.take(noise(100 + n, false)));
        mix.catch_up();
        assert_eq!(mix.lines.iter().map(|l| l.pcm.len()).collect::<Vec<_>>(), [103]);
    }

    /// Needs a speaker, so it is run by hand. He is turned down until nobody would
    /// hear him, and then Windows is asked what he plays and how late it comes.
    #[test]
    #[ignore]
    fn windows_really_plays_him() {
        struct Down(ISimpleAudioVolume);
        impl Drop for Down {
            fn drop(&mut self) {
                unsafe {
                    let _ = self.0.SetMasterVolume(1.0, std::ptr::null());
                }
            }
        }
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let man: IAudioSessionManager2 =
                all.GetDefaultAudioEndpoint(eRender, eConsole).unwrap().Activate(CLSCTX_ALL, None).unwrap();
            let down = Down(man.GetSimpleAudioVolume(None, 0).unwrap());
            down.0.SetMasterVolume(0.02, std::ptr::null()).unwrap();
            let meter: IAudioMeterInformation = man.GetAudioSessionControl(None, 0).unwrap().cast().unwrap();
            let mut v = Voice::default();
            let hear = |v: &mut Voice, s: Sound, ms: u64| {
                let since = Instant::now();
                v.say(s, 1.0);
                let (mut top, mut late) = (0f32, None);
                while since.elapsed() < Duration::from_millis(ms) {
                    std::thread::sleep(Duration::from_millis(4));
                    let p = meter.GetPeakValue().unwrap();
                    top = top.max(p);
                    late = late.or((p > 0.01).then(|| since.elapsed().as_millis()));
                }
                println!("{s:?} {top:.2}, after {late:?} ms");
                (top, late)
            };
            println!("from a cold start");
            hear(&mut v, Sound::Pop, 2_500);
            println!("a meal");
            for (s, ms) in [(Sound::Slurp, 450), (Sound::Crunch, 300), (Sound::Crunch, 300), (Sound::Gulp, 600), (Sound::Burp, 900)] {
                let (top, late) = hear(&mut v, s, ms);
                assert!(top > 0.05 && late.is_some_and(|l| l < 250), "{s:?} {top} {late:?}");
            }
        }
    }
}
