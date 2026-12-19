use std::path::PathBuf;

pub fn data_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Documents")
        .join("eft-ng")
}

pub fn log_dir() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    let p = PathBuf::from(base)
        .join("Temp")
        .join("Battlestate Games")
        .join("EscapeFromTarkov")
        .join("Logs");
    p.is_dir().then_some(p)
}
