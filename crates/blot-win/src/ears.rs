//! Hears how loud the computer is, and nothing else. Windows already keeps a
//! meter of that for its own volume bars, so no sound is ever opened or
//! recorded. Whether it was music is worked out in here, on a thread that
//! sleeps whenever Blot has no wish to dance.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use blot_core::{Ear, Music};
use windows::core::Result;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

const QUICK: Duration = Duration::from_millis(20);
/// How often it checks whether a silent computer has started to play something.
const SILENT: Duration = Duration::from_millis(1500);
/// Headphones come and go, so it checks this often where the sound goes.
const FRESH: Duration = Duration::from_secs(5);
/// Without any sound device there is no hurry.
const DEAF: Duration = Duration::from_secs(10);
/// Seconds it follows a sound that is not music, and then leaves it alone.
const BORED: f32 = 25.0;
const PAUSE: f32 = 40.0;
const LONGEST: f32 = 320.0;
/// The last word on the music counts for this long.
const STALE: Duration = Duration::from_millis(400);

#[derive(Default)]
struct Note {
    wanted: bool,
    quit: bool,
    music: Option<(Music, Instant)>,
}

#[derive(Default)]
struct Desk {
    note: Mutex<Note>,
    bell: Condvar,
}

impl Desk {
    fn note(&self) -> MutexGuard<'_, Note> {
        self.note.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Waits, but not for longer than anybody wants it to.
    fn pause(&self, long: Duration) {
        let note = self.note();
        let _ = self.bell.wait_timeout_while(note, long, |n| n.wanted && !n.quit);
    }
}

#[derive(Default)]
pub struct Ears {
    desk: Arc<Desk>,
    /// The thread only exists once there was something to listen for.
    open: bool,
}

impl Ears {
    pub fn listen(&mut self, wanted: bool) {
        if wanted && !self.open {
            let desk = self.desk.clone();
            self.open = std::thread::Builder::new().name("ears".into()).spawn(move || attend(&desk)).is_ok();
        }
        let mut note = self.desk.note();
        if note.wanted != wanted {
            note.wanted = wanted;
            note.music = None;
            self.desk.bell.notify_all();
        }
    }

    pub fn music(&self) -> Option<Music> {
        let (m, when) = self.desk.note().music?;
        let ago = when.elapsed();
        (ago < STALE).then(|| m.later(ago.as_secs_f32()))
    }
}

impl Drop for Ears {
    fn drop(&mut self) {
        self.desk.note().quit = true;
        self.desk.bell.notify_all();
    }
}

/// Decides how closely to listen, so that a long film costs next to nothing.
struct Pace {
    ear: Ear,
    pause: f32,
}

impl Default for Pace {
    fn default() -> Pace {
        Pace { ear: Ear::default(), pause: PAUSE }
    }
}

impl Pace {
    /// Takes the loudness and says when it wants the next one.
    fn hear(&mut self, dt: f32, level: f32) -> Duration {
        self.ear.hear(dt, level);
        if self.ear.music().is_some() {
            self.pause = PAUSE;
            return QUICK;
        }
        if !self.ear.sound() {
            self.pause = PAUSE;
            return SILENT;
        }
        if self.ear.listened() > BORED {
            let wait = self.pause;
            self.pause = (wait * 2.0).min(LONGEST);
            self.ear = Ear::default();
            return Duration::from_secs_f32(wait);
        }
        QUICK
    }
}

/// The meter of whatever plays the sound right now.
struct Meter {
    all: IMMDeviceEnumerator,
    id: Vec<u16>,
    meter: IAudioMeterInformation,
    looked: Instant,
}

impl Meter {
    fn find() -> Result<Meter> {
        unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = all.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let meter = device.Activate(CLSCTX_ALL, None)?;
            Ok(Meter { all, id: id(&device)?, meter, looked: Instant::now() })
        }
    }

    /// False once the sound has moved to another device.
    fn still_right(&mut self) -> bool {
        self.looked = Instant::now();
        let now = unsafe { self.all.GetDefaultAudioEndpoint(eRender, eMultimedia) }.and_then(|d| id(&d));
        now.is_ok_and(|n| n == self.id)
    }

    fn level(&self) -> Option<f32> {
        unsafe { self.meter.GetPeakValue() }.ok()
    }
}

fn id(device: &IMMDevice) -> Result<Vec<u16>> {
    unsafe {
        let text = device.GetId()?;
        let id = text.as_wide().to_vec();
        CoTaskMemFree(Some(text.0.cast()));
        Ok(id)
    }
}

fn attend(desk: &Desk) {
    if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
        return;
    }
    loop {
        {
            let note = desk.note();
            let note = desk.bell.wait_while(note, |n| !n.wanted && !n.quit).unwrap_or_else(|e| e.into_inner());
            if note.quit {
                break;
            }
        }
        follow(desk);
    }
    unsafe { CoUninitialize() };
}

/// Listens for as long as it is wanted.
fn follow(desk: &Desk) {
    let mut pace = Pace::default();
    let mut found: Option<Meter> = None;
    let mut last = Instant::now();
    loop {
        if found.as_mut().is_none_or(|m| m.looked.elapsed() > FRESH && !m.still_right()) {
            found = Meter::find().ok();
        }
        // A device that was pulled out fails here, and the next one is asked for.
        let level = found.as_ref().and_then(Meter::level);
        let Some(level) = level else {
            let had = found.take().is_some();
            desk.note().music = None;
            desk.pause(if had { SILENT } else { DEAF });
            if done(desk) {
                return;
            }
            continue;
        };
        let now = Instant::now();
        let wait = pace.hear((now - last).as_secs_f32(), level);
        last = now;
        {
            let mut note = desk.note();
            if !note.wanted || note.quit {
                return;
            }
            note.music = pace.ear.music().map(|m| (m, now));
        }
        if wait == QUICK {
            std::thread::sleep(QUICK);
        } else {
            desk.pause(wait);
        }
    }
}

fn done(desk: &Desk) -> bool {
    let note = desk.note();
    !note.wanted || note.quit
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many times it looks at the meter in this many seconds.
    fn looks(secs: f32, level: impl Fn(f32) -> f32) -> (usize, bool) {
        let (mut pace, mut t, mut n, mut music) = (Pace::default(), 0.0, 0, false);
        let mut dt = 0.02;
        while t < secs {
            dt = pace.hear(dt, level(t)).as_secs_f32();
            music |= pace.ear.music().is_some();
            t += dt;
            n += 1;
        }
        (n, music)
    }

    #[test]
    fn silence_is_hardly_looked_at() {
        let (n, music) = looks(600.0, |_| 0.0);
        assert!(n < 500 && !music, "{n}");
    }

    #[test]
    fn a_long_noise_is_soon_left_alone() {
        let (n, music) = looks(3600.0, |t| 0.3 + 0.1 * (t * 0.37).sin());
        assert!(n < 25_000 && !music, "{n}");
    }

    #[test]
    fn music_after_silence_is_found_and_followed() {
        let beat = |t: f32| if t < 30.0 { 0.0 } else { 0.2 + 0.6 * (-(t % 0.5) * 12.0).exp() };
        let (n, music) = looks(60.0, beat);
        assert!(music && n > 1200, "{n}");
    }

    #[test]
    fn it_stops_when_nobody_cares() {
        let mut ears = Ears::default();
        assert!(ears.music().is_none());
        ears.listen(false);
        assert!(!ears.open);
        ears.listen(true);
        std::thread::sleep(Duration::from_millis(300));
        ears.listen(false);
        assert!(ears.music().is_none());
        let desk = Arc::downgrade(&ears.desk);
        drop(ears);
        std::thread::sleep(Duration::from_millis(300));
        assert!(desk.upgrade().is_none(), "the thread is still there");
    }

    /// Seconds of work this program has done so far.
    fn spent() -> f64 {
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
        let mut t = [FILETIME::default(); 4];
        let [a, b, c, d] = &mut t;
        unsafe { GetProcessTimes(GetCurrentProcess(), a, b, c, d) }.unwrap();
        [t[2], t[3]].iter().map(|f| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e7).sum()
    }

    /// Prints what the meter costs on this computer. It makes no sound.
    #[test]
    #[ignore]
    fn price_of_the_meter() {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.unwrap();
        let t = Instant::now();
        let mut m = Meter::find().unwrap();
        println!("to find it {:?}", t.elapsed());
        let t = Instant::now();
        assert!((0..20).all(|_| m.still_right()));
        println!("to check on it {:?}", t.elapsed() / 20);
        let t = Instant::now();
        for _ in 0..1000 {
            m.level().unwrap();
        }
        println!("to read it {:?}, now {:?}", t.elapsed() / 1000, m.level());
        // What it takes to follow music, with a made up beat in place of the real level.
        let (mut pace, t, began) = (Pace::default(), Instant::now(), spent());
        for i in 0..500 {
            m.level().unwrap();
            pace.hear(0.02, 0.2 + 0.6 * (-(i as f32 * 0.02 % 0.5) * 12.0).exp());
            std::thread::sleep(QUICK);
        }
        let cores = std::thread::available_parallelism().unwrap().get() as f64;
        let share = (spent() - began) / t.elapsed().as_secs_f64() / cores * 100.0;
        println!("to follow music {share:.3} % of {cores} cores");
    }
}
