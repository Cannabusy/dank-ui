use dank_ui::prelude::*;
use egui::{Color32, Key};

/// 1. Toggle Card Template Plugin — demonstrates dynamic ConfigStore settings auto-rendered
/// inside a DankLoader-style popup modal when the card is clicked!
pub struct ToggleTemplatePlugin;

impl DankPlugin for ToggleTemplatePlugin {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: "tpl.toggle_card",
            name: "Toggle Card Template",
            category: "UI Card Templates",
            description: "Click card body to open dynamic config modal · Hotkey + solid switch.",
            version: "v1.0",
            icon: Icon::Sliders,
            kind: PluginKind::Toggle,
            default_enabled: true,
            default_keybind: Some(Key::F3),
            action_label: "Run",
        }
    }

    fn on_load(&mut self, ctx: &mut PluginContext<'_>) {
        ctx.config.register(ConfigEntry {
            key: "tpl.toggle_card.intensity".into(),
            plugin_id: "tpl.toggle_card".into(),
            label: "Slider Parameter".into(),
            description: Some("Example float slider bound dynamically to ConfigStore.".into()),
            value: ConfigValue::Float {
                value: 75.0,
                min: 0.0,
                max: 100.0,
                suffix: "%".into(),
            },
        });
        ctx.config.register(ConfigEntry {
            key: "tpl.toggle_card.target".into(),
            plugin_id: "tpl.toggle_card".into(),
            label: "Target Host".into(),
            description: None,
            value: ConfigValue::Choice {
                selected: 0,
                options: vec![
                    "DirectX 11 (DXGI)".into(),
                    "DirectX 12 (DXGI)".into(),
                    "Standalone Desktop".into(),
                    "Discord Bot / CLI".into(),
                ],
            },
        });
        ctx.config.register(ConfigEntry {
            key: "tpl.toggle_card.accent".into(),
            plugin_id: "tpl.toggle_card".into(),
            label: "Overlay Accent Color".into(),
            description: None,
            value: ConfigValue::Color(Color32::from_rgb(0x8c, 0xff, 0x3a)),
        });
    }
}

/// 2. Action Card Template Plugin — demonstrates a one-shot action runner with hotkey & event emission.
pub struct ActionTemplatePlugin;

impl DankPlugin for ActionTemplatePlugin {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: "tpl.action_card",
            name: "Action Card Template",
            category: "UI Card Templates",
            description: "One-shot command runner with hotkey binding and EventBus dispatch.",
            version: "v1.0",
            icon: Icon::Play,
            kind: PluginKind::Action,
            default_enabled: false,
            default_keybind: Some(Key::F5),
            action_label: "Run",
        }
    }

    fn on_load(&mut self, ctx: &mut PluginContext<'_>) {
        ctx.config.register(ConfigEntry {
            key: "tpl.action_card.command".into(),
            plugin_id: "tpl.action_card".into(),
            label: "Command Payload".into(),
            description: Some("Emitted on the 'actions' EventBus topic when executed.".into()),
            value: ConfigValue::Text {
                value: "sync_pipeline".into(),
                placeholder: "Enter command name…".into(),
                secret: false,
            },
        });
    }

    fn on_action(&mut self, ctx: &mut PluginContext<'_>) {
        let cmd = ctx
            .config
            .get_text("tpl.action_card.command")
            .unwrap_or("sync_pipeline")
            .to_owned();
        ctx.events.emit("actions", cmd.clone());
        ctx.logs
            .ok("action", format!("Dispatched command '{}'", cmd));
        ctx.notifications
            .notify(NoticeKind::Ok, format!("Executed action: {}", cmd));
    }
}

/// 3. Always-On Guard / Hook Monitor Template Plugin.
pub struct HookMonitorPlugin {
    heartbeat_accum: f32,
}

impl HookMonitorPlugin {
    pub fn new() -> Self {
        Self {
            heartbeat_accum: 0.0,
        }
    }
}

impl DankPlugin for HookMonitorPlugin {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: "sys.hook_monitor",
            name: "Hook & IPC Monitor",
            category: "Core & Monitors",
            description: "Always-on runtime guard template for DXGI hooks, IPC, or watchdogs.",
            version: "v1.0",
            icon: Icon::Shield,
            kind: PluginKind::AlwaysOn,
            default_enabled: true,
            default_keybind: None,
            action_label: "Run",
        }
    }

    fn on_load(&mut self, ctx: &mut PluginContext<'_>) {
        ctx.config.register(ConfigEntry {
            key: "sys.hook_monitor.verbose".into(),
            plugin_id: "sys.hook_monitor".into(),
            label: "Verbose Telemetry".into(),
            description: Some("Emit periodic heartbeat ticks to the Monitor log buffer.".into()),
            value: ConfigValue::Bool(false),
        });
    }

    fn on_tick(&mut self, ctx: &mut PluginContext<'_>, dt: f32) {
        if ctx.config.get_bool("sys.hook_monitor.verbose").unwrap_or(false) {
            self.heartbeat_accum += dt;
            if self.heartbeat_accum >= 5.0 {
                self.heartbeat_accum = 0.0;
                ctx.logs
                    .ok("monitor", "Heartbeat OK — all channels nominal");
            }
        }
    }
}

/// 4. Hot-Loadable Comms / Bot Bridge Plugin (starts unloaded in catalog so you can hot-load it live!).
pub struct CommsBridgePlugin;

impl DankPlugin for CommsBridgePlugin {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: "ext.comms_bridge",
            name: "Discord / IPC Bridge",
            category: "Hot-Loadable Extensions",
            description: "Example hot-loaded module for Discord bot webhooks or external IPC pipes.",
            version: "v0.9",
            icon: Icon::Activity,
            kind: PluginKind::Toggle,
            default_enabled: true,
            default_keybind: Some(Key::F6),
            action_label: "Ping",
        }
    }

    fn on_load(&mut self, ctx: &mut PluginContext<'_>) {
        ctx.config.register(ConfigEntry {
            key: "ext.comms_bridge.endpoint".into(),
            plugin_id: "ext.comms_bridge".into(),
            label: "Webhook / Pipe Endpoint".into(),
            description: Some("URL or named pipe path for outgoing alerts.".into()),
            value: ConfigValue::Text {
                value: "\\\\.\\pipe\\dank_ipc".into(),
                placeholder: "https://discord.com/api/webhooks/…".into(),
                secret: false,
            },
        });
        ctx.config.register(ConfigEntry {
            key: "ext.comms_bridge.token".into(),
            plugin_id: "ext.comms_bridge".into(),
            label: "Auth Token (Secret)".into(),
            description: None,
            value: ConfigValue::Text {
                value: String::new(),
                placeholder: "••••••••••••".into(),
                secret: true,
            },
        });
    }
}

/// Registers all built-in template plugin factories into the hot-load catalog.
pub fn register_catalog(registry: &mut PluginRegistry) {
    registry.register_catalog(
        "tpl.toggle_card",
        "Toggle Card Template",
        "Interactive toggle card with dynamic popup ConfigStore modal & hotkey.",
        || Box::new(ToggleTemplatePlugin),
    );
    registry.register_catalog(
        "tpl.action_card",
        "Action Card Template",
        "One-shot command card with hotkey & EventBus dispatch.",
        || Box::new(ActionTemplatePlugin),
    );
    registry.register_catalog(
        "sys.hook_monitor",
        "Hook & IPC Monitor",
        "Always-on runtime monitor with optional periodic telemetry.",
        || Box::new(HookMonitorPlugin::new()),
    );
    registry.register_catalog(
        "ext.comms_bridge",
        "Discord / IPC Bridge",
        "Optional extension module for webhooks, bots, or named pipes (try hot-loading!).",
        || Box::new(CommsBridgePlugin),
    );
}
