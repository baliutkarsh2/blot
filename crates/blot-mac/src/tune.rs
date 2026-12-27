//! Decides whether there is music to dance to. Nothing here hears anything. Two
//! players say when they start and stop, and for the others it is enough to know
//! which program is sending sound to the speakers.

use blot_core::Music;

/// The players that tell everybody when they start and stop, and how.
pub const TALKERS: [(&str, &str); 2] =
    [("com.apple.Music", "com.apple.Music.playerInfo"), ("com.spotify.client", "com.spotify.client.PlaybackStateChanged")];

/// Programs that are for music and little else. A browser is not one of them,
/// because it could just as well be a film or a call.
const PLAYERS: [&str; 12] = [
    "com.apple.Music",
    "com.spotify.client",
    "com.tidal.desktop",
    "com.amazon.music",
    "com.deezer.deezer-desktop",
    "com.qobuz",
    "com.swinsian.Swinsian",
    "com.coppertino.Vox",
    "co.brushedtype.doppler-macos",
    "com.audirvana",
    "com.foobar2000.mac",
    "tv.plex.plexamp",
];

/// Without hearing it he cannot know the beat, so he keeps one of his own.
const PERIOD: f64 = 0.52;
const POWER: f32 = 0.7;

/// Seconds between two looks at who is making a sound, while nobody is and while
/// somebody is.
const SELDOM: f64 = 3.0;
const OFTEN: f64 = 1.0;

/// Whether a player, or a helper that belongs to it, has this name.
fn is(player: &str, name: &str) -> bool {
    name.strip_prefix(player).is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '-']))
}

pub fn talker(name: &str) -> Option<usize> {
    TALKERS.iter().position(|t| t.0 == name)
}

#[derive(Debug, Default)]
pub struct Tune {
    /// What each of the two said last. None until it says something.
    said: [Option<bool>; 2],
    /// One of the players is making a sound.
    sounds: bool,
    looked: f64,
    since: Option<f64>,
}

impl Tune {
    pub fn said(&mut self, who: usize, playing: bool) {
        if let Some(s) = self.said.get_mut(who) {
            *s = Some(playing);
            // The others may still be playing, so it looks again right away.
            (self.sounds, self.looked) = (false, f64::NEG_INFINITY);
        }
    }

    /// It is gone, so what it said last no longer counts.
    pub fn left(&mut self, who: usize) {
        self.said(who, false);
    }

    /// Whether it is time to look at who is making a sound. `now` is in seconds.
    pub fn curious(&self, now: f64) -> bool {
        let wait = if self.sounds { OFTEN } else { SELDOM };
        !self.told() && !(0.0..wait).contains(&(now - self.looked))
    }

    /// A player that talks is believed over what its sound seems to say, because
    /// the sound goes on for a moment after it was paused.
    pub fn look<'a>(&mut self, now: f64, mut names: impl Iterator<Item = &'a str>) {
        self.looked = now;
        self.sounds = names.any(|n| {
            let silent = TALKERS.iter().zip(self.said).any(|(t, said)| said.is_some() && is(t.0, n));
            !silent && PLAYERS.iter().any(|p| is(p, n))
        });
    }

    fn told(&self) -> bool {
        self.said.contains(&Some(true))
    }

    pub fn music(&mut self, now: f64) -> Option<Music> {
        if !self.told() && !self.sounds {
            self.since = None;
            return None;
        }
        let since = *self.since.get_or_insert(now);
        Some(Music { beats: ((now - since) / PERIOD % 4096.0) as f32, period: PERIOD as f32, power: POWER })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_believes_the_players() {
        let mut t = Tune::default();
        assert!(t.music(0.0).is_none());
        t.said(1, true);
        assert_eq!(t.music(5.0).unwrap().beats, 0.0);
        assert!((t.music(5.0 + PERIOD * 4.0).unwrap().beats - 4.0).abs() < 1e-3);
        t.said(0, false);
        assert!(t.music(9.0).is_some());
        t.said(1, false);
        assert!(t.music(9.1).is_none());
        t.said(0, true);
        t.left(0);
        assert!(t.music(9.2).is_none());
        t.said(7, true);
        assert!(t.music(9.3).is_none());
    }

    #[test]
    fn he_only_dances_to_programs_that_are_for_music() {
        let mut t = Tune::default();
        let mut hears = |n: &str| {
            t.look(0.0, [n].into_iter());
            t.music(0.0).is_some()
        };
        for n in ["com.apple.Music", "com.tidal.desktop", "com.tidal.desktop.helper", "com.amazon.music-renderer", "com.qobuz.QobuzDesktop"] {
            assert!(hears(n), "{n}");
        }
        for n in ["com.apple.Safari", "com.google.Chrome.helper", "us.zoom.xos", "dev.ubali.blot", "com.apple.MusicMemos", "org.videolan.vlc", ""] {
            assert!(!hears(n), "{n}");
        }
    }

    /// The speakers stay on for a little while after somebody presses pause.
    #[test]
    fn paused_means_paused() {
        let mut t = Tune::default();
        t.look(0.0, ["com.apple.Music"].into_iter());
        assert!(t.music(0.0).is_some());
        t.said(0, false);
        assert!(t.music(0.1).is_none() && t.curious(0.1));
        t.look(1.0, ["com.apple.Music"].into_iter());
        assert!(t.music(1.0).is_none());
        t.look(2.0, ["com.apple.Music", "com.swinsian.Swinsian"].into_iter());
        assert!(t.music(2.0).is_some());
    }

    #[test]
    fn he_seldom_looks() {
        let mut t = Tune::default();
        t.look(100.0, std::iter::empty());
        assert!(!t.curious(102.0) && t.curious(103.1));
        t.look(200.0, ["com.apple.Music"].into_iter());
        assert!(!t.curious(200.5) && t.curious(201.1));
        // There is no need to look for as long as somebody says that it plays.
        t.said(0, true);
        assert!(!t.curious(900.0));
    }
}
