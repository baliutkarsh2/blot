//! Everything that touches a real file. Files are only ever moved to the
//! Recycle Bin, and only after Windows has promised that is where they will go.

use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use blot_core::Food;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;

const TOO_MANY: usize = 20;
const DRIVE_FIXED: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    Eat,
    /// Fine, but only if it is dropped a second time.
    AskTwice,
    No(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bite {
    pub from: PathBuf,
    pub bin: PathBuf,
}

pub fn wide(p: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    p.as_ref().encode_wide().chain([0]).collect()
}

fn lower(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\").trim_start_matches(r"\\?\").trim_end_matches('\\').to_lowercase()
}

fn within(inner: &str, outer: &str) -> bool {
    !outer.is_empty() && (inner == outer || inner.starts_with(&format!("{outer}\\")))
}

fn known(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let s = std::ffi::OsString::from_wide(p.as_wide());
        CoTaskMemFree(Some(p.0 as *const _));
        Some(s.into())
    }
}

/// Folders whose contents are never food.
fn forbidden_ground() -> Vec<String> {
    [&FOLDERID_Windows, &FOLDERID_ProgramFiles, &FOLDERID_ProgramFilesX86, &FOLDERID_ProgramData]
        .into_iter()
        .filter_map(known)
        .map(|p| lower(&p))
        .collect()
}

/// Folders that must not be eaten themselves, nor anything that contains them.
fn precious() -> Vec<String> {
    let mut all: Vec<String> = [
        &FOLDERID_Profile,
        &FOLDERID_Desktop,
        &FOLDERID_Documents,
        &FOLDERID_Downloads,
        &FOLDERID_Pictures,
        &FOLDERID_Music,
        &FOLDERID_Videos,
        &FOLDERID_RoamingAppData,
        &FOLDERID_LocalAppData,
        &FOLDERID_PublicDesktop,
        &FOLDERID_Public,
    ]
    .into_iter()
    .filter_map(known)
    .map(|p| lower(&p))
    .collect();
    if let Ok(me) = std::env::current_exe() {
        all.push(lower(&me));
    }
    all
}

/// How the Recycle Bin is set up on one drive.
#[derive(Clone, Copy, Debug)]
pub struct Drive {
    pub fixed: bool,
    /// The person has turned the bin off, so deleting would be final.
    pub no_bin: bool,
    pub room: Option<u64>,
}

fn reg_u32(root: HKEY, key: &str, name: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    let r = unsafe {
        RegGetValueW(
            root,
            &HSTRING::from(key),
            &HSTRING::from(name),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut _ as *mut _),
            Some(&mut n),
        )
    };
    (r == ERROR_SUCCESS).then_some(v)
}

fn drive_of(p: &Path) -> Drive {
    let none = Drive { fixed: false, no_bin: true, room: None };
    let s = lower(p);
    let b = s.as_bytes();
    if b.len() < 3 || !b[0].is_ascii_alphabetic() || b[1] != b':' || b[2] != b'\\' {
        return none;
    }
    let root = HSTRING::from(format!("{}:\\", b[0] as char));
    unsafe {
        if GetDriveTypeW(&root) != DRIVE_FIXED {
            return none;
        }
        let mut dos = [0u16; 512];
        let n = QueryDosDeviceW(&HSTRING::from(format!("{}:", (b[0] as char).to_ascii_uppercase())), Some(&mut dos));
        if String::from_utf16_lossy(&dos[..n as usize]).starts_with(r"\??\") {
            return none;
        }
        let policy = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";
        let off = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
            .into_iter()
            .any(|h| reg_u32(h, policy, "NoRecycleFiles").unwrap_or(0) != 0);
        let mut vol = [0u16; 64];
        if GetVolumeNameForVolumeMountPointW(&root, &mut vol).is_err() {
            return none;
        }
        let vol = String::from_utf16_lossy(&vol);
        let guid = vol.split_once('{').and_then(|(_, r)| r.split_once('}')).map_or("", |(g, _)| g);
        let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{{{guid}}}");
        Drive {
            fixed: true,
            no_bin: off || reg_u32(HKEY_CURRENT_USER, &key, "NukeOnDelete").unwrap_or(0) != 0,
            room: reg_u32(HKEY_CURRENT_USER, &key, "MaxCapacity").map(|mb| mb as u64 * 1024 * 1024),
        }
    }
}

fn weigh(p: &Path, budget: &mut usize) -> Option<u64> {
    let m = std::fs::symlink_metadata(p).ok()?;
    if !m.is_dir() {
        return Some(m.len());
    }
    let mut total = 0;
    for e in std::fs::read_dir(p).ok()?.flatten() {
        *budget = budget.checked_sub(1)?;
        if !e.file_type().ok()?.is_symlink() {
            total += weigh(&e.path(), budget)?;
        }
    }
    Some(total)
}

fn judge_one(p: &Path, drive: impl Fn(&Path) -> Drive) -> (Verdict, u64) {
    let no = |why| (Verdict::No(why), 0);
    let raw = p.to_string_lossy();
    if raw.starts_with(r"\\") || !p.is_absolute() {
        return no("not on this computer");
    }
    let Ok(meta) = std::fs::symlink_metadata(p) else { return no("not there") };
    if meta.file_type().is_symlink() {
        return no("a link to something else");
    }
    let Ok(real) = std::fs::canonicalize(p) else { return no("cannot be read") };
    if real.to_string_lossy().starts_with(r"\\?\UNC") {
        return no("not on this computer");
    }
    if meta.file_attributes() & (FILE_ATTRIBUTE_SYSTEM.0 | FILE_ATTRIBUTE_HIDDEN.0) != 0 {
        return no("a system or hidden file");
    }
    if real.parent().is_none() {
        return no("a whole drive");
    }
    for name in [lower(p), lower(&real)] {
        if forbidden_ground().iter().any(|f| within(&name, f)) {
            return no("part of Windows or a program");
        }
        if name.contains(r"\$recycle.bin") {
            return no("already in the bin");
        }
        if precious().iter().any(|k| within(k, &name)) {
            return no("a folder you need");
        }
        let inside = |id| known(id).is_some_and(|d| within(&name, &lower(&d)));
        let temp = within(&name, &lower(&std::fs::canonicalize(std::env::temp_dir()).unwrap_or_default()));
        if (inside(&FOLDERID_RoamingAppData) || inside(&FOLDERID_LocalAppData)) && !temp {
            return no("program data");
        }
    }
    let d = drive(&real);
    if !d.fixed || d.no_bin {
        return no("the bin is off or missing on that drive");
    }
    let mut budget = 40_000;
    let Some(bytes) = weigh(p, &mut budget) else { return no("too big to check") };
    // Windows deletes for good anything that does not fit, so stay well clear.
    if d.room.is_some_and(|r| bytes > r / 10 * 9) {
        return no("too big for the bin");
    }
    (if meta.is_dir() { Verdict::AskTwice } else { Verdict::Eat }, bytes)
}

/// Decides whether something may be eaten, what it tastes of, and how big it is.
pub fn judge(paths: &[PathBuf]) -> (Verdict, Food, u64) {
    judge_with(paths, drive_of)
}

fn judge_with(paths: &[PathBuf], drive: impl Fn(&Path) -> Drive) -> (Verdict, Food, u64) {
    let food = paths.first().map_or(Food::Other, |p| {
        if p.is_dir() {
            Food::Folder
        } else {
            Food::from_name(&p.to_string_lossy())
        }
    });
    if paths.is_empty() {
        return (Verdict::No("nothing"), food, 0);
    }
    let mut verdict = if paths.len() > TOO_MANY { Verdict::AskTwice } else { Verdict::Eat };
    let mut bytes = 0;
    for p in paths {
        match judge_one(p, &drive) {
            (no @ Verdict::No(_), _) => return (no, food, 0),
            (Verdict::AskTwice, n) => {
                verdict = Verdict::AskTwice;
                bytes += n;
            }
            (Verdict::Eat, n) => bytes += n,
        }
    }
    (verdict, food, bytes)
}

#[derive(Default)]
struct Outcome {
    made: Option<PathBuf>,
    refused: bool,
    lost: bool,
}

#[implement(IFileOperationProgressSink)]
struct Watcher(Arc<Mutex<Outcome>>);

fn path_of(item: &IShellItem) -> Option<PathBuf> {
    unsafe {
        let p = item
            .GetDisplayName(SIGDN_FILESYSPATH)
            .or_else(|_| item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING))
            .ok()?;
        let s = std::ffi::OsString::from_wide(p.as_wide());
        CoTaskMemFree(Some(p.0 as *const _));
        Some(s.into())
    }
}

#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for Watcher_Impl {
    fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> Result<()> {
        // This flag is the promise. Without it the file would be gone for good.
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            self.0.lock().unwrap().refused = true;
            return Err(E_ABORT.into());
        }
        Ok(())
    }
    fn PostDeleteItem(&self, _: u32, _: Ref<IShellItem>, hr: HRESULT, new: Ref<IShellItem>) -> Result<()> {
        let mut o = self.0.lock().unwrap();
        match new.as_ref() {
            Some(i) if hr.is_ok() => o.made = path_of(i),
            _ => o.lost = hr.is_ok(),
        }
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        hr: HRESULT,
        new: Ref<IShellItem>,
    ) -> Result<()> {
        if let (true, Some(i)) = (hr.is_ok(), new.as_ref()) {
            self.0.lock().unwrap().made = path_of(i);
        }
        Ok(())
    }
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

fn operation(flags: FILEOPERATION_FLAGS) -> Result<(IFileOperation, Arc<Mutex<Outcome>>)> {
    unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        op.SetOperationFlags(FOF_SILENT | FOF_NOERRORUI | FOF_NOCONFIRMATION | flags)?;
        let out = Arc::new(Mutex::new(Outcome::default()));
        let sink: IFileOperationProgressSink = Watcher(out.clone()).into();
        op.Advise(&sink)?;
        Ok((op, out))
    }
}

/// Moves one thing to the Recycle Bin and returns where it is now.
/// The thread must have COM started.
pub fn recycle(path: &Path) -> std::result::Result<PathBuf, String> {
    let go = || -> Result<(HRESULT, Arc<Mutex<Outcome>>)> {
        unsafe {
            let (op, out) = operation(FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE)?;
            let item: IShellItem = SHCreateItemFromParsingName(&plain(path), None)?;
            op.DeleteItem(&item, None)?;
            let hr = op.PerformOperations().map_or_else(|e| e.code(), |_| S_OK);
            Ok((hr, out))
        }
    };
    let (hr, out) = go().map_err(|e| e.message().to_string())?;
    let o = out.lock().unwrap();
    match &o.made {
        Some(p) if p.exists() => Ok(p.clone()),
        _ if o.refused => Err("Windows would have deleted it for good".into()),
        _ if o.lost => Err("Windows did not keep a copy".into()),
        _ => Err(format!("Windows could not move it ({:#010x})", hr.0)),
    }
}

/// The bin keeps a small label beside each item saying where it came from.
fn label_of(bin: &Path) -> Option<PathBuf> {
    let name = bin.file_name()?.to_str()?;
    Some(bin.with_file_name(format!("$I{}", name.strip_prefix("$R")?)))
}

/// Moving an item out leaves its label behind, so remove it, but only when the
/// item is gone and the label really names the file that was put back.
fn tidy_label(bite: &Bite) {
    let Some(label) = label_of(&bite.bin).filter(|_| !bite.bin.exists()) else { return };
    let Ok(raw) = std::fs::read(&label) else { return };
    if raw.len() < 28 || raw.len() > 80_000 {
        return;
    }
    let text: Vec<u16> = raw[28..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    if lower(Path::new(&String::from_utf16_lossy(&text))) == lower(&bite.from) {
        let _ = std::fs::remove_file(&label);
    }
}

/// Windows' own file functions only understand backslashes.
fn plain(p: &Path) -> HSTRING {
    HSTRING::from(p.to_string_lossy().replace('/', "\\"))
}

fn find_in_bin(bin: &Path) -> Result<IShellItem> {
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None)?;
        let all: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let want = lower(bin);
        loop {
            let mut one = [None];
            all.Next(&mut one, None)?;
            let [Some(item)] = one else { break };
            if path_of(&item).is_some_and(|p| lower(&p) == want) {
                return Ok(item);
            }
        }
        SHCreateItemFromParsingName(&plain(bin), None)
    }
}

/// Puts something back where it came from and returns its final name, which
/// differs only if the old name has been taken since.
pub fn restore(bite: &Bite) -> std::result::Result<PathBuf, String> {
    if !bite.bin.exists() {
        return Err("it is no longer in the Recycle Bin".into());
    }
    let (Some(dir), Some(name)) = (bite.from.parent(), bite.from.file_name()) else {
        return Err("it has no home".into());
    };
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let go = || -> Result<Arc<Mutex<Outcome>>> {
        unsafe {
            let (op, out) = operation(FOF_RENAMEONCOLLISION)?;
            let item = find_in_bin(&bite.bin)?;
            let to: IShellItem = SHCreateItemFromParsingName(&plain(dir), None)?;
            op.MoveItem(&item, &to, &HSTRING::from(name), None)?;
            op.PerformOperations()?;
            Ok(out)
        }
    };
    let out = go().map_err(|e| e.message().to_string())?;
    let made = out.lock().unwrap().made.clone();
    tidy_label(bite);
    match made {
        Some(p) if p.exists() => Ok(p),
        _ if !bite.bin.exists() && bite.from.exists() => Ok(bite.from.clone()),
        _ => Err("Windows could not move it back".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn com() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
    }
    fn kitchen(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join("blot-tests").join(format!("{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn info_file(bin: &Path) -> PathBuf {
        label_of(bin).unwrap()
    }

    #[test]
    fn eaten_files_come_back_identical() {
        com();
        let d = kitchen("identical");
        let names = ["plain.txt", "naïve café 日本語 🖤.pdf", "no extension", "many.dots.tar.gz", "  spaced  out .csv"];
        for (i, n) in names.iter().enumerate() {
            let p = d.join(n);
            let bytes: Vec<u8> = (0..(i * 70_001 + 3)).map(|k| (k * 31 + i) as u8).collect();
            std::fs::write(&p, &bytes).unwrap();
            let when = std::fs::metadata(&p).unwrap().modified().unwrap();
            assert_eq!(judge(&[p.clone()]).0, Verdict::Eat, "{n}");
            let bin = recycle(&p).unwrap();
            assert!(!p.exists() && bin.exists());
            let back = restore(&Bite { from: p.clone(), bin: bin.clone() }).unwrap();
            assert_eq!(back, p);
            assert_eq!(std::fs::read(&p).unwrap(), bytes);
            assert_eq!(std::fs::metadata(&p).unwrap().modified().unwrap(), when);
            assert!(!bin.exists(), "{n} still in the bin as {bin:?}");
            assert!(!info_file(&bin).exists(), "{n} left its label behind at {bin:?}");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn folders_ask_twice_and_come_back_whole() {
        com();
        let d = kitchen("folder");
        let f = d.join("project");
        std::fs::create_dir_all(f.join("deep/er")).unwrap();
        std::fs::write(f.join("deep/er/a.txt"), "a").unwrap();
        std::fs::write(f.join("b.txt"), "b").unwrap();
        assert_eq!(judge(&[f.clone()]).0, Verdict::AskTwice);
        let bin = recycle(&f).unwrap();
        assert!(!f.exists());
        restore(&Bite { from: f.clone(), bin }).unwrap();
        assert_eq!(std::fs::read_to_string(f.join("deep/er/a.txt")).unwrap(), "a");
        assert_eq!(std::fs::read_to_string(f.join("b.txt")).unwrap(), "b");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_taken_name_is_never_overwritten() {
        com();
        let d = kitchen("taken");
        let p = d.join("note.txt");
        std::fs::write(&p, "old").unwrap();
        let bin = recycle(&p).unwrap();
        std::fs::write(&p, "new").unwrap();
        let back = restore(&Bite { from: p.clone(), bin }).unwrap();
        assert_ne!(back, p);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(&back).unwrap(), "old");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_missing_home_is_rebuilt() {
        com();
        let d = kitchen("home");
        let p = d.join("sub/note.txt");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "x").unwrap();
        let bin = recycle(&p).unwrap();
        std::fs::remove_dir_all(p.parent().unwrap()).unwrap();
        assert_eq!(lower(&restore(&Bite { from: p.clone(), bin }).unwrap()), lower(&p));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn locked_files_are_left_alone() {
        use std::os::windows::fs::OpenOptionsExt;
        com();
        let d = kitchen("locked");
        let p = d.join("open.txt");
        std::fs::write(&p, "busy").unwrap();
        let hold = std::fs::OpenOptions::new().read(true).share_mode(0).open(&p).unwrap();
        assert!(recycle(&p).is_err());
        drop(hold);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "busy");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn dangerous_things_are_refused() {
        let no = |p: &str| {
            let v = judge(&[PathBuf::from(p)]).0;
            assert!(matches!(v, Verdict::No(_)), "{p} gave {v:?}");
        };
        no(r"C:\");
        no(r"C:\Windows");
        no(r"C:\Windows\notepad.exe");
        no(r"c:\windows\SYSTEM32\drivers\etc\hosts");
        no(r"C:\Program Files");
        no(r"\\server\share\file.txt");
        no(r"\\localhost\c$\file.txt");
        no(r"\\?\C:\Windows\notepad.exe");
        no("relative.txt");
        no(r"C:\this does not exist.txt");
        for id in [&FOLDERID_Profile, &FOLDERID_Desktop, &FOLDERID_Documents, &FOLDERID_Downloads, &FOLDERID_LocalAppData] {
            no(known(id).unwrap().to_str().unwrap());
        }
        no(known(&FOLDERID_Profile).unwrap().parent().unwrap().to_str().unwrap());
        no(std::env::current_exe().unwrap().to_str().unwrap());
    }

    #[test]
    fn one_bad_file_spoils_the_whole_handful() {
        let d = kitchen("handful");
        let p = d.join("ok.txt");
        std::fs::write(&p, "x").unwrap();
        let v = judge(&[p, PathBuf::from(r"C:\Windows\notepad.exe")]).0;
        assert!(matches!(v, Verdict::No(_)));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn drives_without_a_working_bin_are_refused() {
        let d = kitchen("drives");
        let p = d.join("big.bin");
        std::fs::write(&p, vec![0u8; 5000]).unwrap();
        let on = |drive: Drive| judge_with(&[p.clone()], move |_| drive).0;
        let good = Drive { fixed: true, no_bin: false, room: Some(1 << 30) };
        assert_eq!(on(good), Verdict::Eat);
        assert!(matches!(on(Drive { fixed: false, ..good }), Verdict::No(_)));
        assert!(matches!(on(Drive { no_bin: true, ..good }), Verdict::No(_)));
        assert!(matches!(on(Drive { room: Some(5000), ..good }), Verdict::No(_)));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_big_handful_asks_twice() {
        let d = kitchen("many");
        let all: Vec<PathBuf> = (0..21).map(|i| d.join(format!("{i}.txt"))).collect();
        all.iter().for_each(|p| std::fs::write(p, "x").unwrap());
        assert_eq!(judge(&all).0, Verdict::AskTwice);
        assert_eq!(judge(&all[..20]).0, Verdict::Eat);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
