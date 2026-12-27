//! How loud each sound is on small speakers, which play little below 250 Hz.
use blot_core::{sound, Sound};

fn main() {
    use Sound::*;
    for s in [Plop, Boing, Slurp, Crunch, Gulp, Burp, Tap, Purr, Aha, Pop] {
        let x: Vec<f32> = sound::samples(s, 5).iter().map(|v| *v as f32 / 32768.0).collect();
        let db = |v: f32| 20.0 * v.max(1e-6).log10();
        let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        println!("{:7} {:.2}s  peak {:6.1} dB  on a laptop {:6.1}", format!("{s:?}"), x.len() as f32 / 32000.0, db(peak), db(sound::heard(&x)));
    }
}
