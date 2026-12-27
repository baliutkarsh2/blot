use crate::blot::Sound;
use crate::math::*;

pub const RATE: f32 = 32_000.0;

fn env(t: f32, attack: f32, len: f32) -> f32 {
    if t >= len {
        return 0.0;
    }
    let rise = clamp01(t / attack);
    let fall = 1.0 - t / len;
    rise * fall * fall
}

/// Runs a tone whose pitch is a function of time.
struct Tone(f32);
impl Tone {
    fn at(&mut self, hz: f32) -> f32 {
        self.0 = (self.0 + hz / RATE).fract();
        (self.0 * TAU).sin()
    }
}

/// How loud a sound comes out of a small speaker, which plays little below 250 Hz.
pub fn heard(x: &[f32]) -> f32 {
    let k = 1.0 / (1.0 + TAU * 250.0 / RATE);
    let mut y = x.to_vec();
    for _ in 0..2 {
        let (mut last, mut out) = (0.0, 0.0);
        for v in &mut y {
            out = k * (out + *v - last);
            last = std::mem::replace(v, out);
        }
    }
    let part = (0.05 * RATE) as usize;
    let power = |w: &[f32]| (w.iter().map(|v| v * v).sum::<f32>() / part as f32).sqrt();
    y.windows(part).step_by(part / 10).map(power).fold(0.0, f32::max)
}

/// Everything he does is about equally loud, apart from the small noises.
fn loudness(s: Sound) -> f32 {
    match s {
        Sound::Tap => 0.09,
        Sound::Purr => 0.07,
        Sound::Pop | Sound::Slurp | Sound::Crunch => 0.13,
        _ => 0.16,
    }
}

/// A short soft sound, made from nothing, as 16 bit mono samples.
pub fn samples(s: Sound, seed: u64) -> Vec<i16> {
    samples_at(s, seed, 1.0)
}

/// The same sound from a bigger or smaller throat. Higher is squeakier.
pub fn samples_at(s: Sound, seed: u64, pitch: f32) -> Vec<i16> {
    let mut rng = Rng::new(seed);
    // Pitches run from an elephant to a bee, so they are squeezed a little.
    let pitch = pitch.clamp(0.3, 2.5).powf(0.8);
    let bend = rng.range(0.93, 1.07) * pitch;
    let long = match s {
        Sound::Plop => 0.22,
        Sound::Boing => 0.24,
        Sound::Slurp => 0.75,
        Sound::Crunch => 0.12,
        Sound::Gulp => 0.26,
        Sound::Burp => 0.48,
        Sound::Tap => 0.09,
        Sound::Purr => 1.2,
        Sound::Aha => 0.5,
        Sound::Pop => 0.08,
    };
    let (mut a, mut b) = (Tone(0.0), Tone(0.0));
    let (mut low, mut band) = (0.0f32, 0.0f32);
    let n = (long * RATE) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / RATE;
        let white = rng.f() * 2.0 - 1.0;
        let mut through = |hz: f32, q: f32, x: f32| {
            let k = 2.0 * (PI * hz * pitch.sqrt() / RATE).sin();
            low += k * band;
            let high = x - low - q * band;
            band += k * high;
            band
        };
        let x = match s {
            Sound::Plop => {
                let bubble = a.at(bend * (260.0 + 900.0 * smooth(0.02, 0.10, t))) * env((t - 0.02).max(0.0), 0.006, 0.10);
                b.at(bend * (150.0 - 70.0 * clamp01(t / 0.12))) * env(t, 0.004, 0.2) * 0.7 + bubble * 0.6
            }
            Sound::Boing => {
                let hz = bend * (240.0 + 260.0 * smooth(0.0, 0.16, t) + (t * 210.0).sin() * 12.0);
                a.at(hz) * env(t, 0.012, long) * 0.5
            }
            Sound::Slurp => {
                let hz = 380.0 + 1900.0 * smooth(0.0, 0.7, t);
                through(hz, 0.35, white) * env(t, 0.12, long) * (0.75 + 0.25 * (t * 150.0).sin()) * 0.55
            }
            Sound::Crunch => {
                let gate = if (t * 46.0).fract() < 0.45 { 1.0 } else { 0.15 };
                through(1500.0 * bend / pitch, 0.7, white) * env(t, 0.002, long) * gate * 0.6
            }
            Sound::Gulp => {
                let hz = bend * (230.0 - 130.0 * smooth(0.0, 0.1, t) + 170.0 * smooth(0.12, 0.2, t));
                // The octave above is what a small speaker has left of it.
                (a.at(hz) + b.at(hz * 2.0) * 0.5) * env(t, 0.01, long) * 0.6
            }
            Sound::Burp => {
                let hz = bend * (128.0 - 34.0 * t + (t * 63.0).sin() * 12.0);
                let raw = (a.at(hz) * 3.0).tanh() + 0.6 * (b.at(hz * 2.02) * 2.0).tanh() + white * 0.15;
                through(760.0, 0.5, raw) * env(t, 0.03, long) * 0.9
            }
            Sound::Tap => {
                let click = a.at(bend * 1150.0) * env(t, 0.001, 0.05) + b.at(bend * 2450.0) * env(t, 0.001, 0.025) * 0.5;
                click * 0.55
            }
            Sound::Purr => {
                let beat = 0.55 + 0.45 * (t * TAU * 23.0).sin();
                // Small speakers play nothing this low, so most of it is overtones.
                let hum = a.at(bend * 92.0) * 0.4 + through(480.0, 0.7, (b.at(bend * 92.0) * 6.0).tanh()) * 0.8;
                hum * beat * smooth(0.0, 0.2, t) * (1.0 - smooth(0.8, 1.2, t)) * 0.5
            }
            Sound::Aha => {
                let one = a.at(bend * 740.0) * env(t, 0.004, 0.26);
                let two = b.at(bend * 1110.0) * env((t - 0.09).max(0.0), 0.004, 0.4) * if t > 0.09 { 1.0 } else { 0.0 };
                (one + two) * 0.32
            }
            Sound::Pop => a.at(bend * (420.0 + 900.0 * clamp01(t / 0.05))) * env(t, 0.003, long) * 0.6,
        };
        out.push(x);
    }
    let up = loudness(s) / heard(&out).max(1e-4);
    out.iter().map(|x| ((x * up).tanh() * 26_000.0) as i16).collect()
}

/// The same sound as a complete WAV file.
pub fn wav(s: Sound, seed: u64) -> Vec<u8> {
    wav_at(s, seed, 1.0)
}

pub fn wav_at(s: Sound, seed: u64, pitch: f32) -> Vec<u8> {
    file(&samples_at(s, seed, pitch))
}

pub fn file(pcm: &[i16]) -> Vec<u8> {
    let bytes = pcm.len() as u32 * 2;
    let mut f = Vec::with_capacity(44 + bytes as usize);
    f.extend(b"RIFF");
    f.extend((36 + bytes).to_le_bytes());
    f.extend(b"WAVEfmt ");
    f.extend(16u32.to_le_bytes());
    f.extend(1u16.to_le_bytes());
    f.extend(1u16.to_le_bytes());
    f.extend((RATE as u32).to_le_bytes());
    f.extend((RATE as u32 * 2).to_le_bytes());
    f.extend(2u16.to_le_bytes());
    f.extend(16u16.to_le_bytes());
    f.extend(b"data");
    f.extend(bytes.to_le_bytes());
    for x in pcm {
        f.extend(x.to_le_bytes());
    }
    f
}
