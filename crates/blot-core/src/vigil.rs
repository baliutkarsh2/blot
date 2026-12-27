//! How long someone wants to concentrate, and when that ends. The end is a time
//! of day, so closing the lid or starting Blot again changes nothing about it.

/// The clock may drift this many seconds without anybody having set it.
const DRIFT: f64 = 2.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Vigil {
    pub to: f64,
    /// Seconds it was asked for.
    pub long: f32,
    /// Whether the person has been told that the time is up.
    pub told: bool,
    /// The time of day and the steady clock when it last looked.
    seen: Option<(f64, f64)>,
}

impl Vigil {
    pub fn new(unix: f64, up: f64, secs: f32) -> Vigil {
        let long = secs.clamp(1.0, 24.0 * 3600.0);
        Vigil { to: unix + long as f64, long, told: false, seen: Some((unix, up)) }
    }

    /// Seconds left, never more than there were to begin with.
    pub fn left(&self, unix: f64) -> f32 {
        (self.to - unix).clamp(0.0, self.long as f64) as f32
    }

    /// Seconds since it ended. Below 0 while it goes on.
    pub fn late(&self, unix: f64) -> f64 {
        unix - self.to
    }

    /// Notices when somebody has set the clock, and moves the end along with it.
    /// `last` is when Blot was last alive, for the first look after a restart.
    pub fn follow(&mut self, unix: f64, up: f64, last: f64) {
        let moved = match self.seen {
            None => (unix - last).min(0.0),
            Some((then, was)) if up > 0.0 && was > 0.0 => (unix - then) - (up - was),
            Some((then, _)) => (unix - then).min(0.0),
        };
        if moved.abs() > DRIFT {
            self.to += moved;
        }
        self.to = self.to.min(unix + self.long as f64);
        self.seen = Some((unix, up));
    }

    pub fn save(&self) -> String {
        format!("{} {}", self.to, self.long)
    }

    pub fn load(text: &[&str]) -> Option<Vigil> {
        let mut n = text.iter().map(|x| x.parse::<f64>().ok().filter(|x| x.is_finite()));
        let (to, long) = (n.next()??, n.next()?? as f32);
        (long > 0.0 && long <= 24.0 * 3600.0).then_some(Vigil { to, long, told: false, seen: None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOON: f64 = 1.8e9;

    #[test]
    fn counts_down_in_real_time_even_asleep() {
        let mut f = Vigil::new(NOON, 500.0, 1500.0);
        f.follow(NOON + 60.0, 560.0, 0.0);
        assert_eq!(f.left(NOON + 60.0), 1440.0);
        // The lid was shut for ten minutes, and both clocks saw it.
        f.follow(NOON + 660.0, 1160.0, 0.0);
        assert_eq!(f.left(NOON + 660.0), 840.0);
        assert!(f.late(NOON + 1600.0) > 0.0);
    }

    #[test]
    fn a_changed_clock_changes_nothing() {
        for moved in [-7200.0, -90.0, 90.0, 7200.0, 86_400.0] {
            let mut f = Vigil::new(NOON, 500.0, 1500.0);
            f.follow(NOON + 300.0, 800.0, 0.0);
            let now = NOON + 301.0 + moved;
            f.follow(now, 801.0, 0.0);
            assert!((f.left(now) - 1199.0).abs() < 0.01, "{moved}: {}", f.left(now));
        }
    }

    #[test]
    fn without_a_steady_clock_it_still_never_grows() {
        let mut f = Vigil::new(NOON, 0.0, 1500.0);
        f.follow(NOON + 300.0, 0.0, 0.0);
        f.follow(NOON - 5000.0, 0.0, 0.0);
        assert_eq!(f.left(NOON - 5000.0), 1200.0);
    }

    #[test]
    fn survives_a_restart() {
        let f = Vigil::new(NOON, 500.0, 3000.0);
        let text = f.save();
        let read = || Vigil::load(&text.split(' ').collect::<Vec<_>>()).unwrap();
        let mut back = read();
        back.follow(NOON + 1000.0, 40.0, NOON + 990.0);
        assert_eq!(back.left(NOON + 1000.0), 2000.0);
        // The clock went back an hour in between.
        let mut back = read();
        back.follow(NOON - 2600.0, 40.0, NOON + 1000.0);
        assert_eq!(back.left(NOON - 2600.0), 2000.0);
        for bad in ["", "5", "x y", "nan 3", "1 -4", "1 inf", "1 1e30"] {
            assert!(Vigil::load(&bad.split(' ').collect::<Vec<_>>()).is_none(), "{bad}");
        }
    }
}
