//! Where things are (the launcher's folder, the layer, the game), and the small system services
//! the launcher uses: whether the game runs, opening a folder or a page, message boxes, the
//! folder picker, local times.

use std::path::{Path, PathBuf};

pub const REPO_URL: &str = "https://github.com/ka1qux/clancy-larp";
#[allow(dead_code)] // upstream release addresses, kept for reference; this fork never fetches them
pub const RELEASE_LATEST: &str = "https://github.com/ka1qux/clancy-larp/releases/latest";
#[allow(dead_code)]
pub const RELEASE_API: &str = "https://api.github.com/repos/ka1qux/clancy-larp/releases/latest";
#[allow(dead_code)] // see RELEASE_LATEST above
pub const RELEASE_DOWNLOAD: &str = "https://github.com/ka1qux/clancy-larp/releases/download";
pub const AGILITY_PAGE: &str = "https://www.nuget.org/packages/Microsoft.Direct3D.D3D12/1.620.2";
pub const FSR_PAGE: &str = "https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/tree/main/Kits/FidelityFX/signedbin";
pub const DLSS_PAGE: &str = "https://github.com/NVIDIA/DLSS";
pub const XESS_PAGE: &str = "https://github.com/intel/xess/releases/tag/v3.0.2";
pub const GAME_EXE: &str = "game_scarlett_master.exe";
/// The launcher's own file name in a packaged folder (not `clancy.exe`: a process of that name
/// is the game to [`game_running`]).
pub const LAUNCHER_EXE: &str = "Clancy Launcher.exe";

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn wide_path(p: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

/// The engine executables a build folder may hold, in the order they are tried: ours
/// (`jaylu.exe`, then `larp.exe`) before the upstream `clancy.exe`.
pub const ENGINE_EXES: [&str; 3] = ["jaylu.exe", "larp.exe", "clancy.exe"];

/// The layer: the engine executable, the folder its DLLs go to (`bin`), the replacement
/// shaders, and the folder of its data, cache and logs (the build root itself).
#[derive(Clone, Debug)]
pub struct Layer {
    pub exe: PathBuf,
    pub bin: PathBuf,
    pub replace: Option<PathBuf>,
    pub home: PathBuf,
    /// An OptiScaler variant: only OptiScaler's XeFG may generate frames there (the layer
    /// asks Streamline for DLSS-G and OptiScaler answers with XeFG). Detected from the
    /// build's name or folder; see `play::environment`/`play::settings_choices`.
    pub optiscaler: bool,
}

/// One named build in the selector: a friendly name and the folder that holds it
/// (`bin\jaylu.exe`, or the executable at its root).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildEntry {
    pub name: String,
    pub root: PathBuf,
}

/// The builds offered when `launcher.ini` names none (the `builds` key is absent or empty):
/// our builds under `F:\JOGOS`. A folder that does not exist yet is kept in the list and
/// shown as missing; it never blocks the others.
pub const DEFAULT_BUILDS: [(&str, &str); 5] = [
    ("1.2.3 nosso áudio", r"F:\JOGOS\larp-123"),
    ("1.3.1-rc2 pura", r"F:\JOGOS\larp-131-pure"),
    ("1.3.1-rc2 nosso áudio+CPU", r"F:\JOGOS\larp-131-custom"),
    ("1.3.1-rc2 nosso + OptiScaler", r"F:\JOGOS\larp-131-custom-opti"),
    ("1.2.3 nosso áudio + OptiScaler", r"F:\JOGOS\larp-123-opti"),
];

pub fn default_builds() -> Vec<BuildEntry> {
    DEFAULT_BUILDS.iter().map(|(name, root)| BuildEntry { name: (*name).to_owned(), root: PathBuf::from(root) }).collect()
}

/// The `builds` setting's text: `name|root` pairs joined by `;` (a name or a path with
/// `|` or `;` in it cannot be kept; our build names and paths have neither).
pub fn format_builds(builds: &[BuildEntry]) -> String {
    builds.iter().map(|b| format!("{}|{}", b.name, b.root.display())).collect::<Vec<_>>().join(";")
}

/// The `builds` entries of a setting's text, in order; malformed pieces are dropped. An
/// empty result means "no list": the caller falls back to [`default_builds`].
pub fn parse_builds(text: &str) -> Vec<BuildEntry> {
    let mut out: Vec<BuildEntry> = Vec::new();
    for piece in text.split(';') {
        let Some((name, root)) = piece.split_once('|') else { continue };
        let (name, root) = (name.trim(), root.trim());
        if name.is_empty() || root.is_empty() || out.iter().any(|b| b.name.eq_ignore_ascii_case(name)) {
            continue;
        }
        out.push(BuildEntry { name: name.to_owned(), root: PathBuf::from(root) });
    }
    out
}

/// The layer of one build root: the first existing executable of
/// `bin\jaylu.exe`, `bin\larp.exe`, `bin\clancy.exe`, `jaylu.exe`, `larp.exe`, `clancy.exe`;
/// `bin` is its folder, `home` the root (so data/cache/logs live inside the build), with
/// one exception carried over from JayLu: a root that is itself a `bin` folder keeps its
/// parent as home, so no `bin\cache` appears. `None` when no executable is there.
#[allow(dead_code)] // the name-free form; the launcher itself resolves by named entry
pub fn layer_for_root(root: &Path) -> Option<Layer> {
    layer_for(root, false)
}

/// The layer of one named build: like [`layer_for_root`], plus the OptiScaler marking
/// (the name carries "+ OptiScaler"; the folder carries "-opti").
pub fn layer_for_entry(entry: &BuildEntry) -> Option<Layer> {
    // By the build's name ("… + OptiScaler") or by its folder name ("…-opti"): only the
    // folder's own last component counts, never a parent's (a parent may say "opti" for
    // unrelated reasons).
    let folder = entry.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let optiscaler = entry.name.to_ascii_lowercase().contains("optiscaler") || folder.to_ascii_lowercase().contains("opti");
    layer_for(&entry.root, optiscaler)
}

fn layer_for(root: &Path, optiscaler: bool) -> Option<Layer> {
    let bin_dir = root.join("bin");
    let mut candidates: Vec<PathBuf> = ENGINE_EXES.iter().map(|n| bin_dir.join(n)).collect();
    candidates.extend(ENGINE_EXES.iter().map(|n| root.join(n)));
    let exe = candidates.into_iter().find(|p| p.is_file())?;
    let bin = exe.parent()?.to_path_buf();
    let root_is_bin = root.file_name().is_some_and(|n| n.eq_ignore_ascii_case("bin"));
    let home = if root_is_bin { root.parent().map(Path::to_path_buf).unwrap_or_else(|| root.to_path_buf()) } else { root.to_path_buf() };
    let replace = bin.join("shader-replace");
    Some(Layer { exe, bin, replace: replace.is_dir().then_some(replace), home, optiscaler })
}

/// The `build` and `builds` lines of a `launcher.ini` text (absent keys stay empty).
fn build_lines(text: &str) -> (String, Vec<BuildEntry>) {
    let (mut selected, mut builds) = (String::new(), Vec::new());
    for line in text.lines() {
        let Some((key, value)) = line.trim_start_matches('\u{feff}').split_once('=') else { continue };
        match key.trim() {
            "build" => selected = value.trim().to_owned(),
            "builds" => builds = parse_builds(value),
            _ => {}
        }
    }
    (selected, builds)
}

/// The launcher's folder and what is found from it: the selected build's layer.
#[derive(Clone, Debug)]
pub struct Root {
    pub dir: PathBuf,
    /// The selected build's layer (`None` when its folder or executable is missing).
    pub layer: Option<Layer>,
    /// The builds of the selector, from `launcher.ini`'s `builds` (or the defaults).
    pub builds: Vec<BuildEntry>,
    /// The selected build's name (the `build` key).
    pub build: String,
    /// Kept for the old callers: always `false` in this fork (the release-folder update
    /// path is disabled; see `update.rs`).
    pub packaged: bool,
    pub version: String,
}

impl Root {
    pub fn find() -> Root {
        let dir = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_else(|| PathBuf::from("."));
        Root::at(&dir)
    }

    pub fn at(dir: &Path) -> Root {
        let ini = dir.join("launcher.ini");
        let text = std::fs::read_to_string(&ini).unwrap_or_default();
        let (selected, mut builds) = build_lines(&text);
        if builds.is_empty() {
            builds = default_builds();
        }
        // The choice: the `build` key when it names a listed build; otherwise the first
        // build whose folder exists, else the first listed (a missing folder is shown,
        // never a crash).
        let chosen = builds
            .iter()
            .find(|b| b.name.eq_ignore_ascii_case(selected.trim()))
            .or_else(|| builds.iter().find(|b| b.root.is_dir()))
            .or_else(|| builds.first());
        let (build, layer) = match chosen {
            Some(entry) => (entry.name.clone(), layer_for_entry(entry)),
            None => (String::new(), None),
        };
        let version = [dir.join("VERSION"), dir.join("..").join("..").join("VERSION"), dir.join("..").join("VERSION")]
            .iter()
            .find_map(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| t.lines().next().map(|l| l.trim().to_owned()))
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "0.0.0".to_owned());
        Root { dir: dir.to_path_buf(), layer, builds, build, packaged: false, version }
    }

    pub fn ini(&self) -> PathBuf {
        self.dir.join("launcher.ini")
    }

    /// The selected build's entry.
    pub fn selected_build(&self) -> Option<&BuildEntry> {
        self.builds.iter().find(|b| b.name.eq_ignore_ascii_case(&self.build)).or_else(|| self.builds.first())
    }

    /// Selects a listed build by name and resolves its layer; false when not listed.
    pub fn select_build(&mut self, name: &str) -> bool {
        let Some(entry) = self.builds.iter().find(|b| b.name.eq_ignore_ascii_case(name.trim())).cloned() else { return false };
        self.build = entry.name.clone();
        self.layer = layer_for_entry(&entry);
        true
    }
}

/// What the game folder holds of the game's executable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameExe {
    Ok,
    /// Under 1 MB: a placeholder.
    Empty(u64),
    /// Only in the cloud (OneDrive and the like): not on this PC.
    Cloud,
    Missing,
}

pub fn game_exe(dir: &str) -> GameExe {
    use windows_sys::Win32::Storage::FileSystem::{GetFileAttributesW, INVALID_FILE_ATTRIBUTES};
    let dir = dir.trim();
    if dir.is_empty() {
        return GameExe::Missing;
    }
    let exe = Path::new(dir).join(GAME_EXE);
    let Ok(meta) = std::fs::metadata(&exe) else { return GameExe::Missing };
    if !meta.is_file() {
        return GameExe::Missing;
    }
    // SAFETY: a terminated path.
    let attributes = unsafe { GetFileAttributesW(wide_path(&exe).as_ptr()) };
    const OFFLINE: u32 = 0x1000;
    const RECALL_ON_OPEN: u32 = 0x40000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x400000;
    if attributes != INVALID_FILE_ATTRIBUTES && attributes & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0 {
        return GameExe::Cloud;
    }
    if meta.len() < 1 << 20 {
        return GameExe::Empty(meta.len());
    }
    GameExe::Ok
}

/// `"N bytes"` under 1 KB, else `"N KB"` with thousands separators.
pub fn format_bytes(n: u64) -> String {
    if n < 1024 { format!("{n} bytes") } else { format!("{} KB", thousands(n / 1024, ',')) }
}

pub fn thousands(n: u64, sep: char) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

/// The title id in the game folder's `MicrosoftGame.config` (8 hex digits, upper case).
pub fn title_id(game_dir: &str) -> Option<String> {
    let text = std::fs::read_to_string(Path::new(game_dir.trim()).join("MicrosoftGame.config")).ok()?;
    let at = text.find("<TitleId>")? + "<TitleId>".len();
    let end = text[at..].find("</TitleId>")? + at;
    let id = text[at..end].trim();
    (id.len() == 8 && id.bytes().all(|b| b.is_ascii_hexdigit())).then(|| id.to_ascii_uppercase())
}

/// The size of a folder's files, in MB (rounded).
pub fn folder_mb(dir: &Path) -> u64 {
    fn walk(d: &Path) -> u64 {
        let Ok(entries) = std::fs::read_dir(d) else { return 0 };
        entries
            .flatten()
            .map(|e| match e.file_type() {
                Ok(t) if t.is_dir() => walk(&e.path()),
                Ok(_) => e.metadata().map_or(0, |m| m.len()),
                Err(_) => 0,
            })
            .sum()
    }
    (walk(dir) + (1 << 19)) >> 20
}

/// Whether any engine process (`jaylu.exe`, `larp.exe` or `clancy.exe`) runs.
pub fn game_running() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    // SAFETY: a snapshot of our own, walked with a sized entry, closed at the end.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = false;
        let mut more = Process32FirstW(snap, &mut entry) != 0;
        while more {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
            if ENGINE_EXES.iter().any(|e| name.eq_ignore_ascii_case(e)) {
                found = true;
                break;
            }
            more = Process32NextW(snap, &mut entry) != 0;
        }
        CloseHandle(snap);
        found
    }
}

/// The process ids of the running engine processes (`jaylu.exe`, `larp.exe` or `clancy.exe`,
/// and the file name of `exe`) whose program is `exe` (this build's engine): a session that
/// did not close keeps its files open, and a second game started over it fails (files in use).
pub fn game_processes_of(exe: &Path) -> Vec<u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    let want = exe.canonicalize().unwrap_or_else(|_| exe.to_path_buf());
    let mut found = Vec::new();
    // SAFETY: a snapshot of our own, walked with a sized entry; each process opened for a query
    // only and closed; all handles closed at the end.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return found;
        }
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut entry) != 0;
        while more {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            let pname = String::from_utf16_lossy(&entry.szExeFile[..len]);
            let is_engine = ENGINE_EXES.iter().any(|e| pname.eq_ignore_ascii_case(e))
                || exe.file_name().is_some_and(|n| pname.eq_ignore_ascii_case(&n.to_string_lossy()));
            if is_engine {
                let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, entry.th32ProcessID);
                if !h.is_null() {
                    let mut buf = [0u16; 1024];
                    let mut n = buf.len() as u32;
                    if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut n) != 0 {
                        let path = PathBuf::from(String::from_utf16_lossy(&buf[..n as usize]));
                        if path.canonicalize().unwrap_or(path) == want {
                            found.push(entry.th32ProcessID);
                        }
                    }
                    CloseHandle(h);
                }
            }
            more = Process32NextW(snap, &mut entry) != 0;
        }
        CloseHandle(snap);
    }
    found
}

/// Ends the processes `pids` and waits (up to 5 s each) until they are gone; the ones that could
/// not be ended.
pub fn end_processes(pids: &[u32]) -> Vec<u32> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject};
    let mut left = Vec::new();
    for &pid in pids {
        // SAFETY: a process opened to end it and wait for it, closed after.
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, 0, pid);
            if h.is_null() {
                left.push(pid);
                continue;
            }
            let ended = TerminateProcess(h, 1) != 0 && WaitForSingleObject(h, 5000) == 0;
            CloseHandle(h);
            if !ended {
                left.push(pid);
            }
        }
    }
    left
}

/// Opens `target` (a page's address, a folder) the way Explorer would.
pub fn open(target: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let (verb, what) = (wide("open"), wide(target));
    // SAFETY: terminated strings.
    unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), what.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
}

/// An Explorer window with `file` selected.
pub fn show_in_folder(file: &Path) {
    let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", file.display())).spawn();
}

/// The buttons of a message box.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    Ok,
    YesNo,
}

/// The mark of a dialog (shown in the launcher's window).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Info,
    Question,
    Warning,
    Error,
}

/// The folder the user picks (Windows' folder dialog), starting at `start` if it exists.
pub fn pick_folder(title: &str, start: &str) -> Option<PathBuf> {
    use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree};
    use windows_sys::Win32::UI::Shell::{
        BIF_NEWDIALOGSTYLE, BIF_NONEWFOLDERBUTTON, BIF_RETURNONLYFSDIRS, BROWSEINFOW, SHBrowseForFolderW, SHGetPathFromIDListW,
    };
    unsafe extern "system" fn callback(hwnd: windows_sys::Win32::Foundation::HWND, msg: u32, _l: isize, data: isize) -> i32 {
        const BFFM_INITIALIZED: u32 = 1;
        const BFFM_SETSELECTIONW: u32 = 0x0400 + 103;
        if msg == BFFM_INITIALIZED && data != 0 {
            // SAFETY: the dialog's window and the start path `pick_folder` keeps alive.
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW(hwnd, BFFM_SETSELECTIONW, 1, data) };
        }
        0
    }
    let title = wide(title);
    let start_w = wide(start.trim());
    let has_start = !start.trim().is_empty() && Path::new(start.trim()).is_dir();
    // SAFETY: COM for this thread (already so where the window's library made it); a dialog
    // with terminated strings that live through it; the list it returns freed once.
    unsafe {
        CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let info = BROWSEINFOW {
            // No owner: it runs on a thread of its own, the launcher's window going on.
            hwndOwner: std::ptr::null_mut(),
            pidlRoot: std::ptr::null_mut(),
            pszDisplayName: std::ptr::null_mut(),
            lpszTitle: title.as_ptr(),
            ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE | BIF_NONEWFOLDERBUTTON,
            lpfn: Some(callback),
            lParam: if has_start { start_w.as_ptr() as isize } else { 0 },
            iImage: 0,
        };
        let list = SHBrowseForFolderW(&info);
        if list.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 1024];
        let ok = SHGetPathFromIDListW(list, buf.as_mut_ptr()) != 0;
        CoTaskMemFree(list as *const _);
        if !ok {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let path = String::from_utf16_lossy(&buf[..len]);
        Some(PathBuf::from(path.trim_end_matches('\\')))
    }
}

/// A Unix time as the user's short date and time (as .NET's `g` format gives it).
pub fn local_time(unix: i64) -> String {
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows_sys::Win32::Globalization::{DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS};
    use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let ticks = (unix.max(0) as u64 + 11_644_473_600) * 10_000_000;
    let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    // SAFETY: sized structures; the user's locale by a null name.
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc) == 0 || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0 {
            return unix.to_string();
        }
        let mut date = [0u16; 64];
        let mut time = [0u16; 64];
        let nd = GetDateFormatEx(std::ptr::null(), DATE_SHORTDATE, &local, std::ptr::null(), date.as_mut_ptr(), 64, std::ptr::null());
        let nt = GetTimeFormatEx(std::ptr::null(), TIME_NOSECONDS, &local, std::ptr::null(), time.as_mut_ptr(), 64);
        if nd <= 1 || nt <= 1 {
            return unix.to_string();
        }
        format!("{} {}", String::from_utf16_lossy(&date[..nd as usize - 1]), String::from_utf16_lossy(&time[..nt as usize - 1]))
    }
}

/// Seconds since 1970 now.
pub fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// The local time now as `yyyyMMdd-HHmmss` (a metrics file's name).
#[allow(dead_code)] // kept from upstream; this fork's launches do not stamp metric files
pub fn stamp_now() -> String {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut t = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    // SAFETY: a sized structure.
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_and_thousands() {
        assert_eq!(format_bytes(512), "512 bytes");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5,120 KB");
        assert_eq!(thousands(1234567, '.'), "1.234.567");
    }

    #[test]
    fn the_game_folder_states() {
        let dir = std::env::temp_dir().join(format!("clancy-launcher-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let d = dir.to_string_lossy().to_string();
        assert_eq!(game_exe(""), GameExe::Missing);
        assert_eq!(game_exe(&d), GameExe::Missing);
        std::fs::write(dir.join(GAME_EXE), b"tiny").unwrap();
        assert_eq!(game_exe(&d), GameExe::Empty(4));
        std::fs::write(dir.join("MicrosoftGame.config"), "<Game><TitleId> 7952987a </TitleId></Game>").unwrap();
        assert_eq!(title_id(&d).as_deref(), Some("7952987A"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn builds_round_trip_and_defaults_list_ours() {
        let builds = parse_builds(r"1.2.3 nosso áudio|F:\JOGOS\larp-123; 1.3.1-rc2 pura | F:\JOGOS\larp-131-pure ;lixo;|semnome");
        assert_eq!(builds.len(), 2);
        assert_eq!(builds[0].name, "1.2.3 nosso áudio");
        assert_eq!(parse_builds(&format_builds(&builds)), builds);
        assert_eq!(parse_builds(""), Vec::<BuildEntry>::new());
        let defaults = default_builds();
        assert_eq!(defaults.len(), 5);
        assert_eq!(defaults[0].name, "1.2.3 nosso áudio");
        assert_eq!(defaults[4].root, PathBuf::from(r"F:\JOGOS\larp-123-opti"));
    }

    #[test]
    fn a_layer_prefers_bin_jaylu_then_larp_then_clancy_then_the_root() {
        let dir = std::env::temp_dir().join(format!("clancy-layer-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("build");
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        assert!(layer_for_root(&root).is_none());
        std::fs::write(bin.join("clancy.exe"), b"x").unwrap();
        let layer = layer_for_root(&root).unwrap();
        assert_eq!(layer.exe, bin.join("clancy.exe"));
        assert_eq!(layer.bin, bin);
        assert_eq!(layer.home, root);
        // larp.exe wins over clancy.exe, jaylu.exe wins over both.
        std::fs::write(bin.join("larp.exe"), b"x").unwrap();
        assert_eq!(layer_for_root(&root).unwrap().exe, bin.join("larp.exe"));
        std::fs::write(bin.join("jaylu.exe"), b"x").unwrap();
        assert_eq!(layer_for_root(&root).unwrap().exe, bin.join("jaylu.exe"));
        // An exe at the root only: bin is the root, home the root.
        std::fs::remove_dir_all(&bin).unwrap();
        std::fs::write(root.join("larp.exe"), b"x").unwrap();
        let layer = layer_for_root(&root).unwrap();
        assert_eq!(layer.exe, root.join("larp.exe"));
        assert_eq!(layer.bin, root);
        assert_eq!(layer.home, root);
        // A root that is itself a bin folder: home goes up one level (no bin\cache).
        let layer = layer_for_root(&bin).unwrap_or_else(|| {
            std::fs::create_dir_all(&bin).unwrap();
            std::fs::write(bin.join("jaylu.exe"), b"x").unwrap();
            layer_for_root(&bin).unwrap()
        });
        assert_eq!(layer.home, root);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn optiscaler_builds_are_marked_by_name_or_folder() {
        let dir = std::env::temp_dir().join(format!("clancy-opti-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("larp-123-opti");
        std::fs::create_dir_all(root.join("bin")).unwrap();
        std::fs::write(root.join("bin").join("jaylu.exe"), b"x").unwrap();
        let by_folder = BuildEntry { name: "1.2.3 nosso áudio + OptiScaler".into(), root: root.clone() };
        assert!(layer_for_entry(&by_folder).unwrap().optiscaler);
        let plain = BuildEntry { name: "1.2.3 nosso áudio".into(), root: dir.join("larp-123") };
        std::fs::create_dir_all(plain.root.join("bin")).unwrap();
        std::fs::write(plain.root.join("bin").join("jaylu.exe"), b"x").unwrap();
        assert!(!layer_for_entry(&plain).unwrap().optiscaler);
        // The name alone marks it, even in a folder without "opti" in it.
        let by_name = BuildEntry { name: "custom + OptiScaler".into(), root: plain.root.clone() };
        assert!(layer_for_entry(&by_name).unwrap().optiscaler);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn root_without_ini_falls_back_to_the_default_builds() {
        let dir = std::env::temp_dir().join(format!("clancy-root-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let root = Root::at(&dir);
        assert_eq!(root.builds.len(), 5);
        assert_eq!(root.selected_build().unwrap().name, "1.2.3 nosso áudio");
        assert!(!root.packaged);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
