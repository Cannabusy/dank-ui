use crate::DankUi;
use crate::framework::config::ConfigStore;
use crate::framework::events::{EventBus, LogBuffer, NotificationManager};
use crate::framework::keybinds::{KeybindRegistry, KeybindTrigger};
use crate::icons::Icon;
use crate::widgets::NoticeKind;
use egui::{Key, Ui};
use std::collections::HashSet;

/// Control type displayed on a plugin's card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginKind {
    Toggle,
    Action,
    AlwaysOn,
}

/// Static + display metadata describing a hot-loadable [`DankPlugin`].
#[derive(Debug, Clone)]
pub struct PluginMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub version: &'static str,
    pub icon: Icon,
    pub kind: PluginKind,
    pub default_enabled: bool,
    pub default_keybind: Option<Key>,
    pub action_label: &'static str,
}

/// Shared runtime context passed into every plugin lifecycle hook & UI callback.
pub struct PluginContext<'a> {
    pub config: &'a mut ConfigStore,
    pub keybinds: &'a mut KeybindRegistry,
    pub logs: &'a mut LogBuffer,
    pub events: &'a mut EventBus,
    pub notifications: &'a mut NotificationManager,
}

/// Industry-standard trait implemented by every modular feature, hook, bot tool, or widget plugin.
pub trait DankPlugin: Send + 'static {
    fn meta(&self) -> PluginMeta;

    fn on_load(&mut self, _ctx: &mut PluginContext<'_>) {}
    fn on_unload(&mut self, _ctx: &mut PluginContext<'_>) {}
    fn on_tick(&mut self, _ctx: &mut PluginContext<'_>, _dt: f32) {}
    fn on_action(&mut self, _ctx: &mut PluginContext<'_>) {}
    fn render_modal_extra(&mut self, _ui: &mut Ui, _dank: &DankUi, _ctx: &mut PluginContext<'_>) {}
}

pub type PluginFactory = fn() -> Box<dyn DankPlugin>;

pub struct LoadedPlugin {
    pub meta: PluginMeta,
    pub enabled: bool,
    pub favorite: bool,
    pub plugin: Box<dyn DankPlugin>,
}

/// Target navigated to when selecting a [`SearchHit`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchTarget {
    PluginCard { plugin_id: String },
    PluginSetting { plugin_id: String, config_key: String },
    ConfigSetting { section_id: String, setting_id: String },
    SidebarTab { tab_id: String },
}

/// Result entry for Fuzzy Global Search.
#[derive(Debug, Clone)]
pub struct SearchHit {
    pub title: String,
    pub subtitle: String,
    pub badge: String,
    pub icon: Icon,
    pub score: i32,
    pub target: SearchTarget,
}

/// Extra host-defined searchable items (e.g. individual Config tab settings or custom tabs).
#[derive(Debug, Clone)]
pub struct SearchIndexEntry {
    pub title: &'static str,
    pub subtitle: &'static str,
    pub keywords: &'static str,
    pub badge: &'static str,
    pub icon: Icon,
    pub target: SearchTarget,
}

/// Fast Sublime/VSCode-style fuzzy matcher returning `Some(score)` if `query` matches `haystack`.
///
/// Supports:
/// - Exact substring matches (highest score + word-start bonus)
/// - Multi-word fuzzy tokens (`"prim acc"` matches `"Primary Accent (Kush)"`)
/// - Character subsequence matching (`"glb rnd"` or `"prmac"` matches `"Primary Accent"`)
pub fn fuzzy_score(query: &str, haystack: &str) -> Option<i32> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return None;
    }
    let h = haystack.to_ascii_lowercase();

    // 1. Direct exact substring match
    if let Some(pos) = h.find(&q) {
        let mut score = 200 - (pos as i32).min(80);
        if pos == 0 {
            score += 60;
        } else if h.as_bytes().get(pos.saturating_sub(1)).is_some_and(|b| !b.is_ascii_alphanumeric()) {
            score += 35;
        }
        return Some(score);
    }

    // 2. Multi-token match (every space-separated token must fuzzy-match)
    let tokens: Vec<&str> = q.split_whitespace().collect();
    if tokens.len() > 1 {
        let mut total = 0i32;
        for tok in &tokens {
            if let Some(s) = single_token_fuzzy(tok, &h) {
                total += s;
            } else {
                return None;
            }
        }
        return Some(total / tokens.len() as i32 + 20);
    }

    single_token_fuzzy(&q, &h)
}

fn single_token_fuzzy(q: &str, h: &str) -> Option<i32> {
    if let Some(pos) = h.find(q) {
        let bonus = if pos == 0 {
            50
        } else if h.as_bytes().get(pos.saturating_sub(1)).is_some_and(|b| !b.is_ascii_alphanumeric()) {
            30
        } else {
            0
        };
        return Some(140 + bonus - (pos as i32).min(60));
    }

    let q_bytes = q.as_bytes();
    let h_bytes = h.as_bytes();
    let mut qi = 0usize;
    let mut score = 0i32;
    let mut streak = 0i32;
    let mut first_match = None;

    for (hi, &hb) in h_bytes.iter().enumerate() {
        if qi < q_bytes.len() && hb == q_bytes[qi] {
            if first_match.is_none() {
                first_match = Some(hi);
            }
            streak += 1;
            score += 10 + streak * 8;
            if hi == 0 || !h_bytes[hi - 1].is_ascii_alphanumeric() {
                score += 18;
            }
            qi += 1;
        } else {
            streak = 0;
        }
    }

    if qi == q_bytes.len() {
        let span_penalty = first_match.map_or(0, |f| (f as i32).min(40));
        Some((score - span_penalty).max(1))
    } else {
        None
    }
}

/// Dynamic plugin manager supporting real-time hot-load, hot-unload, enable/disable, favorites,
/// category grouping, hotkey dispatch, and ranked fuzzy global search.
#[derive(Default)]
pub struct PluginRegistry {
    loaded: Vec<LoadedPlugin>,
    catalog: Vec<(&'static str, &'static str, &'static str, PluginFactory)>,
    collapsed_categories: HashSet<String>,
    extra_search_entries: Vec<SearchIndexEntry>,
}

impl PluginRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers custom searchable items (such as every individual Config setting & sidebar tab)
    /// into the Global Fuzzy Search index.
    pub fn register_search_entries(&mut self, entries: Vec<SearchIndexEntry>) {
        self.extra_search_entries.extend(entries);
    }

    pub fn register_catalog(
        &mut self,
        id: &'static str,
        name: &'static str,
        description: &'static str,
        factory: PluginFactory,
    ) {
        if !self.catalog.iter().any(|(cid, _, _, _)| *cid == id) {
            self.catalog.push((id, name, description, factory));
        }
    }

    pub fn catalog_status(&self) -> Vec<(&'static str, &'static str, &'static str, bool)> {
        self.catalog
            .iter()
            .map(|&(id, name, desc, _)| (id, name, desc, self.is_loaded(id)))
            .collect()
    }

    pub fn load_from_catalog(&mut self, id: &str, ctx: &mut PluginContext<'_>) -> bool {
        if self.is_loaded(id) {
            return false;
        }
        let Some(&(_, _, _, factory)) = self.catalog.iter().find(|(cid, _, _, _)| *cid == id)
        else {
            return false;
        };
        let instance = factory();
        self.load(instance, ctx);
        true
    }

    pub fn load(&mut self, mut plugin: Box<dyn DankPlugin>, ctx: &mut PluginContext<'_>) {
        let meta = plugin.meta();
        if self.is_loaded(meta.id) {
            return;
        }
        if meta.kind != PluginKind::AlwaysOn {
            let mode = match meta.kind {
                PluginKind::Toggle => crate::framework::keybinds::KeybindMode::Toggle,
                PluginKind::Action => crate::framework::keybinds::KeybindMode::Action,
                PluginKind::AlwaysOn => crate::framework::keybinds::KeybindMode::Toggle,
            };
            ctx.keybinds
                .register(meta.id, meta.id, meta.name, meta.default_keybind, mode);
        }
        plugin.on_load(ctx);
        ctx.logs
            .ok("registry", format!("Loaded plugin '{}' ({})", meta.name, meta.version));
        ctx.notifications
            .notify(NoticeKind::Ok, format!("Loaded plugin: {}", meta.name));

        let enabled = meta.kind == PluginKind::AlwaysOn || meta.default_enabled;
        self.loaded.push(LoadedPlugin {
            meta,
            enabled,
            favorite: false,
            plugin,
        });
    }

    pub fn unload(&mut self, id: &str, ctx: &mut PluginContext<'_>) -> bool {
        let Some(pos) = self.loaded.iter().position(|p| p.meta.id == id) else {
            return false;
        };
        let mut slot = self.loaded.remove(pos);
        slot.plugin.on_unload(ctx);
        ctx.keybinds.unregister_plugin(id);
        ctx.logs
            .warn("registry", format!("Unloaded plugin '{}'", slot.meta.name));
        ctx.notifications
            .notify(NoticeKind::Warn, format!("Unloaded plugin: {}", slot.meta.name));
        true
    }

    pub fn is_loaded(&self, id: &str) -> bool {
        self.loaded.iter().any(|p| p.meta.id == id)
    }

    pub fn loaded(&self) -> &[LoadedPlugin] {
        &self.loaded
    }

    pub fn loaded_mut(&mut self) -> &mut [LoadedPlugin] {
        &mut self.loaded
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut LoadedPlugin> {
        self.loaded.iter_mut().find(|p| p.meta.id == id)
    }

    pub fn get(&self, id: &str) -> Option<&LoadedPlugin> {
        self.loaded.iter().find(|p| p.meta.id == id)
    }

    pub fn categories(&self) -> Vec<&'static str> {
        let mut cats = Vec::new();
        for p in &self.loaded {
            if !cats.contains(&p.meta.category) {
                cats.push(p.meta.category);
            }
        }
        cats
    }

    pub fn is_category_collapsed(&self, cat: &str) -> bool {
        self.collapsed_categories.contains(cat)
    }

    pub fn set_category_collapsed(&mut self, cat: &str, collapsed: bool) {
        if collapsed {
            self.collapsed_categories.insert(cat.to_owned());
        } else {
            self.collapsed_categories.remove(cat);
        }
    }

    pub fn tick_and_dispatch(
        &mut self,
        ctx: &mut PluginContext<'_>,
        triggers: &[KeybindTrigger],
        dt: f32,
    ) {
        for trig in triggers {
            if let Some(slot) = self.loaded.iter_mut().find(|p| p.meta.id == trig.id) {
                match slot.meta.kind {
                    PluginKind::Toggle => {
                        slot.enabled = !slot.enabled;
                        let st = if slot.enabled { "ON" } else { "OFF" };
                        ctx.logs
                            .ok("hotkey", format!("{} toggled {}", slot.meta.name, st));
                        ctx.notifications
                            .notify(NoticeKind::Ok, format!("{}: {}", slot.meta.name, st));
                    }
                    PluginKind::Action => {
                        slot.plugin.on_action(ctx);
                    }
                    PluginKind::AlwaysOn => {}
                }
            }
        }

        for slot in &mut self.loaded {
            if slot.enabled {
                slot.plugin.on_tick(ctx, dt);
            }
        }
    }

    /// Ranked Fuzzy Global Search across ALL loaded plugins, dynamic plugin settings,
    /// registered individual Config settings, and sidebar tabs!
    pub fn global_search(&self, query: &str, config: &ConfigStore) -> Vec<SearchHit> {
        let q = query.trim();
        if q.is_empty() {
            return Vec::new();
        }
        let mut hits = Vec::new();

        // 1. Loaded plugins
        for slot in &self.loaded {
            let best = [
                fuzzy_score(q, slot.meta.name).map(|s| s + 40),
                fuzzy_score(q, slot.meta.category).map(|s| s + 10),
                fuzzy_score(q, slot.meta.description),
                fuzzy_score(q, slot.meta.id),
            ]
            .into_iter()
            .flatten()
            .max();

            if let Some(score) = best {
                hits.push(SearchHit {
                    title: slot.meta.name.to_owned(),
                    subtitle: slot.meta.description.to_owned(),
                    badge: slot.meta.category.to_owned(),
                    icon: slot.meta.icon,
                    score,
                    target: SearchTarget::PluginCard {
                        plugin_id: slot.meta.id.to_owned(),
                    },
                });
            }
        }

        // 2. Dynamic plugin ConfigStore settings
        for entry in config.iter() {
            let best = [
                fuzzy_score(q, &entry.label).map(|s| s + 35),
                entry.description.as_deref().and_then(|d| fuzzy_score(q, d)),
                fuzzy_score(q, &entry.key),
            ]
            .into_iter()
            .flatten()
            .max();

            if let Some(score) = best {
                hits.push(SearchHit {
                    title: entry.label.clone(),
                    subtitle: entry
                        .description
                        .clone()
                        .unwrap_or_else(|| entry.key.clone()),
                    badge: "Plugin Setting".to_owned(),
                    icon: Icon::Sliders,
                    score,
                    target: SearchTarget::PluginSetting {
                        plugin_id: entry.plugin_id.clone(),
                        config_key: entry.key.clone(),
                    },
                });
            }
        }

        // 3. Individual registered Config settings & sidebar tabs
        for item in &self.extra_search_entries {
            let best = [
                fuzzy_score(q, item.title).map(|s| s + 45),
                fuzzy_score(q, item.keywords).map(|s| s + 15),
                fuzzy_score(q, item.subtitle),
            ]
            .into_iter()
            .flatten()
            .max();

            if let Some(score) = best {
                hits.push(SearchHit {
                    title: item.title.to_owned(),
                    subtitle: item.subtitle.to_owned(),
                    badge: item.badge.to_owned(),
                    icon: item.icon,
                    score,
                    target: item.target.clone(),
                });
            }
        }

        hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)));
        hits
    }
}
