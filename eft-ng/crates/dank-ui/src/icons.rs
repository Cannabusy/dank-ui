use crate::theme::{
    FONT_FA_DUOTONE, FONT_FA_SOLID, StyleConfig, fa_duotone_font, fa_solid_font, with_alpha,
};
use egui::{Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke};
use std::collections::BTreeMap;

/// Built-in duotone pack label (`fa-duotone-900.duofix.ttf`).
pub const PACK_DUOTONE: &str = "duotone 900";
/// Built-in solid pack label (`fa-solid-900.ttf`).
pub const PACK_SOLID: &str = "solid 900";

/// Both FontAwesome Pro packs embedded directly inside `dank-ui` (zero external files needed).
pub const BUNDLED_ICON_PACKS: &[(&str, &str, bool)] = &[
    (PACK_DUOTONE, "fa-duotone-900.duofix.ttf (bundled)", true),
    (PACK_SOLID, "fa-solid-900.ttf (bundled)", false),
];

/// Named configurable UI & Sidebar icon slots editable live in the Config -> Icon Studio!
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IconSlot {
    // Sidebar Tabs
    TabTemplates,
    TabSaved,
    TabPlugins,
    TabMonitor,
    TabConfig,
    // Default UI Chrome & Widgets
    Close,
    Minimize,
    Search,
    Shield,
    Play,
    Key,
    Refresh,
    StarFilled,
    StarOutline,
    CheckCircle,
    AlertTriangle,
    Sliders,
    Plus,
    Trash,
    Copy,
    Sparkles,
}

impl IconSlot {
    pub const TAB_SLOTS: [IconSlot; 5] = [
        IconSlot::TabTemplates,
        IconSlot::TabSaved,
        IconSlot::TabPlugins,
        IconSlot::TabMonitor,
        IconSlot::TabConfig,
    ];

    pub const UI_SLOTS: [IconSlot; 16] = [
        IconSlot::Close,
        IconSlot::Minimize,
        IconSlot::Search,
        IconSlot::Shield,
        IconSlot::Play,
        IconSlot::Key,
        IconSlot::Refresh,
        IconSlot::StarFilled,
        IconSlot::StarOutline,
        IconSlot::CheckCircle,
        IconSlot::AlertTriangle,
        IconSlot::Sliders,
        IconSlot::Plus,
        IconSlot::Trash,
        IconSlot::Copy,
        IconSlot::Sparkles,
    ];

    pub const ALL: [IconSlot; 21] = [
        IconSlot::TabTemplates,
        IconSlot::TabSaved,
        IconSlot::TabPlugins,
        IconSlot::TabMonitor,
        IconSlot::TabConfig,
        IconSlot::Close,
        IconSlot::Minimize,
        IconSlot::Search,
        IconSlot::Shield,
        IconSlot::Play,
        IconSlot::Key,
        IconSlot::Refresh,
        IconSlot::StarFilled,
        IconSlot::StarOutline,
        IconSlot::CheckCircle,
        IconSlot::AlertTriangle,
        IconSlot::Sliders,
        IconSlot::Plus,
        IconSlot::Trash,
        IconSlot::Copy,
        IconSlot::Sparkles,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            IconSlot::TabTemplates => "Tab: Templates",
            IconSlot::TabSaved => "Tab: Saved",
            IconSlot::TabPlugins => "Tab: Plugins",
            IconSlot::TabMonitor => "Tab: Monitor",
            IconSlot::TabConfig => "Tab: Config",
            IconSlot::Close => "UI: Close",
            IconSlot::Minimize => "UI: Minimize",
            IconSlot::Search => "UI: Search",
            IconSlot::Shield => "UI: Footer Shield",
            IconSlot::Play => "UI: Action / Play",
            IconSlot::Key => "UI: Keybind",
            IconSlot::Refresh => "UI: Refresh",
            IconSlot::StarFilled => "UI: Favorite On",
            IconSlot::StarOutline => "UI: Favorite Off",
            IconSlot::CheckCircle => "UI: Status OK",
            IconSlot::AlertTriangle => "UI: Warning / Err",
            IconSlot::Sliders => "UI: Sliders",
            IconSlot::Plus => "UI: Add / Load",
            IconSlot::Trash => "UI: Clear / Trash",
            IconSlot::Copy => "UI: Copy",
            IconSlot::Sparkles => "UI: Effects / Splash",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            IconSlot::TabTemplates => "Templates",
            IconSlot::TabSaved => "Saved",
            IconSlot::TabPlugins => "Plugins",
            IconSlot::TabMonitor => "Monitor",
            IconSlot::TabConfig => "Config",
            IconSlot::Close => "Close",
            IconSlot::Minimize => "Minimize",
            IconSlot::Search => "Search",
            IconSlot::Shield => "Shield",
            IconSlot::Play => "Play",
            IconSlot::Key => "Keybind",
            IconSlot::Refresh => "Refresh",
            IconSlot::StarFilled => "Fav On",
            IconSlot::StarOutline => "Fav Off",
            IconSlot::CheckCircle => "OK",
            IconSlot::AlertTriangle => "Warn",
            IconSlot::Sliders => "Sliders",
            IconSlot::Plus => "Add",
            IconSlot::Trash => "Trash",
            IconSlot::Copy => "Copy",
            IconSlot::Sparkles => "FX",
        }
    }

    pub fn default_spec(self) -> IconSpec {
        match self {
            IconSlot::TabTemplates => IconSpec::duotone('\u{e196}'), // grid-2
            IconSlot::TabSaved => IconSpec::duotone('\u{f005}'),     // star
            IconSlot::TabPlugins => IconSpec::duotone('\u{f12e}'),   // puzzle-piece
            IconSlot::TabMonitor => IconSpec::duotone('\u{f120}'),   // terminal
            IconSlot::TabConfig => IconSpec::duotone('\u{f1de}'),    // sliders
            IconSlot::Close => IconSpec::duotone('\u{f00d}'),        // xmark
            IconSlot::Minimize => IconSpec::duotone('\u{f068}'),     // minus
            IconSlot::Search => IconSpec::duotone('\u{f002}'),       // magnifying-glass
            IconSlot::Shield => IconSpec::duotone('\u{f2f7}'),       // shield-check
            IconSlot::Play => IconSpec::duotone('\u{f04b}'),         // play
            IconSlot::Key => IconSpec::duotone('\u{f084}'),          // key
            IconSlot::Refresh => IconSpec::duotone('\u{f021}'),      // arrows-rotate
            IconSlot::StarFilled => IconSpec::duotone('\u{f005}'),   // star
            IconSlot::StarOutline => IconSpec::duotone('\u{f005}'),  // star
            IconSlot::CheckCircle => IconSpec::duotone('\u{f058}'),  // circle-check
            IconSlot::AlertTriangle => IconSpec::duotone('\u{f071}'),// triangle-exclamation
            IconSlot::Sliders => IconSpec::duotone('\u{f1de}'),      // sliders
            IconSlot::Plus => IconSpec::duotone('\u{f055}'),         // circle-plus
            IconSlot::Trash => IconSpec::duotone('\u{f1f8}'),        // trash
            IconSlot::Copy => IconSpec::duotone('\u{f0c5}'),         // copy
            IconSlot::Sparkles => IconSpec::duotone('\u{f890}'),     // sparkles
        }
    }
}

/// A concrete FontAwesome Pro icon reference (pack + primary codepoint + optional duotone secondary layer).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IconSpec {
    /// Font pack label (e.g. `"regular 400"`, `"solid 900"`, `"light 300"`, `"thin 100"`,
    /// `"sharp regular 400"`, `"duotone regular 400"`, `"pixel regular 400"`, `"brands 400"`, etc.).
    pub pack: String,
    pub codepoint: char,
    /// Optional secondary duotone layer (`cp + 0x100000`), drawn underneath at ~42% alpha!
    pub secondary: Option<char>,
}

impl IconSpec {
    pub fn new(pack: impl Into<String>, codepoint: char, secondary: Option<char>) -> Self {
        Self {
            pack: pack.into(),
            codepoint,
            secondary,
        }
    }

    pub fn duotone(codepoint: char) -> Self {
        Self {
            pack: PACK_DUOTONE.to_owned(),
            codepoint,
            secondary: char::from_u32(codepoint as u32 + 0x10_0000),
        }
    }

    pub fn solid(codepoint: char) -> Self {
        Self {
            pack: PACK_SOLID.to_owned(),
            codepoint,
            secondary: None,
        }
    }

    /// Resolves the `egui::FontFamily` for this icon pack.
    pub fn font_family(&self) -> FontFamily {
        match self.pack.as_str() {
            PACK_SOLID => FontFamily::Name(FONT_FA_SOLID.into()),
            _ => FontFamily::Name(FONT_FA_DUOTONE.into()),
        }
    }

    pub fn hex(&self) -> String {
        format!("{:x}", self.codepoint as u32)
    }
}

/// Per-slot configurable icon overrides stored inside [`StyleConfig`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IconTheme {
    pub overrides: BTreeMap<IconSlot, IconSpec>,
}

impl IconTheme {
    pub fn get(&self, slot: IconSlot) -> IconSpec {
        self.overrides
            .get(&slot)
            .cloned()
            .unwrap_or_else(|| slot.default_spec())
    }

    pub fn set(&mut self, slot: IconSlot, spec: IconSpec) {
        if spec == slot.default_spec() {
            self.overrides.remove(&slot);
        } else {
            self.overrides.insert(slot, spec);
        }
    }

    pub fn reset_slot(&mut self, slot: IconSlot) {
        self.overrides.remove(&slot);
    }

    pub fn reset_all(&mut self) {
        self.overrides.clear();
    }

    pub fn is_customized(&self, slot: IconSlot) -> bool {
        self.overrides.contains_key(&slot)
    }

    pub fn customized_count(&self) -> usize {
        self.overrides.len()
    }

    /// Resolves any [`Icon`] through active [`IconTheme`] overrides so UI chrome and sidebar tabs update live!
    pub fn resolve(&self, icon: Icon) -> IconSpec {
        match icon {
            Icon::Slot(slot) => self.get(slot),
            Icon::Close => self.get(IconSlot::Close),
            Icon::Minimize => self.get(IconSlot::Minimize),
            Icon::Search => self.get(IconSlot::Search),
            Icon::Shield => self.get(IconSlot::Shield),
            Icon::Play => self.get(IconSlot::Play),
            Icon::Key => self.get(IconSlot::Key),
            Icon::Refresh => self.get(IconSlot::Refresh),
            Icon::StarFilled => self.get(IconSlot::StarFilled),
            Icon::StarOutline => self.get(IconSlot::StarOutline),
            Icon::CheckCircle => self.get(IconSlot::CheckCircle),
            Icon::AlertTriangle => self.get(IconSlot::AlertTriangle),
            Icon::Sliders => self.get(IconSlot::Sliders),
            Icon::Plus => self.get(IconSlot::Plus),
            Icon::Trash => self.get(IconSlot::Trash),
            Icon::Copy => self.get(IconSlot::Copy),
            Icon::Sparkles => self.get(IconSlot::Sparkles),
            Icon::LayoutGrid => self.get(IconSlot::TabTemplates),
            Icon::Puzzle => self.get(IconSlot::TabPlugins),
            Icon::Terminal => self.get(IconSlot::TabMonitor),
            other => {
                let (ch, solid) = other.glyph();
                if solid {
                    IconSpec::solid(ch)
                } else {
                    IconSpec::duotone(ch)
                }
            }
        }
    }

    /// Generates a copy-pasteable Rust snippet for all customized icon overrides.
    pub fn to_rust_snippet(&self) -> String {
        if self.overrides.is_empty() {
            return "IconTheme::default()".to_owned();
        }
        let mut out = String::from("{\n    let mut icons = IconTheme::default();\n");
        for (slot, spec) in &self.overrides {
            let sec = match spec.secondary {
                Some(c) => format!("Some('\\u{{{:x}}}')", c as u32),
                None => "None".to_owned(),
            };
            out.push_str(&format!(
                "    icons.set(IconSlot::{:?}, IconSpec::new(\"{}\", '\\u{{{:x}}}', {}));\n",
                slot,
                spec.pack,
                spec.codepoint as u32,
                sec
            ));
        }
        out.push_str("    icons\n}");
        out
    }
}

/// Crisp FontAwesome Pro icons (regular weight by default — never fuzzy bold!).
///
/// Use [`Icon::Slot`] for live-customizable sidebar/UI slots, or [`Icon::CustomRegular`] /
/// [`Icon::CustomSolid`] for arbitrary FontAwesome Pro glyphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Close,
    Minimize,
    Play,
    CheckCircle,
    AlertTriangle,
    Shield,
    Wrench,
    Key,
    Refresh,
    Lock,
    Logout,
    ArrowLeft,
    StarFilled,
    StarOutline,
    ChevronRight,
    ChevronDown,
    Sliders,
    Terminal,
    Sparkles,
    LayoutGrid,
    Puzzle,
    Search,
    Copy,
    Plus,
    Trash,
    Activity,
    Palette,
    Image,
    Cannabis,
    /// Configurable icon slot resolved dynamically via `style.icons`.
    Slot(IconSlot),
    /// Any arbitrary FontAwesome Pro Duotone glyph by Unicode codepoint.
    Custom(char),
    /// Any arbitrary FontAwesome Pro Regular/Duotone glyph by Unicode codepoint.
    CustomRegular(char),
    /// Any arbitrary FontAwesome Pro Solid glyph by Unicode codepoint.
    CustomSolid(char),
}

impl Icon {
    /// Returns `(unicode_glyph, use_solid_font)` verified against `fa-regular-400.ttf` & `fa-solid-900.ttf`.
    #[inline]
    pub const fn glyph(self) -> (char, bool) {
        match self {
            Icon::Close => ('\u{f00d}', false),          // xmark
            Icon::Minimize => ('\u{f068}', false),       // minus
            Icon::Play => ('\u{f04b}', true),            // play
            Icon::CheckCircle => ('\u{f058}', false),    // circle-check
            Icon::AlertTriangle => ('\u{f071}', false),  // triangle-exclamation
            Icon::Shield => ('\u{f2f7}', false),         // shield-check
            Icon::Wrench => ('\u{f0ad}', false),         // wrench
            Icon::Key => ('\u{f084}', false),            // key
            Icon::Refresh => ('\u{f021}', false),        // arrows-rotate
            Icon::Lock => ('\u{f023}', false),           // lock
            Icon::Logout => ('\u{f2f5}', false),         // right-from-bracket
            Icon::ArrowLeft => ('\u{f060}', false),      // arrow-left
            Icon::StarFilled => ('\u{f005}', true),      // star (filled)
            Icon::StarOutline => ('\u{f005}', false),    // star (outline)
            Icon::ChevronRight => ('\u{f054}', false),   // chevron-right
            Icon::ChevronDown => ('\u{f078}', false),    // chevron-down
            Icon::Sliders => ('\u{f1de}', false),        // sliders
            Icon::Terminal => ('\u{f120}', false),       // terminal
            Icon::Sparkles => ('\u{f890}', false),       // sparkles
            Icon::LayoutGrid => ('\u{e196}', false),     // grid-2
            Icon::Puzzle => ('\u{f12e}', false),         // puzzle-piece
            Icon::Search => ('\u{f002}', false),         // magnifying-glass
            Icon::Copy => ('\u{f0c5}', false),           // copy
            Icon::Plus => ('\u{f055}', false),           // circle-plus
            Icon::Trash => ('\u{f1f8}', false),          // trash
            Icon::Activity => ('\u{f5f8}', false),       // wave-pulse
            Icon::Palette => ('\u{f53f}', false),        // palette
            Icon::Image => ('\u{f03e}', false),          // image
            Icon::Cannabis => ('\u{f55f}', false),       // cannabis
            Icon::Slot(slot) => match slot {
                IconSlot::TabTemplates => ('\u{e196}', false),
                IconSlot::TabSaved => ('\u{f005}', true),
                IconSlot::TabPlugins => ('\u{f12e}', false),
                IconSlot::TabMonitor => ('\u{f120}', false),
                IconSlot::TabConfig => ('\u{f1de}', false),
                IconSlot::Close => ('\u{f00d}', false),
                IconSlot::Minimize => ('\u{f068}', false),
                IconSlot::Search => ('\u{f002}', false),
                IconSlot::Shield => ('\u{f2f7}', false),
                IconSlot::Play => ('\u{f04b}', true),
                IconSlot::Key => ('\u{f084}', false),
                IconSlot::Refresh => ('\u{f021}', false),
                IconSlot::StarFilled => ('\u{f005}', true),
                IconSlot::StarOutline => ('\u{f005}', false),
                IconSlot::CheckCircle => ('\u{f058}', false),
                IconSlot::AlertTriangle => ('\u{f071}', false),
                IconSlot::Sliders => ('\u{f1de}', false),
                IconSlot::Plus => ('\u{f055}', false),
                IconSlot::Trash => ('\u{f1f8}', false),
                IconSlot::Copy => ('\u{f0c5}', false),
                IconSlot::Sparkles => ('\u{f890}', false),
            },
            Icon::Custom(c) | Icon::CustomRegular(c) => (c, false),
            Icon::CustomSolid(c) => (c, true),
        }
    }
}

/// Paints a concrete [`IconSpec`] (supporting built-in packs, any dynamically loaded FontViewer pack,
/// and 2-layer duotone rendering!) mathematically centered inside `rect`.
#[inline]
pub fn paint_icon_spec(painter: &Painter, rect: Rect, spec: &IconSpec, color: Color32) {
    let size = rect.width().min(rect.height()).max(10.0);
    let scale = if spec.pack.contains("solid") || spec.pack.contains("900") {
        0.87
    } else {
        0.90
    };
    let font = FontId::new(size * scale, spec.font_family());

    if let Some(sec_ch) = spec.secondary {
        let mut sbuf = [0u8; 4];
        let ss = sec_ch.encode_utf8(&mut sbuf);
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            ss,
            font.clone(),
            with_alpha(color, 0.42),
        );
    }

    let mut buf = [0u8; 4];
    let s = spec.codepoint.encode_utf8(&mut buf);
    painter.text(rect.center(), Align2::CENTER_CENTER, s, font, color);
}

/// Paints `icon` resolved through `style.icons` (live-configurable FontViewer packs & overrides!).
#[inline]
pub fn paint_icon_themed(
    painter: &Painter,
    rect: Rect,
    icon: Icon,
    style: &StyleConfig,
    color: Color32,
) {
    let spec = style.icons.resolve(icon);
    paint_icon_spec(painter, rect, &spec, color);
}

/// Paints `icon` resolved through `style.icons` with an optional subtle glow halo behind it.
pub fn paint_icon_glow_themed(
    painter: &Painter,
    rect: Rect,
    icon: Icon,
    style: &StyleConfig,
    color: Color32,
    glow_color: Option<(Color32, f32)>,
) {
    if let Some((gc, intensity)) = glow_color {
        if intensity > 0.005 {
            let r = rect.width().min(rect.height()) * 0.50;
            painter.circle_filled(rect.center(), r, with_alpha(gc, intensity * 0.35));
        }
    }
    paint_icon_themed(painter, rect, icon, style, color);
}

/// Paints `icon` centered inside `rect` with an optional subtle glow halo behind it.
pub fn paint_icon_glow(
    painter: &Painter,
    rect: Rect,
    icon: Icon,
    color: Color32,
    glow_color: Option<(Color32, f32)>,
) {
    if let Some((gc, intensity)) = glow_color {
        if intensity > 0.005 {
            let r = rect.width().min(rect.height()) * 0.50;
            painter.circle_filled(rect.center(), r, with_alpha(gc, intensity * 0.35));
        }
    }
    paint_icon(painter, rect, icon, color);
}

/// Paints a crisp FontAwesome Pro glyph mathematically centered inside `rect` (default pack).
#[inline]
pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let size = rect.width().min(rect.height()).max(10.0);
    let (ch, solid) = icon.glyph();
    let font = if solid {
        fa_solid_font(size * 0.87)
    } else {
        fa_duotone_font(size * 0.88)
    };
    let mut buf = [0u8; 4];
    let s = ch.encode_utf8(&mut buf);
    painter.text(rect.center(), Align2::CENTER_CENTER, s, font, color);
}

/// Paints a crisp rotating chevron (`0.0` = right, `PI/2` = down) for collapsible categories.
pub fn paint_rotated_chevron(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    angle_rad: f32,
    stroke: Stroke,
) {
    let (sa, ca) = angle_rad.sin_cos();
    let rot = |x: f32, y: f32| -> Pos2 {
        Pos2::new(center.x + x * ca - y * sa, center.y + x * sa + y * ca)
    };
    let pts = vec![
        rot(-radius * 0.42, -radius * 0.82),
        rot(radius * 0.52, 0.0),
        rot(-radius * 0.42, radius * 0.82),
    ];
    painter.add(Shape::line(pts, stroke));
}
