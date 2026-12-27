//! What Blot may eat. Nothing here touches a file. The facts are gathered in
//! `trash.rs` and judged here, so every rule can be tested anywhere.

use blot_core::Food;

const TOO_MANY: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    Eat,
    /// Fine, but only if it is dropped a second time.
    AskTwice,
    No(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    File,
    Folder,
    Link,
    /// A device, a socket or something else that is not a document.
    Odd,
}

#[derive(Clone, Debug)]
pub struct Facts {
    /// The path as it was dropped, and with every link in it followed.
    pub path: String,
    pub real: String,
    pub kind: Kind,
    pub hidden: bool,
    pub locked: bool,
    /// On a disk of this computer rather than a server.
    pub local: bool,
    /// macOS says that disk has a Trash.
    pub has_trash: bool,
    /// Missing when it holds more than could be counted.
    pub bytes: Option<u64>,
}

/// Where the person's own things are.
#[derive(Clone, Debug)]
pub struct Places {
    pub home: String,
    pub temp: String,
    /// The app itself.
    pub me: String,
}

/// Lower case without a trailing slash, because Mac disks ignore case.
fn plain(p: &str) -> String {
    let p = p.trim_end_matches('/').to_lowercase();
    // The same files can also be reached through the data volume.
    let p = match p.strip_prefix("/system/volumes/data") {
        Some(rest) if rest.starts_with('/') => rest.to_string(),
        _ => p,
    };
    // These three are really links into /private.
    match ["/var", "/tmp", "/etc"].iter().any(|l| within(&p, l)) {
        true => format!("/private{p}"),
        false => p,
    }
}

fn within(inner: &str, outer: &str) -> bool {
    !outer.is_empty() && inner.strip_prefix(outer).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Folders whose contents are never food.
const FORBIDDEN: [&str; 11] =
    ["/system", "/library", "/applications", "/usr", "/bin", "/sbin", "/private", "/opt", "/dev", "/cores", "/network"];

/// Folders in the home folder that must not be eaten themselves.
const PRECIOUS: [&str; 9] =
    ["desktop", "documents", "downloads", "pictures", "music", "movies", "public", "library", "applications"];

const ICLOUD: &str = "library/mobile documents";

fn why_not(name: &str, places: &Places) -> Option<&'static str> {
    let home = plain(&places.home);
    if name.is_empty() {
        return Some("a whole disk");
    }
    if name.strip_prefix("/volumes").is_some_and(|rest| rest.matches('/').count() < 2) {
        return Some("a whole disk");
    }
    if name.split('/').any(|part| part == ".trash" || part == ".trashes") {
        return Some("already in the Trash");
    }
    let temp = plain(&places.temp);
    let scrap = within(name, &temp) && name != temp;
    if !scrap && FORBIDDEN.iter().any(|f| within(name, f)) {
        return Some("part of macOS or an app");
    }
    let me = plain(&places.me);
    let kept = PRECIOUS.iter().map(|p| format!("{home}/{p}"));
    if within(&home, name) || within(&me, name) || kept.into_iter().any(|p| p == name) {
        return Some("a folder you need");
    }
    if within(name, "/users") && !within(name, &home) && !within(name, "/users/shared") {
        return Some("somebody else's");
    }
    if name == "/users/shared" {
        return Some("a folder you need");
    }
    if within(name, &format!("{home}/applications")) {
        return Some("part of macOS or an app");
    }
    let library = format!("{home}/library");
    if within(name, &library) {
        // Everything in iCloud Drive lives in here too, one level further in.
        let icloud = format!("{home}/{ICLOUD}/");
        let deep = name.strip_prefix(&icloud).is_some_and(|rest| rest.contains('/'));
        if within(name, &format!("{library}/cloudstorage")) {
            return Some("in a cloud drive with a bin of its own");
        }
        if !deep {
            return Some("app data");
        }
    }
    if [".photoslibrary", ".musiclibrary", ".tvlibrary"].iter().any(|e| name.contains(e)) {
        return Some("a library that an app needs");
    }
    None
}

fn judge_one(f: &Facts, places: &Places) -> Verdict {
    match f.kind {
        Kind::Link => return Verdict::No("a link to something else"),
        Kind::Odd => return Verdict::No("not a file"),
        _ => {}
    }
    if !f.path.starts_with('/') {
        return Verdict::No("not on this Mac");
    }
    if let Some(why) = [&f.path, &f.real].into_iter().find_map(|p| why_not(&plain(p), places)) {
        return Verdict::No(why);
    }
    if f.hidden {
        return Verdict::No("a hidden file");
    }
    if f.locked {
        return Verdict::No("locked");
    }
    if !f.local {
        return Verdict::No("not on this Mac");
    }
    if !f.has_trash {
        return Verdict::No("on a disk without a Trash");
    }
    if f.bytes.is_none() {
        return Verdict::No("too big to check");
    }
    if f.kind == Kind::Folder {
        Verdict::AskTwice
    } else {
        Verdict::Eat
    }
}

/// Decides about a whole handful. One bad thing in it means none of it is eaten.
pub fn judge(facts: &[Facts], places: &Places) -> (Verdict, u64) {
    if facts.is_empty() {
        return (Verdict::No("nothing"), 0);
    }
    let mut verdict = if facts.len() > TOO_MANY { Verdict::AskTwice } else { Verdict::Eat };
    let mut bytes = 0;
    for f in facts {
        match judge_one(f, places) {
            no @ Verdict::No(_) => return (no, 0),
            Verdict::AskTwice => verdict = Verdict::AskTwice,
            Verdict::Eat => {}
        }
        bytes += f.bytes.unwrap_or(0);
    }
    (verdict, bytes)
}

pub fn taste(first: Option<(&str, bool)>) -> Food {
    match first {
        // Pages and Keynote documents are folders underneath, but taste of what they are.
        Some((path, true)) => match Food::from_name(path) {
            Food::Other => Food::Folder,
            f => f,
        },
        Some((path, false)) => Food::from_name(path),
        None => Food::Other,
    }
}

/// The first name that is free, the way Finder does it. "a.txt" then "a 2.txt".
pub fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> Option<String> {
    if !taken(name) {
        return Some(name.into());
    }
    let (stem, end) = match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    };
    (2..1000).map(|n| format!("{stem} {n}{end}")).find(|n| !taken(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Places {
        Places {
            home: "/Users/sam".into(),
            temp: "/private/var/folders/ab/cd/T".into(),
            me: "/Users/sam/Tools/Blot.app".into(),
        }
    }
    fn file(path: &str) -> Facts {
        Facts {
            path: path.into(),
            real: path.into(),
            kind: Kind::File,
            hidden: false,
            locked: false,
            local: true,
            has_trash: true,
            bytes: Some(10),
        }
    }
    fn one(f: Facts) -> Verdict {
        judge(&[f], &places()).0
    }
    fn refused(path: &str) -> bool {
        matches!(one(file(path)), Verdict::No(_))
    }

    #[test]
    fn ordinary_files_are_food() {
        for p in [
            "/Users/sam/Downloads/a.pdf",
            "/Users/sam/Desktop/deep/er/b.png",
            "/Users/Shared/c.txt",
            "/Volumes/Stick/d.zip",
            "/private/var/folders/ab/cd/T/e.txt",
            "/var/folders/ab/cd/T/e.txt",
            "/Users/sam/Library/Mobile Documents/com~apple~CloudDocs/f.txt",
        ] {
            assert_eq!(one(file(p)), Verdict::Eat, "{p}");
        }
    }

    #[test]
    fn the_system_and_apps_are_never_food() {
        for p in [
            "/",
            "/System/Library/a",
            "/Library/Fonts/a.ttf",
            "/Applications/Safari.app",
            "/usr/bin/true",
            "/bin/ls",
            "/etc/hosts",
            "/private/etc/hosts",
            "/tmp/a.txt",
            "/var/log/a.log",
            "/private/var/db/a",
            "/opt/homebrew/bin/a",
            "/dev/null",
            "/Users/sam/Applications/a.app",
            "/APPLICATIONS/safari.app",
            "/System/Volumes/Data/Library/a",
        ] {
            assert!(refused(p), "{p}");
        }
    }

    #[test]
    fn folders_the_person_needs_are_never_food() {
        for p in [
            "/Users",
            "/Users/sam",
            "/Users/sam/",
            "/Users/sam/Desktop",
            "/users/SAM/documents",
            "/Users/Shared",
            "/Users/alex/a.txt",
            "/Users/sam/Library/Preferences/a.plist",
            "/Users/sam/Library/Mobile Documents",
            "/Users/sam/Library/Mobile Documents/com~apple~CloudDocs",
            "/Users/sam/Library/CloudStorage/Drive/a.txt",
            "/Users/sam/Tools/Blot.app",
            "/Users/sam/Tools",
            "/Volumes",
            "/Volumes/Stick",
            "/private/var/folders/ab/cd/T",
            "/System/Volumes/Data/Users/sam/Desktop",
            "/Users/sam/Pictures/Photos Library.photoslibrary",
            "/Users/sam/Pictures/Photos Library.photoslibrary/originals/a.heic",
        ] {
            let mut f = file(p);
            f.kind = Kind::Folder;
            assert!(matches!(one(f), Verdict::No(_)), "{p}");
        }
    }

    #[test]
    fn names_that_only_look_alike_are_fine() {
        assert_eq!(one(file("/Users/sam/Desktop2/a.txt")), Verdict::Eat);
        assert_eq!(one(file("/Users/sam/Systems/a.txt")), Verdict::Eat);
        assert_eq!(one(file("/Users/sam/Documents/Library/a.txt")), Verdict::Eat);
        assert!(refused("/Users/samantha/a.txt"));
    }

    #[test]
    fn a_link_in_the_path_cannot_hide_where_it_leads() {
        let mut f = file("/Users/sam/shortcut/a.txt");
        f.real = "/Library/a.txt".into();
        assert!(matches!(one(f), Verdict::No(_)));
        let mut f = file("/Users/sam/a");
        f.kind = Kind::Link;
        assert!(matches!(one(f), Verdict::No(_)));
    }

    #[test]
    fn anything_without_a_trash_is_spat_out() {
        let base = || file("/Volumes/Stick/a.txt");
        for f in [
            Facts { has_trash: false, ..base() },
            Facts { local: false, ..base() },
            Facts { locked: true, ..base() },
            Facts { hidden: true, ..base() },
            Facts { bytes: None, ..base() },
            Facts { kind: Kind::Odd, ..base() },
            file("/Users/sam/.Trash/a.txt"),
            file("/Volumes/Stick/.Trashes/501/a.txt"),
            file("relative.txt"),
        ] {
            assert!(matches!(one(f.clone()), Verdict::No(_)), "{f:?}");
        }
    }

    #[test]
    fn folders_and_big_handfuls_are_asked_about() {
        let folder = Facts { kind: Kind::Folder, ..file("/Users/sam/Desktop/old") };
        assert_eq!(one(folder), Verdict::AskTwice);
        let many = vec![file("/Users/sam/Desktop/a.txt"); 21];
        assert_eq!(judge(&many, &places()), (Verdict::AskTwice, 210));
        assert_eq!(judge(&many[..20], &places()), (Verdict::Eat, 200));
    }

    #[test]
    fn one_bad_thing_spoils_the_handful() {
        let all = [file("/Users/sam/Desktop/a.txt"), file("/etc/hosts")];
        assert!(matches!(judge(&all, &places()).0, Verdict::No(_)));
        assert!(matches!(judge(&[], &places()).0, Verdict::No(_)));
    }

    #[test]
    fn documents_that_are_folders_taste_of_what_they_are() {
        assert_eq!(taste(Some(("/a/talk.key", true))), Food::Slides);
        assert_eq!(taste(Some(("/a/things", true))), Food::Folder);
        assert_eq!(taste(Some(("/a/b.pdf", false))), Food::Pdf);
        assert_eq!(taste(None), Food::Other);
    }

    #[test]
    fn a_taken_name_gets_a_number() {
        let taken = |n: &str| ["a.txt", "a 2.txt", "notes", ".env"].contains(&n);
        assert_eq!(free_name("b.txt", taken).unwrap(), "b.txt");
        assert_eq!(free_name("a.txt", taken).unwrap(), "a 3.txt");
        assert_eq!(free_name("notes", taken).unwrap(), "notes 2");
        assert_eq!(free_name(".env", taken).unwrap(), ".env 2");
        assert_eq!(free_name("x", |_| true), None);
    }
}
