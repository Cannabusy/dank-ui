//! Consolidated disk storage rooted strictly at `Documents/dank` (zero AppData or Temp writes!).
//!
//! Layout:
//! - `Documents/dank/profiles/<name>.cfg` — unified profiles (style, icons, keybinds, plugins, config)
//! - `Documents/dank/plugins/<plugin_id>/` — per-plugin data/config folder
//! - `Documents/dank/logs/` — optional diagnostic log exports
//! - `Documents/dank/assets/` — custom background images / user assets

use crate::framework::AppRuntime;
use crate::icons::{IconSlot, IconSpec};
use crate::theme::{Strain, StyleConfig};
use egui::{Color32, Key};
use std::path::{Path, PathBuf};

#[cfg(windows)]
fn resolve_documents_dir() -> Option<PathBuf> {
    const CSIDL_PERSONAL: i32 = 0x0005;
    const SHGFP_TYPE_CURRENT: u32 = 0;

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHGetFolderPathW(
            hwnd: isize,
            csidl: i32,
            h_token: isize,
            dw_flags: u32,
            psz_path: *mut u16,
        ) -> i32;
    }

    let mut buf = [0u16; 260];
    let hr = unsafe { SHGetFolderPathW(0, CSIDL_PERSONAL, 0, SHGFP_TYPE_CURRENT, buf.as_mut_ptr()) };
    if hr >= 0 {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        if len > 0 {
            let s = String::from_utf16_lossy(&buf[..len]);
            return Some(PathBuf::from(s));
        }
    }
    std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Documents"))
}

#[cfg(not(windows))]
fn resolve_documents_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|p| PathBuf::from(p).join("Documents"))
}

/// Consolidated storage manager rooted at `Documents/dank`.
#[derive(Debug, Clone)]
pub struct DankStorage {
    root: PathBuf,
}

impl Default for DankStorage {
    fn default() -> Self {
        Self::new()
    }
}

impl DankStorage {
    /// Resolves `Documents/dank` (or `./dank_saves` only if `Documents` cannot be resolved).
    pub fn new() -> Self {
        let root = resolve_documents_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("dank");
        Self { root }
    }

    /// Creates a `DankStorage` rooted at a custom directory (handy for unit tests).
    pub fn with_root(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Base directory: `Documents\dank`.
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn profiles_dir(&self) -> PathBuf {
        self.root.join("profiles")
    }

    pub fn plugins_dir(&self) -> PathBuf {
        self.root.join("plugins")
    }

    pub fn plugin_dir(&self, plugin_id: &str) -> PathBuf {
        let safe: String = plugin_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.plugins_dir().join(safe)
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }

    pub fn assets_dir(&self) -> PathBuf {
        self.root.join("assets")
    }

    pub fn profile_path(&self, name: &str) -> PathBuf {
        let safe: String = name
            .trim()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let stem = if safe.is_empty() { "default" } else { &safe };
        self.profiles_dir().join(format!("{}.cfg", stem))
    }

    /// Ensures `Documents/dank/{profiles,plugins,logs,assets}` exist on disk.
    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(self.profiles_dir())?;
        std::fs::create_dir_all(self.plugins_dir())?;
        std::fs::create_dir_all(self.logs_dir())?;
        std::fs::create_dir_all(self.assets_dir())?;
        Ok(())
    }

    /// Lists saved profile names inside `Documents/dank/profiles/`.
    pub fn list_profiles(&self) -> Vec<String> {
        let mut names = Vec::new();
        if let Ok(rd) = std::fs::read_dir(self.profiles_dir()) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|s| s.to_str()) == Some("cfg") {
                    if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                        names.push(stem.to_owned());
                    }
                }
            }
        }
        names.sort();
        names
    }

    /// Saves full `StyleConfig` + `IconTheme` + `KeybindRegistry` + `PluginRegistry` + `ConfigStore`
    /// into `Documents/dank/profiles/<profile_name>.cfg`.
    pub fn save_profile(
        &self,
        profile_name: &str,
        style: &StyleConfig,
        runtime: &AppRuntime,
    ) -> std::io::Result<PathBuf> {
        self.ensure_dirs()?;
        let path = self.profile_path(profile_name);
        let data = serialize_profile(style, runtime);
        std::fs::write(&path, data)?;
        Ok(path)
    }

    /// Loads `Documents/dank/profiles/<profile_name>.cfg` into `style` and `runtime`.
    /// Returns `Ok(true)` if loaded, `Ok(false)` if the profile file doesn't exist yet.
    pub fn load_profile(
        &self,
        profile_name: &str,
        style: &mut StyleConfig,
        runtime: &mut AppRuntime,
    ) -> std::io::Result<bool> {
        let path = self.profile_path(profile_name);
        if !path.is_file() {
            return Ok(false);
        }
        let text = std::fs::read_to_string(&path)?;
        apply_profile_text(&text, style, runtime);
        Ok(true)
    }

    /// Opens `Documents/dank` in Windows Explorer (no-op on unsupported platforms).
    pub fn open_in_explorer(&self) {
        let _ = self.ensure_dirs();
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("explorer.exe")
                .arg(&self.root)
                .spawn();
        }
    }
}

fn fmt_color(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}{:02x}", c.r(), c.g(), c.b(), c.a())
}

fn parse_color(s: &str) -> Option<Color32> {
    let h = s.trim().strip_prefix('#')?;
    if h.len() != 8 {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
    let a = u8::from_str_radix(&h[6..8], 16).ok()?;
    Some(Color32::from_rgba_unmultiplied(r, g, b, a))
}

fn key_to_str(k: Key) -> String {
    k.name().to_owned()
}

fn str_to_key(s: &str) -> Option<Key> {
    let t = s.trim();
    if t.eq_ignore_ascii_case("none") || t.is_empty() {
        return None;
    }
    Key::from_name(t).or_else(|| {
        Key::ALL
            .iter()
            .copied()
            .find(|k| format!("{:?}", k).eq_ignore_ascii_case(t))
    })
}

fn slot_to_str(slot: IconSlot) -> String {
    format!("{:?}", slot)
}

fn str_to_slot(s: &str) -> Option<IconSlot> {
    IconSlot::ALL.iter().copied().find(|sl| format!("{:?}", sl) == s)
}

/// Serializes full app state (style, icons, keybinds, plugins, and config) to a clean human-readable `.cfg`.
pub fn serialize_profile(style: &StyleConfig, runtime: &AppRuntime) -> String {
    let mut out = String::from("# DankUI Unified Profile (Documents/dank/profiles)\n\n");

    out.push_str("[style]\n");
    out.push_str(&format!("strain = {}\n", style.strain.id()));
    if let Some(c) = style.custom_kush {
        out.push_str(&format!("custom_kush = {}\n", fmt_color(c)));
    }
    if let Some(c) = style.custom_haze {
        out.push_str(&format!("custom_haze = {}\n", fmt_color(c)));
    }
    if let Some(c) = style.custom_panel {
        out.push_str(&format!("custom_panel = {}\n", fmt_color(c)));
    }
    if let Some(c) = style.custom_panel_2 {
        out.push_str(&format!("custom_panel_2 = {}\n", fmt_color(c)));
    }
    if let Some(c) = style.custom_line {
        out.push_str(&format!("custom_line = {}\n", fmt_color(c)));
    }
    out.push_str(&format!("rounding_global = {}\n", style.rounding.global));
    out.push_str(&format!("pill_controls = {}\n", style.rounding.pill_controls));
    out.push_str(&format!("glow_enabled = {}\n", style.glow.enabled));
    out.push_str(&format!("glow_shell_blur = {}\n", style.glow.shell_blur));
    out.push_str(&format!("glow_shell_intensity = {:.3}\n", style.glow.shell_intensity));
    out.push_str(&format!("glow_button_intensity = {:.3}\n", style.glow.button_intensity));
    out.push_str(&format!("glow_toggle_intensity = {:.3}\n", style.glow.toggle_intensity));
    out.push_str(&format!("glow_icon_intensity = {:.3}\n", style.glow.icon_intensity));
    out.push_str(&format!("anim_speed = {:.3}\n", style.anim_speed));
    out.push_str(&format!("ambient_animations = {}\n", style.ambient_animations));
    out.push_str(&format!("bg_kind = {:?}\n", style.background.kind));
    out.push_str(&format!("bg_intensity = {:.3}\n", style.background.intensity));
    out.push_str(&format!("bg_speed = {:.3}\n", style.background.speed));
    out.push_str(&format!("bg_rgb = {}\n", style.background.rgb_cycle));
    out.push_str(&format!("bg_interactive = {}\n", style.background.interactive));
    out.push_str(&format!("bg_animated = {}\n", style.background.animated));

    out.push_str("\n[icons]\n");
    for (slot, spec) in &style.icons.overrides {
        let sec = spec
            .secondary
            .map_or_else(|| "none".to_owned(), |c| format!("{:x}", c as u32));
        out.push_str(&format!(
            "{} = {}|{:x}|{}\n",
            slot_to_str(*slot),
            spec.pack,
            spec.codepoint as u32,
            sec
        ));
    }

    out.push_str("\n[keybinds]\n");
    for bind in runtime.keybinds.iter_all() {
        let k_str = bind.key.map_or_else(|| "None".to_owned(), key_to_str);
        out.push_str(&format!(
            "{} = {}|{}|{:?}|{}\n",
            bind.id, k_str, bind.plugin_id, bind.mode, bind.label
        ));
    }

    out.push_str("\n[plugins]\n");
    // Persist EVERY catalog plugin (loaded, enabled, favorite) + any non-catalog loaded plugins
    let mut saved_ids = std::collections::HashSet::new();
    for (id, _, _, is_loaded) in runtime.plugins.catalog_status() {
        saved_ids.insert(id);
        let (enabled, favorite) = runtime
            .plugins
            .get(id)
            .map_or((false, false), |s| (s.enabled, s.favorite));
        out.push_str(&format!("{} = {}|{}|{}\n", id, is_loaded, enabled, favorite));
    }
    for slot in runtime.plugins.loaded() {
        if saved_ids.insert(slot.meta.id) {
            out.push_str(&format!(
                "{} = true|{}|{}\n",
                slot.meta.id, slot.enabled, slot.favorite
            ));
        }
    }

    out.push_str("\n[config]\n");
    out.push_str(&runtime.config.export_kv());
    out
}

/// Applies a `.cfg` profile string into `style` and `runtime`.
pub fn apply_profile_text(text: &str, style: &mut StyleConfig, runtime: &mut AppRuntime) {
    let mut section = "";
    let mut config_lines = String::new();

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = &line[1..line.len() - 1];
            continue;
        }
        if section == "config" {
            config_lines.push_str(line);
            config_lines.push('\n');
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim();

        match section {
            "style" => match k {
                "strain" => style.strain = Strain::from_id(v),
                "custom_kush" => style.custom_kush = parse_color(v),
                "custom_haze" => style.custom_haze = parse_color(v),
                "custom_panel" => style.custom_panel = parse_color(v),
                "custom_panel_2" => style.custom_panel_2 = parse_color(v),
                "custom_line" => style.custom_line = parse_color(v),
                "rounding_global" => {
                    if let Ok(n) = v.parse::<u8>() {
                        style.rounding.global = n.min(24);
                    }
                }
                "pill_controls" => {
                    if let Ok(b) = v.parse::<bool>() {
                        style.rounding.pill_controls = b;
                    }
                }
                "glow_enabled" => {
                    if let Ok(b) = v.parse::<bool>() {
                        style.glow.enabled = b;
                    }
                }
                "glow_shell_blur" => {
                    if let Ok(n) = v.parse::<u8>() {
                        style.glow.shell_blur = n.min(16);
                    }
                }
                "glow_shell_intensity" => {
                    if let Ok(f) = v.parse::<f32>() {
                        style.glow.shell_intensity = f.clamp(0.0, 0.35);
                    }
                }
                "glow_button_intensity" => {
                    if let Ok(f) = v.parse::<f32>() {
                        style.glow.button_intensity = f.clamp(0.0, 0.45);
                    }
                }
                "glow_toggle_intensity" => {
                    if let Ok(f) = v.parse::<f32>() {
                        style.glow.toggle_intensity = f.clamp(0.0, 0.40);
                    }
                }
                "glow_icon_intensity" => {
                    if let Ok(f) = v.parse::<f32>() {
                        style.glow.icon_intensity = f.clamp(0.0, 0.40);
                    }
                }
                "anim_speed" => {
                    if let Ok(f) = v.parse::<f32>() {
                        style.anim_speed = f.clamp(0.04, 0.40);
                    }
                }
                "ambient_animations" => {
                    if let Ok(b) = v.parse::<bool>() {
                        style.ambient_animations = b;
                    }
                }
                "bg_kind" => {
                    if let Some(kind) = crate::background::BackgroundKind::ALL
                        .iter()
                        .copied()
                        .find(|bk| format!("{:?}", bk) == v)
                    {
                        style.background.kind = kind;
                    }
                }
                "bg_intensity" => {
                    if let Ok(f) = v.parse::<f32>() {
                        style.background.intensity = f.clamp(0.0, 1.0);
                    }
                }
                "bg_speed" => {
                    if let Ok(f) = v.parse::<f32>() {
                        style.background.speed = f.clamp(0.2, 2.5);
                    }
                }
                "bg_rgb" => {
                    if let Ok(b) = v.parse::<bool>() {
                        style.background.rgb_cycle = b;
                    }
                }
                "bg_interactive" => {
                    if let Ok(b) = v.parse::<bool>() {
                        style.background.interactive = b;
                    }
                }
                "bg_animated" => {
                    if let Ok(b) = v.parse::<bool>() {
                        style.background.animated = b;
                    }
                }
                _ => {}
            },
            "icons" => {
                if let Some(slot) = str_to_slot(k) {
                    let parts: Vec<&str> = v.split('|').collect();
                    if parts.len() >= 2 {
                        let pack = parts[0].trim();
                        if let Ok(cp) = u32::from_str_radix(parts[1].trim(), 16) {
                            if let Some(ch) = char::from_u32(cp) {
                                let sec = parts
                                    .get(2)
                                    .and_then(|s| u32::from_str_radix(s.trim(), 16).ok())
                                    .and_then(char::from_u32);
                                style.icons.set(slot, IconSpec::new(pack, ch, sec));
                            }
                        }
                    }
                }
            }
            "keybinds" => {
                let parts: Vec<&str> = v.splitn(4, '|').collect();
                if parts.len() == 4 {
                    let key = str_to_key(parts[0]);
                    let plugin_id = parts[1].trim();
                    let mode = match parts[2].trim() {
                        "Hold" => crate::framework::keybinds::KeybindMode::Hold,
                        "Action" => crate::framework::keybinds::KeybindMode::Action,
                        _ => crate::framework::keybinds::KeybindMode::Toggle,
                    };
                    let label = parts[3].trim();
                    runtime
                        .keybinds
                        .register_restored(k, plugin_id, label, key, mode);
                }
            }
            "plugins" => {
                let parts: Vec<&str> = v.split('|').collect();
                if parts.len() >= 3 {
                    let loaded = parts[0].trim().parse::<bool>().unwrap_or(true);
                    let enabled = parts[1].trim().parse::<bool>().unwrap_or(false);
                    let favorite = parts[2].trim().parse::<bool>().unwrap_or(false);
                    if loaded {
                        if !runtime.plugins.is_loaded(k) {
                            runtime.with_plugin_ctx(|reg, pctx| {
                                reg.load_from_catalog(k, pctx);
                            });
                        }
                        if let Some(slot) = runtime.plugins.get_mut(k) {
                            slot.enabled = enabled;
                            slot.favorite = favorite;
                        }
                    } else if runtime.plugins.is_loaded(k) {
                        runtime.with_plugin_ctx(|reg, pctx| {
                            reg.unload(k, pctx);
                        });
                    }
                } else if parts.len() == 2 {
                    let enabled = parts[0].trim().parse::<bool>().unwrap_or(false);
                    let favorite = parts[1].trim().parse::<bool>().unwrap_or(false);
                    if let Some(slot) = runtime.plugins.get_mut(k) {
                        slot.enabled = enabled;
                        slot.favorite = favorite;
                    }
                }
            }
            _ => {}
        }
    }

    if !config_lines.is_empty() {
        runtime.config.import_kv(&config_lines);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_roundtrip_in_custom_documents_dank_root() {
        let temp_root = std::env::temp_dir().join("dank_storage_unit_test");
        let _ = std::fs::remove_dir_all(&temp_root);
        let storage = DankStorage::with_root(&temp_root);

        let mut style = StyleConfig::default();
        style.strain = Strain::PurpleHaze;
        style.rounding.global = 4;
        let mut rt = AppRuntime::new();
        rt.keybinds
            .register("nav.config", "nav", "Config", Some(Key::F9), crate::KeybindMode::Action);
        rt.keybinds
            .register("nav.plugins", "nav", "Plugins", Some(Key::Num1), crate::KeybindMode::Action);
        rt.keybinds
            .register("nav.diag", "nav", "Diagnostics", Some(Key::Backtick), crate::KeybindMode::Action);

        let saved = storage.save_profile("test_prof", &style, &rt).unwrap();
        assert!(saved.is_file());
        assert_eq!(storage.list_profiles(), vec!["test_prof".to_owned()]);

        let mut loaded_style = StyleConfig::default();
        let mut loaded_rt = AppRuntime::new();
        assert!(storage
            .load_profile("test_prof", &mut loaded_style, &mut loaded_rt)
            .unwrap());
        assert_eq!(loaded_style.strain, Strain::PurpleHaze);
        assert_eq!(loaded_style.rounding.global, 4);
        assert_eq!(loaded_rt.keybinds.key_of("nav.config"), Some(Key::F9));
        assert_eq!(loaded_rt.keybinds.key_of("nav.plugins"), Some(Key::Num1));
        assert_eq!(loaded_rt.keybinds.key_of("nav.diag"), Some(Key::Backtick));

        let _ = std::fs::remove_dir_all(&temp_root);
    }
}
