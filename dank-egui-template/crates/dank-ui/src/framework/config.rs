use egui::Color32;
use std::collections::BTreeMap;

/// Dynamic typed value stored in [`ConfigStore`].
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigValue {
    Bool(bool),
    Float {
        value: f32,
        min: f32,
        max: f32,
        suffix: String,
    },
    Int {
        value: i32,
        min: i32,
        max: i32,
        suffix: String,
    },
    Text {
        value: String,
        placeholder: String,
        secret: bool,
    },
    Choice {
        selected: usize,
        options: Vec<String>,
    },
    Color(Color32),
}

/// Metadata + live value for a dynamically registered configuration entry.
#[derive(Debug, Clone)]
pub struct ConfigEntry {
    pub key: String,
    pub plugin_id: String,
    pub label: String,
    pub description: Option<String>,
    pub value: ConfigValue,
}

/// Dynamic, namespaced configuration store with dirty tracking & lightweight KV persistence.
///
/// Plugins register their own typed settings in `on_load()`, which automatically appear in
/// popup configuration modals, global search, and config export — and unregister cleanly in `on_unload()`.
#[derive(Debug, Default)]
pub struct ConfigStore {
    entries: BTreeMap<String, ConfigEntry>,
    defaults: BTreeMap<String, ConfigValue>,
    order: Vec<String>,
    dirty: bool,
}

impl ConfigStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a new setting (preserving existing value if already present across hot-reloads!).
    pub fn register(&mut self, entry: ConfigEntry) {
        let key = entry.key.clone();
        self.defaults
            .entry(key.clone())
            .or_insert_with(|| entry.value.clone());
        if !self.entries.contains_key(&key) {
            self.order.push(key.clone());
            self.entries.insert(key, entry);
        } else if let Some(existing) = self.entries.get_mut(&key) {
            // Update label/description metadata while preserving user's runtime value!
            existing.label = entry.label;
            existing.description = entry.description;
            existing.plugin_id = entry.plugin_id;
        }
    }

    /// Captures the current values of all settings belonging to `plugin_id` (for dirty-check & Discard).
    pub fn snapshot_plugin(&self, plugin_id: &str) -> Vec<(String, ConfigValue)> {
        self.order
            .iter()
            .filter_map(|k| {
                let e = self.entries.get(k)?;
                if e.plugin_id == plugin_id {
                    Some((k.clone(), e.value.clone()))
                } else {
                    None
                }
            })
            .collect()
    }

    /// Returns `true` if any setting in `snapshot` differs from its live value in `ConfigStore`.
    pub fn is_plugin_dirty(&self, snapshot: &[(String, ConfigValue)]) -> bool {
        snapshot.iter().any(|(k, old_val)| {
            self.entries
                .get(k)
                .is_some_and(|e| &e.value != old_val)
        })
    }

    /// Restores a previously captured plugin snapshot (used when discarding unsaved modal edits).
    pub fn restore_snapshot(&mut self, snapshot: &[(String, ConfigValue)]) {
        for (k, val) in snapshot {
            if let Some(e) = self.entries.get_mut(k) {
                e.value = val.clone();
            }
        }
        self.dirty = false;
    }

    /// Resets all settings belonging to `plugin_id` back to their registered defaults.
    pub fn reset_plugin_defaults(&mut self, plugin_id: &str) -> usize {
        let mut count = 0usize;
        for k in &self.order {
            if let Some(e) = self.entries.get_mut(k) {
                if e.plugin_id == plugin_id {
                    if let Some(def) = self.defaults.get(k) {
                        if &e.value != def {
                            e.value = def.clone();
                            count += 1;
                        }
                    }
                }
            }
        }
        if count > 0 {
            self.dirty = true;
        }
        count
    }

    /// Removes all settings owned by `plugin_id` (optional on unload; keep values for seamless hot-reload).
    pub fn remove_plugin(&mut self, plugin_id: &str) {
        self.entries.retain(|_, e| e.plugin_id != plugin_id);
        self.order.retain(|k| self.entries.contains_key(k));
    }

    pub fn get(&self, key: &str) -> Option<&ConfigEntry> {
        self.entries.get(key)
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut ConfigEntry> {
        self.dirty = true;
        self.entries.get_mut(key)
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        match &self.entries.get(key)?.value {
            ConfigValue::Bool(v) => Some(*v),
            _ => None,
        }
    }

    pub fn get_float(&self, key: &str) -> Option<f32> {
        match &self.entries.get(key)?.value {
            ConfigValue::Float { value, .. } => Some(*value),
            _ => None,
        }
    }

    pub fn get_text(&self, key: &str) -> Option<&str> {
        match &self.entries.get(key)?.value {
            ConfigValue::Text { value, .. } => Some(value.as_str()),
            _ => None,
        }
    }

    /// Returns keys belonging to a specific `plugin_id` in registration order.
    pub fn keys_for_plugin(&self, plugin_id: &str) -> Vec<String> {
        self.order
            .iter()
            .filter(|k| {
                self.entries
                    .get(*k)
                    .is_some_and(|e| e.plugin_id == plugin_id)
            })
            .cloned()
            .collect()
    }

    /// Iterates all registered entries in insertion order (used by Global Search).
    pub fn iter(&self) -> impl Iterator<Item = &ConfigEntry> {
        self.order.iter().filter_map(|k| self.entries.get(k))
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn mark_clean(&mut self) {
        self.dirty = false;
    }

    /// Exports all settings as a clean, zero-dependency `key = value` config string.
    pub fn export_kv(&self) -> String {
        let mut out = String::from("# DankUI Dynamic Config\n");
        for entry in self.iter() {
            let val_str = match &entry.value {
                ConfigValue::Bool(b) => b.to_string(),
                ConfigValue::Float { value, .. } => format!("{:.3}", value),
                ConfigValue::Int { value, .. } => value.to_string(),
                ConfigValue::Text { value, .. } => value.replace('\n', "\\n"),
                ConfigValue::Choice { selected, options } => options
                    .get(*selected)
                    .cloned()
                    .unwrap_or_else(|| selected.to_string()),
                ConfigValue::Color(c) => format!("#{:02x}{:02x}{:02x}{:02x}", c.r(), c.g(), c.b(), c.a()),
            };
            out.push_str(&format!("{} = {}\n", entry.key, val_str));
        }
        out
    }

    /// Imports values from a `key = value` config string into already-registered settings.
    pub fn import_kv(&mut self, data: &str) -> usize {
        let mut applied = 0;
        for line in data.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let Some((k, raw_v)) = trimmed.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = raw_v.trim();
            if let Some(entry) = self.entries.get_mut(key) {
                match &mut entry.value {
                    ConfigValue::Bool(b) => {
                        if let Ok(parsed) = val.parse::<bool>() {
                            *b = parsed;
                            applied += 1;
                        }
                    }
                    ConfigValue::Float { value, min, max, .. } => {
                        if let Ok(parsed) = val.parse::<f32>() {
                            *value = parsed.clamp(*min, *max);
                            applied += 1;
                        }
                    }
                    ConfigValue::Int { value, min, max, .. } => {
                        if let Ok(parsed) = val.parse::<i32>() {
                            *value = parsed.clamp(*min, *max);
                            applied += 1;
                        }
                    }
                    ConfigValue::Text { value, .. } => {
                        *value = val.replace("\\n", "\n");
                        applied += 1;
                    }
                    ConfigValue::Choice { selected, options } => {
                        if let Some(idx) = options.iter().position(|o| o == val) {
                            *selected = idx;
                            applied += 1;
                        } else if let Ok(idx) = val.parse::<usize>() {
                            if idx < options.len() {
                                *selected = idx;
                                applied += 1;
                            }
                        }
                    }
                    ConfigValue::Color(c) => {
                        if let Some(hex_str) = val.strip_prefix('#') {
                            if hex_str.len() == 8 {
                                if let (Ok(r), Ok(g), Ok(b), Ok(a)) = (
                                    u8::from_str_radix(&hex_str[0..2], 16),
                                    u8::from_str_radix(&hex_str[2..4], 16),
                                    u8::from_str_radix(&hex_str[4..6], 16),
                                    u8::from_str_radix(&hex_str[6..8], 16),
                                ) {
                                    *c = Color32::from_rgba_unmultiplied(r, g, b, a);
                                    applied += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        if applied > 0 {
            self.dirty = false;
        }
        applied
    }
}
