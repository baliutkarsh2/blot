//! Everything that touches a real file. Files are only ever moved to the
//! Recycle Bin, and only after Windows has promised that is where they will go.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::Metadata;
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
/// A file with any of these is only a name here, and its contents are online.
/// Deleting one can skip the bin altogether.
const ONLINE: u32 = FILE_ATTRIBUTE_OFFLINE.0 | FILE_ATTRIBUTE_RECALL_ON_OPEN.0 | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0;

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

/// Why something is not in the bin after all.
#[derive(Clone, Debug, PartialEq)]
pub enum Miss {
    /// It was not touched.
    Kept(String),
    /// Windows deleted it for good.
    Lost,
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

/// Windows can hide from a program that a file is only online. Blot has to know.
pub fn see_online_files() {
    const SHOW: i8 = 2;
    unsafe { windows::Wdk::Storage::FileSystem::RtlSetProcessPlaceholderCompatibilityMode(SHOW) };
}

/// Whether one path is inside another, or the same.
pub fn inside(inner: &Path, outer: &Path) -> bool {
    within(&lower(inner), &lower(outer))
}

/// True only when it is certainly not there. Being refused an answer is not that.
pub fn gone(p: &Path) -> bool {
    matches!(p.try_exists(), Ok(false))
}

fn letter(p: &Path) -> Option<char> {
    let s = lower(p);
    let b = s.as_bytes();
    (b.len() > 2 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\").then_some(b[0] as char)
}

/// Whether the drive a path is on is plugged in.
pub fn plugged_in(p: &Path) -> bool {
    letter(p).is_some_and(|c| !gone(Path::new(&format!("{c}:\\"))))
}

/// The drive Windows is on is always the same one. Any other letter may belong to
/// a different disk tomorrow.
pub fn on_main_drive(p: &Path) -> bool {
    letter(p).is_some() && letter(p) == known(&FOLDERID_Windows).and_then(|w| letter(&w))
}

/// Windows quietly turns some names into others, so asking for one of these can
/// reach a different file.
fn slippery(p: &Path) -> bool {
    let Some(s) = p.to_str() else { return true };
    s.split(['\\', '/']).any(|part| part.ends_with(['.', ' ']) || part.contains(char::is_control))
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
    /// How much the bin may hold and how much is in it, if Windows will say.
    pub limit: Option<u64>,
    pub used: Option<u64>,
}

impl Drive {
    /// When the bin is full Windows makes room by deleting the oldest things in
    /// it, or the new one, so stay well clear of that.
    fn check(&self, more: u64) -> std::result::Result<(), &'static str> {
        if !self.fixed || self.no_bin {
            return Err("the bin is off or missing on that drive");
        }
        let (Some(limit), Some(used)) = (self.limit, self.used) else {
            return Err("Windows does not say how much the bin can hold on that drive");
        };
        if used.saturating_add(more) > limit / 10 * 9 {
            return Err("the bin does not have enough room for it");
        }
        Ok(())
    }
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

fn bin_use(root: &HSTRING) -> Option<u64> {
    let mut q = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe { SHQueryRecycleBinW(root, &mut q) }.ok()?;
    u64::try_from(q.i64Size).ok()
}

fn size_of_drive(root: &HSTRING) -> Option<u64> {
    let mut size = 0;
    unsafe { GetDiskFreeSpaceExW(root, None, Some(&mut size), None) }.ok()?;
    Some(size)
}

/// How much the bin may hold, from the number Windows stored and the size of the
/// drive if it is the one Windows is on.
fn limit_from(stored: Option<u32>, office_rule: bool, main: Option<u64>) -> Option<u64> {
    if office_rule {
        // An office can set a smaller limit that is not stored with the others.
        return None;
    }
    // On a new account nothing is stored until somebody changes it. The bin then
    // gets a tenth of the first 40 GB and a twentieth of the rest, so never less
    // than a twentieth. Other drives may not be real disks, so nothing is assumed.
    stored.map(|mb| mb as u64 * 1024 * 1024).or(main.map(|size| size / 20))
}

fn drive_of(p: &Path) -> Drive {
    let none = Drive { fixed: false, no_bin: true, limit: None, used: None };
    let Some(c) = letter(p) else { return none };
    let root = HSTRING::from(format!("{c}:\\"));
    unsafe {
        if GetDriveTypeW(&root) != DRIVE_FIXED {
            return none;
        }
        let mut dos = [0u16; 512];
        let n = QueryDosDeviceW(&HSTRING::from(format!("{}:", c.to_ascii_uppercase())), Some(&mut dos));
        if String::from_utf16_lossy(&dos[..n as usize]).starts_with(r"\??\") {
            return none;
        }
        let policy = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";
        let rules = |name| [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().filter_map(move |h| reg_u32(h, policy, name));
        let mut vol = [0u16; 64];
        if GetVolumeNameForVolumeMountPointW(&root, &mut vol).is_err() {
            return none;
        }
        let vol = String::from_utf16_lossy(&vol);
        let guid = vol.split_once('{').and_then(|(_, r)| r.split_once('}')).map_or("", |(g, _)| g);
        let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{{{guid}}}");
        let stored = reg_u32(HKEY_CURRENT_USER, &key, "MaxCapacity");
        let main = on_main_drive(p).then(|| size_of_drive(&root)).flatten();
        Drive {
            fixed: true,
            no_bin: rules("NoRecycleFiles").any(|v| v != 0)
                || reg_u32(HKEY_CURRENT_USER, &key, "NukeOnDelete").unwrap_or(0) != 0,
            limit: limit_from(stored, rules("RecycleBinSize").next().is_some(), main),
            used: bin_use(&root),
        }
    }
}

type Attributes<'a> = &'a dyn Fn(&Path, &Metadata) -> u32;

fn weigh(p: &Path, attributes: Attributes, budget: &mut usize) -> std::result::Result<u64, &'static str> {
    let hard = |_| "it cannot all be read";
    let m = std::fs::symlink_metadata(p).map_err(hard)?;
    if attributes(p, &m) & ONLINE != 0 {
        return Err("what is in it is only online, so the bin could not keep it");
    }
    if !m.is_dir() {
        return Ok(m.len());
    }
    let mut total = 0;
    for e in std::fs::read_dir(p).map_err(hard)? {
        let e = e.map_err(hard)?;
        *budget = budget.checked_sub(1).ok_or("too big to check")?;
        if !e.file_type().map_err(hard)?.is_symlink() {
            total += weigh(&e.path(), attributes, budget)?;
        }
    }
    Ok(total)
}

struct Morsel {
    real: PathBuf,
    folder: bool,
    bytes: u64,
}

fn judge_one(p: &Path, attributes: Attributes) -> std::result::Result<Morsel, &'static str> {
    let raw = p.to_string_lossy();
    if raw.starts_with(r"\\") || !p.is_absolute() {
        return Err("not on this computer");
    }
    if slippery(p) {
        return Err("Windows could mistake its name for another file");
    }
    let meta = std::fs::symlink_metadata(p).map_err(|_| "not there")?;
    if meta.file_type().is_symlink() {
        return Err("a link to something else");
    }
    let real = std::fs::canonicalize(p).map_err(|_| "cannot be read")?;
    if real.to_string_lossy().starts_with(r"\\?\UNC") {
        return Err("not on this computer");
    }
    if meta.file_attributes() & (FILE_ATTRIBUTE_SYSTEM.0 | FILE_ATTRIBUTE_HIDDEN.0) != 0 {
        return Err("a system or hidden file");
    }
    if real.parent().is_none() {
        return Err("a whole drive");
    }
    for name in [lower(p), lower(&real)] {
        if forbidden_ground().iter().any(|f| within(&name, f)) {
            return Err("part of Windows or a program");
        }
        if name.contains(r"\$recycle.bin") {
            return Err("already in the bin");
        }
        if precious().iter().any(|k| within(k, &name)) {
            return Err("a folder you need");
        }
        let inside = |id| known(id).is_some_and(|d| within(&name, &lower(&d)));
        let temp = within(&name, &lower(&std::fs::canonicalize(std::env::temp_dir()).unwrap_or_default()));
        if (inside(&FOLDERID_RoamingAppData) || inside(&FOLDERID_LocalAppData)) && !temp {
            return Err("program data");
        }
    }
    let bytes = weigh(p, attributes, &mut 40_000)?;
    Ok(Morsel { real, folder: meta.is_dir(), bytes })
}

/// Decides whether something may be eaten, what it tastes of, and how big it is.
pub fn judge(paths: &[PathBuf]) -> (Verdict, Food, u64) {
    let seen = RefCell::new(HashMap::new());
    let drive = |p: &Path| *seen.borrow_mut().entry(letter(p)).or_insert_with(|| drive_of(p));
    judge_with(paths, &drive, &|_, m| m.file_attributes())
}

fn judge_with(paths: &[PathBuf], drive: &dyn Fn(&Path) -> Drive, attributes: Attributes) -> (Verdict, Food, u64) {
    let food = paths.first().map_or(Food::Other, |p| {
        if p.is_dir() {
            Food::Folder
        } else {
            Food::from_name(&p.to_string_lossy())
        }
    });
    match weigh_all(paths, drive, attributes) {
        Ok((folders, bytes)) if folders || paths.len() > TOO_MANY => (Verdict::AskTwice, food, bytes),
        Ok((_, bytes)) => (Verdict::Eat, food, bytes),
        Err(why) => (Verdict::No(why), food, 0),
    }
}

fn weigh_all(
    paths: &[PathBuf],
    drive: &dyn Fn(&Path) -> Drive,
    attributes: Attributes,
) -> std::result::Result<(bool, u64), &'static str> {
    if paths.is_empty() {
        return Err("nothing");
    }
    let (mut folders, mut bytes) = (false, 0);
    let mut load: HashMap<Option<char>, u64> = HashMap::new();
    for p in paths {
        let m = judge_one(p, attributes)?;
        folders |= m.folder;
        bytes += m.bytes;
        let on = load.entry(letter(&m.real)).or_default();
        *on += m.bytes;
        // The name it was dropped with may be on a drive that only stands for a
        // folder on another one, and Windows keeps no bin for those.
        drive(p).check(*on)?;
        drive(&m.real).check(*on)?;
    }
    Ok((folders, bytes))
}

/// What Windows said about the one thing it was asked to move.
#[derive(Default)]
struct Outcome {
    asked: Option<PathBuf>,
    made: Option<PathBuf>,
    refused: bool,
}

impl Outcome {
    fn hear(&mut self, item: Option<&IShellItem>, hr: HRESULT, new: Option<&IShellItem>) {
        let about = item.and_then(path_of);
        let ours = about.is_some_and(|p| self.asked.as_ref().is_some_and(|a| lower(a) == lower(&p)));
        if ours && hr.is_ok() {
            self.made = new.and_then(path_of);
        }
    }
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
    fn PostDeleteItem(&self, _: u32, item: Ref<IShellItem>, hr: HRESULT, new: Ref<IShellItem>) -> Result<()> {
        self.0.lock().unwrap().hear(item.as_ref(), hr, new.as_ref());
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        item: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        hr: HRESULT,
        new: Ref<IShellItem>,
    ) -> Result<()> {
        self.0.lock().unwrap().hear(item.as_ref(), hr, new.as_ref());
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

fn operation(flags: FILEOPERATION_FLAGS, item: &IShellItem) -> Result<(IFileOperation, Arc<Mutex<Outcome>>)> {
    // Without the last of these a saved web page takes its folder along.
    let always = FOF_SILENT | FOF_NOERRORUI | FOF_NOCONFIRMATION | FOF_NO_CONNECTED_ELEMENTS;
    unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        op.SetOperationFlags(always | flags)?;
        let out = Arc::new(Mutex::new(Outcome { asked: path_of(item), ..Default::default() }));
        let sink: IFileOperationProgressSink = Watcher(out.clone()).into();
        op.Advise(&sink)?;
        Ok((op, out))
    }
}

/// Moves one thing to the Recycle Bin and returns where it is now.
/// The thread must have COM started.
pub fn recycle(path: &Path) -> std::result::Result<PathBuf, Miss> {
    recycle_with(path, FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE)
}

fn recycle_with(path: &Path, flags: FILEOPERATION_FLAGS) -> std::result::Result<PathBuf, Miss> {
    if gone(path) {
        return Err(Miss::Kept("it was no longer there".into()));
    }
    let go = || -> Result<(HRESULT, Arc<Mutex<Outcome>>)> {
        unsafe {
            let item: IShellItem = SHCreateItemFromParsingName(&plain(path), None)?;
            let (op, out) = operation(flags | FOFX_EARLYFAILURE, &item)?;
            op.DeleteItem(&item, None)?;
            let hr = op.PerformOperations().map_or_else(|e| e.code(), |_| S_OK);
            Ok((hr, out))
        }
    };
    let (hr, out) = go().map_err(|e| Miss::Kept(e.message().to_string()))?;
    let o = out.lock().unwrap();
    match &o.made {
        Some(p) if !gone(p) => Ok(p.clone()),
        // What is on the disk decides this, whatever Windows reported.
        _ if gone(path) => Err(Miss::Lost),
        _ if o.refused => Err(Miss::Kept("Windows would have deleted it for good".into())),
        _ => Err(Miss::Kept(format!("Windows could not move it ({:#010x})", hr.0))),
    }
}

/// The bin keeps a small label beside each item saying where it came from.
fn label_of(bin: &Path) -> Option<PathBuf> {
    let name = bin.file_name()?.to_str()?;
    Some(bin.with_file_name(format!("$I{}", name.strip_prefix("$R")?)))
}

/// Where a label says its item came from, and when it was deleted, in
/// milliseconds since 1970.
fn read_label(label: &Path) -> Option<(PathBuf, u64)> {
    let raw = std::fs::read(label).ok()?;
    if raw.len() < 28 || raw.len() > 80_000 {
        return None;
    }
    let ticks = u64::from_le_bytes(raw[16..24].try_into().ok()?);
    let text: Vec<u16> = raw[28..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    Some((std::ffi::OsString::from_wide(&text).into(), (ticks / 10_000).saturating_sub(11_644_473_600_000)))
}

/// Moving an item out leaves its label behind, so remove it, but only when the
/// item is gone and the label really names the file that was put back.
fn tidy_label(bite: &Bite) {
    let Some(label) = label_of(&bite.bin).filter(|_| gone(&bite.bin)) else { return };
    if read_label(&label).is_some_and(|(from, _)| lower(&from) == lower(&bite.from)) {
        let _ = std::fs::remove_file(&label);
    }
}

/// Finds something in the bin that was deleted from here since a moment.
pub fn look_for(from: &Path, since: u64) -> Option<PathBuf> {
    let home = std::fs::canonicalize(from.parent()?).ok()?.join(from.file_name()?);
    in_bin(|bin| {
        let said = label_of(bin).and_then(|l| read_label(&l));
        said.is_some_and(|(p, when)| when >= since && [from, &home].iter().any(|f| lower(f) == lower(&p)))
    })
    .ok()?
    .and_then(|item| path_of(&item))
}

/// Windows' own file functions only understand backslashes.
fn plain(p: &Path) -> HSTRING {
    let slash = |c| if c == b'/' as u16 { b'\\' as u16 } else { c };
    HSTRING::from_wide(&p.as_os_str().encode_wide().map(slash).collect::<Vec<u16>>())
}

fn in_bin(wanted: impl Fn(&Path) -> bool) -> Result<Option<IShellItem>> {
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None)?;
        let all: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut one = [None];
            all.Next(&mut one, None)?;
            let [Some(item)] = one else { return Ok(None) };
            if path_of(&item).is_some_and(|p| wanted(&p)) {
                return Ok(Some(item));
            }
        }
    }
}

fn find_in_bin(bin: &Path) -> Result<IShellItem> {
    let want = lower(bin);
    match in_bin(|p| lower(p) == want)? {
        Some(item) => Ok(item),
        None => unsafe { SHCreateItemFromParsingName(&plain(bin), None) },
    }
}

/// Puts something back where it came from and returns its final name, which
/// differs only if the old name has been taken since.
pub fn restore(bite: &Bite) -> std::result::Result<PathBuf, String> {
    if !plugged_in(&bite.bin) {
        return Err("its drive is not plugged in".into());
    }
    if gone(&bite.bin) {
        return Err("it is no longer in the Recycle Bin".into());
    }
    let (Some(dir), Some(name)) = (bite.from.parent(), bite.from.file_name()) else {
        return Err("it has no home".into());
    };
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let go = || -> Result<Arc<Mutex<Outcome>>> {
        unsafe {
            let item = find_in_bin(&bite.bin)?;
            let (op, out) = operation(FOF_RENAMEONCOLLISION, &item)?;
            let to: IShellItem = SHCreateItemFromParsingName(&plain(dir), None)?;
            op.MoveItem(&item, &to, &plain(Path::new(name)), None)?;
            op.PerformOperations()?;
            Ok(out)
        }
    };
    let out = go().map_err(|e| e.message().to_string())?;
    let made = out.lock().unwrap().made.clone();
    tidy_label(bite);
    match made {
        Some(p) if !gone(&p) => Ok(p),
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
        // Some computers give the temporary folder a short name, like RUNNER~1.
        let real = std::fs::canonicalize(&d).unwrap();
        PathBuf::from(real.to_str().unwrap().trim_start_matches(r"\\?\"))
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
        let on = |drive: Drive| judge_with(&[p.clone()], &|_| drive, &|_, _| 0).0;
        let good = Drive { fixed: true, no_bin: false, limit: Some(1 << 30), used: Some(0) };
        assert_eq!(on(good), Verdict::Eat);
        assert!(matches!(on(Drive { fixed: false, ..good }), Verdict::No(_)));
        assert!(matches!(on(Drive { no_bin: true, ..good }), Verdict::No(_)));
        assert!(matches!(on(Drive { limit: Some(5000), ..good }), Verdict::No(_)));
        assert!(matches!(on(Drive { limit: None, ..good }), Verdict::No(_)), "nobody knows how much fits");
        assert!(matches!(on(Drive { used: None, ..good }), Verdict::No(_)), "nobody knows how full it is");
        std::fs::remove_dir_all(&d).unwrap();
    }

    const ROOMY: Drive = Drive { fixed: true, no_bin: false, limit: Some(1 << 30), used: Some(0) };

    fn refused(v: Verdict) -> bool {
        matches!(v, Verdict::No(_))
    }
    /// The exact name, which Windows would otherwise tidy up.
    fn exact(p: &Path) -> PathBuf {
        let mut s = std::ffi::OsString::from(r"\\?\");
        s.push(std::path::absolute(p.parent().unwrap()).unwrap());
        s.push("\\");
        s.push(p.file_name().unwrap());
        s.into()
    }

    #[test]
    fn a_full_bin_never_pushes_anything_out() {
        let d = kitchen("full");
        let all: Vec<PathBuf> = (0..3).map(|i| d.join(format!("{i}.bin"))).collect();
        all.iter().for_each(|p| std::fs::write(p, vec![0u8; 3000]).unwrap());
        let on = |n: usize, limit, used| {
            let drive = Drive { limit: Some(limit), used: Some(used), ..ROOMY };
            judge_with(&all[..n], &|_| drive, &|_, _| 0).0
        };
        assert_eq!(on(1, 10_000, 0), Verdict::Eat);
        assert_eq!(on(3, 10_000, 0), Verdict::Eat, "exactly nine tenths");
        assert!(refused(on(3, 9_990, 0)), "each would fit alone, but not together");
        assert_eq!(on(1, 10_000, 6000), Verdict::Eat);
        assert!(refused(on(1, 10_000, 6010)), "older things would be pushed out");
        assert!(refused(on(1, 10_000, 50_000)));
        assert!(refused(on(1, 0, 0)));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn this_computer_says_how_full_its_bin_is() {
        let d = drive_of(&std::env::temp_dir());
        assert!(d.fixed && !d.no_bin && d.limit.is_some_and(|l| l > 0) && d.used.is_some(), "{d:?}");
        assert!(!drive_of(Path::new(r"\\server\share")).fixed);
    }

    #[test]
    fn a_limit_is_only_assumed_on_the_windows_drive() {
        const GB: u64 = 1 << 30;
        assert_eq!(limit_from(Some(2048), false, Some(500 * GB)), Some(2 * GB), "what is stored counts");
        assert_eq!(limit_from(None, false, None), None);
        assert_eq!(limit_from(Some(2048), true, Some(500 * GB)), None);
        for size in [10 * GB, 40 * GB, 500 * GB, 4000 * GB] {
            let usual = size.min(40 * GB) / 10 + size.saturating_sub(40 * GB) / 20;
            assert!(limit_from(None, false, Some(size)).unwrap() <= usual);
        }
        let windows = known(&FOLDERID_Windows).unwrap();
        let root = HSTRING::from(format!("{}:\\", letter(&windows).unwrap()));
        assert!(size_of_drive(&root).unwrap() > GB);
    }

    /// Made with subst, a letter can stand for a folder and has no bin of its own.
    #[test]
    fn both_the_dropped_and_the_real_drive_need_a_bin() {
        let d = kitchen("two-drives");
        let p = d.join("a.txt");
        std::fs::write(&p, "x").unwrap();
        let long = |p: &Path| p.to_string_lossy().starts_with(r"\\?\");
        let none = Drive { fixed: false, ..ROOMY };
        let on = |bad: bool| judge_with(&[p.clone()], &|q| if long(q) == bad { none } else { ROOMY }, &|_, _| 0).0;
        assert!(refused(on(true)) && refused(on(false)));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_saved_web_page_and_its_folder_travel_alone() {
        com();
        let d = kitchen("page");
        let (page, files) = (d.join("page.htm"), d.join("page_files"));
        std::fs::write(&page, "<html>").unwrap();
        std::fs::create_dir_all(&files).unwrap();
        std::fs::write(files.join("a.css"), "a").unwrap();

        let bin = recycle(&page).unwrap();
        assert!(!page.exists() && files.join("a.css").exists());
        assert_eq!(std::fs::read_to_string(&bin).unwrap(), "<html>", "the page itself was recorded");
        restore(&Bite { from: page.clone(), bin }).unwrap();
        assert!(page.exists());

        let bin = recycle(&files).unwrap();
        assert!(!files.exists() && page.exists());
        assert!(bin.join("a.css").exists(), "the folder itself was recorded");

        // The page goes too, and coming back it leaves the folder in the bin.
        let page_bin = recycle(&page).unwrap();
        restore(&Bite { from: page.clone(), bin: page_bin }).unwrap();
        assert!(page.exists() && !files.exists() && bin.exists());
        restore(&Bite { from: files.clone(), bin }).unwrap();
        assert!(files.join("a.css").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_result_for_something_else_is_not_ours() {
        com();
        let d = kitchen("others");
        let item = |n: &str| -> IShellItem {
            std::fs::write(d.join(n), "x").unwrap();
            unsafe { SHCreateItemFromParsingName(&plain(&d.join(n)), None).unwrap() }
        };
        let (ours, other, new) = (item("ours.txt"), item("other.txt"), item("new.txt"));
        let mut o = Outcome { asked: path_of(&ours), ..Default::default() };
        o.hear(Some(&other), S_OK, Some(&new));
        o.hear(None, S_OK, Some(&new));
        o.hear(Some(&ours), E_ABORT, Some(&new));
        assert_eq!(o.made, None);
        o.hear(Some(&ours), S_OK, Some(&new));
        assert_eq!(o.made, path_of(&new));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_real_delete_is_stopped_in_time() {
        com();
        let d = kitchen("abort");
        let p = d.join("precious.txt");
        std::fs::write(&p, "still here").unwrap();
        // Without these flags Windows is being asked to delete for good.
        let r = recycle_with(&p, FILEOPERATION_FLAGS(0));
        assert_eq!(r, Err(Miss::Kept("Windows would have deleted it for good".into())));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "still here");
        assert!(matches!(recycle(&d.join("never was.txt")), Err(Miss::Kept(_))), "missing is not the same as lost");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn files_that_are_only_online_are_refused() {
        let d = kitchen("online");
        let f = d.join("album");
        std::fs::create_dir_all(f.join("deep")).unwrap();
        for n in ["here.txt", "cloud.txt"] {
            std::fs::write(f.join("deep").join(n), "x").unwrap();
        }
        let on = |p: &Path, mark: u32, name: &'static str| {
            let marks = move |q: &Path, _: &Metadata| if q.ends_with(name) { mark } else { FILE_ATTRIBUTE_ARCHIVE.0 };
            judge_with(&[p.to_path_buf()], &|_| ROOMY, &marks).0
        };
        for mark in [FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_OPEN, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS] {
            assert!(refused(on(&f.join("deep/cloud.txt"), mark.0, "cloud.txt")));
            assert!(refused(on(&f, mark.0, "cloud.txt")), "deep inside a folder");
            assert!(refused(on(&f, mark.0, "deep")), "a folder that is not all here yet");
            assert_eq!(on(&f.join("deep/here.txt"), mark.0, "cloud.txt"), Verdict::Eat);
        }
        assert_eq!(on(&f, 0, "cloud.txt"), Verdict::AskTwice);

        // One of the three marks can be put on an ordinary file.
        let p = f.join("deep/cloud.txt");
        unsafe { SetFileAttributesW(&plain(&p), FILE_ATTRIBUTE_OFFLINE).unwrap() };
        assert!(refused(judge(&[p.clone()]).0) && refused(judge(&[f.clone()]).0));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn odd_names_never_reach_another_file() {
        com();
        let d = kitchen("odd");
        std::fs::create_dir_all(exact(&d.join("folder."))).unwrap();
        std::fs::create_dir_all(d.join("folder")).unwrap();
        std::fs::write(d.join("folder/in.txt"), "plain").unwrap();
        let broken = std::ffi::OsString::from_wide(&[0x61, 0xD800, 0x62]);
        let odd = [d.join("note.txt."), d.join("note.txt "), d.join(&broken)];
        for (p, text) in [(d.join("note.txt"), "plain"), (d.join("a\u{FFFD}b"), "twin")] {
            std::fs::write(p, text).unwrap();
        }
        for p in &odd {
            std::fs::write(exact(p), "odd").unwrap();
            assert!(refused(judge(&[p.clone()]).0), "{p:?}");
        }
        assert!(refused(judge(&[d.join("folder.")]).0) && refused(judge(&[d.join("folder./in.txt")]).0));
        assert_eq!(judge(&[d.join("a\u{FFFD}b")]).0, Verdict::Eat, "an odd but honest name");

        // Even when asked directly, a broken character is passed on as it is.
        let bin = recycle(&d.join(&broken)).unwrap();
        assert_eq!(std::fs::read_to_string(&bin).unwrap(), "odd");
        assert_eq!(std::fs::read_to_string(d.join("a\u{FFFD}b")).unwrap(), "twin");
        restore(&Bite { from: d.join(&broken), bin }).unwrap();
        assert_eq!(std::fs::read_to_string(d.join(&broken)).unwrap(), "odd");
        std::fs::remove_dir_all(exact(&d)).unwrap();
    }

    #[test]
    fn a_folder_never_mixes_with_a_new_one_of_the_same_name() {
        com();
        let d = kitchen("mix");
        let f = d.join("album");
        std::fs::create_dir_all(&f).unwrap();
        std::fs::write(f.join("same.txt"), "old").unwrap();
        let bin = recycle(&f).unwrap();
        std::fs::create_dir_all(&f).unwrap();
        std::fs::write(f.join("same.txt"), "new").unwrap();
        let back = restore(&Bite { from: f.clone(), bin }).unwrap();
        assert_ne!(back, f);
        assert_eq!(std::fs::read_to_string(f.join("same.txt")).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(back.join("same.txt")).unwrap(), "old");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_busy_folder_stays_whole() {
        use std::os::windows::fs::OpenOptionsExt;
        com();
        let d = kitchen("busy");
        let f = d.join("album");
        std::fs::create_dir_all(&f).unwrap();
        ["a", "b", "c"].iter().for_each(|n| std::fs::write(f.join(n), n).unwrap());
        let hold = std::fs::OpenOptions::new().read(true).share_mode(0).open(f.join("b")).unwrap();
        assert!(matches!(recycle(&f), Err(Miss::Kept(_))));
        drop(hold);
        assert_eq!(std::fs::read_dir(&f).unwrap().count(), 3);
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
