//! Diagnostics file logging with dual roots.
//!
//! Writes go to `Documents\eft-ng` (the module's data dir) and to
//! `%LOCALAPPDATA%\Temp\eft-ng` (always writable by the game, right next to
//! EFT's own logs). Both are best-effort; logging never panics or blocks.

use std::path::PathBuf;

fn roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(home) = std::env::var_os("USERPROFILE") {
        roots.push(PathBuf::from(home).join("Documents").join("eft-ng"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        roots.push(PathBuf::from(local).join("Temp").join("eft-ng"));
    }
    roots
}

/// Append `msg` to `<root>/<filename>` under every available root.
pub fn write(filename: &str, msg: &str) {
    use std::io::Write;
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let line = format!("[{ts}] {msg}\n");
    for root in roots() {
        if std::fs::create_dir_all(&root).is_err() {
            continue;
        }
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(root.join(filename))
        {
            let _ = f.write_all(line.as_bytes());
        }
    }
}
