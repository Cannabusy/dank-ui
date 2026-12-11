#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod plugins;

use dank_ui::prelude::*;
use egui::{Align, Color32, Layout, ScrollArea, TextureHandle, Vec2, ViewportCommand};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SidebarView {
    Plugins,
    Saved,
    Registry,
    Diagnostics,
    Config,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConfigTab {
    Customization,
    System,
}

struct DankUiApp {
    dank: DankUi,
    runtime: AppRuntime,
    view: SidebarView,
    config_tab: ConfigTab,
    centered_on_startup: bool,
    search_query: String,
    splash_style: SplashStyle,
    splash_tex: Option<TextureHandle>,
    custom_bg_tex: Option<TextureHandle>,
    custom_bg_path: String,

    // Currently inspected plugin popup modal (DankLoader-style click-card modal)
    active_modal_plugin: Option<String>,
    plugin_modal_snapshot: Vec<(String, ConfigValue)>,
    confirm_discard_plugin_modal: bool,
    loading_progress: Option<f32>,
    confirm_exit_open: bool,

    // Collapsible sections inside Config tab
    cfg_theme_collapsed: bool,
    cfg_icons_collapsed: bool,
    cfg_rounding_collapsed: bool,
    cfg_glow_collapsed: bool,
    cfg_bg_collapsed: bool,
    cfg_window_collapsed: bool,

    // Dynamic FontViewer pack manager & live Icon Browser modal
    font_registry: FontPackRegistry,
    icon_browser: IconBrowserState,
    selected_global_pack: String,

    // Memoized fuzzy search results & reusable sidebar keybind mirror (zero per-frame allocs!)
    cached_search_query: String,
    cached_search_plugin_count: usize,
    cached_search_hits: Vec<SearchHit>,
    sidebar_kb_mirror: KeybindRegistry,

    // Silent OS-level global hotkeys (unminimizes & focuses app on bound key with zero Windows beep!)
    global_hotkeys: GlobalHotkeyManager,
    global_hotkeys_enabled: bool,
    just_restored_timer: f32,

    // Consolidated saves rooted strictly at Documents/dank
    storage: DankStorage,
    profile_name: String,
    profile_loaded_after_boot: bool,

    // Target setting jumped to from Fuzzy Global Search: (setting_id, remaining_highlight_secs, needs_scroll)
    focused_setting: Option<(String, f32, bool)>,
}

const BG_EFFECT_OPTIONS: [(BackgroundKind, &str); 7] = [
    (BackgroundKind::None, BackgroundKind::None.label()),
    (BackgroundKind::NeuralConstellation, BackgroundKind::NeuralConstellation.label()),
    (BackgroundKind::MatrixLeafRain, BackgroundKind::MatrixLeafRain.label()),
    (BackgroundKind::LeafDrift, BackgroundKind::LeafDrift.label()),
    (BackgroundKind::PsychedelicVortex, BackgroundKind::PsychedelicVortex.label()),
    (BackgroundKind::StarfieldWarp, BackgroundKind::StarfieldWarp.label()),
    (BackgroundKind::CustomImage, BackgroundKind::CustomImage.label()),
];

const IMAGE_FIT_OPTIONS: [(ImageFit, &str); 5] = [
    (ImageFit::Cover, ImageFit::Cover.label()),
    (ImageFit::Contain, ImageFit::Contain.label()),
    (ImageFit::Stretch, ImageFit::Stretch.label()),
    (ImageFit::Tile, ImageFit::Tile.label()),
    (ImageFit::Centered, ImageFit::Centered.label()),
];

fn build_search_index() -> Vec<SearchIndexEntry> {
    let cfg = |section: &'static str,
               id: &'static str,
               title: &'static str,
               subtitle: &'static str,
               keywords: &'static str,
               icon: Icon| SearchIndexEntry {
        title,
        subtitle,
        keywords,
        badge: "Config",
        icon,
        target: SearchTarget::ConfigSetting {
            section_id: section.into(),
            setting_id: id.into(),
        },
    };
    let tab = |id: &'static str, title: &'static str, subtitle: &'static str, icon: Icon| {
        SearchIndexEntry {
            title,
            subtitle,
            keywords: title,
            badge: "Tab",
            icon,
            target: SearchTarget::SidebarTab { tab_id: id.into() },
        }
    };

    vec![
        // Sidebar Tabs
        tab("plugins", "Plugins", "Browse loaded plugins & active modules", Icon::LayoutGrid),
        tab("saved", "Saved Favorites", "View starred favorite cards", Icon::StarFilled),
        tab("registry", "Plugin Manager", "Hot-load and hot-unload modules in real time", Icon::Puzzle),
        tab("diagnostics", "Diagnostics", "Live ring-buffer diagnostics and event log", Icon::Terminal),
        tab("config", "Config & Visual Studio", "Fine-tune colors, rounding, glow, and background", Icon::Sliders),
        // Individual Config -> Theme & Custom Colors
        cfg("theme", "primary_accent", "Primary Accent (Kush)", "Customize primary accent color", "color theme kush neon green primary", Icon::Sparkles),
        cfg("theme", "secondary_accent", "Secondary Accent (Haze)", "Customize secondary accent color", "color theme haze purple secondary", Icon::Sparkles),
        cfg("theme", "body_surface", "Body Surface (Panel)", "Customize main window body surface color", "color panel background dark surface", Icon::Sparkles),
        cfg("theme", "border_line", "Border Line", "Customize hairline border & divider color", "color border outline stroke divider", Icon::Sparkles),
        cfg("theme", "reset_colors", "Reset Strain Colors", "Restore default strain palette colors", "reset default theme palette", Icon::Refresh),
        // Individual Config -> Icons & FontViewer Studio
        cfg("icons", "icon_studio", "Icons & FontViewer Studio", "Browse all FontViewer FontAwesome Pro packs & customize tab / UI icons", "icons fontviewer fontawesome pack glyphs tabs ui duotone sharp light thin pixel", Icon::Sparkles),
        cfg("icons", "icon_global_pack", "Global Icon Font Pack", "Switch all UI & sidebar icons to light, thin, sharp, duotone, or pixel packs", "icon pack global font style light thin sharp duotone pixel", Icon::Palette),
        // Individual Config -> Global Rounding
        cfg("rounding", "global_radius", "Global Corner Radius", "Adjust rounding globally from 0px (square) to 24px", "rounding corner radius square sharp pill", Icon::Sliders),
        cfg("rounding", "pill_controls", "Pill Buttons & Badges", "Toggle pill-shaped buttons & badges", "pill rounded buttons badges square", Icon::Sliders),
        // Individual Config -> Per-Element Glow
        cfg("glow", "master_glow", "Master Neon Glow", "Enable or disable all neon glow effects", "glow bloom neon master toggle", Icon::Sparkles),
        cfg("glow", "shell_blur", "Shell Glow Blur", "Adjust outer window shell glow blur radius", "glow shell blur outer window", Icon::Sliders),
        cfg("glow", "shell_intensity", "Shell Glow Intensity", "Adjust outer window shell glow intensity", "glow shell intensity alpha opacity", Icon::Sliders),
        cfg("glow", "button_intensity", "Button Glow Intensity", "Adjust neon button bloom intensity", "glow button bloom intensity", Icon::Sliders),
        cfg("glow", "toggle_intensity", "Toggle Glow Intensity", "Adjust toggle switch & slider thumb glow", "glow toggle switch slider", Icon::Sliders),
        cfg("glow", "icon_intensity", "Icon Glow Intensity", "Adjust active sidebar outline & icon glow", "glow icon sidebar outline tab", Icon::Sliders),
        // Individual Config -> Background Layer
        cfg("bg", "bg_effect", "Background Effect", "Neural web, matrix leaf rain, kush leaf drift, psychedelic mandala, starfield warp, or custom image", "background layer matrix rain leaf drift weed cannabis psychedelic mandala vortex neural web starfield warp image", Icon::Image),
        cfg("bg", "bg_intensity", "Layer Intensity", "Adjust background effect opacity/strength", "background opacity strength intensity", Icon::Sliders),
        cfg("bg", "bg_speed", "Animation Speed", "Adjust background effect motion speed", "background speed fast slow", Icon::Activity),
        cfg("bg", "bg_rgb", "RGB Chroma Cycle", "Cycle smooth rainbow RGB neon colors across the background", "rgb rainbow chroma dance neon colors", Icon::Palette),
        cfg("bg", "bg_interactive", "Interactive Mouse & Click Ripples", "React to mouse hover trails/spotlights and click shockwaves", "interactive mouse click ripples shockwave trail", Icon::Sparkles),
        cfg("bg", "bg_animated", "Animate Background Layer", "Toggle background animation for zero idle GPU", "background animate static calm performance", Icon::Activity),
        cfg("bg", "bg_custom_image", "Custom Background Image & Tiling", "Load any PNG file with Cover, Contain, Stretch, Tile, or Centered scaling", "custom image wallpaper tile pattern png scale", Icon::Image),
        // Individual Config -> Window Size, Splash & Export
        cfg("window", "window_size", "Window Size Presets", "Compact, Default, Wide, or drag edges/corners", "resize size width height window", Icon::Wrench),
        cfg("window", "global_hotkeys", "Global Hotkeys (Focus When Minimized)", "Press any bound tab/action hotkey while minimized to silently unminimize & focus", "global hotkey minimized unminimize focus restore quick access sound", Icon::Key),
        cfg("window", "ambient_anim", "Ambient Idle Animations", "Toggle throttled 30fps ambient leaf sway", "performance fps cpu gpu ambient leaf", Icon::Activity),
        cfg("window", "splash_style", "Pre-App Splash Style", "Switch between Transparent Emblem and Floating Modal", "splash screen transparent rotating sign", Icon::Sparkles),
        cfg("window", "replay_splash", "Replay Splash", "Preview the animated pre-app splash screen", "splash replay preview boot", Icon::Play),
        cfg("window", "copy_style", "Copy StyleConfig", "Copy Rust StyleConfig defaults to clipboard", "export copy rust code config", Icon::Copy),
    ]
}

impl DankUiApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut dank = DankUi::new(Strain::OgKush);
        dank.init(&cc.egui_ctx);

        let splash_tex = dank_ui::load_png_texture(
            &cc.egui_ctx,
            "splash_sign",
            include_bytes!("../assets/sign.png"),
        );

        let mut runtime = AppRuntime::new();
        plugins::register_catalog(&mut runtime.plugins);
        runtime.plugins.register_search_entries(build_search_index());

        // Dynamic boot steps executed live during the pure-transparent pre-app rotating sign splash!
        runtime.push_boot_step("Initializing dynamic config & event bus…", |rt| {
            rt.logs
                .ok("boot", "Core ConfigStore, KeybindRegistry, and EventBus online");
        });
        runtime.push_boot_step("Hot-loading core plugins…", |rt| {
            rt.with_plugin_ctx(|reg, pctx| {
                reg.load_from_catalog("tpl.toggle_card", pctx);
                reg.load_from_catalog("tpl.action_card", pctx);
                reg.load_from_catalog("sys.hook_monitor", pctx);
            });
        });
        runtime.push_boot_step("Indexing fuzzy search & hover keybinds…", |rt| {
            rt.logs
                .ok("boot", "Hover any tab, toggle, or button + press a key to bind!");
            rt.notifications.dismiss();
        });

        let font_registry = FontPackRegistry::default();

        Self {
            dank,
            runtime,
            view: SidebarView::Plugins,
            config_tab: ConfigTab::Customization,
            centered_on_startup: false,
            search_query: String::new(),
            splash_style: SplashStyle::TransparentEmblem,
            splash_tex,
            custom_bg_tex: None,
            custom_bg_path: String::new(),
            active_modal_plugin: None,
            plugin_modal_snapshot: Vec::new(),
            confirm_discard_plugin_modal: false,
            loading_progress: None,
            confirm_exit_open: false,
            cfg_theme_collapsed: false,
            cfg_icons_collapsed: false,
            cfg_rounding_collapsed: false,
            cfg_glow_collapsed: false,
            cfg_bg_collapsed: false,
            cfg_window_collapsed: false,
            font_registry,
            icon_browser: IconBrowserState::default(),
            selected_global_pack: PACK_DUOTONE.to_owned(),
            cached_search_query: String::new(),
            cached_search_plugin_count: 0,
            cached_search_hits: Vec::new(),
            sidebar_kb_mirror: KeybindRegistry::new(),
            global_hotkeys: GlobalHotkeyManager::new(),
            global_hotkeys_enabled: true,
            just_restored_timer: 0.0,
            storage: DankStorage::new(),
            profile_name: "default".to_owned(),
            profile_loaded_after_boot: false,
            focused_setting: None,
        }
    }

    fn auto_save(&self) {
        let _ = self
            .storage
            .save_profile(&self.profile_name, &self.dank.style, &self.runtime);
    }

    /// Jumps to a specific Config setting from Fuzzy Global Search, auto-expanding its section & highlighting it.
    fn jump_to_config_setting(&mut self, section_id: &str, setting_id: &str) {
        self.view = SidebarView::Config;
        self.config_tab = if section_id == "window" {
            ConfigTab::System
        } else {
            ConfigTab::Customization
        };
        match section_id {
            "theme" => self.cfg_theme_collapsed = false,
            "icons" => self.cfg_icons_collapsed = false,
            "rounding" => self.cfg_rounding_collapsed = false,
            "glow" => self.cfg_glow_collapsed = false,
            "bg" => self.cfg_bg_collapsed = false,
            "window" => self.cfg_window_collapsed = false,
            _ => {}
        }
        self.focused_setting = Some((setting_id.to_owned(), 2.0, true));
    }
}

fn apply_focus_highlight(
    focused: &mut Option<(String, f32, bool)>,
    ui: &mut egui::Ui,
    dank: &DankUi,
    setting_id: &str,
    rect: egui::Rect,
) {
    if let Some((ref target, rem, ref mut needs_scroll)) = *focused {
        if target == setting_id {
            if *needs_scroll {
                ui.scroll_to_rect(rect.expand(16.0), Some(Align::Center));
                *needs_scroll = false;
            }
        let pulse = (rem / 2.0).clamp(0.0, 1.0);
            paint_focus_highlight(ui, rect, dank.palette(), &dank.style, pulse);
        }
    }
}

impl eframe::App for DankUiApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = self
            .storage
            .save_profile(&self.profile_name, &self.dank.style, &self.runtime);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.centered_on_startup {
            if let Some(cmd) = ViewportCommand::center_on_screen(ctx) {
                ctx.send_viewport_cmd(cmd);
                self.centered_on_startup = true;
            }
        }
        let dt = ctx.input(|i| i.unstable_dt).min(0.05);
        self.global_hotkeys.capture_hwnd();
        if self.just_restored_timer > 0.0 {
            self.just_restored_timer = (self.just_restored_timer - dt).max(0.0);
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }

        // Suppress hover-keybind while any modal or task overlay is active
        self.runtime.keybinds.suppress_hover_bind = self.active_modal_plugin.is_some()
            || self.confirm_discard_plugin_modal
            || self.loading_progress.is_some()
            || self.icon_browser.open
            || self.confirm_exit_open;

        // Decay search jump highlight
        if let Some((_, ref mut rem, _)) = self.focused_setting {
            *rem -= dt;
            if *rem <= 0.0 {
                self.focused_setting = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
            }
        }

        // 0. Drain silent OS-level global hotkeys triggered while minimized/unfocused
        let global_triggers = self.global_hotkeys.drain_triggers();
        if !global_triggers.is_empty() {
            self.just_restored_timer = 0.30;
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            self.runtime.dispatch_external_triggers(&global_triggers);
        }

        // 1. Advance dynamic bootloading, hover-to-keybind interception, plugin ticks & notifications
        let was_capturing_kb = self.runtime.keybinds.is_capturing_any();
        let mut triggers = self.runtime.tick(ctx, dt);
        let kb_capture_finished =
            was_capturing_kb && !self.runtime.keybinds.is_capturing_any();
        let any_toggle_hotkey = triggers.iter().any(|t| matches!(t.mode, KeybindMode::Toggle));
        triggers.extend(global_triggers);

        // Dispatch host UI hotkeys (sidebar tab switches + hover-bound config toggles/buttons!)
        for trig in &triggers {
            match trig.id.as_str() {
                "nav.plugins" => self.view = SidebarView::Plugins,
                "nav.saved" => self.view = SidebarView::Saved,
                "nav.registry" => self.view = SidebarView::Registry,
                "nav.diagnostics" => self.view = SidebarView::Diagnostics,
                "nav.config" => self.view = SidebarView::Config,
                "cfg.master_glow" => {
                    self.dank.style.glow.enabled = !self.dank.style.glow.enabled;
                    self.dank.sync_style(ctx);
                    self.runtime.notifications.notify(
                        NoticeKind::Ok,
                        format!(
                            "Master Neon Glow: {}",
                            if self.dank.style.glow.enabled { "ON" } else { "OFF" }
                        ),
                    );
                }
                "cfg.pill_controls" => {
                    self.dank.style.rounding.pill_controls = !self.dank.style.rounding.pill_controls;
                    self.dank.sync_style(ctx);
                }
                "cfg.bg_animated" => {
                    self.dank.style.background.animated = !self.dank.style.background.animated;
                    self.dank.sync_style(ctx);
                }
                "cfg.bg_rgb" => {
                    self.dank.style.background.rgb_cycle = !self.dank.style.background.rgb_cycle;
                    self.dank.sync_style(ctx);
                    self.runtime.notifications.notify(
                        NoticeKind::Ok,
                        format!(
                            "RGB Chroma Cycle: {}",
                            if self.dank.style.background.rgb_cycle { "ON" } else { "OFF" }
                        ),
                    );
                }
                "cfg.bg_interactive" => {
                    self.dank.style.background.interactive = !self.dank.style.background.interactive;
                    self.dank.sync_style(ctx);
                }
                "cfg.ambient_anim" => {
                    self.dank.style.ambient_animations = !self.dank.style.ambient_animations;
                    self.dank.sync_style(ctx);
                }
                "cfg.replay_splash" => {
                    self.runtime.replay_splash();
                }
                _ => {}
            }
        }
        if kb_capture_finished || any_toggle_hotkey {
            self.auto_save();
        }

        // 2. Render TRUE pre-app rotating `sign.png` Splash Screen BEFORE the app shell appears!
        if !self.runtime.is_boot_complete() {
            let visual = self
                .splash_tex
                .as_ref()
                .map(|t| SplashVisual::Image(t.id()))
                .unwrap_or(SplashVisual::WeedLeaf);
            self.dank.standalone_splash(
                ctx,
                self.splash_style,
                visual,
                "DANK",
                "UI",
                self.runtime.boot_label(),
                self.runtime.boot_progress(),
                self.runtime.boot_fade_in(),
                self.runtime.boot_fade(),
            );
            return;
        }

        // Auto-load saved profile from Documents/dank/profiles/<name>.cfg once boot finishes
        if !self.profile_loaded_after_boot {
            self.profile_loaded_after_boot = true;
            if let Ok(true) =
                self.storage
                    .load_profile(&self.profile_name, &mut self.dank.style, &mut self.runtime)
            {
                self.dank.sync_style(ctx);
                self.runtime.logs.ok(
                    "storage",
                    format!(
                        "Loaded profile from {}",
                        self.storage.profile_path(&self.profile_name).display()
                    ),
                );
            }
        }

        if let Some(p) = &mut self.loading_progress {
            *p += dt * 0.42;
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
            if *p >= 1.0 {
                self.loading_progress = None;
                self.runtime
                    .notifications
                    .notify(NoticeKind::Ok, "Dynamic pipeline action finished.");
            }
        }

        let loaded_count = self.runtime.plugins.loaded().len();
        let active_count = self
            .runtime
            .plugins
            .loaded()
            .iter()
            .filter(|p| p.enabled)
            .count();

        let shell_cfg = ShellConfig {
            brand_white: "DANK".to_owned(),
            brand_accent: "UI".to_owned(),
            version: String::new(),
            show_leaf: true,
            show_theme_switcher: false,
            show_minimize: true,
            show_close: true,
            confirm_close: true,
            resizable: true,
            sidebar_width: 58.0,
            footer_left: format!("{}/{} Plugins Active", active_count, loaded_count),
            footer_right: format!("Strain: {}", self.dank.style.strain.name()),
            mode: ShellMode::Standalone,
        };

        let dank = self.dank.clone();
        let mut updated_style = self.dank.style.clone();
        let mut style_dirty = false;
        let mut auto_save_now = false;
        let mut open_plugin_modal: Option<String> = None;
        let mut replay_splash = false;
        let mut resize_window: Option<Vec2> = None;
        let mut copy_snippet = false;
        let mut export_cfg = false;
        let mut load_custom_png = false;
        let mut use_sample_pattern = false;
        let mut open_icon_browser_slot: Option<IconSlot> = None;
        let mut apply_global_icon_pack: Option<String> = None;
        let mut copy_icon_snippet = false;
        let mut save_profile_now = false;
        let mut load_profile_now = false;
        let mut open_saves_folder = false;

        let current_toast = self.runtime.notifications.current().cloned();
        let view_snapshot = self.view;
        let mut active_view = self.view;
        let mut jump_view: Option<SidebarView> = None;
        let mut jump_cfg: Option<(String, String)> = None;
        let mut hovered_bind_request: Option<(String, String, String, KeybindMode)> = None;

        // Pass a lightweight clone/temp of keybinds for sidebar hover-binding, then merge back!
        // Even cleaner: capture hover events from sidebar & body into `hovered_bind_request`!
        let mut sidebar_kb_hover: Option<(String, String, String, KeybindMode)> = None;
        // Let sidebar read bound keys directly from runtime via a temporary split:
        let sidebar_tabs = [
            SidebarTab {
                value: SidebarView::Plugins,
                bind_id: "nav.plugins",
                tooltip: "Plugins",
                icon: Icon::Slot(IconSlot::TabTemplates),
            },
            SidebarTab {
                value: SidebarView::Saved,
                bind_id: "nav.saved",
                tooltip: "Saved Favorites",
                icon: Icon::Slot(IconSlot::TabSaved),
            },
            SidebarTab {
                value: SidebarView::Registry,
                bind_id: "nav.registry",
                tooltip: "Plugin Manager",
                icon: Icon::Slot(IconSlot::TabPlugins),
            },
            SidebarTab {
                value: SidebarView::Diagnostics,
                bind_id: "nav.diagnostics",
                tooltip: "Diagnostics",
                icon: Icon::Slot(IconSlot::TabMonitor),
            },
            SidebarTab {
                value: SidebarView::Config,
                bind_id: "nav.config",
                tooltip: "Config",
                icon: Icon::Slot(IconSlot::TabConfig),
            },
        ];

        // Sync only the 5 nav keys into reusable `sidebar_kb_mirror` (zero per-frame BTreeMap rebuild!)
        for t in &sidebar_tabs {
            let k = self.runtime.keybinds.key_of(t.bind_id);
            if self.sidebar_kb_mirror.key_of(t.bind_id) != k {
                self.sidebar_kb_mirror
                    .register(t.bind_id, "nav", t.tooltip, k, KeybindMode::Action);
                self.sidebar_kb_mirror.set_key(t.bind_id, k);
            }
        }
        let sidebar_kb = &mut self.sidebar_kb_mirror;

        let shell = self.dank.window_shell(
            ctx,
            &shell_cfg,
            current_toast.as_ref(),
            // --- Compact Icon-Only Sidebar (rubbery bouncy spring, larger 23px icons, outline-only glow, hover-bind!) ---
            |ui, _p| {
                dank.icon_sidebar(ui, sidebar_kb, "main_sidebar", &mut active_view, &sidebar_tabs);
            },
            // --- Main Body ---
            |ui, p| {
                // Clean, minimal Global Search bar ("Global search")
                dank.global_search_input(ui, &mut self.search_query, "Global search");
                ui.add_space(8.0);

                // Memoized Fuzzy Global Search Results View (re-runs ONLY when query or loaded plugins change!)
                if !self.search_query.trim().is_empty() {
                    if self.cached_search_query != self.search_query
                        || self.cached_search_plugin_count != loaded_count
                    {
                        self.cached_search_hits = self
                            .runtime
                            .plugins
                            .global_search(&self.search_query, &self.runtime.config);
                        self.cached_search_query.clone_from(&self.search_query);
                        self.cached_search_plugin_count = loaded_count;
                    }
                    let hits = &self.cached_search_hits;

                    ui.label(
                        egui::RichText::new(format!("SEARCH RESULTS ({})", hits.len()))
                            .font(bold_font(11.0))
                            .color(p.kush),
                    );
                    ui.add_space(4.0);

                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let content_w = (ui.available_width() - 6.0).max(160.0);
                            ui.set_max_width(content_w);
                            if hits.is_empty() {
                                dank.section_box(ui, "", |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new("No matching plugins, settings, or tabs.")
                                                .font(body_font(12.0))
                                                .color(p.mute),
                                        )
                                        .wrap(),
                                    );
                                });
                            } else {
                                for (i, hit) in hits.iter().enumerate() {
                                    let (resp, _) = dank.card(ui, ("search_hit", i), |ui| {
                                        ui.set_max_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 10.0;
                                            let (ir, _) = ui.allocate_exact_size(
                                                Vec2::splat(19.0),
                                                egui::Sense::hover(),
                                            );
                                            paint_icon_themed(ui.painter(), ir, hit.icon, &dank.style, p.kush);
                                            let text_w = (ui.available_width() - 78.0).max(90.0);
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(text_w, 0.0),
                                                Layout::top_down(Align::LEFT),
                                                |ui| {
                                                    ui.spacing_mut().item_spacing.y = 1.0;
                                                    ui.add(
                                                        egui::Label::new(
                                                            egui::RichText::new(&hit.title)
                                                                .font(bold_font(12.5))
                                                                .color(p.frost),
                                                        )
                                                        .wrap(),
                                                    );
                                                    ui.add(
                                                        egui::Label::new(
                                                            egui::RichText::new(&hit.subtitle)
                                                                .font(body_font(11.2))
                                                                .color(p.soft),
                                                        )
                                                        .wrap(),
                                                    );
                                                },
                                            );
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    dank.tag(ui, &hit.badge, true);
                                                },
                                            );
                                        });
                                    });
                                    let click = ui
                                        .interact(
                                            resp.rect,
                                            ui.id().with(("search_click", i)),
                                            egui::Sense::click(),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                                    if click.clicked() {
                                        match &hit.target {
                                            SearchTarget::PluginCard { plugin_id }
                                            | SearchTarget::PluginSetting { plugin_id, .. } => {
                                                jump_view = Some(SidebarView::Plugins);
                                                open_plugin_modal = Some(plugin_id.clone());
                                                self.search_query.clear();
                                            }
                                            SearchTarget::ConfigSetting {
                                                section_id,
                                                setting_id,
                                            } => {
                                                jump_cfg =
                                                    Some((section_id.clone(), setting_id.clone()));
                                                self.search_query.clear();
                                            }
                                            SearchTarget::SidebarTab { tab_id } => {
                                                jump_view = Some(match tab_id.as_str() {
                                                    "saved" => SidebarView::Saved,
                                                    "registry" => SidebarView::Registry,
                                                    "diagnostics" => SidebarView::Diagnostics,
                                                    "config" => SidebarView::Config,
                                                    _ => SidebarView::Plugins,
                                                });
                                                self.search_query.clear();
                                            }
                                        }
                                    }
                                    ui.add_space(4.0);
                                }
                            }
                        });
                    return;
                }

                // Normal Tab Body
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let content_w = (ui.available_width() - 6.0).max(200.0);
                        ui.set_max_width(content_w);

                        match view_snapshot {
                            SidebarView::Plugins | SidebarView::Saved => {
                                let saved_only = view_snapshot == SidebarView::Saved;
                                let categories = self.runtime.plugins.categories();

                                if categories.is_empty() {
                                    dank.section_box(ui, "No Plugins Loaded", |ui| {
                                        ui.label(
                                            egui::RichText::new(
                                                "Open the Plugins icon in the sidebar to hot-load modules in real time.",
                                            )
                                            .font(body_font(12.0))
                                            .color(p.soft),
                                        );
                                    });
                                }

                                let mut triggered_actions: Vec<String> = Vec::new();
                                let mut keybind_capture: Option<String> = None;
                                let mut keybind_clear: Option<String> = None;
                                let mut toggled_msgs: Vec<(String, bool)> = Vec::new();

                                for cat in categories {
                                    let matching_ids: Vec<&'static str> = self
                                        .runtime
                                        .plugins
                                        .loaded()
                                        .iter()
                                        .filter(|s| {
                                            s.meta.category == cat && (!saved_only || s.favorite)
                                        })
                                        .map(|s| s.meta.id)
                                        .collect();

                                    if matching_ids.is_empty() {
                                        continue;
                                    }

                                    let mut collapsed =
                                        self.runtime.plugins.is_category_collapsed(cat);
                                    let expanded = dank.collapsible_category(
                                        ui,
                                        cat,
                                        cat,
                                        &mut collapsed,
                                        Some(matching_ids.len()),
                                    );
                                    self.runtime.plugins.set_category_collapsed(cat, collapsed);

                                    if expanded {
                                        ui.add_space(3.0);
                                        for pid in matching_ids {
                                            let kb_label: Option<(String, bool)> = {
                                                let is_always = self
                                                    .runtime
                                                    .plugins
                                                    .get(pid)
                                                    .is_some_and(|s| s.meta.kind == PluginKind::AlwaysOn);
                                                if is_always {
                                                    None
                                                } else if self.runtime.keybinds.is_capturing(pid) {
                                                    Some(("Press Key...".to_owned(), true))
                                                } else if let Some(k) =
                                                    self.runtime.keybinds.key_of(pid)
                                                {
                                                    Some((k.name().to_uppercase(), true))
                                                } else {
                                                    Some(("Bind".to_owned(), false))
                                                }
                                            };

                                            if let Some(slot) = self.runtime.plugins.get_mut(pid) {
                                                let meta = slot.meta.clone();
                                                let prev_fav = slot.favorite;
                                                let kb_ref = kb_label
                                                    .as_ref()
                                                    .map(|(s, b)| (s.as_str(), *b));
                                                let out = match meta.kind {
                                                    PluginKind::Toggle => dank.feature_card(
                                                        ui,
                                                        meta.id,
                                                        Some(meta.icon),
                                                        meta.name,
                                                        meta.description,
                                                        Some(&mut slot.favorite),
                                                        kb_ref,
                                                        FeatureControl::Toggle(&mut slot.enabled),
                                                    ),
                                                    PluginKind::Action => dank.feature_card(
                                                        ui,
                                                        meta.id,
                                                        Some(meta.icon),
                                                        meta.name,
                                                        meta.description,
                                                        Some(&mut slot.favorite),
                                                        kb_ref,
                                                        FeatureControl::Action(meta.action_label),
                                                    ),
                                                    PluginKind::AlwaysOn => dank.feature_card(
                                                        ui,
                                                        meta.id,
                                                        Some(meta.icon),
                                                        meta.name,
                                                        meta.description,
                                                        Some(&mut slot.favorite),
                                                        None,
                                                        FeatureControl::LockedOn("LOCKED ON"),
                                                    ),
                                                };

                                                // Universal hover-to-keybind on any toggle/action card!
                                                if out.hovered && meta.kind != PluginKind::AlwaysOn {
                                                    let mode = if meta.kind == PluginKind::Action {
                                                        KeybindMode::Action
                                                    } else {
                                                        KeybindMode::Toggle
                                                    };
                                                    hovered_bind_request = Some((
                                                        meta.id.to_owned(),
                                                        meta.id.to_owned(),
                                                        meta.name.to_owned(),
                                                        mode,
                                                    ));
                                                }

                                                if out.clicked {
                                                    open_plugin_modal = Some(meta.id.to_owned());
                                                }
                                                if prev_fav != slot.favorite {
                                                    toggled_msgs
                                                        .push((meta.name.to_owned(), slot.enabled));
                                                }
                                                if out.toggled {
                                                    toggled_msgs
                                                        .push((meta.name.to_owned(), slot.enabled));
                                                }
                                                if out.action_clicked {
                                                    triggered_actions.push(meta.id.to_owned());
                                                }
                                                if out.keybind_clicked {
                                                    keybind_capture = Some(meta.id.to_owned());
                                                }
                                                if out.keybind_cleared {
                                                    keybind_clear = Some(meta.id.to_owned());
                                                }
                                            }
                                            ui.add_space(4.0);
                                        }
                                    }
                                    ui.add_space(4.0);
                                }

                                let had_toggle_or_fav = !toggled_msgs.is_empty();
                                for (name, on) in toggled_msgs {
                                    let st = if on { "Enabled" } else { "Disabled" };
                                    self.runtime.logs.ok("ui", format!("{}: {}", name, st));
                                    self.runtime
                                        .notifications
                                        .notify(NoticeKind::Ok, format!("{}: {}", name, st));
                                }
                                for aid in triggered_actions {
                                    self.runtime.with_plugin_ctx(|reg, pctx| {
                                        if let Some(slot) = reg.get_mut(&aid) {
                                            slot.plugin.on_action(pctx);
                                        }
                                    });
                                }
                                if let Some(cid) = keybind_capture {
                                    self.runtime.keybinds.start_capture(cid);
                                }
                                let cleared_kb = keybind_clear.is_some();
                                if let Some(cid) = keybind_clear {
                                    self.runtime.keybinds.set_key(&cid, None);
                                    self.runtime
                                        .notifications
                                        .notify(NoticeKind::Warn, "Keybind cleared.");
                                }
                                if had_toggle_or_fav || cleared_kb {
                                    auto_save_now = true;
                                }
                            }

                            SidebarView::Registry => {
                                dank.section_box(ui, "Hot-Loadable Plugin Registry", |ui| {
                                    ui.label(
                                        egui::RichText::new(
                                            "Load or unload plugins in real time — cards, settings, hotkeys, and fuzzy global search update dynamically.",
                                        )
                                        .font(body_font(11.5))
                                        .color(p.soft),
                                    );
                                });
                                ui.add_space(6.0);

                                let catalog = self.runtime.plugins.catalog_status();
                                let mut to_load: Option<&'static str> = None;
                                let mut to_unload: Option<&'static str> = None;

                                for (id, name, desc, is_loaded) in catalog {
                                    dank.card(ui, ("plug_cat", id), |ui| {
                                        ui.horizontal(|ui| {
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 2.0;
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 8.0;
                                                    ui.label(
                                                        egui::RichText::new(name)
                                                            .font(bold_font(13.0))
                                                            .color(p.frost),
                                                    );
                                                    dank.status_badge(
                                                        ui,
                                                        if is_loaded {
                                                            StatusKind::Online
                                                        } else {
                                                            StatusKind::Offline
                                                        },
                                                        if is_loaded { "Loaded" } else { "Unloaded" },
                                                    );
                                                });
                                                ui.label(
                                                    egui::RichText::new(desc)
                                                        .font(body_font(11.3))
                                                        .color(p.soft),
                                                );
                                            });
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    if is_loaded {
                                                        if dank.danger_button(ui, "Unload").clicked()
                                                        {
                                                            to_unload = Some(id);
                                                        }
                                                        if dank.ghost_button(ui, "Config").clicked()
                                                        {
                                                            open_plugin_modal =
                                                                Some(id.to_owned());
                                                        }
                                                    } else if dank
                                                        .primary_button_icon(
                                                            ui,
                                                            Icon::Plus,
                                                            "Hot-Load",
                                                        )
                                                        .clicked()
                                                    {
                                                        to_load = Some(id);
                                                    }
                                                },
                                            );
                                        });
                                    });
                                    ui.add_space(5.0);
                                }

                                let mut plugin_registry_changed = false;
                                if let Some(id) = to_load {
                                    self.runtime.with_plugin_ctx(|reg, pctx| {
                                        reg.load_from_catalog(id, pctx);
                                    });
                                    plugin_registry_changed = true;
                                }
                                if let Some(id) = to_unload {
                                    if self.active_modal_plugin.as_deref() == Some(id) {
                                        self.active_modal_plugin = None;
                                        self.plugin_modal_snapshot.clear();
                                        self.confirm_discard_plugin_modal = false;
                                    }
                                    self.runtime.with_plugin_ctx(|reg, pctx| {
                                        reg.unload(id, pctx);
                                    });
                                    plugin_registry_changed = true;
                                }
                                if plugin_registry_changed {
                                    auto_save_now = true;
                                }
                            }

                            SidebarView::Diagnostics => {
                                dank.card(ui, "mon_hero", |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(
                                                egui::RichText::new("RUNTIME DIAGNOSTICS")
                                                    .font(bold_font(10.5))
                                                    .color(p.kush),
                                            );
                                            ui.label(
                                                egui::RichText::new("DIAGNOSTICS")
                                                    .font(display_font(15.5))
                                                    .color(Color32::WHITE),
                                            );
                                            ui.label(
                                                egui::RichText::new(
                                                    "Live ring-buffer telemetry for hooks, IPC pipes, Discord bots, and plugins.",
                                                )
                                                .font(body_font(11.3))
                                                .color(p.soft),
                                            );
                                        });
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                dank.readiness_ring(ui, 1.0, 56.0);
                                            },
                                        );
                                    });
                                });
                                ui.add_space(6.0);

                                if dank.check_row(
                                    ui,
                                    1,
                                    Icon::Shield,
                                    "Plugin & Keybind Runtime",
                                    "Hot-loadable registry + Hover-to-Keybind active across all widgets.",
                                    StatusKind::Online,
                                    "OK",
                                    "Ping",
                                ) {
                                    self.runtime
                                        .logs
                                        .ok("diag", "Manual health check passed");
                                    self.runtime.notifications.notify(
                                        NoticeKind::Ok,
                                        "Health check passed.",
                                    );
                                }
                                ui.add_space(6.0);

                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "LIVE EVENT LOG ({})",
                                            self.runtime.logs.len()
                                        ))
                                        .font(bold_font(11.0))
                                        .color(p.kush),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if dank
                                            .ghost_button_icon(
                                                ui,
                                                Icon::Trash,
                                                Some(p.ember),
                                                "Clear",
                                            )
                                            .clicked()
                                        {
                                            self.runtime.logs.clear();
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                                dank.log_console(
                                    ui,
                                    "main_log_console",
                                    self.runtime.logs.iter(),
                                    210.0,
                                );
                            }

                            SidebarView::Config => {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    for (tab_val, lbl) in [
                                        (ConfigTab::Customization, "Customization"),
                                        (ConfigTab::System, "Window & Export"),
                                    ] {
                                        let active = self.config_tab == tab_val;
                                        let r = if active {
                                            dank.primary_button(ui, lbl)
                                        } else {
                                            dank.ghost_button(ui, lbl)
                                        };
                                        if r.clicked() {
                                            self.config_tab = tab_val;
                                        }
                                    }
                                });
                                ui.add_space(6.0);

                                if self.config_tab == ConfigTab::Customization {
                                // 1. Theme & Custom Colors
                                if dank.collapsible_category(
                                    ui,
                                    "cfg_theme",
                                    "Theme & Custom Colors",
                                    &mut self.cfg_theme_collapsed,
                                    None,
                                ) {
                                    ui.add_space(3.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        ui.label(
                                            egui::RichText::new("Strain Preset:")
                                                .font(bold_font(12.0))
                                                .color(p.soft),
                                        );
                                        let mut strain_tmp = updated_style.strain;
                                        if dank_ui::theme_swatch_bar_rounding(
                                            ui,
                                            &mut strain_tmp,
                                            p,
                                            updated_style.rounding,
                                        ) {
                                            updated_style.strain = strain_tmp;
                                            updated_style.reset_custom_colors();
                                            style_dirty = true;
                                        }
                                        ui.label(
                                            egui::RichText::new(updated_style.strain.name())
                                                .font(body_font(11.5))
                                                .color(p.kush),
                                        );
                                    });
                                    ui.add_space(5.0);
                                    let resolved = updated_style.resolved_palette();

                                    let mut kush = resolved.kush;
                                    let r = ui.scope(|ui| {
                                        if dank.color_row(ui, "Primary Accent (Kush)", &mut kush) {
                                            updated_style.custom_kush = Some(kush);
                                            style_dirty = true;
                                        }
                                    });
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "primary_accent", r.response.rect);
                                    ui.add_space(4.0);

                                    let mut haze = resolved.haze;
                                    let r = ui.scope(|ui| {
                                        if dank.color_row(ui, "Secondary Accent (Haze)", &mut haze) {
                                            updated_style.custom_haze = Some(haze);
                                            style_dirty = true;
                                        }
                                    });
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "secondary_accent", r.response.rect);
                                    ui.add_space(4.0);

                                    let mut panel = resolved.panel;
                                    let r = ui.scope(|ui| {
                                        if dank.color_row(ui, "Body Surface (Panel)", &mut panel) {
                                            updated_style.custom_panel = Some(panel);
                                            style_dirty = true;
                                        }
                                    });
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "body_surface", r.response.rect);
                                    ui.add_space(4.0);

                                    let mut line = resolved.line;
                                    let r = ui.scope(|ui| {
                                        if dank.color_row(ui, "Border Line", &mut line) {
                                            updated_style.custom_line = Some(line);
                                            style_dirty = true;
                                        }
                                    });
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "border_line", r.response.rect);
                                    ui.add_space(5.0);

                                    let r = ui.horizontal(|ui| {
                                        if dank.ghost_button(ui, "Reset Strain Colors").clicked() {
                                            updated_style.reset_custom_colors();
                                            style_dirty = true;
                                        }
                                    });
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "reset_colors", r.response.rect);
                                }
                                ui.add_space(6.0);

                                // 2. Icons Studio (Embedded Duotone 900 + Solid 900)
                                if dank.collapsible_category(
                                    ui,
                                    "cfg_icons",
                                    "Icons Studio (Duotone 900 + Solid 900)",
                                    &mut self.cfg_icons_collapsed,
                                    Some(self.font_registry.pack_count()),
                                ) {
                                    ui.add_space(3.0);
                                    let r = ui.scope(|ui| {
                                        dank.section_box(ui, "Icon Browser & Quick Switch", |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                if dank
                                                    .primary_button_icon(
                                                        ui,
                                                        Icon::Sparkles,
                                                        "Open Icon Browser",
                                                    )
                                                    .clicked()
                                                {
                                                    open_icon_browser_slot =
                                                        Some(self.icon_browser.target_slot);
                                                }
                                                dank.tag(
                                                    ui,
                                                    &format!(
                                                        "{} Packs",
                                                        self.font_registry.pack_count()
                                                    ),
                                                    true,
                                                );
                                                let custom_n = updated_style.icons.customized_count();
                                                if custom_n > 0 {
                                                    dank.tag(
                                                        ui,
                                                        &format!("{} Custom", custom_n),
                                                        false,
                                                    );
                                                }
                                            });
                                            ui.add_space(6.0);

                                            // Quick Global Pack switcher across all FontViewer packs
                                            let gp_r = ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                ui.label(
                                                    egui::RichText::new("Global Pack:")
                                                        .font(bold_font(11.8))
                                                        .color(p.soft),
                                                );
                                                egui::ComboBox::from_id_salt("cfg_global_icon_pack")
                                                    .width(185.0)
                                                    .selected_text(
                                                        egui::RichText::new(&self.selected_global_pack)
                                                            .font(body_font(11.5))
                                                            .color(p.kush),
                                                    )
                                                    .show_ui(ui, |ui| {
                                                        for pack in &self.font_registry.packs {
                                                            let lbl = if pack.is_duotone {
                                                                format!("{} (duotone)", pack.label)
                                                            } else {
                                                                pack.label.clone()
                                                            };
                                                            ui.selectable_value(
                                                                &mut self.selected_global_pack,
                                                                pack.label.clone(),
                                                                lbl,
                                                            );
                                                        }
                                                    });
                                                if dank.ghost_button(ui, "Apply to All").clicked() {
                                                    apply_global_icon_pack =
                                                        Some(self.selected_global_pack.clone());
                                                }
                                            });
                                            apply_focus_highlight(
                                                &mut self.focused_setting,
                                                ui,
                                                &dank,
                                                "icon_global_pack",
                                                gp_r.response.rect,
                                            );
                                        });
                                    });
                                    apply_focus_highlight(
                                        &mut self.focused_setting,
                                        ui,
                                        &dank,
                                        "icon_studio",
                                        r.response.rect,
                                    );
                                    ui.add_space(5.0);

                                    // Helper closure to paint compact clickable icon slot tiles
                                    let input_cr = dank.style.rounding.input_cr();
                                    let mut draw_slot_grid = |ui: &mut egui::Ui, slots: &[IconSlot]| {
                                        let tile_w = 72.0_f32;
                                        let tile_h = 54.0_f32;
                                        let gap = 5.0_f32;
                                        let cols = ((ui.available_width() + gap) / (tile_w + gap))
                                            .floor()
                                            .max(3.0)
                                            as usize;
                                        for chunk in slots.chunks(cols) {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = gap;
                                                for &slot in chunk {
                                                    let spec = updated_style.icons.get(slot);
                                                    let custom =
                                                        updated_style.icons.is_customized(slot);
                                                    let (rect, resp) = ui.allocate_exact_size(
                                                        Vec2::new(tile_w, tile_h),
                                                        egui::Sense::click(),
                                                    );
                                                    // Lazy hover tooltip: zero String allocations for non-hovered tiles!
                                                    let resp = resp
                                                        .on_hover_cursor(
                                                            egui::CursorIcon::PointingHand,
                                                        )
                                                        .on_hover_ui(|ui| {
                                                            let icon_name = self
                                                                .font_registry
                                                                .icon_name(spec.codepoint as u32);
                                                            ui.label(
                                                                egui::RichText::new(slot.label())
                                                                    .font(bold_font(11.8))
                                                                    .color(p.kush),
                                                            );
                                                            ui.label(
                                                                egui::RichText::new(format!(
                                                                    "fa-{} (0x{}) · {}",
                                                                    icon_name,
                                                                    spec.hex(),
                                                                    spec.pack
                                                                ))
                                                                .font(data_font(10.8))
                                                                .color(p.frost),
                                                            );
                                                            ui.label(
                                                                egui::RichText::new(
                                                                    "Click to pick from FontViewer",
                                                                )
                                                                .font(body_font(10.5))
                                                                .color(p.mute),
                                                            );
                                                        });
                                                    let hov = resp.hovered();
                                                    let bg = if hov {
                                                        p.panel_2
                                                    } else if custom {
                                                        dank_ui::with_alpha(p.kush, 0.08)
                                                    } else {
                                                        p.panel
                                                    };
                                                    let border = if hov {
                                                        p.kush
                                                    } else if custom {
                                                        dank_ui::with_alpha(p.kush, 0.50)
                                                    } else {
                                                        p.line
                                                    };
                                                    ui.painter().rect_filled(rect, input_cr, bg);
                                                    ui.painter().rect_stroke(
                                                        rect,
                                                        input_cr,
                                                        egui::Stroke::new(1.0_f32, border),
                                                        egui::StrokeKind::Inside,
                                                    );

                                                    let gr = egui::Rect::from_center_size(
                                                        egui::Pos2::new(
                                                            rect.center().x,
                                                            rect.top() + 20.0,
                                                        ),
                                                        Vec2::splat(20.0),
                                                    );
                                                    paint_icon_spec(
                                                        ui.painter(),
                                                        gr,
                                                        &spec,
                                                        if hov || custom {
                                                            p.kush
                                                        } else {
                                                            p.frost
                                                        },
                                                    );
                                                    ui.painter().text(
                                                        egui::Pos2::new(
                                                            rect.center().x,
                                                            rect.bottom() - 9.0,
                                                        ),
                                                        egui::Align2::CENTER_CENTER,
                                                        slot.short_label(),
                                                        body_font(10.0),
                                                        if hov { p.frost } else { p.mute },
                                                    );
                                                    if resp.clicked() {
                                                        open_icon_browser_slot = Some(slot);
                                                    }
                                                }
                                            });
                                            ui.add_space(gap);
                                        }
                                    };

                                    dank.section_box(
                                        ui,
                                        "Sidebar Tab Icons (Click any tile to customize)",
                                        |ui| draw_slot_grid(ui, &IconSlot::TAB_SLOTS),
                                    );
                                    ui.add_space(5.0);

                                    dank.section_box(
                                        ui,
                                        "Default UI Icons (Click any tile to customize)",
                                        |ui| draw_slot_grid(ui, &IconSlot::UI_SLOTS),
                                    );
                                    ui.add_space(5.0);

                                    dank.section_box(ui, "Icon Actions", |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            if dank.ghost_button(ui, "Reset All Icons").clicked() {
                                                updated_style.icons.reset_all();
                                                style_dirty = true;
                                            }
                                            if dank
                                                .ghost_button_icon(
                                                    ui,
                                                    Icon::Copy,
                                                    Some(p.soft),
                                                    "Copy IconTheme",
                                                )
                                                .clicked()
                                            {
                                                copy_icon_snippet = true;
                                            }
                                        });
                                    });
                                }
                                ui.add_space(6.0);

                                // 3. Global Rounding (0 = Pure Square GUI up to 24 = Pill Modern)
                                if dank.collapsible_category(
                                    ui,
                                    "cfg_rounding",
                                    "Global Rounding (0 = Square GUI)",
                                    &mut self.cfg_rounding_collapsed,
                                    None,
                                ) {
                                    ui.add_space(3.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        if dank.ghost_button(ui, "Square (0px)").clicked() {
                                            updated_style.rounding = RoundingConfig::square();
                                            style_dirty = true;
                                        }
                                        if dank.ghost_button(ui, "Sharp (6px)").clicked() {
                                            updated_style.rounding = RoundingConfig::sharp();
                                            style_dirty = true;
                                        }
                                        if dank.ghost_button(ui, "Rounded (14px)").clicked() {
                                            updated_style.rounding = RoundingConfig::rounded();
                                            style_dirty = true;
                                        }
                                        if dank.ghost_button(ui, "Pill (20px)").clicked() {
                                            updated_style.rounding = RoundingConfig::pill();
                                            style_dirty = true;
                                        }
                                    });
                                    ui.add_space(4.0);
                                    let mut gr = updated_style.rounding.global as f32;
                                    let r = dank.slider_row(ui, &mut gr, 0.0..=24.0, "Global Corner Radius", "px");
                                    if r.changed() {
                                        updated_style.rounding.global = gr.round() as u8;
                                        style_dirty = true;
                                    }
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "global_radius", r.rect);
                                    ui.add_space(4.0);
                                    let r = dank.toggle_row(
                                        ui,
                                        &mut updated_style.rounding.pill_controls,
                                        "Pill Buttons & Badges",
                                        Some("Automatically flattens to square when Global Radius = 0."),
                                    );
                                    if r.hovered() {
                                        hovered_bind_request = Some((
                                            "cfg.pill_controls".into(),
                                            "config".into(),
                                            "Pill Buttons & Badges".into(),
                                            KeybindMode::Toggle,
                                        ));
                                    }
                                    if r.changed() {
                                        style_dirty = true;
                                    }
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "pill_controls", r.rect);
                                }
                                ui.add_space(6.0);

                                // 3. Per-Element Glow Controls
                                if dank.collapsible_category(
                                    ui,
                                    "cfg_glow",
                                    "Per-Element Glow Tuning",
                                    &mut self.cfg_glow_collapsed,
                                    None,
                                ) {
                                    ui.add_space(3.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        if dank.ghost_button(ui, "Subtle").clicked() {
                                            updated_style.glow = GlowConfig::subtle();
                                            style_dirty = true;
                                        }
                                        if dank.ghost_button(ui, "Balanced").clicked() {
                                            updated_style.glow = GlowConfig::balanced();
                                            style_dirty = true;
                                        }
                                        if dank.ghost_button(ui, "Neon").clicked() {
                                            updated_style.glow = GlowConfig::neon();
                                            style_dirty = true;
                                        }
                                        if dank.ghost_button(ui, "Off").clicked() {
                                            updated_style.glow = GlowConfig::off();
                                            style_dirty = true;
                                        }
                                    });
                                    ui.add_space(4.0);
                                    let r = dank.toggle_row(
                                        ui,
                                        &mut updated_style.glow.enabled,
                                        "Master Neon Glow",
                                        Some("Hover + press any key to bind a hotkey."),
                                    );
                                    if r.hovered() {
                                        hovered_bind_request = Some((
                                            "cfg.master_glow".into(),
                                            "config".into(),
                                            "Master Neon Glow".into(),
                                            KeybindMode::Toggle,
                                        ));
                                    }
                                    if r.changed() {
                                        style_dirty = true;
                                    }
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "master_glow", r.rect);
                                    ui.add_space(4.0);

                                    let mut sb = updated_style.glow.shell_blur as f32;
                                    let r = dank.slider_row(ui, &mut sb, 0.0..=16.0, "Shell Glow Blur", "px");
                                    if r.changed() {
                                        updated_style.glow.shell_blur = sb.round() as u8;
                                        style_dirty = true;
                                    }
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "shell_blur", r.rect);
                                    ui.add_space(4.0);

                                    let mut si = updated_style.glow.shell_intensity * 100.0;
                                    let r = dank.slider_row(ui, &mut si, 0.0..=30.0, "Shell Glow Intensity", "%");
                                    if r.changed() {
                                        updated_style.glow.shell_intensity = si / 100.0;
                                        style_dirty = true;
                                    }
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "shell_intensity", r.rect);
                                    ui.add_space(4.0);

                                    let mut bi = updated_style.glow.button_intensity * 100.0;
                                    let r = dank.slider_row(ui, &mut bi, 0.0..=40.0, "Button Glow Intensity", "%");
                                    if r.changed() {
                                        updated_style.glow.button_intensity = bi / 100.0;
                                        style_dirty = true;
                                    }
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "button_intensity", r.rect);
                                    ui.add_space(4.0);

                                    let mut ti = updated_style.glow.toggle_intensity * 100.0;
                                    let r = dank.slider_row(ui, &mut ti, 0.0..=40.0, "Toggle Glow Intensity", "%");
                                    if r.changed() {
                                        updated_style.glow.toggle_intensity = ti / 100.0;
                                        style_dirty = true;
                                    }
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "toggle_intensity", r.rect);
                                    ui.add_space(4.0);

                                    let mut ii = updated_style.glow.icon_intensity * 100.0;
                                    let r = dank.slider_row(ui, &mut ii, 0.0..=40.0, "Icon Glow Intensity", "%");
                                    if r.changed() {
                                        updated_style.glow.icon_intensity = ii / 100.0;
                                        style_dirty = true;
                                    }
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "icon_intensity", r.rect);
                                }
                                ui.add_space(6.0);

                                // 4. Background Layer (AAA Interactive Effects + Custom Image / Tiling!)
                                if dank.collapsible_category(
                                    ui,
                                    "cfg_bg",
                                    "Background Layer & Effects",
                                    &mut self.cfg_bg_collapsed,
                                    None,
                                ) {
                                    ui.add_space(3.0);
                                    let r = ui.scope(|ui| {
                                        if dank.combo_row(
                                            ui,
                                            "bg_kind_combo",
                                            "Background Effect",
                                            &mut updated_style.background.kind,
                                            &BG_EFFECT_OPTIONS,
                                        ) {
                                            if updated_style.background.kind == BackgroundKind::CustomImage
                                                && updated_style.background.image_tex.is_none()
                                            {
                                                if let Some(ref tex) = self.custom_bg_tex.as_ref().or(self.splash_tex.as_ref()) {
                                                    updated_style.background.image_tex =
                                                        Some((tex.id(), tex.size_vec2()));
                                                }
                                            }
                                            style_dirty = true;
                                        }
                                    });
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "bg_effect", r.response.rect);
                                    ui.add_space(4.0);

                                    let mut bg_i = updated_style.background.intensity * 100.0;
                                    let r = dank.slider_row(ui, &mut bg_i, 0.0..=100.0, "Layer Intensity", "%");
                                    if r.changed() {
                                        updated_style.background.intensity = bg_i / 100.0;
                                        style_dirty = true;
                                    }
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "bg_intensity", r.rect);
                                    ui.add_space(4.0);

                                    let r = dank.slider_row(
                                        ui,
                                        &mut updated_style.background.speed,
                                        0.2..=2.5,
                                        "Animation Speed",
                                        "x",
                                    );
                                    if r.changed() {
                                        style_dirty = true;
                                    }
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "bg_speed", r.rect);
                                    ui.add_space(4.0);

                                    let r = dank.toggle_row(
                                        ui,
                                        &mut updated_style.background.rgb_cycle,
                                        "RGB Chroma Cycle",
                                        Some("Smooth neon rainbow / dance hue cycling across active effects."),
                                    );
                                    if r.hovered() {
                                        hovered_bind_request = Some((
                                            "cfg.bg_rgb".into(),
                                            "config".into(),
                                            "RGB Chroma Cycle".into(),
                                            KeybindMode::Toggle,
                                        ));
                                    }
                                    if r.changed() {
                                        style_dirty = true;
                                    }
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "bg_rgb", r.rect);
                                    ui.add_space(4.0);

                                    let r = dank.toggle_row(
                                        ui,
                                        &mut updated_style.background.interactive,
                                        "Interactive Mouse & Click Ripples",
                                        Some("Cursor links/swirl, hold-LMB starfield warp, and click shockwaves."),
                                    );
                                    if r.hovered() {
                                        hovered_bind_request = Some((
                                            "cfg.bg_interactive".into(),
                                            "config".into(),
                                            "Interactive Background".into(),
                                            KeybindMode::Toggle,
                                        ));
                                    }
                                    if r.changed() {
                                        style_dirty = true;
                                    }
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "bg_interactive", r.rect);
                                    ui.add_space(4.0);

                                    let r = dank.toggle_row(
                                        ui,
                                        &mut updated_style.background.animated,
                                        "Animate Background Layer",
                                        Some("Disable for static Calm Mode (0% idle GPU)."),
                                    );
                                    if r.hovered() {
                                        hovered_bind_request = Some((
                                            "cfg.bg_animated".into(),
                                            "config".into(),
                                            "Animate Background Layer".into(),
                                            KeybindMode::Toggle,
                                        ));
                                    }
                                    if r.changed() {
                                        style_dirty = true;
                                    }
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "bg_animated", r.rect);

                                    // Custom Image / Tiling / Pattern controls
                                    if updated_style.background.kind == BackgroundKind::CustomImage {
                                        ui.add_space(5.0);
                                        let r = ui.scope(|ui| {
                                            dank.section_box(ui, "Custom Image & Pattern Tiling", |ui| {
                                                if dank.combo_row(
                                                    ui,
                                                    "bg_img_fit",
                                                    "Fit / Pattern Mode",
                                                    &mut updated_style.background.image_fit,
                                                    &IMAGE_FIT_OPTIONS,
                                                ) {
                                                    style_dirty = true;
                                                }
                                                ui.add_space(4.0);
                                                if dank
                                                    .slider_row(
                                                        ui,
                                                        &mut updated_style.background.image_scale,
                                                        0.25..=3.0,
                                                        "Tile / Image Scale",
                                                        "x",
                                                    )
                                                    .changed()
                                                {
                                                    style_dirty = true;
                                                }
                                                ui.add_space(4.0);
                                                let mut dim = updated_style.background.image_dim * 100.0;
                                                if dank
                                                    .slider_row(
                                                        ui,
                                                        &mut dim,
                                                        0.0..=90.0,
                                                        "Overlay Dimming",
                                                        "%",
                                                    )
                                                    .changed()
                                                {
                                                    updated_style.background.image_dim = dim / 100.0;
                                                    style_dirty = true;
                                                }
                                                ui.add_space(5.0);
                                                dank.text_input(
                                                    ui,
                                                    &mut self.custom_bg_path,
                                                    "Custom PNG File Path",
                                                    "C:\\path\\to\\wallpaper.png",
                                                    false,
                                                );
                                                ui.add_space(5.0);
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    if dank
                                                        .primary_button_icon(
                                                            ui,
                                                            Icon::Image,
                                                            "Load PNG",
                                                        )
                                                        .clicked()
                                                    {
                                                        load_custom_png = true;
                                                    }
                                                    if dank
                                                        .ghost_button(ui, "Use Sample Pattern")
                                                        .clicked()
                                                    {
                                                        use_sample_pattern = true;
                                                    }
                                                });
                                            });
                                        });
                                        apply_focus_highlight(&mut self.focused_setting, ui, &dank, "bg_custom_image", r.response.rect);
                                    }
                                }
                                } else {
                                // 5. Window Size, Performance, Splash & Export
                                if dank.collapsible_category(
                                    ui,
                                    "cfg_win",
                                    "Window Size, Splash & Export",
                                    &mut self.cfg_window_collapsed,
                                    None,
                                ) {
                                    ui.add_space(3.0);
                                    let r = ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        if dank.ghost_button(ui, "Compact (660×520)").clicked() {
                                            resize_window = Some(Vec2::new(660.0, 520.0));
                                        }
                                        if dank.ghost_button(ui, "Default (760×590)").clicked() {
                                            resize_window = Some(Vec2::new(760.0, 590.0));
                                        }
                                        if dank.ghost_button(ui, "Wide (900×640)").clicked() {
                                            resize_window = Some(Vec2::new(900.0, 640.0));
                                        }
                                    });
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "window_size", r.response.rect);
                                    ui.add_space(4.0);

                                    let r = dank.toggle_row(
                                        ui,
                                        &mut self.global_hotkeys_enabled,
                                        "Global Hotkeys (Focus When Minimized)",
                                        Some("Silently unminimizes & focuses the app to your bound tab with zero Windows beep."),
                                    );
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "global_hotkeys", r.rect);
                                    ui.add_space(4.0);

                                    let r = dank.toggle_row(
                                        ui,
                                        &mut updated_style.ambient_animations,
                                        "Ambient Idle Animations",
                                        Some("Throttled 30fps leaf sway (disable for 0% idle GPU)."),
                                    );
                                    if r.hovered() {
                                        hovered_bind_request = Some((
                                            "cfg.ambient_anim".into(),
                                            "config".into(),
                                            "Ambient Idle Animations".into(),
                                            KeybindMode::Toggle,
                                        ));
                                    }
                                    if r.changed() {
                                        style_dirty = true;
                                    }
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "ambient_anim", r.rect);
                                    ui.add_space(4.0);

                                    let r = ui.scope(|ui| {
                                        dank.combo_row(
                                            ui,
                                            "splash_style_combo",
                                            "Pre-App Splash Style",
                                            &mut self.splash_style,
                                            &[
                                                (SplashStyle::TransparentEmblem, "Transparent (No Box)"),
                                                (SplashStyle::FloatingModal, "Floating Modal"),
                                            ],
                                        );
                                    });
                                    apply_focus_highlight(&mut self.focused_setting, ui, &dank, "splash_style", r.response.rect);
                                    ui.add_space(6.0);

                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        let sp_r = dank.primary_button_icon(
                                            ui,
                                            Icon::Sparkles,
                                            "Replay Splash",
                                        );
                                        if sp_r.hovered() {
                                            hovered_bind_request = Some((
                                                "cfg.replay_splash".into(),
                                                "config".into(),
                                                "Replay Splash Screen".into(),
                                                KeybindMode::Action,
                                            ));
                                        }
                                        if sp_r.clicked() {
                                            replay_splash = true;
                                        }
                                        apply_focus_highlight(&mut self.focused_setting, ui, &dank, "replay_splash", sp_r.rect);

                                        let cp_r = dank.ghost_button_icon(
                                            ui,
                                            Icon::Copy,
                                            Some(p.kush),
                                            "Copy StyleConfig",
                                        );
                                        if cp_r.clicked() {
                                            copy_snippet = true;
                                        }
                                        apply_focus_highlight(&mut self.focused_setting, ui, &dank, "copy_style", cp_r.rect);

                                        if dank
                                            .ghost_button_icon(
                                                ui,
                                                Icon::Copy,
                                                Some(p.soft),
                                                "Copy Config KV",
                                            )
                                            .clicked()
                                        {
                                            export_cfg = true;
                                        }
                                    });
                                    ui.add_space(8.0);

                                    dank.section_box(ui, "Consolidated Saves (Documents\\dank)", |ui| {
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "Save Path: {}",
                                                self.storage.profile_path(&self.profile_name).display()
                                            ))
                                            .font(data_font(11.0))
                                            .color(p.soft),
                                        );
                                        ui.add_space(5.0);
                                        dank.text_input(
                                            ui,
                                            &mut self.profile_name,
                                            "Profile Name",
                                            "default",
                                            false,
                                        );
                                        ui.add_space(5.0);
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            if dank.primary_button(ui, "Save Profile").clicked() {
                                                save_profile_now = true;
                                            }
                                            if dank.ghost_button(ui, "Load Profile").clicked() {
                                                load_profile_now = true;
                                            }
                                            if dank.ghost_button(ui, "Open Documents\\dank").clicked() {
                                                open_saves_folder = true;
                                            }
                                        });
                                    });
                                }
                                }
                            }
                        }
                    });
            },
        );

        // Merge sidebar hover-bind detection into the main KeybindRegistry!
        // Poll sidebar_kb once with a dummy check? No, even cleaner: check `sidebar_kb.take_hovered()`!
        // Let's pass sidebar hover directly via a tiny method on KeybindRegistry.
        if let Some((id, pid, lbl, mode)) = sidebar_kb.take_hovered_target() {
            sidebar_kb_hover = Some((id, pid, lbl, mode));
        }
        if let Some((id, pid, lbl, mode)) = sidebar_kb_hover.or(hovered_bind_request) {
            self.runtime.keybinds.report_hovered(id, pid, lbl, mode);
        }

        self.view = jump_view.unwrap_or(active_view);
        if let Some((sec, set)) = jump_cfg {
            self.jump_to_config_setting(&sec, &set);
        }

        if shell.notification_dismissed {
            self.runtime.notifications.dismiss();
        }

        // Sync silent Win32 RegisterHotKey bridge: armed immediately when minimized/unfocused,
        // disarmed while focused so typing, Hover-to-Keybind, and local capture stay 100% native!
        if shell.minimize_clicked {
            self.just_restored_timer = 0.0;
        }
        let (vp_minimized, vp_focused) = ctx.input(|i| {
            let vp = i.viewport();
            (vp.minimized.unwrap_or(false), vp.focused.unwrap_or(true))
        });
        let arm_global = self.global_hotkeys_enabled
            && self.just_restored_timer <= 0.0
            && (shell.minimize_clicked || vp_minimized || !vp_focused);
        self.global_hotkeys
            .sync(ctx, arm_global, self.runtime.keybinds.iter());
        if style_dirty {
            self.dank.style = updated_style;
            self.dank.sync_style(ctx);
        }
        if auto_save_now {
            self.auto_save();
        }
        if let Some(pid) = open_plugin_modal {
            self.plugin_modal_snapshot = self.runtime.config.snapshot_plugin(&pid);
            self.confirm_discard_plugin_modal = false;
            self.active_modal_plugin = Some(pid);
        }
        if replay_splash {
            self.runtime.replay_splash();
        }
        if let Some(sz) = resize_window {
            request_window_resize(ctx, sz);
            self.runtime.notifications.notify(
                NoticeKind::Ok,
                format!("Resized window to {}×{}", sz.x as i32, sz.y as i32),
            );
        }
        if copy_snippet {
            ctx.copy_text(self.dank.style.to_rust_snippet());
            self.runtime
                .notifications
                .notify(NoticeKind::Ok, "Copied Rust StyleConfig snippet to clipboard.");
        }
        if export_cfg {
            ctx.copy_text(self.runtime.config.export_kv());
            self.runtime
                .notifications
                .notify(NoticeKind::Ok, "Copied dynamic ConfigStore KV to clipboard.");
        }
        if load_custom_png {
            let p_str = self.custom_bg_path.trim().trim_matches('"');
            match std::fs::read(p_str) {
                Ok(bytes) => {
                    if let Some(tex) = dank_ui::load_png_texture(ctx, "custom_bg_png", &bytes) {
                        self.dank.style.background.image_tex = Some((tex.id(), tex.size_vec2()));
                        self.dank.style.background.kind = BackgroundKind::CustomImage;
                        self.custom_bg_tex = Some(tex);
                        self.dank.sync_style(ctx);
                        self.runtime
                            .notifications
                            .notify(NoticeKind::Ok, "Loaded custom background PNG.");
                    } else {
                        self.runtime
                            .notifications
                            .notify(NoticeKind::Err, "Could not decode PNG file.");
                    }
                }
                Err(e) => {
                    self.runtime
                        .notifications
                        .notify(NoticeKind::Err, format!("Read failed: {}", e));
                }
            }
        }
        if use_sample_pattern {
            if let Some(ref tex) = self.splash_tex {
                self.dank.style.background.image_tex = Some((tex.id(), tex.size_vec2()));
                self.dank.style.background.kind = BackgroundKind::CustomImage;
                self.dank.style.background.image_fit = ImageFit::Tile;
                self.dank.style.background.image_scale = 0.28;
                self.dank.style.background.image_dim = 0.72;
                self.dank.sync_style(ctx);
                self.runtime
                    .notifications
                    .notify(NoticeKind::Ok, "Applied tiled sample pattern.");
            }
        }
        if let Some(slot) = open_icon_browser_slot {
            let cur = self.dank.style.icons.get(slot);
            self.icon_browser.open_for_slot(slot, &cur);
        }
        if let Some(pack_label) = apply_global_icon_pack {
            let n = self.font_registry.apply_pack_to_all_slots(
                ctx,
                &pack_label,
                &mut self.dank.style.icons,
            );
            self.dank.sync_style(ctx);
            self.runtime.notifications.notify(
                NoticeKind::Ok,
                format!("Applied '{}' pack to {} UI & Tab icons.", pack_label, n),
            );
        }
        if shell.close_clicked {
            self.confirm_exit_open = true;
        }
        if copy_icon_snippet {
            ctx.copy_text(self.dank.style.icons.to_rust_snippet());
            self.runtime
                .notifications
                .notify(NoticeKind::Ok, "Copied IconTheme Rust snippet to clipboard.");
        }
        if save_profile_now {
            match self
                .storage
                .save_profile(&self.profile_name, &self.dank.style, &self.runtime)
            {
                Ok(path) => {
                    self.runtime.logs.ok("storage", format!("Saved {}", path.display()));
                    self.runtime.notifications.notify(
                        NoticeKind::Ok,
                        format!("Saved profile '{}'", self.profile_name),
                    );
                }
                Err(e) => {
                    self.runtime
                        .notifications
                        .notify(NoticeKind::Err, format!("Save failed: {}", e));
                }
            }
        }
        if load_profile_now {
            match self.storage.load_profile(
                &self.profile_name,
                &mut self.dank.style,
                &mut self.runtime,
            ) {
                Ok(true) => {
                    self.dank.sync_style(ctx);
                    self.runtime.notifications.notify(
                        NoticeKind::Ok,
                        format!("Loaded profile '{}'", self.profile_name),
                    );
                }
                Ok(false) => {
                    self.runtime.notifications.notify(
                        NoticeKind::Warn,
                        format!("Profile '{}' not found yet.", self.profile_name),
                    );
                }
                Err(e) => {
                    self.runtime
                        .notifications
                        .notify(NoticeKind::Err, format!("Load failed: {}", e));
                }
            }
        }
        if open_saves_folder {
            self.storage.open_in_explorer();
        }

        // =========================================================================
        // -1. EXIT CONFIRMATION MODAL ("Are you sure?")
        // =========================================================================
        if self.confirm_exit_open {
            let mut open = true;
            let mut cancel = false;
            let mut confirm_exit = false;
            let dank = self.dank.clone();
            dank.modal(
                ctx,
                shell.shell_rect,
                "confirm_exit_modal",
                Some(Icon::AlertTriangle),
                "EXIT APPLICATION",
                &mut open,
                360.0,
                |ui| {
                    ui.label(
                        egui::RichText::new("Are you sure you want to exit?")
                            .font(body_font(12.5))
                            .color(dank.palette().frost),
                    );
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if dank.danger_button(ui, "Exit").clicked() {
                                confirm_exit = true;
                            }
                            if dank.ghost_button(ui, "Cancel").clicked() {
                                cancel = true;
                            }
                        });
                    });
                },
            );
            if confirm_exit {
                self.confirm_exit_open = false;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else if !open || cancel {
                self.confirm_exit_open = false;
            }
        }

        // =========================================================================
        // 0. FONTVIEWER DYNAMIC ICON BROWSER MODAL (runs unconditionally for smooth close fade!)
        // =========================================================================
        {
            let palette = self.dank.palette();
            let out = icon_browser_modal(
                ctx,
                palette,
                &mut self.dank.style,
                shell.shell_rect,
                &mut self.font_registry,
                &mut self.icon_browser,
            );
            if out.changed {
                self.dank.sync_style(ctx);
            }
            if let Some(msg) = out.status_msg {
                self.runtime.notifications.notify(NoticeKind::Ok, msg);
            }
        }

        // =========================================================================
        // 1. UNIVERSAL HOVER-TO-KEYBIND CONFIRMATION MODAL
        // =========================================================================
        if let Some(pending) = self.runtime.keybinds.pending_hover_bind().cloned() {
            match self
                .dank
                .hover_bind_confirm_modal(ctx, shell.shell_rect, &pending)
            {
                HoverBindDecision::Confirm => {
                    if let Some((lbl, key)) = self.runtime.keybinds.confirm_hover_bind() {
                        let kname = key.name().to_uppercase();
                        self.runtime
                            .logs
                            .ok("hotkey", format!("Bound [{}] -> {}", kname, lbl));
                        self.runtime
                            .notifications
                            .notify(NoticeKind::Ok, format!("Bound [{}] to {}", kname, lbl));
                        self.auto_save();
                    }
                }
                HoverBindDecision::Unbind => {
                    if let Some(lbl) = self.runtime.keybinds.unbind_pending_hover_target() {
                        self.runtime
                            .logs
                            .warn("hotkey", format!("Unbound hotkey for {}", lbl));
                        self.runtime
                            .notifications
                            .notify(NoticeKind::Warn, format!("Unbound hotkey: {}", lbl));
                        self.auto_save();
                    }
                }
                HoverBindDecision::Cancel => {
                    self.runtime.keybinds.cancel_hover_bind();
                }
                HoverBindDecision::None => {}
            }
        }

        // =========================================================================
        // 2. DANKLOADER-STYLE POPUP CONFIGURATION MODAL FOR CLICKED PLUGIN CARDS
        // =========================================================================
        if let Some(pid) = self.active_modal_plugin.clone() {
            let meta_opt = self.runtime.plugins.get(&pid).map(|s| s.meta.clone());
            if let Some(meta) = meta_opt {
                let mut open = true;
                let mut save_clicked = false;
                let mut reset_clicked = false;
                let mut run_action = false;
                let dank = self.dank.clone();
                let keys = self.runtime.config.keys_for_plugin(&pid);

                dank.modal(
                    ctx,
                    shell.shell_rect,
                    ("plugin_modal", &pid),
                    Some(meta.icon),
                    &meta.name.to_uppercase(),
                    &mut open,
                    440.0,
                    |ui| {
                        ui.horizontal(|ui| {
                            dank.tag(ui, meta.category, true);
                            dank.tag(ui, meta.version, false);
                            dank.tag(ui, meta.id, false);
                        });
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(meta.description)
                                .font(body_font(12.0))
                                .color(dank.palette().soft),
                        );
                        ui.add_space(10.0);

                        if keys.is_empty() {
                            dank.section_box(ui, "Settings", |ui| {
                                ui.label(
                                    egui::RichText::new("No configurable settings registered for this plugin.")
                                        .font(body_font(11.5))
                                        .color(dank.palette().mute),
                                );
                            });
                        } else {
                            for key in &keys {
                                if let Some(entry) = self.runtime.config.get_mut(key) {
                                    dank.render_config_entry(ui, entry);
                                    ui.add_space(6.0);
                                }
                            }
                        }

                        self.runtime.with_plugin_ctx(|reg, pctx| {
                            if let Some(slot) = reg.get_mut(&pid) {
                                slot.plugin.render_modal_extra(ui, &dank, pctx);
                            }
                        });

                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                if meta.kind == PluginKind::Action
                                    && dank
                                        .primary_button_icon(ui, Icon::Play, meta.action_label)
                                        .clicked()
                                {
                                    run_action = true;
                                    save_clicked = true;
                                } else if dank.primary_button(ui, "Save").clicked() {
                                    save_clicked = true;
                                }
                                if dank.ghost_button(ui, "Reset").clicked() {
                                    reset_clicked = true;
                                }
                            });
                        });
                    },
                );

                if run_action {
                    self.runtime.with_plugin_ctx(|reg, pctx| {
                        if let Some(slot) = reg.get_mut(&pid) {
                            slot.plugin.on_action(pctx);
                        }
                    });
                }
                if reset_clicked {
                    self.runtime.config.reset_plugin_defaults(&pid);
                    self.runtime
                        .notifications
                        .notify(NoticeKind::Ok, "Reset plugin config to defaults.");
                } else if save_clicked {
                    self.auto_save();
                    self.active_modal_plugin = None;
                    self.plugin_modal_snapshot.clear();
                    self.confirm_discard_plugin_modal = false;
                } else if !open {
                    if self
                        .runtime
                        .config
                        .is_plugin_dirty(&self.plugin_modal_snapshot)
                    {
                        self.confirm_discard_plugin_modal = true;
                    } else {
                        self.active_modal_plugin = None;
                        self.plugin_modal_snapshot.clear();
                    }
                }
            } else {
                self.active_modal_plugin = None;
                self.plugin_modal_snapshot.clear();
                self.confirm_discard_plugin_modal = false;
            }
        }

        if self.confirm_discard_plugin_modal && self.active_modal_plugin.is_some() {
            let mut prompt_open = true;
            let mut do_discard = false;
            let mut do_save = false;
            let mut do_cancel = false;
            let dank = self.dank.clone();
            dank.modal(
                ctx,
                shell.shell_rect,
                "confirm_discard_plugin_modal",
                Some(Icon::AlertTriangle),
                "UNSAVED CHANGES",
                &mut prompt_open,
                380.0,
                |ui| {
                    ui.label(
                        egui::RichText::new("Save configuration changes before closing?")
                            .font(body_font(12.5))
                            .color(dank.palette().frost),
                    );
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if dank.primary_button(ui, "Save").clicked() {
                                do_save = true;
                            }
                            if dank.ghost_button(ui, "Cancel").clicked() {
                                do_cancel = true;
                            }
                            if dank.danger_button(ui, "Discard").clicked() {
                                do_discard = true;
                            }
                        });
                    });
                },
            );
            if do_save {
                self.auto_save();
                self.confirm_discard_plugin_modal = false;
                self.active_modal_plugin = None;
                self.plugin_modal_snapshot.clear();
            } else if do_discard {
                self.runtime
                    .config
                    .restore_snapshot(&self.plugin_modal_snapshot);
                self.confirm_discard_plugin_modal = false;
                self.active_modal_plugin = None;
                self.plugin_modal_snapshot.clear();
            } else if do_cancel || !prompt_open {
                self.confirm_discard_plugin_modal = false;
            }
        }

        // 3. Optional task loading overlay
        if let Some(progress) = self.loading_progress {
            if self.dank.loading_overlay(
                ctx,
                shell.shell_rect,
                "PROCESSING",
                "Running modular task pipeline…",
                Some(progress),
                true,
            ) {
                self.loading_progress = None;
                self.runtime
                    .notifications
                    .notify(NoticeKind::Warn, "Operation cancelled.");
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    // Standalone OS window / taskbar icon: exact rasterized 7-leaflet brand cannabis leaf!
    let app_icon = Arc::new(rasterize_leaf_icon(128, Strain::OgKush.palette()));

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(app_icon)
            .with_inner_size(Vec2::new(760.0, 590.0))
            .with_min_inner_size(Vec2::new(560.0, 460.0))
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(true),
        ..Default::default()
    };

    eframe::run_native(
        "DankUI",
        options,
        Box::new(|cc| Ok(Box::new(DankUiApp::new(cc)))),
    )
}
