pub mod config;
pub mod events;
pub mod global_hotkeys;
pub mod keybinds;
pub mod plugin;
pub mod storage;

pub use config::{ConfigEntry, ConfigStore, ConfigValue};
pub use events::{EventBus, FooterNotification, LogBuffer, LogEntry, NotificationManager};
pub use global_hotkeys::{
    GlobalHotkeyManager, egui_key_to_vk, is_window_maximized_os, unmaximize_window_os,
};
pub use keybinds::{
    KeybindEntry, KeybindMode, KeybindRegistry, KeybindTrigger, PendingHoverBind,
    is_hover_bindable_key,
};
pub use plugin::{
    DankPlugin, LoadedPlugin, PluginContext, PluginFactory, PluginKind, PluginMeta, PluginRegistry,
    SearchHit, SearchIndexEntry, SearchTarget, fuzzy_score,
};
pub use storage::{DankStorage, apply_profile_text, serialize_profile};

use egui::Context;

/// Boot step executed sequentially during the pre-app animated Splash Screen.
pub struct BootStep {
    pub label: String,
    pub task: Box<dyn FnOnce(&mut AppRuntime) + Send>,
}

/// Complete modular application runtime unifying plugins, dynamic config, keybinds, event bus,
/// bounded logs, footer notifications, and dynamic splash-screen bootloading.
pub struct AppRuntime {
    pub plugins: PluginRegistry,
    pub config: ConfigStore,
    pub keybinds: KeybindRegistry,
    pub logs: LogBuffer,
    pub events: EventBus,
    pub notifications: NotificationManager,

    boot_steps: Vec<BootStep>,
    boot_index: usize,
    boot_step_timer: f32,
    boot_elapsed: f32,
    boot_complete: bool,
    boot_fade: f32,
    current_boot_label: String,
}

impl Default for AppRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl AppRuntime {
    pub fn new() -> Self {
        Self {
            plugins: PluginRegistry::new(),
            config: ConfigStore::new(),
            keybinds: KeybindRegistry::new(),
            logs: LogBuffer::with_capacity(256),
            events: EventBus::new(),
            notifications: NotificationManager::new(),
            boot_steps: Vec::new(),
            boot_index: 0,
            boot_step_timer: 0.0,
            boot_elapsed: 0.0,
            boot_complete: true,
            boot_fade: 1.0,
            current_boot_label: "Ready".to_owned(),
        }
    }

    /// Queues a dynamic boot step that runs during the pre-app animated Splash Screen.
    pub fn push_boot_step(
        &mut self,
        label: impl Into<String>,
        task: impl FnOnce(&mut AppRuntime) + Send + 'static,
    ) {
        self.boot_complete = false;
        self.boot_fade = 0.0;
        self.boot_elapsed = 0.0;
        self.boot_steps.push(BootStep {
            label: label.into(),
            task: Box::new(task),
        });
    }

    /// Replays the splash screen smoothly (useful in the Config tab to preview splash style).
    pub fn replay_splash(&mut self) {
        self.boot_complete = false;
        self.boot_fade = 0.0;
        self.boot_elapsed = 0.0;
        self.boot_index = 0;
        self.boot_step_timer = 0.0;
        self.current_boot_label = "Initializing framework…".to_owned();
    }

    /// Smooth fade-in progress (`0.0..=1.0`) over the first `0.32s` of the splash screen.
    pub fn boot_fade_in(&self) -> f32 {
        (self.boot_elapsed / 0.32).clamp(0.0, 1.0)
    }

    /// Returns `true` once all boot steps have executed and the splash screen has faded out.
    pub fn is_boot_complete(&self) -> bool {
        self.boot_complete && self.boot_fade >= 1.0
    }

    /// Progress in `0.0..=1.0` for the splash screen progress bar.
    pub fn boot_progress(&self) -> f32 {
        if self.boot_complete {
            return 1.0;
        }
        let total = self.boot_steps.len().max(1) as f32;
        let done = self.boot_index as f32;
        ((done + (self.boot_step_timer / 0.28).clamp(0.0, 0.95)) / total).clamp(0.0, 1.0)
    }

    /// Current boot status label shown on the splash screen.
    pub fn boot_label(&self) -> &str {
        &self.current_boot_label
    }

    /// Fade-out progress (`0.0` = fully visible splash, `1.0` = finished).
    pub fn boot_fade(&self) -> f32 {
        self.boot_fade
    }

    /// Advances dynamic bootloading (before app renders) OR runs normal plugin ticks & keybinds.
    /// Returns all fired [`KeybindTrigger`]s this frame so the host app can also dispatch
    /// hover-bound tab switches, UI toggles, or custom button actions!
    pub fn tick(&mut self, ctx: &Context, dt: f32) -> Vec<KeybindTrigger> {
        // Advance splash boot pipeline
        if !self.boot_complete {
            self.boot_elapsed += dt;
            self.boot_step_timer += dt;
            if self.boot_steps.is_empty() {
                if self.boot_step_timer >= 1.15 {
                    self.boot_complete = true;
                }
            } else if self.boot_index < self.boot_steps.len() {
                self.current_boot_label = self.boot_steps[self.boot_index].label.clone();
                if self.boot_step_timer >= 0.34 {
                    self.boot_step_timer = 0.0;
                    let step = self.boot_steps.remove(0);
                    (step.task)(self);
                    if self.boot_steps.is_empty() {
                        self.current_boot_label = "Ready".to_owned();
                        self.boot_complete = true;
                    }
                }
            } else {
                self.boot_complete = true;
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
            return Vec::new();
        }

        if self.boot_fade < 1.0 {
            self.boot_fade = (self.boot_fade + dt * 3.8).min(1.0);
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }

        // Advance bottom-footer notification expiry
        if self.notifications.tick(dt) {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }

        // Poll keybinds & tick enabled plugins
        let triggers = self.keybinds.poll(ctx);
        let mut pctx = PluginContext {
            config: &mut self.config,
            keybinds: &mut self.keybinds,
            logs: &mut self.logs,
            events: &mut self.events,
            notifications: &mut self.notifications,
        };
        self.plugins.tick_and_dispatch(&mut pctx, &triggers, dt);
        triggers
    }

    /// Dispatches externally triggered hotkeys (e.g. from [`GlobalHotkeyManager`] while minimized)
    /// into loaded plugins and suppresses local polling for 2 frames to prevent double-fires.
    pub fn dispatch_external_triggers(&mut self, triggers: &[KeybindTrigger]) {
        if triggers.is_empty() {
            return;
        }
        self.keybinds.suppress_next_frames(2);
        let mut pctx = PluginContext {
            config: &mut self.config,
            keybinds: &mut self.keybinds,
            logs: &mut self.logs,
            events: &mut self.events,
            notifications: &mut self.notifications,
        };
        self.plugins.tick_and_dispatch(&mut pctx, triggers, 0.0);
    }

    /// Helper to invoke a closure with a mutable [`PluginContext`].
    pub fn with_plugin_ctx<R>(&mut self, f: impl FnOnce(&mut PluginRegistry, &mut PluginContext<'_>) -> R) -> R {
        let mut pctx = PluginContext {
            config: &mut self.config,
            keybinds: &mut self.keybinds,
            logs: &mut self.logs,
            events: &mut self.events,
            notifications: &mut self.notifications,
        };
        f(&mut self.plugins, &mut pctx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::Icon;
    use crate::theme::RoundingConfig;
    use egui::{Color32, Key};

    struct DummyPlugin;
    impl DankPlugin for DummyPlugin {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: "test.dummy",
                name: "Dummy Module",
                category: "Test",
                description: "Verifies hotload & config roundtrip",
                version: "v1.0",
                icon: Icon::Shield,
                kind: PluginKind::Toggle,
                default_enabled: true,
                default_keybind: Some(Key::F4),
                action_label: "Run",
            }
        }

        fn on_load(&mut self, ctx: &mut PluginContext<'_>) {
            ctx.config.register(ConfigEntry {
                key: "test.dummy.scale".into(),
                plugin_id: "test.dummy".into(),
                label: "Scale Factor".into(),
                description: None,
                value: ConfigValue::Float {
                    value: 1.5,
                    min: 0.5,
                    max: 4.0,
                    suffix: "x".into(),
                },
            });
            ctx.config.register(ConfigEntry {
                key: "test.dummy.color".into(),
                plugin_id: "test.dummy".into(),
                label: "Tint".into(),
                description: None,
                value: ConfigValue::Color(Color32::from_rgba_unmultiplied(10, 20, 30, 255)),
            });
        }
    }

    #[test]
    fn hotload_unload_search_and_kv_roundtrip() {
        let mut rt = AppRuntime::new();
        rt.plugins.register_catalog("test.dummy", "Dummy", "desc", || Box::new(DummyPlugin));

        // Hot-load
        let loaded = rt.with_plugin_ctx(|reg, pctx| reg.load_from_catalog("test.dummy", pctx));
        assert!(loaded);
        assert!(rt.plugins.is_loaded("test.dummy"));
        assert_eq!(rt.keybinds.key_of("test.dummy"), Some(Key::F4));
        assert_eq!(rt.config.get_float("test.dummy.scale"), Some(1.5));

        // Global fuzzy search hits plugin + setting + registered extra entries
        rt.plugins.register_search_entries(vec![SearchIndexEntry {
            title: "Primary Accent (Kush)",
            subtitle: "Customize primary accent color",
            keywords: "color theme kush neon primary",
            badge: "Config",
            icon: Icon::Sparkles,
            target: SearchTarget::ConfigSetting {
                section_id: "theme".into(),
                setting_id: "primary_accent".into(),
            },
        }]);
        assert!(!rt.plugins.global_search("Dummy", &rt.config).is_empty());
        assert!(!rt.plugins.global_search("Scale Factor", &rt.config).is_empty());
        let acc_hits = rt.plugins.global_search("primary accent", &rt.config);
        assert_eq!(acc_hits.first().map(|h| h.title.as_str()), Some("Primary Accent (Kush)"));
        // Fuzzy subsequence match ("prm acc")
        let fuzzy_hits = rt.plugins.global_search("prm acc", &rt.config);
        assert_eq!(fuzzy_hits.first().map(|h| h.title.as_str()), Some("Primary Accent (Kush)"));

        // Export & import KV roundtrip
        if let Some(e) = rt.config.get_mut("test.dummy.scale") {
            if let ConfigValue::Float { value, .. } = &mut e.value {
                *value = 3.25;
            }
        }
        let exported = rt.config.export_kv();
        if let Some(e) = rt.config.get_mut("test.dummy.scale") {
            if let ConfigValue::Float { value, .. } = &mut e.value {
                *value = 1.0;
            }
        }
        assert!(rt.config.import_kv(&exported) >= 2);
        assert!((rt.config.get_float("test.dummy.scale").unwrap() - 3.25).abs() < 0.01);

        // Hot-unload keeps config & user-assigned keybind intact while deactivating the plugin
        let unloaded = rt.with_plugin_ctx(|reg, pctx| reg.unload("test.dummy", pctx));
        assert!(unloaded);
        assert!(!rt.plugins.is_loaded("test.dummy"));
        assert!((rt.config.get_float("test.dummy.scale").unwrap() - 3.25).abs() < 0.01);
        assert_eq!(rt.keybinds.iter().count(), 0);

        // User-assigned keybind persists when plugin is hot-reloaded!
        rt.keybinds.set_key("test.dummy", Some(Key::F8));
        assert!(rt.with_plugin_ctx(|reg, pctx| reg.load_from_catalog("test.dummy", pctx)));
        assert_eq!(rt.keybinds.key_of("test.dummy"), Some(Key::F8));
    }

    #[test]
    fn square_rounding_is_zero_everywhere() {
        let r = RoundingConfig::square();
        assert_eq!(r.shell(), 0);
        assert_eq!(r.card(), 0);
        assert_eq!(r.input(), 0);
        assert_eq!(r.control(32.0), 0);
    }
}
