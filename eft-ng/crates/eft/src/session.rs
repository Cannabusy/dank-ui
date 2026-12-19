use std::sync::atomic::{AtomicU8, Ordering};
use windows::Win32::Storage::FileSystem::{
    FindClose, FindFirstFileW, FindNextFileW, WIN32_FIND_DATAW,
};
use windows::core::HSTRING;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Posture {
    Unknown = 0,
    Pve = 1,
    Pvp = 2,
}

static MODE: AtomicU8 = AtomicU8::new(0);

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

fn newest_log() -> Option<std::path::PathBuf> {
    let dir = crate::paths::log_dir()?;
    let pat = dir.join("log_*output_000.log");
    let mut fd = WIN32_FIND_DATAW::default();
    let h = unsafe { FindFirstFileW(&HSTRING::from(pat.to_string_lossy().as_ref()), &mut fd) }.ok()?;

    let mut best: Option<(u64, String)> = None;
    loop {
        let mtime = ((fd.ftLastWriteTime.dwHighDateTime as u64) << 32)
            | fd.ftLastWriteTime.dwLowDateTime as u64;
        let name = name_of(&fd);
        if best.as_ref().is_none_or(|(b, _)| mtime > *b) {
            best = Some((mtime, name));
        }
        if unsafe { FindNextFileW(h, &mut fd) }.is_err() {
            break;
        }
    }
    let _ = unsafe { FindClose(h) };
    best.map(|(_, n)| dir.join(n))
}

pub fn spawn() {
    std::thread::spawn(|| {
        let mut last: Option<String> = None;
        loop {
            if let Some(p) = newest_log() {
                let key = p.display().to_string();
                if last.as_deref() != Some(&key) {
                    if let Ok(text) = std::fs::read_to_string(&p) {
                        let mode = text
                            .lines()
                            .find_map(|l| l.split_once("Session mode:"))
                            .map(|(_, v)| v.trim());
                        match mode {
                            Some("PvE") => {
                                MODE.store(1, Ordering::Release);
                                last = Some(key);
                            }
                            Some("PvP") => {
                                MODE.store(2, Ordering::Release);
                                last = Some(key);
                            }
                            _ => {}
                        }
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
}
