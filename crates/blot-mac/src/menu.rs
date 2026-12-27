//! What the menu says. The same menu opens from the menu bar and from a right
//! click on Blot.

use blot_core::{shapes, Shape, PACKS};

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
    /// One from the list that was shown.
    Meal(usize),
    Shape(usize),
}

/// Meals listed before the rest go into a menu of their own.
const RECENT: usize = 15;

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
            SHAPE.. => Pick::Shape((t - SHAPE) as usize),
            MEAL.. => Pick::Meal((t - MEAL) as usize),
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
    pub login: Login,
    pub away: bool,
    pub shape: &'static Shape,
}

pub fn items(s: &State) -> Vec<Item> {
    let mut out = Vec::new();
    if let Some(n) = s.note {
        out.extend([Item::Note(n.into()), Item::Line]);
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
    out.push(match meals.is_empty() {
        true => Item::Note("Nothing eaten yet".into()),
        false => Item::More("Give back".into(), meals),
    });
    out.extend([
        Item::More("Turn into".into(), wardrobe(s.shape)),
        Item::Line,
        Item::Do(Pick::Clip, "Save the last 15 seconds".into()),
        Item::Do(Pick::Clips, "Show saved clips".into()),
        Item::Line,
        Item::Check(Pick::Calm, "Calm mode".into(), s.calm),
        Item::Check(Pick::Sound, "Sound".into(), s.sound),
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

/// Every shape, grouped by pack. A pack with a single shape needs no group.
fn wardrobe(now: &'static Shape) -> Vec<Item> {
    let mut out = Vec::new();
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
        State { note: None, meals, now: 200_000, calm: false, sound: true, login: Login::Off, away: false, shape: shapes::blot() }
    }

    #[test]
    fn every_choice_survives_being_a_number() {
        use Pick::*;
        for p in [Clip, Clips, Calm, Sound, Login, Break, Quit, Meal(0), Meal(59), Shape(0), Shape(400)] {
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
        let all = items(&state(&meals));
        let Item::More(title, inner) = &all[0] else { panic!("{all:?}") };
        assert_eq!(title, "Give back");
        assert_eq!(inner[0], Item::Do(Pick::Meal(1), "new.txt, just now".into()));
        assert_eq!(inner[1], Item::Do(Pick::Meal(0), "old.txt, 3 minutes ago".into()));
        assert_eq!(items(&state(&[]))[0], Item::Note("Nothing eaten yet".into()));
    }

    #[test]
    fn every_meal_can_be_reached() {
        let bite = || Bite { from: "/a/b".into(), bin: "/t".into(), made: 0 };
        let meals: Vec<_> = (0..60).map(|when| Meal { when, food: Food::Text, bytes: 1, bites: vec![bite()] }).collect();
        let Item::More(_, inner) = &items(&state(&meals))[0] else { panic!() };
        let Some(Item::More(_, older)) = inner.last() else { panic!() };
        assert_eq!((inner.len(), older.len()), (16, 45));
        assert!(matches!(older.last(), Some(Item::Do(Pick::Meal(0), _))));
    }

    #[test]
    fn it_only_offers_to_start_at_login_from_a_real_home() {
        let has = |login| items(&State { login, ..state(&[]) }).iter().any(|i| matches!(i, Item::Check(Pick::Login, ..)));
        assert!(has(Login::On) && has(Login::Off) && !has(Login::Homeless));
    }

    #[test]
    fn long_names_keep_their_ending() {
        let s = short("a very long file name that nobody could possibly read in a menu.pdf");
        assert!(s.ends_with("a menu.pdf") && s.chars().count() <= 44, "{s}");
        assert_eq!(short("two\nlines"), "two lines");
    }
}
