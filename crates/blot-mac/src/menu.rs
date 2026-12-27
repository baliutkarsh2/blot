//! What the menu says. The same menu opens from the menu bar and from a right
//! click on Blot.

use blot_core::{shapes, On, Shape, PACKS, PRANKS, TRICKS};

use crate::store::Meal;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    Clip,
    Clips,
    Calm,
    Sound,
    Login,
    Break,
    Quit,
    Diary,
    Name,
    Ball,
    Focus,
    FocusLong,
    Unfocus,
    /// A mix of four others that nobody chose.
    Surprise,
    Talk,
    Nap,
    Dance,
    Climb,
    Peek,
    Prank(usize),
    Trick(usize),
    /// One from the list that was shown.
    Meal(usize),
    Shape(usize),
}

/// Meals listed before the rest go into a menu of their own.
const RECENT: usize = 15;

const PRANK: isize = 20;
const TRICK: isize = 50;
const MEAL: isize = 100;
const SHAPE: isize = 1000;

impl Pick {
    /// Menu items on the Mac can carry one number.
    pub fn tag(self) -> isize {
        match self {
            Pick::Clip => 1,
            Pick::Clips => 2,
            Pick::Calm => 3,
            Pick::Sound => 4,
            Pick::Login => 5,
            Pick::Break => 6,
            Pick::Quit => 7,
            Pick::Diary => 8,
            Pick::Name => 9,
            Pick::Ball => 10,
            Pick::Focus => 11,
            Pick::FocusLong => 12,
            Pick::Unfocus => 13,
            Pick::Surprise => 14,
            Pick::Talk => 15,
            Pick::Nap => 16,
            Pick::Dance => 17,
            Pick::Climb => 18,
            Pick::Peek => 19,
            Pick::Prank(n) => PRANK + n as isize,
            Pick::Trick(n) => TRICK + n as isize,
            Pick::Meal(n) => MEAL + n as isize,
            Pick::Shape(n) => SHAPE + n as isize,
        }
    }
    pub fn from_tag(t: isize) -> Option<Pick> {
        Some(match t {
            1 => Pick::Clip,
            2 => Pick::Clips,
            3 => Pick::Calm,
            4 => Pick::Sound,
            5 => Pick::Login,
            6 => Pick::Break,
            7 => Pick::Quit,
            8 => Pick::Diary,
            9 => Pick::Name,
            10 => Pick::Ball,
            11 => Pick::Focus,
            12 => Pick::FocusLong,
            13 => Pick::Unfocus,
            14 => Pick::Surprise,
            15 => Pick::Talk,
            16 => Pick::Nap,
            17 => Pick::Dance,
            18 => Pick::Climb,
            19 => Pick::Peek,
            SHAPE.. => Pick::Shape((t - SHAPE) as usize),
            MEAL.. => Pick::Meal((t - MEAL) as usize),
            TRICK.. => Pick::Trick((t - TRICK) as usize),
            PRANK.. => Pick::Prank((t - PRANK) as usize),
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Note(String),
    Do(Pick, String),
    Check(Pick, String, bool),
    Line,
    More(String, Vec<Item>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Login {
    On,
    Off,
    /// It has to move to Applications first.
    Homeless,
}

pub struct State<'a> {
    pub note: Option<&'a str>,
    pub meals: &'a [Meal],
    /// Milliseconds, the same clock the meals use.
    pub now: u64,
    pub calm: bool,
    pub sound: bool,
    pub talk: bool,
    /// Something is using the microphone, so he is quiet.
    pub mic: bool,
    pub on: On,
    pub feeling: &'static str,
    /// Which tricks he has learned.
    pub knows: [bool; TRICKS.len()],
    pub login: Login,
    pub away: bool,
    pub shape: &'static Shape,
    /// What it is called, and whether somebody chose that.
    pub who: &'a str,
    pub named: bool,
    /// What today is, on days that matter.
    pub occasion: Option<String>,
    pub ball_out: bool,
    /// Seconds of focusing left.
    pub focus: Option<f32>,
}

pub fn items(s: &State) -> Vec<Item> {
    let mut out = vec![Item::Note(s.feeling.into()), Item::Line];
    if let Some(n) = s.note {
        out.extend([Item::Note(n.into()), Item::Line]);
    }
    if let Some(day) = &s.occasion {
        out.extend([Item::Note(day.clone()), Item::Line]);
    }
    let mut meals: Vec<Item> = (0..s.meals.len())
        .rev()
        .map(|i| {
            let m = &s.meals[i];
            Item::Do(Pick::Meal(i), format!("{}, {}", short(&m.name()), ago(s.now.saturating_sub(m.when) / 1000)))
        })
        .collect();
    if meals.len() > RECENT {
        let older = meals.split_off(RECENT);
        meals.push(Item::More("Older".into(), older));
    }
    match s.meals.last() {
        None => out.push(Item::Note("His belly is empty".into())),
        Some(m) => out.push(Item::Do(Pick::Meal(s.meals.len() - 1), format!("Give back {}", short(&m.name())))),
    }
    if s.meals.len() > 1 {
        meals.remove(0);
        out.push(Item::More("Give back something else".into(), meals));
    }
    out.extend([
        Item::Line,
        tricks(s),
        Item::More("Turn into".into(), wardrobe(s.shape)),
        Item::Line,
        Item::Do(Pick::Diary, format!("Read {}'s diary", s.who)),
        Item::Do(Pick::Name, if s.named { "Change his name" } else { "Give him a name" }.into()),
        Item::Do(Pick::Ball, if s.ball_out { "Put the ball away" } else { "Take out the ball" }.into()),
        match s.focus {
            Some(left) => Item::Do(Pick::Unfocus, format!("Stop focusing, {}", still(left))),
            None => Item::More(
                "Focus together".into(),
                vec![Item::Do(Pick::Focus, "25 minutes".into()), Item::Do(Pick::FocusLong, "50 minutes".into())],
            ),
        },
        Item::Line,
        Item::Do(Pick::Clip, "Save the last 15 seconds".into()),
        Item::Do(Pick::Clips, "Show saved clips".into()),
        Item::Line,
        Item::Check(Pick::Calm, "Calm mode".into(), s.calm),
        Item::Check(Pick::Talk, "Chatting".into(), s.talk),
        Item::Check(Pick::Sound, if s.mic { "Sound (off while your mic is on)" } else { "Sound" }.into(), s.sound),
        match s.login {
            Login::Homeless => Item::Note("Move Blot to Applications to start it at login".into()),
            l => Item::Check(Pick::Login, "Start at login".into(), l == Login::On),
        },
        Item::Line,
        Item::Do(Pick::Break, if s.away { "Come back" } else { "Go away for an hour" }.into()),
        Item::Do(Pick::Quit, "Quit Blot".into()),
    ]);
    out
}

fn tricks(s: &State) -> Item {
    let mut all: Vec<Item> = TRICKS.iter().enumerate().map(|(i, t)| Item::Check(Pick::Trick(i), format!("{t:?}"), s.knows[i])).collect();
    all.push(Item::Note("Pet him right after one, 3 times, and he learns it".into()));
    all.extend([Item::Line, Item::Do(Pick::Dance, "Dance".into()), Item::Do(Pick::Nap, "Take a nap".into())]);
    match s.on {
        On::Floor => all.push(Item::Do(Pick::Climb, "Climb something".into())),
        On::Edge(_) => all.push(Item::Do(Pick::Peek, "Hide behind the window".into())),
        _ => {}
    }
    let naughty = PRANKS.iter().enumerate().map(|(i, (_, name))| Item::Do(Pick::Prank(i), (*name).into())).collect();
    all.extend([Item::Line, Item::More("Misbehave".into(), naughty)]);
    Item::More("Tricks".into(), all)
}

fn still(left: f32) -> String {
    match (left / 60.0).ceil() as u32 {
        0 | 1 => "1 minute left".into(),
        n => format!("{n} minutes left"),
    }
}

/// Every shape, grouped by pack. A pack with a single shape needs no group.
fn wardrobe(now: &'static Shape) -> Vec<Item> {
    let mut out = vec![Item::Do(Pick::Surprise, "A surprise mix".into()), Item::Line];
    for pack in PACKS {
        let mut group: Vec<Item> = shapes::all()
            .iter()
            .enumerate()
            .filter(|(_, s)| s.pack == pack)
            .map(|(n, s)| Item::Check(Pick::Shape(n), s.name.into(), s.name == now.name))
            .collect();
        match group.len() {
            0 => {}
            1 => out.append(&mut group),
            _ => out.push(Item::More(pack.name().into(), group)),
        }
    }
    out
}

fn short(s: &str) -> String {
    let s = s.replace(['\n', '\t'], " ");
    if s.chars().count() <= 44 {
        return s;
    }
    let head: String = s.chars().take(30).collect();
    let tail: Vec<char> = s.chars().rev().take(11).collect();
    format!("{head}...{}", tail.iter().rev().collect::<String>())
}

fn ago(secs: u64) -> String {
    match secs {
        0..=89 => "just now".into(),
        90..=5399 => format!("{} minutes ago", (secs + 30) / 60),
        5400..=129_599 => format!("{} hours ago", (secs + 1800) / 3600),
        _ => format!("{} days ago", (secs + 43_200) / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Bite;
    use blot_core::Food;

    fn state(meals: &[Meal]) -> State<'_> {
        State {
            note: None,
            meals,
            now: 200_000,
            calm: false,
            sound: true,
            talk: true,
            mic: false,
            on: On::Floor,
            feeling: "He loves you",
            knows: [false; TRICKS.len()],
            login: Login::Off,
            away: false,
            shape: shapes::blot(),
            who: "Blot",
            named: false,
            occasion: None,
            ball_out: false,
            focus: None,
        }
    }

    #[test]
    fn every_choice_survives_being_a_number() {
        use Pick::*;
        for p in [Clip, Clips, Calm, Sound, Login, Break, Quit, Talk, Nap, Dance, Climb, Peek, Prank(0), Prank(3), Trick(0), Trick(10), Meal(0), Meal(59), Shape(0), Shape(400)] {
            assert_eq!(Pick::from_tag(p.tag()), Some(p));
        }
        assert_eq!(Pick::from_tag(0), None);
        assert_eq!(Pick::from_tag(-4), None);
    }

    #[test]
    fn every_shape_is_in_the_menu_once() {
        fn count(items: &[Item], out: &mut Vec<usize>) {
            for i in items {
                match i {
                    Item::More(_, inner) => count(inner, out),
                    Item::Check(Pick::Shape(n), ..) => out.push(*n),
                    _ => {}
                }
            }
        }
        let mut found = Vec::new();
        count(&items(&state(&[])), &mut found);
        found.sort();
        assert_eq!(found, (0..shapes::all().len()).collect::<Vec<_>>());
    }

    #[test]
    fn the_newest_meal_comes_first() {
        let meal = |when, n: &str| Meal {
            when,
            food: Food::Text,
            bytes: 1,
            bites: vec![Bite { from: format!("/a/{n}").into(), bin: "/t".into(), made: 0 }],
        };
        let meals = [meal(1000, "old.txt"), meal(199_000, "new.txt")];
        let all = &items(&state(&meals))[2..];
        assert_eq!(all[0], Item::Do(Pick::Meal(1), "Give back new.txt".into()));
        assert_eq!(all[1], Item::More("Give back something else".into(), vec![Item::Do(Pick::Meal(0), "old.txt, 3 minutes ago".into())]));
        assert_eq!(items(&state(&meals[..1]))[3], Item::Line);
        assert_eq!(items(&state(&[]))[2], Item::Note("His belly is empty".into()));
    }

    #[test]
    fn every_meal_can_be_reached() {
        let bite = || Bite { from: "/a/b".into(), bin: "/t".into(), made: 0 };
        let meals: Vec<_> = (0..60).map(|when| Meal { when, food: Food::Text, bytes: 1, bites: vec![bite()] }).collect();
        let Item::More(_, inner) = &items(&state(&meals))[3] else { panic!() };
        let Some(Item::More(_, older)) = inner.last() else { panic!() };
        assert_eq!((inner.len(), older.len()), (15, 45));
        assert!(matches!(older.last(), Some(Item::Do(Pick::Meal(0), _))));
    }

    #[test]
    fn it_only_offers_to_start_at_login_from_a_real_home() {
        let has = |login| items(&State { login, ..state(&[]) }).iter().any(|i| matches!(i, Item::Check(Pick::Login, ..)));
        assert!(has(Login::On) && has(Login::Off) && !has(Login::Homeless));
    }

    #[test]
    fn it_talks_about_the_day_and_the_one_it_belongs_to() {
        let s = State { who: "Pip", named: true, occasion: Some("Pip is one week old today".into()), focus: Some(61.0), ..state(&[]) };
        let all = items(&s);
        assert_eq!(all[2], Item::Note("Pip is one week old today".into()));
        for (pick, text) in [(Pick::Diary, "Read Pip's diary"), (Pick::Name, "Change his name"), (Pick::Unfocus, "Stop focusing, 2 minutes left")] {
            assert!(all.contains(&Item::Do(pick, text.into())), "{text}");
            assert_eq!(Pick::from_tag(pick.tag()), Some(pick));
        }
    }

    #[test]
    fn long_names_keep_their_ending() {
        let s = short("a very long file name that nobody could possibly read in a menu.pdf");
        assert!(s.ends_with("a menu.pdf") && s.chars().count() <= 44, "{s}");
        assert_eq!(short("two\nlines"), "two lines");
    }
}
