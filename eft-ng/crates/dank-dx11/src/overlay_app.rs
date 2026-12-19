use dank_ui::prelude::*;
use egui::{Align, Context, Id, Layout, Pos2, ScrollArea, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OverlayTab {
    Plugins,
    Diagnostics,
    Config,
}

struct OverlaySampleToggle;
impl DankPlugin for OverlaySampleToggle {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: "dx11.sample_esp",
            name: "Visuals Overlay",
            category: "DX11 Internal",
            description: "Sample internal feature card with live config & persistent hotkey.",
            version: "v1.0",
            icon: Icon::Sparkles,
            kind: PluginKind::Toggle,
            default_enabled: false,
            default_keybind: Some(egui::Key::F2),
            action_label: "Run",
        }
    }

    fn on_load(&mut self, ctx: &mut PluginContext<'_>) {
        ctx.config.register(ConfigEntry {
            key: "dx11.sample_esp.opacity".into(),
            plugin_id: "dx11.sample_esp".into(),
            label: "Overlay Opacity".into(),
            description: None,
            value: ConfigValue::Float {
                value: 85.0,
                min: 10.0,
                max: 100.0,
                suffix: "%".into(),
            },
        });
    }
}

struct OverlayAction;
impl DankPlugin for OverlayAction {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: "dx11.dump_state",
            name: "Dump DX11 State",
            category: "DX11 Internal",
            description: "Logs SwapChain & runtime diagnostics to the Diagnostics console.",
            version: "v1.0",
            icon: Icon::Terminal,
            kind: PluginKind::Action,
            default_enabled: false,
            default_keybind: Some(egui::Key::F5),
            action_label: "Run",
        }
    }

    fn on_action(&mut self, ctx: &mut PluginContext<'_>) {
        ctx.logs.ok("dx11", "SwapChain Present hook healthy");
        ctx.notifications
            .notify(NoticeKind::Ok, "DX11 SwapChain diagnostics logged.");
    }
}

/// Internal overlay UI state rendered inside `IDXGISwapChain::Present`.
pub struct OverlayState {
    dank: DankUi,
    runtime: AppRuntime,
    storage: DankStorage,
    tab: OverlayTab,
    show_watermark: bool,
    active_modal: Option<String>,
    plugin_modal_snapshot: Vec<(String, ConfigValue)>,
    confirm_discard_plugin_modal: bool,
    sidebar_kb: KeybindRegistry,
}

impl OverlayState {
    pub fn new(ctx: &Context) -> Self {
        let mut dank = DankUi::new(Strain::OgKush);
        dank.style.background.kind = BackgroundKind::None;
        dank.init(ctx);

        let mut runtime = AppRuntime::new();
        runtime.plugins.register_catalog(
            "dx11.sample_esp",
            "Visuals Overlay",
            "Sample DX11 toggle module",
            || Box::new(OverlaySampleToggle),
        );
        runtime.plugins.register_catalog(
            "dx11.dump_state",
            "Dump DX11 State",
            "Sample DX11 action module",
            || Box::new(OverlayAction),
        );
        runtime.with_plugin_ctx(|reg, pctx| {
            reg.load_from_catalog("dx11.sample_esp", pctx);
            reg.load_from_catalog("dx11.dump_state", pctx);
        });

        let storage = DankStorage::new();
        if let Ok(true) = storage.load_profile("default", &mut dank.style, &mut runtime) {
            dank.sync_style(ctx);
        }

        runtime
            .logs
            .ok("dx11", "dank.dll attached · Press [INSERT] to toggle menu");

        Self {
            dank,
            runtime,
            storage,
            tab: OverlayTab::Plugins,
            show_watermark: true,
            active_modal: None,
            plugin_modal_snapshot: Vec::new(),
            confirm_discard_plugin_modal: false,
            sidebar_kb: KeybindRegistry::new(),
        }
    }

    fn auto_save(&self) {
        let _ = self
            .storage
            .save_profile("default", &self.dank.style, &self.runtime);
    }

    pub fn render(&mut self, ctx: &Context, menu_open: bool) {
        let dt = ctx.input(|i| i.unstable_dt).min(0.05);
        self.runtime.keybinds.suppress_hover_bind =
            !menu_open || self.active_modal.is_some() || self.confirm_discard_plugin_modal;

        let was_capturing_kb = self.runtime.keybinds.is_capturing_any();
        let triggers = self.runtime.tick(ctx, dt);
        let kb_capture_finished =
            was_capturing_kb && !self.runtime.keybinds.is_capturing_any();
        let any_toggle_hotkey = triggers.iter().any(|t| matches!(t.mode, KeybindMode::Toggle));
        if kb_capture_finished || any_toggle_hotkey {
            self.auto_save();
        }
        for trig in &triggers {
            match trig.id.as_str() {
                "nav.plugins" => self.tab = OverlayTab::Plugins,
                "nav.diagnostics" => self.tab = OverlayTab::Diagnostics,
                "nav.config" => self.tab = OverlayTab::Config,
                _ => {}
            }
        }

        if self.show_watermark {
            self.dank.watermark_pill(
                ctx,
                "DANK",
                "DX11",
                if menu_open { "INSERT · MENU" } else { "ACTIVE" },
                Vec2::new(14.0, 14.0),
            );
        }

        if !menu_open {
            return;
        }

        let shell_cfg = ShellConfig {
            brand_white: "DANK".to_owned(),
            brand_accent: "DX11".to_owned(),
            version: "v0.1.0".to_owned(),
            show_leaf: true,
            show_theme_switcher: true,
            show_minimize: false,
            show_close: true,
            confirm_close: true,
            resizable: true,
            sidebar_width: 56.0,
            footer_left: "DX11 SwapChain Hook".to_owned(),
            footer_right: "Insert · Toggle".to_owned(),
            mode: ShellMode::Overlay {
                id: Id::new("dank_dx11_overlay_shell"),
                default_pos: Pos2::new(72.0, 72.0),
                size: Vec2::new(620.0, 460.0),
            },
        };

        let tabs = [
            SidebarTab {
                value: OverlayTab::Plugins,
                bind_id: "nav.plugins",
                tooltip: "Plugins",
                icon: Icon::Slot(IconSlot::TabTemplates),
            },
            SidebarTab {
                value: OverlayTab::Diagnostics,
                bind_id: "nav.diagnostics",
                tooltip: "Diagnostics",
                icon: Icon::Slot(IconSlot::TabMonitor),
            },
            SidebarTab {
                value: OverlayTab::Config,
                bind_id: "nav.config",
                tooltip: "Config",
                icon: Icon::Slot(IconSlot::TabConfig),
            },
        ];

        for t in &tabs {
            let k = self.runtime.keybinds.key_of(t.bind_id);
            if self.sidebar_kb.key_of(t.bind_id) != k {
                self.sidebar_kb
                    .register(t.bind_id, "nav", t.tooltip, k, KeybindMode::Action);
                self.sidebar_kb.set_key(t.bind_id, k);
            }
        }

        let dank = self.dank.clone();
        let tab_snapshot = self.tab;
        let mut active_tab = self.tab;
        let current_toast = self.runtime.notifications.current().cloned();
        let mut open_modal: Option<String> = None;
        let mut next_strain = self.dank.style.strain;
        let mut strain_changed = false;
        let mut auto_save_needed = false;
        let mut keybind_capture: Option<String> = None;
        let mut keybind_clear: Option<String> = None;
        let mut hovered_bind_req: Option<(String, String, String, KeybindMode)> = None;

        let sidebar_kb = &mut self.sidebar_kb;
        let shell = self.dank.window_shell(
            ctx,
            &shell_cfg,
            current_toast.as_ref(),
            |ui, _p| {
                dank.icon_sidebar(ui, sidebar_kb, "dx11_sidebar", &mut active_tab, &tabs);
            },
            |ui, p| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match tab_snapshot {
                        OverlayTab::Plugins => {
                            let ids: Vec<&'static str> = self
                                .runtime
                                .plugins
                                .loaded()
                                .iter()
                                .map(|s| s.meta.id)
                                .collect();
                            let mut run_id = None;
                            for pid in ids {
                                let kb = self
                                    .runtime
                                    .keybinds
                                    .key_of(pid)
                                    .map(|k| (k.name().to_uppercase(), true));
                                if let Some(slot) = self.runtime.plugins.get_mut(pid) {
                                    let meta = slot.meta.clone();
                                    let prev_fav = slot.favorite;
                                    let kb_ref = kb.as_ref().map(|(s, b)| (s.as_str(), *b));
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
                                    if out.hovered && meta.kind != PluginKind::AlwaysOn {
                                        let mode = if meta.kind == PluginKind::Action {
                                            KeybindMode::Action
                                        } else {
                                            KeybindMode::Toggle
                                        };
                                        hovered_bind_req = Some((
                                            meta.id.to_owned(),
                                            meta.id.to_owned(),
                                            meta.name.to_owned(),
                                            mode,
                                        ));
                                    }
                                    if out.clicked {
                                        open_modal = Some(meta.id.to_owned());
                                    }
                                    if out.toggled || prev_fav != slot.favorite {
                                        auto_save_needed = true;
                                    }
                                    if out.keybind_clicked {
                                        keybind_capture = Some(meta.id.to_owned());
                                    }
                                    if out.keybind_cleared {
                                        keybind_clear = Some(meta.id.to_owned());
                                    }
                                    if out.action_clicked {
                                        run_id = Some(meta.id.to_owned());
                                    }
                                    ui.add_space(5.0);
                                }
                            }
                            if let Some(id) = run_id {
                                self.runtime.with_plugin_ctx(|reg, pctx| {
                                    if let Some(s) = reg.get_mut(&id) {
                                        s.plugin.on_action(pctx);
                                    }
                                });
                            }
                        }
                        OverlayTab::Diagnostics => {
                            dank.log_console(
                                ui,
                                "dx11_logs",
                                self.runtime.logs.iter(),
                                260.0,
                            );
                        }
                        OverlayTab::Config => {
                            dank.toggle_row(
                                ui,
                                &mut self.show_watermark,
                                "Show Watermark Pill",
                                Some("Top-left status pill rendered even when menu is closed."),
                            );
                            ui.add_space(6.0);
                            dank.section_box(ui, "Strain Theme", |ui| {
                                ui.horizontal(|ui| {
                                    for s in Strain::ALL {
                                        let r = if s == next_strain {
                                            dank.primary_button(ui, s.name())
                                        } else {
                                            dank.ghost_button(ui, s.name())
                                        };
                                        if r.clicked() {
                                            next_strain = s;
                                            strain_changed = true;
                                        }
                                    }
                                });
                            });
                            ui.add_space(6.0);
                            if dank.primary_button(ui, "Save Profile (default.cfg)").clicked() {
                                let _ = self.storage.save_profile(
                                    "default",
                                    &dank.style,
                                    &self.runtime,
                                );
                                self.runtime
                                    .notifications
                                    .notify(NoticeKind::Ok, "Saved default.cfg profile.");
                            }
                            let _ = p;
                        }
                    });
            },
        );

        self.tab = active_tab;
        if let Some((id, pid, lbl, mode)) = hovered_bind_req {
            self.runtime.keybinds.report_hovered(id, pid, lbl, mode);
        } else if let Some((id, pid, lbl, mode)) = self.sidebar_kb.take_hovered_target() {
            self.runtime.keybinds.report_hovered(id, pid, lbl, mode);
        }
        if let Some(cid) = keybind_capture {
            self.runtime.keybinds.start_capture(cid);
        }
        if let Some(cid) = keybind_clear {
            self.runtime.keybinds.set_key(&cid, None);
            auto_save_needed = true;
        }
        if shell.close_clicked {
            crate::win32_input::set_menu_open(false);
        }
        if strain_changed {
            self.dank.style.strain = next_strain;
            self.dank.sync_style(ctx);
            auto_save_needed = true;
        }
        if auto_save_needed {
            self.auto_save();
        }
        if let Some(id) = open_modal {
            self.plugin_modal_snapshot = self.runtime.config.snapshot_plugin(&id);
            self.confirm_discard_plugin_modal = false;
            self.active_modal = Some(id);
        }

        if let Some(pid) = self.active_modal.clone() {
            if let Some(meta) = self.runtime.plugins.get(&pid).map(|s| s.meta.clone()) {
                let mut open = true;
                let mut save_clicked = false;
                let mut reset_clicked = false;
                let keys = self.runtime.config.keys_for_plugin(&pid);
                let dank = self.dank.clone();
                dank.modal(
                    ctx,
                    shell.shell_rect,
                    ("dx11_modal", &pid),
                    Some(meta.icon),
                    &meta.name.to_uppercase(),
                    &mut open,
                    380.0,
                    |ui| {
                        for k in &keys {
                            if let Some(entry) = self.runtime.config.get_mut(k) {
                                dank.render_config_entry(ui, entry);
                                ui.add_space(5.0);
                            }
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                if dank.primary_button(ui, "Save").clicked() {
                                    save_clicked = true;
                                }
                                if dank.ghost_button(ui, "Reset").clicked() {
                                    reset_clicked = true;
                                }
                            });
                        });
                    },
                );
                if reset_clicked {
                    self.runtime.config.reset_plugin_defaults(&pid);
                    self.runtime
                        .notifications
                        .notify(NoticeKind::Ok, "Reset plugin config to defaults.");
                } else if save_clicked {
                    self.auto_save();
                    self.active_modal = None;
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
                        self.active_modal = None;
                        self.plugin_modal_snapshot.clear();
                    }
                }
            } else {
                self.active_modal = None;
                self.plugin_modal_snapshot.clear();
                self.confirm_discard_plugin_modal = false;
            }
        }

        if self.confirm_discard_plugin_modal && self.active_modal.is_some() {
            let mut prompt_open = true;
            let mut do_discard = false;
            let mut do_save = false;
            let mut do_cancel = false;
            let dank = self.dank.clone();
            dank.modal(
                ctx,
                shell.shell_rect,
                "dx11_confirm_discard_plugin_modal",
                Some(Icon::AlertTriangle),
                "UNSAVED CHANGES",
                &mut prompt_open,
                360.0,
                |ui| {
                    ui.label(
                        egui::RichText::new("Save configuration changes before closing?")
                            .font(body_font(12.0))
                            .color(dank.palette().frost),
                    );
                    ui.add_space(10.0);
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
                self.active_modal = None;
                self.plugin_modal_snapshot.clear();
            } else if do_discard {
                self.runtime
                    .config
                    .restore_snapshot(&self.plugin_modal_snapshot);
                self.confirm_discard_plugin_modal = false;
                self.active_modal = None;
                self.plugin_modal_snapshot.clear();
            } else if do_cancel || !prompt_open {
                self.confirm_discard_plugin_modal = false;
            }
        }

        if let Some(pending) = self.runtime.keybinds.pending_hover_bind().cloned() {
            match self
                .dank
                .hover_bind_confirm_modal(ctx, shell.shell_rect, &pending)
            {
                HoverBindDecision::Confirm => {
                    self.runtime.keybinds.confirm_hover_bind();
                    self.auto_save();
                }
                HoverBindDecision::Unbind => {
                    self.runtime.keybinds.unbind_pending_hover_target();
                    self.auto_save();
                }
                HoverBindDecision::Cancel => {
                    self.runtime.keybinds.cancel_hover_bind();
                }
                HoverBindDecision::None => {}
            }
        }

        self.dank.render_cursor_overlay(ctx);
    }
}

impl crate::host::OverlayHost for OverlayState {
    fn render(&mut self, ctx: &egui::Context, menu_open: bool) {
        OverlayState::render(self, ctx, menu_open)
    }
}
