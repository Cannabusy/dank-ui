use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow,
    Stroke, Visuals,
};
use std::sync::Arc;

/// Custom font family names registered by [`install_fonts`].
pub const FONT_DISPLAY: &str = "dank_display";
pub const FONT_BOLD: &str = "dank_bold";
pub const FONT_DATA: &str = "dank_data";
pub const FONT_FA_DUOTONE: &str = "dank_fa_duotone";
pub const FONT_FA_SOLID: &str = "dank_fa_solid";

/// The 5 built-in strain themes shared by `dank-loader-tauri` and `dank-eft-src`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Strain {
    #[default]
    OgKush,
    PurpleHaze,
    BlueDream,
    SourDiesel,
    NorthernLights,
}

impl Strain {
    pub const ALL: [Strain; 5] = [
        Strain::OgKush,
        Strain::PurpleHaze,
        Strain::BlueDream,
        Strain::SourDiesel,
        Strain::NorthernLights,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Strain::OgKush => "OG Kush",
            Strain::PurpleHaze => "Purple Haze",
            Strain::BlueDream => "Blue Dream",
            Strain::SourDiesel => "Sour Diesel",
            Strain::NorthernLights => "Northern Lights",
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Strain::OgKush => "og",
            Strain::PurpleHaze => "haze",
            Strain::BlueDream => "dream",
            Strain::SourDiesel => "diesel",
            Strain::NorthernLights => "lights",
        }
    }

    pub fn from_id(id: &str) -> Self {
        match id {
            "haze" => Strain::PurpleHaze,
            "dream" => Strain::BlueDream,
            "diesel" => Strain::SourDiesel,
            "lights" => Strain::NorthernLights,
            _ => Strain::OgKush,
        }
    }

    pub const fn palette(self) -> Palette {
        match self {
            Strain::OgKush => Palette {
                bg: hex(0x06, 0x0a, 0x05),
                panel: hex(0x0c, 0x13, 0x09),
                panel_2: hex(0x12, 0x1c, 0x0e),
                line: hex(0x22, 0x33, 0x1a),
                kush: hex(0x8c, 0xff, 0x3a),
                haze: hex(0xb5, 0x7c, 0xff),
                resin: hex(0xff, 0xb0, 0x2e),
                ember: hex(0xff, 0x5a, 0x2a),
                frost: hex(0xea, 0xf6, 0xe0),
                mute: hex(0x86, 0x99, 0x7a),
                soft: hex(0xb9, 0xc9, 0xad),
                ink: hex(0x08, 0x11, 0x04),
                accent_blue: hex(0x5f, 0xd4, 0xff),
            },
            Strain::PurpleHaze => Palette {
                bg: hex(0x09, 0x06, 0x0f),
                panel: hex(0x12, 0x0c, 0x1a),
                panel_2: hex(0x1a, 0x12, 0x26),
                line: hex(0x2d, 0x21, 0x42),
                kush: hex(0xc3, 0x8b, 0xff),
                haze: hex(0xff, 0x6f, 0xd8),
                resin: hex(0xff, 0xd1, 0x66),
                ember: hex(0xff, 0x5a, 0x2a),
                frost: hex(0xf2, 0xeb, 0xff),
                mute: hex(0x9a, 0x89, 0xb0),
                soft: hex(0xcb, 0xbd, 0xe0),
                ink: hex(0x13, 0x08, 0x1f),
                accent_blue: hex(0x5f, 0xd4, 0xff),
            },
            Strain::BlueDream => Palette {
                bg: hex(0x04, 0x08, 0x0d),
                panel: hex(0x0a, 0x12, 0x1a),
                panel_2: hex(0x10, 0x1b, 0x26),
                line: hex(0x1c, 0x2d, 0x3d),
                kush: hex(0x5f, 0xd4, 0xff),
                haze: hex(0x9d, 0xff, 0x7a),
                resin: hex(0xff, 0xe0, 0x66),
                ember: hex(0xff, 0x5a, 0x2a),
                frost: hex(0xe8, 0xf4, 0xfc),
                mute: hex(0x7f, 0x97, 0xaa),
                soft: hex(0xb6, 0xca, 0xd8),
                ink: hex(0x04, 0x10, 0x19),
                accent_blue: hex(0x5f, 0xd4, 0xff),
            },
            Strain::SourDiesel => Palette {
                bg: hex(0x0b, 0x09, 0x04),
                panel: hex(0x15, 0x11, 0x0a),
                panel_2: hex(0x1d, 0x17, 0x0d),
                line: hex(0x35, 0x2a, 0x19),
                kush: hex(0xff, 0xd2, 0x3a),
                haze: hex(0xff, 0x6a, 0x3d),
                resin: hex(0xb8, 0xff, 0x5a),
                ember: hex(0xff, 0x5a, 0x2a),
                frost: hex(0xfa, 0xf3, 0xe0),
                mute: hex(0xa6, 0x98, 0x78),
                soft: hex(0xd8, 0xcc, 0xae),
                ink: hex(0x1a, 0x13, 0x02),
                accent_blue: hex(0x5f, 0xd4, 0xff),
            },
            Strain::NorthernLights => Palette {
                bg: hex(0x03, 0x09, 0x0a),
                panel: hex(0x09, 0x13, 0x14),
                panel_2: hex(0x0f, 0x1c, 0x1d),
                line: hex(0x1b, 0x31, 0x33),
                kush: hex(0x4d, 0xff, 0xc3),
                haze: hex(0xff, 0x7a, 0xd9),
                resin: hex(0x9a, 0x8c, 0xff),
                ember: hex(0xff, 0x5a, 0x2a),
                frost: hex(0xe6, 0xfa, 0xf5),
                mute: hex(0x7e, 0xa2, 0x9c),
                soft: hex(0xb9, 0xd8, 0xd2),
                ink: hex(0x03, 0x14, 0x0e),
                accent_blue: hex(0x5f, 0xd4, 0xff),
            },
        }
    }
}

/// Semantic color tokens matching `dank-loader-tauri` and `dank-eft-src`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub panel_2: Color32,
    pub line: Color32,
    pub kush: Color32,
    pub haze: Color32,
    pub resin: Color32,
    pub ember: Color32,
    pub frost: Color32,
    pub mute: Color32,
    pub soft: Color32,
    pub ink: Color32,
    pub accent_blue: Color32,
}

impl Palette {
    pub fn shell_border(&self) -> Color32 {
        mix(self.line, self.kush, 0.08)
    }

    pub fn card_hover_border(&self) -> Color32 {
        mix(self.line, self.kush, 0.60)
    }

    pub fn scroll_thumb(&self) -> Color32 {
        mix(self.line, self.kush, 0.55)
    }
}

/// Per-element configurable neon glow & shadow settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlowConfig {
    /// Master toggle for all neon glow effects.
    pub enabled: bool,
    /// Outer window shell neon glow blur (`0..=16`, clamped safely inside viewport shadow margin).
    pub shell_blur: u8,
    /// Outer window shell neon glow alpha (`0.0..=0.35`).
    pub shell_intensity: f32,
    /// Subtle ambient drop shadow opacity (`0.0..=0.50`).
    pub shell_shadow_alpha: f32,
    /// Primary button neon bloom blur (`0..=18`).
    pub button_blur: u8,
    /// Primary button neon bloom intensity (`0.0..=0.45`).
    pub button_intensity: f32,
    /// Toggle switch neon bloom blur (`0..=14`).
    pub toggle_blur: u8,
    /// Toggle switch neon bloom intensity (`0.0..=0.40`).
    pub toggle_intensity: f32,
    /// Active/hovered icon neon bloom blur (`0..=14`).
    pub icon_blur: u8,
    /// Active/hovered icon neon bloom intensity (`0.0..=0.40`).
    pub icon_intensity: f32,
    /// Card hover neon glow blur (`0..=16`).
    pub card_blur: u8,
    /// Card hover neon glow intensity (`0.0..=0.30`).
    pub card_intensity: f32,
}

impl Default for GlowConfig {
    fn default() -> Self {
        Self::subtle()
    }
}

impl GlowConfig {
    /// Tight, crisp default with zero corner blow-out.
    pub const fn subtle() -> Self {
        Self {
            enabled: true,
            shell_blur: 9,
            shell_intensity: 0.08,
            shell_shadow_alpha: 0.22,
            button_blur: 9,
            button_intensity: 0.16,
            toggle_blur: 8,
            toggle_intensity: 0.20,
            icon_blur: 8,
            icon_intensity: 0.18,
            card_blur: 9,
            card_intensity: 0.08,
        }
    }

    pub const fn balanced() -> Self {
        Self {
            enabled: true,
            shell_blur: 12,
            shell_intensity: 0.12,
            shell_shadow_alpha: 0.28,
            button_blur: 12,
            button_intensity: 0.22,
            toggle_blur: 10,
            toggle_intensity: 0.26,
            icon_blur: 10,
            icon_intensity: 0.24,
            card_blur: 12,
            card_intensity: 0.12,
        }
    }

    pub const fn neon() -> Self {
        Self {
            enabled: true,
            shell_blur: 15,
            shell_intensity: 0.18,
            shell_shadow_alpha: 0.32,
            button_blur: 15,
            button_intensity: 0.30,
            toggle_blur: 12,
            toggle_intensity: 0.34,
            icon_blur: 12,
            icon_intensity: 0.30,
            card_blur: 14,
            card_intensity: 0.16,
        }
    }

    pub const fn off() -> Self {
        Self {
            enabled: false,
            shell_blur: 0,
            shell_intensity: 0.0,
            shell_shadow_alpha: 0.16,
            button_blur: 0,
            button_intensity: 0.0,
            toggle_blur: 0,
            toggle_intensity: 0.0,
            icon_blur: 0,
            icon_intensity: 0.0,
            card_blur: 0,
            card_intensity: 0.0,
        }
    }
}

/// Global rounding controller (`0` = pure razor-sharp square GUI, `16..=24` = rounded modern GUI).
///
/// Every widget in `dank-ui` derives its corner radius from this struct so borders, glows,
/// panels, cards, inputs, buttons, and modals always match with 100% geometric alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoundingConfig {
    /// Master rounding (`0..=24`). Setting this to `0` makes the ENTIRE GUI cleanly square.
    pub global: u8,
    /// Whether buttons/badges/tabs use full pill caps when `global > 0`.
    pub pill_controls: bool,
}

impl Default for RoundingConfig {
    fn default() -> Self {
        Self {
            global: 14,
            pill_controls: true,
        }
    }
}

impl RoundingConfig {
    pub const fn square() -> Self {
        Self {
            global: 0,
            pill_controls: false,
        }
    }

    pub const fn sharp() -> Self {
        Self {
            global: 6,
            pill_controls: false,
        }
    }

    pub const fn rounded() -> Self {
        Self {
            global: 14,
            pill_controls: true,
        }
    }

    pub const fn pill() -> Self {
        Self {
            global: 20,
            pill_controls: true,
        }
    }

    #[inline]
    pub const fn shell(&self) -> u8 {
        self.global
    }

    #[inline]
    pub fn card(&self) -> u8 {
        if self.global == 0 {
            0
        } else {
            ((self.global as f32) * 0.65).round().clamp(2.0, 16.0) as u8
        }
    }

    #[inline]
    pub fn input(&self) -> u8 {
        if self.global == 0 {
            0
        } else {
            ((self.global as f32) * 0.55).round().clamp(2.0, 12.0) as u8
        }
    }

    #[inline]
    pub fn control(&self, height: f32) -> u8 {
        if self.global == 0 {
            0
        } else if self.pill_controls {
            (height * 0.5).round().min(255.0) as u8
        } else {
            ((self.global as f32) * 0.50).round().clamp(2.0, 12.0) as u8
        }
    }

    #[inline]
    pub fn shell_cr(&self) -> CornerRadius {
        CornerRadius::same(self.shell())
    }

    #[inline]
    pub fn card_cr(&self) -> CornerRadius {
        CornerRadius::same(self.card())
    }

    #[inline]
    pub fn input_cr(&self) -> CornerRadius {
        CornerRadius::same(self.input())
    }

    #[inline]
    pub fn control_cr(&self, height: f32) -> CornerRadius {
        CornerRadius::same(self.control(height))
    }
}

/// Complete live-editable visual style configuration for any `dank-ui` application.
#[derive(Debug, Clone, PartialEq)]
pub struct StyleConfig {
    pub strain: Strain,
    /// Optional custom color overrides on top of the active `strain` palette.
    pub custom_kush: Option<Color32>,
    pub custom_haze: Option<Color32>,
    pub custom_panel: Option<Color32>,
    pub custom_panel_2: Option<Color32>,
    pub custom_line: Option<Color32>,
    pub glow: GlowConfig,
    pub rounding: RoundingConfig,
    /// Global animation duration in seconds (`0.05..=0.35`).
    pub anim_speed: f32,
    /// Enable ambient idle animations (e.g. titlebar leaf sway). Disabling saves GPU/CPU.
    pub ambient_animations: bool,
    /// Background layer effect rendered cleanly inside the shell body.
    pub background: crate::background::BackgroundConfig,
    /// Per-slot configurable FontAwesome Pro icons & dynamically loaded FontViewer packs.
    pub icons: crate::icons::IconTheme,
}

impl Default for StyleConfig {
    fn default() -> Self {
        Self {
            strain: Strain::OgKush,
            custom_kush: None,
            custom_haze: None,
            custom_panel: None,
            custom_panel_2: None,
            custom_line: None,
            glow: GlowConfig::off(),
            rounding: RoundingConfig::default(),
            anim_speed: 0.16,
            ambient_animations: false,
            background: crate::background::BackgroundConfig::default(),
            icons: crate::icons::IconTheme::default(),
        }
    }
}

impl StyleConfig {
    /// Resolves the final [`Palette`] after applying any custom color overrides.
    pub fn resolved_palette(&self) -> Palette {
        let mut p = self.strain.palette();
        if let Some(c) = self.custom_kush {
            p.kush = c;
        }
        if let Some(c) = self.custom_haze {
            p.haze = c;
        }
        if let Some(c) = self.custom_panel {
            p.panel = c;
        }
        if let Some(c) = self.custom_panel_2 {
            p.panel_2 = c;
        }
        if let Some(c) = self.custom_line {
            p.line = c;
        }
        p
    }

    /// Clears custom color overrides back to the base strain palette.
    pub fn reset_custom_colors(&mut self) {
        self.custom_kush = None;
        self.custom_haze = None;
        self.custom_panel = None;
        self.custom_panel_2 = None;
        self.custom_line = None;
    }

    /// Generates a copy-pasteable Rust snippet representing these exact style defaults.
    pub fn to_rust_snippet(&self) -> String {
        format!(
            "StyleConfig {{\n\
             \x20   strain: Strain::{:?},\n\
             \x20   rounding: RoundingConfig {{ global: {}, pill_controls: {} }},\n\
             \x20   glow: GlowConfig {{\n\
             \x20       enabled: {},\n\
             \x20       shell_blur: {}, shell_intensity: {:.2},\n\
             \x20       button_blur: {}, button_intensity: {:.2},\n\
             \x20       toggle_blur: {}, toggle_intensity: {:.2},\n\
             \x20       icon_blur: {}, icon_intensity: {:.2},\n\
             \x20       card_blur: {}, card_intensity: {:.2},\n\
             \x20       shell_shadow_alpha: {:.2},\n\
             \x20   }},\n\
             \x20   anim_speed: {:.2},\n\
             \x20   ambient_animations: {},\n\
             \x20   ..Default::default()\n\
             }}",
            self.strain,
            self.rounding.global,
            self.rounding.pill_controls,
            self.glow.enabled,
            self.glow.shell_blur,
            self.glow.shell_intensity,
            self.glow.button_blur,
            self.glow.button_intensity,
            self.glow.toggle_blur,
            self.glow.toggle_intensity,
            self.glow.icon_blur,
            self.glow.icon_intensity,
            self.glow.card_blur,
            self.glow.card_intensity,
            self.glow.shell_shadow_alpha,
            self.anim_speed,
            self.ambient_animations,
        )
    }
}

/// Spacing tokens.
pub mod tokens {
    pub const PAD_X: f32 = 16.0;
    pub const PAD_Y: f32 = 10.0;
    pub const CARD_GAP: f32 = 6.0;
    pub const ITEM_GAP: f32 = 5.0;
    /// Transparent shadow margin around the shell in Standalone mode (always >= max shell_blur).
    pub const VIEWPORT_MARGIN: i8 = 18;
}

pub const fn hex(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        lerp(a.r(), b.r()),
        lerp(a.g(), b.g()),
        lerp(a.b(), b.b()),
        lerp(a.a(), b.a()),
    )
}

pub fn with_alpha(c: Color32, alpha: f32) -> Color32 {
    let a = ((c.a() as f32) * alpha.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub fn brighten(c: Color32, factor: f32) -> Color32 {
    let scale = |v: u8| -> u8 { ((v as f32) * factor).clamp(0.0, 255.0).round() as u8 };
    Color32::from_rgba_unmultiplied(scale(c.r()), scale(c.g()), scale(c.b()), c.a())
}

pub fn display_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_DISPLAY.into()))
}

/// Clean medium-weight label font (intentionally NOT heavy bold — avoids fuzziness on small UI text).
pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn body_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn data_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_DATA.into()))
}

pub fn fa_duotone_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_FA_DUOTONE.into()))
}

pub fn fa_solid_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_FA_SOLID.into()))
}

#[cfg(feature = "bundled-fonts")]
pub(crate) const BUNDLED_FA_DUOTONE_BYTES: &[u8] =
    include_bytes!("../assets/fonts/fa-duotone-900.duofix.ttf");

#[cfg(feature = "bundled-fonts")]
pub(crate) const BUNDLED_FA_SOLID_BYTES: &[u8] =
    include_bytes!("../assets/fonts/fa-solid-900.ttf");

/// Builds the canonical base [`FontDefinitions`] (`NotoSans-Medium`, `Bungee-Regular`,
/// `fa-duotone-900.duofix`, and `fa-solid-900`). Fully self-contained with zero external files.
pub fn base_font_definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();

    #[cfg(feature = "bundled-fonts")]
    {
        fonts.font_data.insert(
            "noto_medium".to_owned(),
            Arc::new(FontData::from_static(include_bytes!(
                "../assets/fonts/NotoSans-Medium.ttf"
            ))),
        );
        fonts.font_data.insert(
            "bungee".to_owned(),
            Arc::new(FontData::from_static(include_bytes!(
                "../assets/fonts/Bungee-Regular.ttf"
            ))),
        );
        fonts.font_data.insert(
            "fa_duotone".to_owned(),
            Arc::new(FontData::from_static(BUNDLED_FA_DUOTONE_BYTES)),
        );
        fonts.font_data.insert(
            "fa_solid".to_owned(),
            Arc::new(FontData::from_static(BUNDLED_FA_SOLID_BYTES)),
        );

        // Clean crisp medium weight everywhere (no fuzzy bold!)
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "noto_medium".to_owned());

        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "noto_medium".to_owned());

        fonts.families.insert(
            FontFamily::Name(FONT_DISPLAY.into()),
            vec!["bungee".to_owned(), "noto_medium".to_owned()],
        );
        fonts.families.insert(
            FontFamily::Name(FONT_BOLD.into()),
            vec!["noto_medium".to_owned()],
        );
        fonts.families.insert(
            FontFamily::Name(FONT_DATA.into()),
            vec!["noto_medium".to_owned()],
        );
        fonts.families.insert(
            FontFamily::Name(FONT_FA_DUOTONE.into()),
            vec!["fa_duotone".to_owned(), "fa_solid".to_owned()],
        );
        fonts.families.insert(
            FontFamily::Name(FONT_FA_SOLID.into()),
            vec!["fa_solid".to_owned(), "fa_duotone".to_owned()],
        );
    }

    #[cfg(not(feature = "bundled-fonts"))]
    {
        let prop = fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
        let mono = fonts
            .families
            .get(&FontFamily::Monospace)
            .cloned()
            .unwrap_or_default();
        fonts
            .families
            .insert(FontFamily::Name(FONT_DISPLAY.into()), prop.clone());
        fonts
            .families
            .insert(FontFamily::Name(FONT_BOLD.into()), prop.clone());
        fonts
            .families
            .insert(FontFamily::Name(FONT_DATA.into()), mono);
        fonts
            .families
            .insert(FontFamily::Name(FONT_FA_DUOTONE.into()), prop.clone());
        fonts
            .families
            .insert(FontFamily::Name(FONT_FA_SOLID.into()), prop);
    }

    fonts
}

/// Installs bundled `NotoSans-Medium`, `Bungee-Regular`, `fa-duotone-900.duofix`, and `fa-solid-900` into `ctx`.
pub fn install_fonts(ctx: &Context) {
    ctx.set_fonts(base_font_definitions());
}

/// Applies `StyleConfig` (resolved palette, global rounding, scrollbars, animations, and non-selectable labels) to `ctx`.
pub fn apply_style_config(ctx: &Context, cfg: &StyleConfig) {
    let p = cfg.resolved_palette();
    let r = cfg.rounding;

    let mut style = (*ctx.style()).clone();

    style.text_styles = [
        (
            egui::TextStyle::Heading,
            FontId::new(17.5, FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Body,
            FontId::new(13.0, FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Monospace,
            FontId::new(12.0, FontFamily::Monospace),
        ),
        (
            egui::TextStyle::Button,
            FontId::new(12.5, FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Small,
            FontId::new(11.0, FontFamily::Proportional),
        ),
    ]
    .into();

    let mut visuals = Visuals::dark();
    visuals.override_text_color = Some(p.frost);
    visuals.panel_fill = p.panel;
    visuals.window_fill = p.panel;
    visuals.extreme_bg_color = p.bg;
    visuals.faint_bg_color = p.panel_2;
    visuals.code_bg_color = p.bg;

    let input_cr = r.input_cr();
    visuals.window_corner_radius = r.shell_cr();
    visuals.menu_corner_radius = input_cr;
    visuals.window_stroke = Stroke::new(1.0_f32, p.line);
    visuals.window_shadow = Shadow {
        offset: [0, 6],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(100),
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_black_alpha(120),
    };

    visuals.selection.bg_fill = with_alpha(p.kush, 0.25);
    visuals.selection.stroke = Stroke::new(1.0_f32, p.kush);
    visuals.hyperlink_color = p.kush;
    visuals.warn_fg_color = p.resin;
    visuals.error_fg_color = p.ember;

    visuals.widgets.noninteractive.bg_fill = p.panel_2;
    visuals.widgets.noninteractive.weak_bg_fill = p.panel_2;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.line);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.frost);
    visuals.widgets.noninteractive.corner_radius = input_cr;

    visuals.widgets.inactive.bg_fill = p.scroll_thumb();
    visuals.widgets.inactive.weak_bg_fill = p.panel_2;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.line);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.soft);
    visuals.widgets.inactive.corner_radius = input_cr;

    visuals.widgets.hovered.bg_fill = p.kush;
    visuals.widgets.hovered.weak_bg_fill = p.panel_2;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.kush);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.kush);
    visuals.widgets.hovered.corner_radius = input_cr;
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = p.kush;
    visuals.widgets.active.weak_bg_fill = p.kush;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.kush);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.ink);
    visuals.widgets.active.corner_radius = input_cr;
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = p.panel_2;
    visuals.widgets.open.weak_bg_fill = p.panel_2;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.kush);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.frost);
    visuals.widgets.open.corner_radius = input_cr;

    style.visuals = visuals;

    style.spacing.item_spacing = egui::vec2(7.0, 6.0);
    style.spacing.window_margin = Margin::same(0);
    style.spacing.button_padding = egui::vec2(10.0, 4.0);
    style.spacing.scroll.bar_width = 10.0;
    style.spacing.scroll.handle_min_length = 36.0;
    style.spacing.scroll.bar_inner_margin = 4.0;
    style.spacing.scroll.bar_outer_margin = 3.0;
    style.spacing.scroll.floating = false;
    style.spacing.scroll.foreground_color = false;

    style.animation_time = cfg.anim_speed.clamp(0.04, 0.40);
    style.interaction.selectable_labels = false;

    ctx.set_style(style);
}
