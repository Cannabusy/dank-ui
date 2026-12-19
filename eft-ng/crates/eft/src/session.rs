use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::time::{Duration, Instant};

use windows::core::HSTRING;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Storage::FileSystem::{
    FindClose, FindFirstFileW, FindNextFileW, GetFileAttributesW, FILE_ATTRIBUTE_DIRECTORY,
    WIN32_FIND_DATAW,
};
use windows::Win32::System::Environment::GetCommandLineW;
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

/// Local `SYSTEMTIME` mirror (kept private to avoid depending on the
/// `Win32_System_Time` feature module).
#[repr(C)]
struct LocalSystemTime {
    w_year: u16,
    w_month: u16,
    w_day_of_week: u16,
    w_day: u16,
    w_hour: u16,
    w_minute: u16,
    w_second: u16,
    w_milliseconds: u16,
}

impl Default for LocalSystemTime {
    fn default() -> Self {
        Self {
            w_year: 0,
            w_month: 0,
            w_day_of_week: 0,
            w_day: 0,
            w_hour: 0,
            w_minute: 0,
            w_second: 0,
            w_milliseconds: 0,
        }
    }
}

unsafe extern "system" {
    fn FileTimeToLocalFileTime(lp_file_time: *const FILETIME, lp_local_file_time: *mut FILETIME) -> i32;
    fn FileTimeToSystemTime(lp_file_time: *const FILETIME, lp_system_time: *mut LocalSystemTime) -> i32;
}

/// Ticks (100ns units) per second in FILETIME arithmetic.
const TICKS_PER_SEC: u64 = 10_000_000;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Posture {
    Unknown = 0,
    Pve = 1,
    Pvp = 2,
}

static MODE: AtomicU8 = AtomicU8::new(0);
static WAITED: AtomicU32 = AtomicU32::new(0);

pub fn posture() -> Posture {
    match MODE.load(Ordering::Acquire) {
        1 => Posture::Pve,
        2 => Posture::Pvp,
        _ => Posture::Unknown,
    }
}

fn name_of(fd: &WIN32_FIND_DATAW) -> String {
    let units: Vec<u16> = fd.cFileName.iter().copied().take_while(|c| *c != 0).collect();
    String::from_utf16_lossy(&units)
}

/// Best-effort diagnostic log (dual-rooted via `diag`).
fn log(msg: &str) {
    crate::diag::write("session.log", msg);
}

fn classify(mode: &str) -> u8 {
    if mode.eq_ignore_ascii_case("Pve") {
        1
    } else if mode.eq_ignore_ascii_case("Pvp") {
        2
    } else {
        0
    }
}

fn proc_start_ticks() -> u64 {
    unsafe {
        let (mut c, mut e, mut k, mut u) =
            (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        if GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u).is_ok() {
            ((c.dwHighDateTime as u64) << 32) | c.dwLowDateTime as u64
        } else {
            0
        }
    }
}

fn file_stamp(fd: &WIN32_FIND_DATAW) -> u64 {
    ((fd.ftLastWriteTime.dwHighDateTime as u64) << 32) | fd.ftLastWriteTime.dwLowDateTime as u64
}

/// Local-date prefix of the process start time: `YYYY.MM.DD_`.
fn date_prefix(start: u64) -> String {
    let ft = FILETIME {
        dwLowDateTime: start as u32,
        dwHighDateTime: (start >> 32) as u32,
    };
    unsafe {
        let mut local = FILETIME::default();
        let _ = FileTimeToLocalFileTime(&ft, &mut local);
        let mut st = LocalSystemTime::default();
        let _ = FileTimeToSystemTime(&local, &mut st);
        format!("{:04}.{:02}.{:02}_", st.w_year, st.w_month, st.w_day)
    }
}

fn exe_dir() -> Option<PathBuf> {
    let mut buf = [0u16; 260]; // MAX_PATH
    let n = unsafe { GetModuleFileNameW(None, &mut buf) };
    let s = String::from_utf16_lossy(&buf[..n as usize]);
    Path::new(&s).parent().map(Path::to_path_buf)
}

fn is_dir(p: &Path) -> bool {
    let attrs = unsafe { GetFileAttributesW(&HSTRING::from(p.to_string_lossy().as_ref())) };
    attrs != u32::MAX && attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0
}

/// Log roots, mirroring eftbypass's `LogRoot`:
/// 0 = %LOCALAPPDATA%\Temp\Battlestate Games\EscapeFromTarkov\Logs
/// 1 = %LOCALAPPDATA%\Battlestate Games\EscapeFromTarkov\Logs
/// 2 = <game exe dir>\Logs
fn log_root(i: u32) -> Option<PathBuf> {
    let p = match i {
        0 | 1 => {
            let base: PathBuf = std::env::var_os("LOCALAPPDATA")?.into();
            if i == 0 {
                base.join("Temp")
                    .join("Battlestate Games")
                    .join("EscapeFromTarkov")
                    .join("Logs")
            } else {
                base.join("Battlestate Games")
                    .join("EscapeFromTarkov")
                    .join("Logs")
            }
        }
        2 => exe_dir()?.join("Logs"),
        _ => return None,
    };
    is_dir(&p).then_some(p)
}

/// Newest `.log` file under `dir` whose name satisfies `matches`.
fn newest_matching(dir: &Path, matches: impl Fn(&str) -> bool) -> Option<(u64, PathBuf)> {
    let mut fd = WIN32_FIND_DATAW::default();
    let pat = dir.join("*");
    let h = unsafe { FindFirstFileW(&HSTRING::from(pat.to_string_lossy().as_ref()), &mut fd) }.ok()?;

    let mut best = 0u64;
    let mut out: Option<PathBuf> = None;
    loop {
        if fd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 == 0 {
            let name = name_of(&fd);
            if matches(&name) {
                let t = file_stamp(&fd);
                if t > best {
                    best = t;
                    out = Some(dir.join(&name));
                }
            }
        }
        if unsafe { FindNextFileW(h, &mut fd) }.is_err() {
            break;
        }
    }
    let _ = unsafe { FindClose(h) };
    out.map(|p| (best, p))
}

/// Newest subdirectory created at or after `not_before` (name-independent),
/// mirroring eftbypass's `NewestSessionDir`.
fn newest_session_dir(root: &Path, not_before: u64) -> Option<(u64, PathBuf)> {
    let mut fd = WIN32_FIND_DATAW::default();
    let pat = root.join("*");
    let h = unsafe { FindFirstFileW(&HSTRING::from(pat.to_string_lossy().as_ref()), &mut fd) }.ok()?;

    let mut best = 0u64;
    let mut out: Option<PathBuf> = None;
    loop {
        if fd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0 {
            let name = name_of(&fd);
            // cFileName[0] == '.' skips "." and ".." in the C++ reference.
            if !name.starts_with('.') {
                let mut t =
                    ((fd.ftCreationTime.dwHighDateTime as u64) << 32) | fd.ftCreationTime.dwLowDateTime as u64;
                if t == 0 {
                    t = file_stamp(&fd);
                }
                if not_before == 0 || t >= not_before {
                    if t > best {
                        best = t;
                        out = Some(root.join(&name));
                    }
                }
            }
        }
        if unsafe { FindNextFileW(h, &mut fd) }.is_err() {
            break;
        }
    }
    let _ = unsafe { FindClose(h) };
    out.map(|p| (best, p))
}

/// Locate the live session log, mirroring eftbypass's `FindLiveLog`.
/// Returns `(path, from_start)` — `from_start` means the log predates this
/// process and should be tailed from the beginning.
fn find_live_log() -> Option<(PathBuf, bool)> {
    let start = proc_start_ticks();
    let not_before = start.saturating_sub(120 * TICKS_PER_SEC);
    let waited = WAITED.load(Ordering::Relaxed);
    let legacy = format!("log_{}", date_prefix(start));

    for i in 0..3u32 {
        let Some(root) = log_root(i) else {
            continue;
        };

        // Session-directory layout: <root>\<session>\<channel>.log
        if let Some((_, sess)) = newest_session_dir(&root, not_before) {
            let channel = newest_matching(&sess, |n| {
                n.contains("application_") && n.ends_with(".log")
            })
            .or_else(|| {
                newest_matching(&sess, |n| n.contains("output_") && n.ends_with(".log"))
            })
            .or_else(|| newest_matching(&sess, |n| n.ends_with(".log")));
            if let Some((_, ch)) = channel {
                log(&format!("src={i} session={}", sess.display()));
                return Some((ch, true));
            }
            if waited < 60 {
                log(&format!("dir without channel {}", sess.display()));
            }
        }

        // Flat legacy layout: <root>\log_YYYY.MM.DD_*.log
        if let Some((t, name)) =
            newest_matching(&root, |n| n.starts_with(&legacy) && n.ends_with(".log"))
        {
            let fresh = t + 15 * TICKS_PER_SEC >= start;
            if fresh || waited >= 80 {
                log(&format!("src={i} flat"));
                return Some((name, !fresh));
            }
        }
    }

    None
}

/// Mirrors eftbypass's `ExtractMode`: recognises both log keys.
fn extract_mode(line: &str) -> Option<String> {
    for key in ["Session mode: ", "Profile mode: "] {
        if let Some(p) = line.find(key) {
            let rest = &line[p + key.len()..];
            let end = rest.find(['\r', '\n']).unwrap_or(rest.len());
            let m = rest[..end].trim();
            if !m.is_empty() {
                return Some(m.to_string());
            }
            return None;
        }
    }
    None
}

/// Advisory startup hint from the launcher command line (`gw-pve` / `gw-pvp`),
/// mirroring eftbypass's `ModeFromCmdline`. The log watcher overrides it.
fn apply_cmdline_hint() {
    unsafe {
        let cl = GetCommandLineW();
        if cl.is_null() {
            return;
        }
        let mut len = 0usize;
        while *cl.0.add(len) != 0 {
            len += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(cl.0, len));
        if s.contains("gw-pve") {
            MODE.store(1, Ordering::Release);
        } else if s.contains("gw-pvp") {
            MODE.store(2, Ordering::Release);
        }
    }
}

/// Tail the live log and publish the session mode, mirroring eftbypass's
/// `WatchSession` (without the PvE-only termination policy — eft-ng supports
/// both postures and only records the observed mode).
fn watch_session() {
    let mut found: Option<(PathBuf, bool)> = None;
    for _ in 0..720 {
        if let Some(p) = find_live_log() {
            found = Some(p);
            break;
        }
        WAITED.fetch_add(1, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(250));
    }

    let Some((path, from_start)) = found else {
        log("live log NOT FOUND after 180s - standing by");
        return;
    };
    log(&format!(
        "tailing {}{}",
        path.display(),
        if from_start { " (from start)" } else { "" }
    ));

    let Ok(mut file) = std::fs::File::open(&path) else {
        log("open FAILED");
        return;
    };
    if !from_start {
        use std::io::Seek;
        if file.seek(std::io::SeekFrom::End(0)).is_err() {
            log("seek FAILED - tailing from start");
        }
    }

    use std::io::Read;
    let mut buf: Vec<u8> = Vec::new();
    let mut last = String::new();
    let mut last_change = Instant::now();
    let mut tmp = [0u8; 4096];

    loop {
        match file.read(&mut tmp) {
            Ok(0) => std::thread::sleep(Duration::from_millis(200)),
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }

        while let Some(nl) = buf.iter().position(|&b| b == b'\n') {
            let line_bytes: Vec<u8> = buf.drain(..=nl).collect();
            let line = String::from_utf8_lossy(&line_bytes[..nl]);
            if let Some(m) = extract_mode(&line) {
                if !m.eq_ignore_ascii_case(&last) {
                    last = m.clone();
                    last_change = Instant::now();
                    log(&format!("mode -> {last}"));
                    match classify(&m) {
                        1 => MODE.store(1, Ordering::Release),
                        2 => MODE.store(2, Ordering::Release),
                        _ => {}
                    }
                }
            }
        }
        if buf.len() > 65536 {
            buf.drain(..buf.len() - 65536);
        }
        let _ = last_change;
    }
}

/// Spawn the session-mode watcher thread. Call once from the boot thread.
pub fn spawn() {
    apply_cmdline_hint();
    let _ = std::thread::Builder::new().name("session".into()).spawn(watch_session);
}


