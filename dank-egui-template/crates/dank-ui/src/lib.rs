//! `dank-ui` — Modular, high-performance, backend-agnostic Rust / `egui` GUI Framework.
//!
//! Zero renderer lock-in: depends **only** on `egui`, so the exact same UI, plugins, keybinds,
//! configs, background layers, and pre-app splash screen run identically in:
//! - Frameless transparent standalone `eframe` apps (`ShellMode::Standalone`)
//! - Internal DXGI D3D11 / D3D12 SwapChain game overlays (`ShellMode::Overlay`)
//! - Discord bot dashboards, hardware/diagnostic utilities, or any custom `egui` host

pub mod background;
pub mod framework;
pub mod icon_browser;
pub mod icons;
pub mod leaf;
pub mod overlay;
pub mod shell;
pub mod theme;
pub mod widgets;

use egui::{Color32, Context, Rect, Response, Ui};

pub use background::{
    BackgroundConfig, BackgroundKind, BackgroundRenderer, ImageFit, paint_background_layer,
};
pub use framework::{
    AppRuntime, BootStep, ConfigEntry, ConfigStore, ConfigValue, DankPlugin, DankStorage, EventBus,
    FooterNotification, GlobalHotkeyManager, KeybindEntry, KeybindMode, KeybindRegistry,
    KeybindTrigger, LoadedPlugin, LogBuffer, LogEntry, NotificationManager, PendingHoverBind,
    PluginContext, PluginFactory, PluginKind, PluginMeta, PluginRegistry, SearchHit,
    SearchIndexEntry, SearchTarget, apply_profile_text, egui_key_to_vk, fuzzy_score,
    serialize_profile,
};
pub use icon_browser::{
    DUO_OFFSET, FaIconMeta, FontPackEntry, FontPackRegistry, IconBrowserOutput, IconBrowserState,
    PackGlyphIndex, icon_browser_modal, parse_fa_names_cache, parse_ttf_pua_cmap,
};
pub use icons::{
    BUNDLED_ICON_PACKS, Icon, IconSlot, IconSpec, IconTheme, PACK_DUOTONE, PACK_SOLID, paint_icon,
    paint_icon_glow, paint_icon_glow_themed, paint_icon_spec, paint_icon_themed,
    paint_rotated_chevron,
};
pub use leaf::{leaf_widget, paint_leaf, paint_leaf_rotated, rasterize_leaf_icon};
#[cfg(feature = "png-loader")]
pub use overlay::load_png_texture;
pub use overlay::{
    HoverBindDecision, SplashStyle, SplashVisual, hover_bind_confirm_modal, loading_overlay, modal,
    paint_rotated_image, standalone_splash,
};
pub use shell::{
    ShellConfig, ShellMode, ShellOutput, request_window_resize, show_window_shell,
};
pub use theme::{
    FONT_BOLD, FONT_DATA, FONT_DISPLAY, FONT_FA_DUOTONE, FONT_FA_SOLID, GlowConfig, Palette,
    RoundingConfig, Strain, StyleConfig, apply_style_config, base_font_definitions, body_font,
    bold_font, brighten, data_font, display_font, fa_duotone_font, fa_solid_font, hex,
    install_fonts, mix, tokens, with_alpha,
};
pub use widgets::{
    FeatureCardOutput, FeatureControl, NoticeKind, SidebarTab, StatusKind, attach_hover_bind, card,
    check_row, chrome_icon_button, collapsible_category, color_row, combo_row, danger_button,
    divider, feature_card, ghost_button, ghost_button_ex, ghost_button_icon, global_search_input,
    icon_sidebar, log_console, paint_focus_highlight, paint_shell_frame, pill_button_icon,
    primary_button, primary_button_ex, primary_button_icon, progress_bar, readiness_ring,
    render_config_entry, render_cursor_overlay, section_box, slider_row, status_badge, tag,
    text_input, theme_swatch_bar, theme_swatch_bar_rounding, toggle_row, toggle_switch,
    watermark_pill,
};

/// Convenient re-export bundle: `use dank_ui::prelude::*;`
pub mod prelude {
    pub use crate::{
        AppRuntime, BUNDLED_ICON_PACKS, BackgroundConfig, BackgroundKind, ConfigEntry, ConfigStore,
        ConfigValue, DankPlugin, DankStorage, DankUi, FeatureCardOutput, FeatureControl,
        FontPackRegistry, GlobalHotkeyManager, GlowConfig, HoverBindDecision, Icon, IconBrowserOutput,
        IconBrowserState, IconSlot, IconSpec, IconTheme, ImageFit, KeybindMode, KeybindRegistry,
        NoticeKind, PACK_DUOTONE, PACK_SOLID, Palette, PendingHoverBind, PluginContext, PluginKind,
        PluginMeta, PluginRegistry, RoundingConfig, SearchHit, SearchIndexEntry, SearchTarget,
        ShellConfig, ShellMode, ShellOutput, SidebarTab, SplashStyle, SplashVisual, StatusKind,
        Strain, StyleConfig, attach_hover_bind, body_font, bold_font, data_font, display_font,
        icon_browser_modal, paint_focus_highlight, paint_icon_spec, paint_icon_themed,
        rasterize_leaf_icon, request_window_resize, tokens,
    };
}

/// Stateful, high-performance facade over `dank-ui`.
#[derive(Debug, Clone)]
pub struct DankUi {
    pub style: StyleConfig,
    last_applied: Option<StyleConfig>,
    fonts_installed: bool,
}

impl Default for DankUi {
    fn default() -> Self {
        Self::new(Strain::OgKush)
    }
}

impl DankUi {
    pub fn new(strain: Strain) -> Self {
        let mut style = StyleConfig::default();
        style.strain = strain;
        Self {
            style,
            last_applied: None,
            fonts_installed: false,
        }
    }

    #[inline]
    pub fn palette(&self) -> Palette {
        self.style.resolved_palette()
    }

    /// Installs fonts and syncs `StyleConfig` only when mutated (zero unnecessary style cloning!).
    pub fn init(&mut self, ctx: &Context) {
        if !self.fonts_installed {
            install_fonts(ctx);
            self.fonts_installed = true;
        }
        self.sync_style(ctx);
    }

    /// Re-applies egui visuals ONLY when [`StyleConfig`] actually changed.
    pub fn sync_style(&mut self, ctx: &Context) {
        if self.last_applied.as_ref() != Some(&self.style) {
            apply_style_config(ctx, &self.style);
            self.last_applied = Some(self.style.clone());
        }
    }

    /// Renders the pre-app animated Splash Screen BEFORE the main shell appears.
    #[allow(clippy::too_many_arguments)]
    pub fn standalone_splash(
        &mut self,
        ctx: &Context,
        splash_style: SplashStyle,
        visual: SplashVisual,
        brand_white: &str,
        brand_accent: &str,
        step_label: &str,
        progress: f32,
        fade_in: f32,
        fade_out: f32,
    ) {
        self.init(ctx);
        standalone_splash(
            ctx,
            self.palette(),
            &self.style,
            splash_style,
            visual,
            brand_white,
            brand_accent,
            step_label,
            progress,
            fade_in,
            fade_out,
        );
    }

    pub fn hover_bind_confirm_modal(
        &self,
        ctx: &Context,
        bounds: Rect,
        pending: &PendingHoverBind,
    ) -> HoverBindDecision {
        hover_bind_confirm_modal(ctx, self.palette(), &self.style, bounds, pending)
    }

    /// Renders the unified `.dank-win-shell` (sidebar, BackgroundLayer, footer toast, 8-way resize).
    pub fn window_shell(
        &mut self,
        ctx: &Context,
        config: &ShellConfig,
        notification: Option<&FooterNotification>,
        sidebar: impl FnOnce(&mut Ui, Palette),
        body: impl FnOnce(&mut Ui, Palette),
    ) -> ShellOutput {
        self.init(ctx);
        let out = show_window_shell(ctx, &mut self.style, config, notification, sidebar, body);
        if out.theme_changed {
            self.sync_style(ctx);
        }
        out
    }

    // --- Ergonomic widget shortcuts ---

    pub fn primary_button(&self, ui: &mut Ui, label: &str) -> Response {
        primary_button(ui, self.palette(), &self.style, label)
    }

    pub fn primary_button_icon(&self, ui: &mut Ui, icon: Icon, label: &str) -> Response {
        primary_button_icon(ui, self.palette(), &self.style, icon, label)
    }

    pub fn ghost_button(&self, ui: &mut Ui, label: &str) -> Response {
        ghost_button(ui, self.palette(), &self.style, label)
    }

    pub fn ghost_button_icon(
        &self,
        ui: &mut Ui,
        icon: Icon,
        icon_color: Option<Color32>,
        label: &str,
    ) -> Response {
        ghost_button_icon(ui, self.palette(), &self.style, icon, icon_color, label)
    }

    pub fn danger_button(&self, ui: &mut Ui, label: &str) -> Response {
        danger_button(ui, self.palette(), &self.style, label)
    }

    pub fn icon_sidebar<T: Copy + PartialEq>(
        &self,
        ui: &mut Ui,
        keybinds: &mut KeybindRegistry,
        id_salt: impl std::hash::Hash,
        active: &mut T,
        tabs: &[SidebarTab<'_, T>],
    ) -> bool {
        icon_sidebar(ui, self.palette(), &self.style, keybinds, id_salt, active, tabs)
    }

    pub fn card<R>(
        &self,
        ui: &mut Ui,
        id_salt: impl std::hash::Hash,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> (Response, R) {
        card(ui, self.palette(), &self.style, id_salt, add_contents)
    }

    pub fn section_box<R>(
        &self,
        ui: &mut Ui,
        title: &str,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        section_box(ui, self.palette(), &self.style, title, add_contents)
    }

    pub fn readiness_ring(&self, ui: &mut Ui, fraction: f32, size: f32) {
        readiness_ring(ui, self.palette(), &self.style, fraction, size);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn check_row(
        &self,
        ui: &mut Ui,
        index: usize,
        icon: Icon,
        title: &str,
        detail: &str,
        status: StatusKind,
        status_label: &str,
        action_label: &str,
    ) -> bool {
        check_row(
            ui,
            self.palette(),
            &self.style,
            index,
            icon,
            title,
            detail,
            status,
            status_label,
            action_label,
        )
    }

    pub fn toggle_row(
        &self,
        ui: &mut Ui,
        value: &mut bool,
        title: &str,
        subtitle: Option<&str>,
    ) -> Response {
        toggle_row(ui, self.palette(), &self.style, value, title, subtitle)
    }

    pub fn slider_row(
        &self,
        ui: &mut Ui,
        value: &mut f32,
        range: std::ops::RangeInclusive<f32>,
        label: &str,
        suffix: &str,
    ) -> Response {
        slider_row(ui, self.palette(), &self.style, value, range, label, suffix)
    }

    pub fn text_input(
        &self,
        ui: &mut Ui,
        value: &mut String,
        label: &str,
        placeholder: &str,
        password: bool,
    ) -> Response {
        text_input(
            ui,
            self.palette(),
            &self.style,
            value,
            label,
            placeholder,
            password,
        )
    }

    pub fn combo_row<T: Copy + PartialEq>(
        &self,
        ui: &mut Ui,
        id_salt: impl std::hash::Hash,
        label: &str,
        selected: &mut T,
        options: &[(T, &str)],
    ) -> bool {
        combo_row(
            ui,
            self.palette(),
            &self.style,
            id_salt,
            label,
            selected,
            options,
        )
    }

    pub fn color_row(&self, ui: &mut Ui, label: &str, color: &mut Color32) -> bool {
        color_row(ui, self.palette(), &self.style, label, color)
    }

    pub fn render_config_entry(&self, ui: &mut Ui, entry: &mut ConfigEntry) -> bool {
        render_config_entry(ui, self.palette(), &self.style, entry)
    }

    pub fn status_badge(&self, ui: &mut Ui, kind: StatusKind, text: &str) {
        status_badge(ui, self.palette(), &self.style, kind, text);
    }

    pub fn tag(&self, ui: &mut Ui, text: &str, accent: bool) {
        tag(ui, self.palette(), &self.style, text, accent);
    }

    pub fn progress_bar(&self, ui: &mut Ui, fraction: f32, label: Option<&str>) {
        progress_bar(ui, self.palette(), &self.style, fraction, label);
    }

    pub fn divider(&self, ui: &mut Ui) {
        divider(ui, self.palette());
    }

    pub fn collapsible_category(
        &self,
        ui: &mut Ui,
        id_salt: impl std::hash::Hash,
        title: &str,
        collapsed: &mut bool,
        count: Option<usize>,
    ) -> bool {
        collapsible_category(
            ui,
            self.palette(),
            &self.style,
            id_salt,
            title,
            collapsed,
            count,
        )
    }

    pub fn global_search_input(&self, ui: &mut Ui, query: &mut String, hint: &str) {
        global_search_input(ui, self.palette(), &self.style, query, hint);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn feature_card(
        &self,
        ui: &mut Ui,
        id_salt: &str,
        icon: Option<Icon>,
        title: &str,
        description: &str,
        favorite: Option<&mut bool>,
        keybind_label: Option<(&str, bool)>,
        control: FeatureControl<'_>,
    ) -> FeatureCardOutput {
        feature_card(
            ui,
            self.palette(),
            &self.style,
            id_salt,
            icon,
            title,
            description,
            favorite,
            keybind_label,
            control,
        )
    }

    pub fn log_console<'a>(
        &self,
        ui: &mut Ui,
        id_salt: impl std::hash::Hash,
        entries: impl Iterator<Item = &'a LogEntry>,
        max_height: f32,
    ) {
        log_console(ui, self.palette(), &self.style, id_salt, entries, max_height);
    }

    pub fn watermark_pill(
        &self,
        ctx: &Context,
        brand_white: &str,
        brand_accent: &str,
        status_text: &str,
        offset: egui::Vec2,
    ) {
        watermark_pill(
            ctx,
            self.palette(),
            &self.style,
            brand_white,
            brand_accent,
            status_text,
            offset,
        );
    }

    pub fn render_cursor_overlay(&self, ctx: &Context) {
        render_cursor_overlay(ctx, self.palette());
    }

    #[allow(clippy::too_many_arguments)]
    pub fn modal(
        &self,
        ctx: &Context,
        bounds: Rect,
        id_salt: impl std::hash::Hash,
        icon: Option<Icon>,
        title: &str,
        open: &mut bool,
        width: f32,
        content: impl FnOnce(&mut Ui),
    ) {
        modal(
            ctx,
            self.palette(),
            &self.style,
            bounds,
            id_salt,
            icon,
            title,
            open,
            width,
            content,
        );
    }

    pub fn loading_overlay(
        &self,
        ctx: &Context,
        bounds: Rect,
        title: &str,
        step_detail: &str,
        progress: Option<f32>,
        can_cancel: bool,
    ) -> bool {
        loading_overlay(
            ctx,
            self.palette(),
            &self.style,
            bounds,
            title,
            step_detail,
            progress,
            can_cancel,
        )
    }
}
