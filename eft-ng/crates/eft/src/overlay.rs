use dank_ui::prelude::*;
use egui::{Align, Context, Id, Layout, Pos2, ScrollArea, Vec2};
use std::time::{Duration, Instant};

use crate::session::{Posture, posture};

const POSTURE_SETTLE: Duration = Duration::from_millis(150);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Features,
    Diagnostics,
    Config,
}

fn pvp_safe(id: &str) -> bool {
    matches!(id, "eft.fps" | "eft.esp")
}

pub struct EftOverlay {
    dank: DankUi,
    runtime: AppRuntime,
    storage: DankStorage,
    tab: Tab,
    active_modal: Option<String>,
    modal_snapshot: Vec<(String, ConfigValue)>,
    confirm_discard: bool,
    sidebar_kb: KeybindRegistry,
    show_watermark: bool,
    last_posture: Posture,
    last_change: Instant,
    settled: bool,
}

impl EftOverlay {
    pub fn new(ctx: &Context) -> Self {
        let mut dank = DankUi::new(Strain::OgKush);
        dank.style.background.kind = BackgroundKind::None;
        dank.init(ctx);

        let mut runtime = AppRuntime::new();
        crate::features::register(&mut runtime);

        let storage = DankStorage::with_root(crate::paths::data_dir());
        let profile = Self::profile_name(posture());
        if let Ok(true) = storage.load_profile(profile, &mut dank.style, &mut runtime) {
            dank.sync_style(ctx);
        }

        runtime.logs.ok("eft", "attached - Insert toggles");

        Self {
            dank,
            runtime,
            storage,
            tab: Tab::Features,
            active_modal: None,
            modal_snapshot: Vec::new(),
            confirm_discard: false,
            sidebar_kb: KeybindRegistry::new(),
            show_watermark: true,
            last_posture: posture(),
            last_change: Instant::now(),
            settled: true,
        }
    }

    fn profile_name(p: Posture) -> &'static str {
        match p {
            Posture::Pve => "pve",
            _ => "pvp",
        }
    }

    fn save(&self) {
        let _ = self.storage.save_profile(
            Self::profile_name(self.last_posture),
            &self.dank.style,
            &self.runtime,
        );
    }

    fn tick_posture(&mut self) -> bool {
        let now = posture();
        if now != self.last_posture {
            self.last_posture = now;
            self.last_change = Instant::now();
            self.settled = false;
            self.active_modal = None;
            self.confirm_discard = false;
            self.save();
        }
        if !self.settled && self.last_change.elapsed() >= POSTURE_SETTLE {
            self.settled = true;
        }
        self.settled
    }

    pub fn render(&mut self, ctx: &Context, menu_open: bool) {
        let dt = ctx.input(|i| i.unstable_dt).min(0.05);
        self.runtime.keybinds.suppress_hover_bind =
            !menu_open || self.active_modal.is_some() || self.confirm_discard;

        let was_capturing = self.runtime.keybinds.is_capturing_any();
        let triggers = self.runtime.tick(ctx, dt);
        let capture_done = was_capturing && !self.runtime.keybinds.is_capturing_any();
        let toggled = triggers.iter().any(|t| matches!(t.mode, KeybindMode::Toggle));
        if capture_done || toggled {
            self.save();
        }
        for t in &triggers {
            match t.id.as_str() {
                "nav.features" => self.tab = Tab::Features,
                "nav.diagnostics" => self.tab = Tab::Diagnostics,
                "nav.config" => self.tab = Tab::Config,
                _ => {}
            }
        }

        let settled = self.tick_posture();

        let label = match self.last_posture {
            Posture::Pve => "PVE",
            Posture::Pvp => "PVP",
            _ => "?",
        };
        if self.show_watermark {
            self.dank
                .watermark_pill(ctx, "EFT", "NG", label, Vec2::new(14.0, 14.0));
        }

        if settled {
            if let Some(slot) = self.runtime.plugins.get("eft.esp") {
                if slot.enabled {
                    // SAFETY: single-threaded within the egui frame; "eft.esp" is always `Esp`.
                    let esp = unsafe {
                        &*(slot.plugin.as_ref() as *const dyn DankPlugin
                            as *const crate::features::esp::Esp)
                    };
                    crate::features::esp::draw(ctx, esp);
                }
            }
        }

        if !menu_open || !settled {
            return;
        }

        let shell_cfg = ShellConfig {
            brand_white: "EFT".to_owned(),
            brand_accent: "NG".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            show_leaf: true,
            show_theme_switcher: true,
            show_minimize: false,
            show_close: true,
            confirm_close: false,
            resizable: true,
            sidebar_width: 56.0,
            footer_left: "read-only".to_owned(),
            footer_right: "Insert - Toggle".to_owned(),
            mode: ShellMode::Overlay {
                id: Id::new("eft_overlay_shell"),
                default_pos: Pos2::new(72.0, 72.0),
                size: Vec2::new(640.0, 480.0),
            },
        };

        let tabs = [
            SidebarTab {
                value: Tab::Features,
                bind_id: "nav.features",
                tooltip: "Features",
                icon: Icon::Sparkles,
            },
            SidebarTab {
                value: Tab::Diagnostics,
                bind_id: "nav.diagnostics",
                tooltip: "Diagnostics",
                icon: Icon::Slot(IconSlot::TabMonitor),
            },
            SidebarTab {
                value: Tab::Config,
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

        let pvp = self.last_posture == Posture::Pvp;
        let dank = self.dank.clone();
        let tab_snapshot = self.tab;
        let mut active_tab = self.tab;
        let toast = self.runtime.notifications.current().cloned();
        let mut open_modal: Option<String> = None;
        let mut next_strain = self.dank.style.strain;
        let mut strain_changed = false;
        let mut dirty = false;
        let mut capture: Option<String> = None;
        let mut clear: Option<String> = None;
        let mut hovered: Option<(String, String, String, KeybindMode)> = None;
        let sidebar_kb = &mut self.sidebar_kb;

        let shell = self.dank.window_shell(
            ctx,
            &shell_cfg,
            toast.as_ref(),
            |ui, _p| {
                dank.icon_sidebar(ui, sidebar_kb, "eft_sidebar", &mut active_tab, &tabs);
            },
            |ui, _p| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match tab_snapshot {
                        Tab::Features => {
                            let ids: Vec<&'static str> = self
                                .runtime
                                .plugins
                                .loaded()
                                .iter()
                                .map(|s| s.meta.id)
                                .filter(|id| !pvp || pvp_safe(id))
                                .collect();

                            if pvp {
                                ui.label(
                                    egui::RichText::new("PvP - visual set only")
                                        .font(data_font(11.0))
                                        .color(dank.palette().mute),
                                );
                                ui.add_space(6.0);
                            }

                            let mut run_id = None;
                            for pid in ids {
                                let kb = self
                                    .runtime
                                    .keybinds
                                    .key_of(pid)
                                    .map(|k| (k.name().to_uppercase(), true));
                                let Some(slot) = self.runtime.plugins.get_mut(pid) else {
                                    continue;
                                };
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
                                    hovered = Some((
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
                                    dirty = true;
                                }
                                if out.keybind_clicked {
                                    capture = Some(meta.id.to_owned());
                                }
                                if out.keybind_cleared {
                                    clear = Some(meta.id.to_owned());
                                }
                                if out.action_clicked {
                                    run_id = Some(meta.id.to_owned());
                                }
                                ui.add_space(5.0);
                            }

                            if let Some(id) = run_id {
                                self.runtime.with_plugin_ctx(|reg, pctx| {
                                    if let Some(s) = reg.get_mut(&id) {
                                        s.plugin.on_action(pctx);
                                    }
                                });
                            }
                        }
                        Tab::Diagnostics => {
                            dank.log_console(ui, "eft_logs", self.runtime.logs.iter(), 280.0);
                        }
                        Tab::Config => {
                            dank.toggle_row(
                                ui,
                                &mut self.show_watermark,
                                "Show Watermark",
                                Some("Pill stays visible with the menu closed."),
                            );
                            ui.add_space(8.0);
                            dank.section_box(ui, "Strain", |ui| {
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
                            ui.add_space(8.0);
                            if dank.primary_button(ui, "Save profile").clicked() {
                                dirty = true;
                            }
                        }
                    });
            },
        );

        self.tab = active_tab;
        if let Some(h) = hovered {
            self.runtime.keybinds.report_hovered(h.0, h.1, h.2, h.3);
        } else if let Some(h) = self.sidebar_kb.take_hovered_target() {
            self.runtime.keybinds.report_hovered(h.0, h.1, h.2, h.3);
        }
        if let Some(id) = capture {
            self.runtime.keybinds.start_capture(id);
        }
        if let Some(id) = clear {
            self.runtime.keybinds.set_key(&id, None);
            dirty = true;
        }
        if shell.close_clicked {
            dank::win32_input::set_menu_open(false);
        }
        if strain_changed {
            self.dank.style.strain = next_strain;
            self.dank.sync_style(ctx);
            dirty = true;
        }
        if dirty {
            self.save();
        }

        if let Some(id) = open_modal {
            self.modal_snapshot = self.runtime.config.snapshot_plugin(&id);
            self.confirm_discard = false;
            self.active_modal = Some(id);
        }

        self.render_modal(ctx, shell.shell_rect);

        if let Some(p) = self.runtime.keybinds.pending_hover_bind().cloned() {
            match self.dank.hover_bind_confirm_modal(ctx, shell.shell_rect, &p) {
                HoverBindDecision::Confirm => {
                    self.runtime.keybinds.confirm_hover_bind();
                    self.save();
                }
                HoverBindDecision::Unbind => {
                    self.runtime.keybinds.unbind_pending_hover_target();
                    self.save();
                }
                HoverBindDecision::Cancel => self.runtime.keybinds.cancel_hover_bind(),
                HoverBindDecision::None => {}
            }
        }

        self.dank.render_cursor_overlay(ctx);
    }

    fn render_modal(&mut self, ctx: &Context, bounds: egui::Rect) {
        let Some(pid) = self.active_modal.clone() else {
            return;
        };
        let Some(meta) = self.runtime.plugins.get(&pid).map(|s| s.meta.clone()) else {
            self.active_modal = None;
            return;
        };

        let mut open = true;
        let mut save = false;
        let mut reset = false;
        let keys = self.runtime.config.keys_for_plugin(&pid);
        let dank = self.dank.clone();

        dank.modal(
            ctx,
            bounds,
            ("eft_modal", &pid),
            Some(meta.icon),
            &meta.name.to_uppercase(),
            &mut open,
            380.0,
            |ui| {
                for k in &keys {
                    if let Some(e) = self.runtime.config.get_mut(k) {
                        dank.render_config_entry(ui, e);
                        ui.add_space(5.0);
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if dank.primary_button(ui, "Save").clicked() {
                            save = true;
                        }
                        if dank.ghost_button(ui, "Reset").clicked() {
                            reset = true;
                        }
                    });
                });
            },
        );

        if reset {
            self.runtime.config.reset_plugin_defaults(&pid);
            self.runtime
                .notifications
                .notify(NoticeKind::Ok, "Reset to defaults.");
        } else if save {
            self.save();
            self.active_modal = None;
            self.modal_snapshot.clear();
            self.confirm_discard = false;
        } else if !open {
            if self.runtime.config.is_plugin_dirty(&self.modal_snapshot) {
                self.confirm_discard = true;
            } else {
                self.active_modal = None;
                self.modal_snapshot.clear();
            }
        }

        if self.confirm_discard && self.active_modal.is_some() {
            let mut prompt = true;
            let (mut discard, mut keep) = (false, false);
            let dank = self.dank.clone();
            dank.modal(
                ctx,
                bounds,
                "eft_confirm_discard",
                Some(Icon::AlertTriangle),
                "UNSAVED CHANGES",
                &mut prompt,
                360.0,
                |ui| {
                    ui.label(
                        egui::RichText::new("Save changes before closing?")
                            .font(body_font(12.0))
                            .color(dank.palette().frost),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if dank.primary_button(ui, "Save").clicked() {
                                keep = true;
                            }
                            if dank.danger_button(ui, "Discard").clicked() {
                                discard = true;
                            }
                        });
                    });
                },
            );
            if keep {
                self.save();
                self.confirm_discard = false;
                self.active_modal = None;
                self.modal_snapshot.clear();
            } else if discard {
                self.runtime.config.restore_snapshot(&self.modal_snapshot);
                self.confirm_discard = false;
                self.active_modal = None;
                self.modal_snapshot.clear();
            } else if !prompt {
                self.confirm_discard = false;
            }
        }
    }
}

impl dank::host::OverlayHost for EftOverlay {
    fn render(&mut self, ctx: &Context, menu_open: bool) {
        EftOverlay::render(self, ctx, menu_open)
    }
}
