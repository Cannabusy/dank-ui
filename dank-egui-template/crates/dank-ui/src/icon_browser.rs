use crate::icons::{
    BUNDLED_ICON_PACKS, Icon, IconSlot, IconSpec, IconTheme, PACK_DUOTONE, PACK_SOLID,
    paint_icon_spec, paint_icon_themed,
};
use crate::theme::{
    Palette, StyleConfig, body_font, bold_font, data_font, display_font, mix, with_alpha,
};
use crate::widgets::{divider, ghost_button, primary_button, tag};
use egui::{
    Align, Align2, Area, Color32, Context, CursorIcon, Id, Layout, Order, Pos2, Rect, ScrollArea,
    Sense, Shadow, Stroke, StrokeKind, TextEdit, UiBuilder, Vec2,
};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// FontAwesome Pro duotone secondary layer plane offset (`cp + 0x100000`).
pub const DUO_OFFSET: u32 = 0x10_0000;

const PUA_START: u32 = 0xE000;
const PUA_END: u32 = 0xF8FF;

/// Human-readable icon metadata loaded from embedded `fa_names_cache.json`.
#[derive(Debug, Clone)]
pub struct FaIconMeta {
    pub name: String,
    pub label: String,
    pub search_blob: String,
}

/// One built-in FontAwesome Pro pack (`duotone 900` or `solid 900`).
#[derive(Debug, Clone)]
pub struct FontPackEntry {
    pub label: String,
    pub filename: String,
    pub is_duotone: bool,
}

#[derive(Debug, Clone, Default)]
pub struct PackGlyphIndex {
    pub primaries: Vec<u32>,
    pub primary_set: HashSet<u32>,
    pub duotone_set: HashSet<u32>,
}

fn shared_icon_names() -> &'static HashMap<u32, FaIconMeta> {
    static NAMES: OnceLock<HashMap<u32, FaIconMeta>> = OnceLock::new();
    NAMES.get_or_init(|| {
        #[cfg(feature = "bundled-fonts")]
        {
            let parsed = parse_fa_names_cache(include_str!("../assets/fa_names_cache.json"));
            if !parsed.is_empty() {
                return parsed;
            }
        }
        let mut fallback = HashMap::new();
        seed_fallback_names(&mut fallback);
        fallback
    })
}

/// Self-contained icon pack registry for the 2 bundled FontAwesome Pro packs (`duotone 900` & `solid 900`).
/// Zero external files or disk I/O required — works identically on any Windows 10/11 machine!
#[derive(Debug, Clone)]
pub struct FontPackRegistry {
    pub packs: Vec<FontPackEntry>,
    pub names: &'static HashMap<u32, FaIconMeta>,
    pack_glyphs: HashMap<String, PackGlyphIndex>,
}

impl Default for FontPackRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl FontPackRegistry {
    pub fn new() -> Self {
        let packs = BUNDLED_ICON_PACKS
            .iter()
            .map(|&(label, filename, is_duotone)| FontPackEntry {
                label: label.to_owned(),
                filename: filename.to_owned(),
                is_duotone,
            })
            .collect();

        Self {
            packs,
            names: shared_icon_names(),
            pack_glyphs: HashMap::with_capacity(2),
        }
    }

    pub fn pack_count(&self) -> usize {
        self.packs.len()
    }

    /// Indexes the requested built-in pack's `cmap` once (O(1) on subsequent calls).
    pub fn ensure_pack_loaded(&mut self, _ctx: &Context, pack_label: &str) -> bool {
        if self.pack_glyphs.contains_key(pack_label) {
            return true;
        }
        #[cfg(feature = "bundled-fonts")]
        {
            let bytes = match pack_label {
                PACK_SOLID => crate::theme::BUNDLED_FA_SOLID_BYTES,
                _ => crate::theme::BUNDLED_FA_DUOTONE_BYTES,
            };
            self.pack_glyphs
                .insert(pack_label.to_owned(), build_pack_glyph_index(bytes));
            return true;
        }
        #[cfg(not(feature = "bundled-fonts"))]
        {
            self.pack_glyphs
                .insert(pack_label.to_owned(), PackGlyphIndex::default());
            true
        }
    }

    pub fn glyphs_for(&self, pack_label: &str) -> Option<&PackGlyphIndex> {
        self.pack_glyphs.get(pack_label)
    }

    pub fn secondary_for(&self, pack_label: &str, cp: u32) -> Option<char> {
        let idx = self.pack_glyphs.get(pack_label)?;
        if idx.duotone_set.contains(&cp) {
            char::from_u32(cp + DUO_OFFSET)
        } else {
            None
        }
    }

    #[inline]
    pub fn icon_name_str(&self, cp: u32) -> Option<&str> {
        self.names.get(&cp).map(|m| m.name.as_str())
    }

    #[inline]
    pub fn icon_label_str(&self, cp: u32) -> Option<&str> {
        self.names.get(&cp).map(|m| m.label.as_str())
    }

    pub fn icon_name(&self, cp: u32) -> String {
        if let Some(m) = self.names.get(&cp) {
            m.name.clone()
        } else {
            format!("icon_{:x}", cp)
        }
    }

    pub fn icon_label(&self, cp: u32) -> String {
        if let Some(m) = self.names.get(&cp) {
            m.label.clone()
        } else {
            format!("Icon 0x{:X}", cp)
        }
    }

    /// Switches ALL configurable UI & Sidebar slots to `pack_label` (`duotone 900` or `solid 900`).
    pub fn apply_pack_to_all_slots(
        &mut self,
        ctx: &Context,
        pack_label: &str,
        icons: &mut IconTheme,
    ) -> usize {
        if !self.ensure_pack_loaded(ctx, pack_label) {
            return 0;
        }
        let Some(idx) = self.pack_glyphs.get(pack_label) else {
            return 0;
        };
        let mut changed = 0usize;
        for slot in IconSlot::ALL {
            let cur = icons.get(slot);
            let cp = cur.codepoint as u32;
            if idx.primary_set.contains(&cp) {
                let sec = if idx.duotone_set.contains(&cp) {
                    char::from_u32(cp + DUO_OFFSET)
                } else {
                    None
                };
                icons.set(slot, IconSpec::new(pack_label, cur.codepoint, sec));
                changed += 1;
            }
        }
        changed
    }
}

/// Persistent UI state for the Icon Studio modal.
#[derive(Debug, Clone)]
pub struct IconBrowserState {
    pub open: bool,
    pub target_slot: IconSlot,
    pub active_pack: String,
    pub search: String,
    pub preview_size: f32,
    // Memoized filtered results so we never re-scan 3,750+ glyphs per frame!
    cached_pack: String,
    cached_query: String,
    cached_pack_len: usize,
    cached_items: Vec<u32>,
}

impl Default for IconBrowserState {
    fn default() -> Self {
        Self {
            open: false,
            target_slot: IconSlot::TabTemplates,
            active_pack: PACK_DUOTONE.to_owned(),
            search: String::new(),
            preview_size: 26.0,
            cached_pack: String::new(),
            cached_query: String::new(),
            cached_pack_len: 0,
            cached_items: Vec::new(),
        }
    }
}

impl IconBrowserState {
    pub fn open_for_slot(&mut self, slot: IconSlot, current_spec: &IconSpec) {
        self.target_slot = slot;
        self.active_pack = if current_spec.pack == PACK_SOLID {
            PACK_SOLID.to_owned()
        } else {
            PACK_DUOTONE.to_owned()
        };
        self.open = true;
    }

    fn refresh_filtered(&mut self, registry: &FontPackRegistry) {
        let total = registry
            .glyphs_for(&self.active_pack)
            .map_or(0, |g| g.primaries.len());
        if self.cached_pack == self.active_pack
            && self.cached_query == self.search
            && self.cached_pack_len == total
        {
            return;
        }
        self.cached_pack = self.active_pack.clone();
        self.cached_query = self.search.clone();
        self.cached_pack_len = total;
        self.cached_items.clear();

        let Some(index) = registry.glyphs_for(&self.active_pack) else {
            return;
        };
        let q = self.search.trim().to_ascii_lowercase();
        if q.is_empty() {
            self.cached_items.extend_from_slice(&index.primaries);
            return;
        }
        let tokens: Vec<&str> = q.split_whitespace().collect();
        for &cp in &index.primaries {
            let hex = format!("{:x}", cp);
            let matched = if let Some(meta) = registry.names.get(&cp) {
                tokens
                    .iter()
                    .all(|tok| meta.search_blob.contains(tok) || hex.contains(tok))
            } else {
                tokens.iter().all(|tok| hex.contains(tok))
            };
            if matched {
                self.cached_items.push(cp);
            }
        }
    }
}

/// Output events emitted by [`icon_browser_modal`].
#[derive(Debug, Clone, Default)]
pub struct IconBrowserOutput {
    pub changed: bool,
    pub copied_rust: bool,
    pub status_msg: Option<String>,
}

/// Renders the clean, strictly bounded **Icon Studio** modal inside `bounds`
/// (`duotone 900` + `solid 900`, virtualized `ScrollArea::show_rows` clipped inside its box).
pub fn icon_browser_modal(
    ctx: &Context,
    palette: Palette,
    style: &mut StyleConfig,
    bounds: Rect,
    registry: &mut FontPackRegistry,
    state: &mut IconBrowserState,
) -> IconBrowserOutput {
    let mut out = IconBrowserOutput::default();
    let id = Id::new("dank_icon_browser_modal");
    let anim_t = ctx.animate_bool_with_time(id.with("anim"), state.open, style.anim_speed);
    if !state.open && anim_t <= 0.01 {
        return out;
    }

    registry.ensure_pack_loaded(ctx, &state.active_pack);
    state.refresh_filtered(registry);

    let shell_cr = style.rounding.shell_cr();
    let input_cr = style.rounding.input_cr();

    Area::new(id)
        .fixed_pos(bounds.min)
        .order(Order::Foreground)
        .show(ctx, |ui| {
            let (backdrop_rect, backdrop_resp) =
                ui.allocate_exact_size(bounds.size(), Sense::click());

            ui.painter().rect_filled(
                backdrop_rect,
                shell_cr,
                Color32::from_black_alpha((190.0 * anim_t).round() as u8),
            );

            let scale = 0.96 + 0.04 * anim_t;
            let modal_w = (bounds.width() - 36.0).clamp(420.0, 620.0) * scale;
            let modal_h = (bounds.height() - 40.0).clamp(360.0, 500.0) * scale;
            let modal_rect =
                Rect::from_center_size(backdrop_rect.center(), Vec2::new(modal_w, modal_h));

            if backdrop_resp.clicked() && state.open {
                if let Some(pos) = backdrop_resp.interact_pointer_pos() {
                    if !modal_rect.contains(pos) {
                        state.open = false;
                    }
                }
            }

            let drop_shadow = Shadow {
                offset: [0, 6],
                blur: 18,
                spread: 0,
                color: Color32::from_black_alpha((130.0 * anim_t).round() as u8),
            };
            ui.painter().add(drop_shadow.as_shape(modal_rect, shell_cr));
            if style.glow.enabled && style.glow.shell_blur > 0 && style.glow.shell_intensity > 0.005
            {
                let glow_shadow = Shadow {
                    offset: [0, 0],
                    blur: style.glow.shell_blur,
                    spread: 0,
                    color: with_alpha(palette.kush, style.glow.shell_intensity * anim_t),
                };
                ui.painter().add(glow_shadow.as_shape(modal_rect, shell_cr));
            }
            ui.painter()
                .rect_filled(modal_rect, shell_cr, with_alpha(palette.panel, anim_t));
            ui.painter().rect_stroke(
                modal_rect,
                shell_cr,
                Stroke::new(1.0_f32, with_alpha(palette.shell_border(), anim_t)),
                StrokeKind::Inside,
            );

            let inner_rect = modal_rect.shrink2(Vec2::new(18.0, 14.0));
            let mut mui = ui.new_child(
                UiBuilder::new()
                    .max_rect(inner_rect)
                    .layout(Layout::top_down(Align::LEFT)),
            );
            mui.set_clip_rect(inner_rect);
            mui.multiply_opacity(anim_t);

            // --- Header ---
            mui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                paint_icon_themed(ui.painter(), ic_r, Icon::Sparkles, style, palette.kush);
                ui.label(
                    egui::RichText::new("ICON STUDIO")
                        .font(display_font(15.0))
                        .color(palette.frost),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (cr, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                    paint_icon_themed(
                        ui.painter(),
                        Rect::from_center_size(cr.center(), Vec2::splat(17.0)),
                        Icon::Close,
                        style,
                        if resp.hovered() {
                            palette.frost
                        } else {
                            palette.mute
                        },
                    );
                    if resp.clicked() {
                        state.open = false;
                    }
                });
            });

            mui.add_space(7.0);
            divider(&mut mui, palette);
            mui.add_space(8.0);

            // --- Target Slot Bar + Current Assigned Preview ---
            let current_spec = style.icons.get(state.target_slot);
            mui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(
                    egui::RichText::new("Assign to:")
                        .font(bold_font(11.8))
                        .color(palette.soft),
                );
                egui::ComboBox::from_id_salt("fv_slot_combo")
                    .width(148.0)
                    .selected_text(
                        egui::RichText::new(state.target_slot.label())
                            .font(bold_font(11.5))
                            .color(palette.kush),
                    )
                    .show_ui(ui, |ui| {
                        for slot in IconSlot::ALL {
                            if ui
                                .selectable_value(&mut state.target_slot, slot, slot.label())
                                .changed()
                            {
                                let sp = style.icons.get(slot);
                                state.active_pack = sp.pack;
                            }
                        }
                    });

                let (prev_r, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                ui.painter().rect_filled(prev_r, input_cr, palette.bg);
                ui.painter().rect_stroke(
                    prev_r,
                    input_cr,
                    Stroke::new(1.0_f32, with_alpha(palette.kush, 0.55)),
                    StrokeKind::Inside,
                );
                paint_icon_spec(
                    ui.painter(),
                    prev_r.shrink(3.5),
                    &current_spec,
                    palette.kush,
                );

                let cur_name = registry
                    .icon_name_str(current_spec.codepoint as u32)
                    .unwrap_or("custom");
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!(
                            "fa-{} · 0x{} · {}",
                            cur_name,
                            current_spec.hex(),
                            current_spec.pack
                        ))
                        .font(data_font(11.0))
                        .color(palette.mute),
                    )
                    .truncate(),
                );
            });

            mui.add_space(7.0);

            // --- Pack Toggle (Duotone 900 / Solid 900) + Auto-Fit Search + Right-Aligned S/M/L ---
            let mut pack_changed = false;
            mui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for &pack_lbl in &[PACK_DUOTONE, PACK_SOLID] {
                    let active = state.active_pack == pack_lbl;
                    let pill_lbl = if pack_lbl == PACK_DUOTONE {
                        "Duotone 900"
                    } else {
                        "Solid 900"
                    };
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(88.0, 24.0), Sense::click());
                    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                    ui.painter().rect_filled(
                        r,
                        input_cr,
                        if active { palette.kush } else { palette.bg },
                    );
                    ui.painter().rect_stroke(
                        r,
                        input_cr,
                        Stroke::new(
                            1.0_f32,
                            if active || resp.hovered() {
                                palette.kush
                            } else {
                                palette.line
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        pill_lbl,
                        bold_font(11.0),
                        if active { palette.ink } else { palette.soft },
                    );
                    if resp.clicked() && !active {
                        state.active_pack = pack_lbl.to_owned();
                        pack_changed = true;
                    }
                }

                // Right-align S/M/L first so Search takes exact remaining space with zero overflow!
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (sz, lbl) in [(34.0_f32, "L"), (26.0, "M"), (20.0, "S")] {
                        let active = (state.preview_size - sz).abs() < 0.5;
                        let (r, resp) =
                            ui.allocate_exact_size(Vec2::new(22.0, 24.0), Sense::click());
                        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                        ui.painter().rect_filled(
                            r,
                            input_cr,
                            if active { palette.kush } else { palette.bg },
                        );
                        ui.painter().rect_stroke(
                            r,
                            input_cr,
                            Stroke::new(
                                1.0_f32,
                                if active || resp.hovered() {
                                    palette.kush
                                } else {
                                    palette.line
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        ui.painter().text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            lbl,
                            data_font(10.5),
                            if active { palette.ink } else { palette.soft },
                        );
                        if resp.clicked() {
                            state.preview_size = sz;
                        }
                    }

                    let search_w = (ui.available_width() - 6.0).max(80.0);
                    let (s_rect, _) =
                        ui.allocate_exact_size(Vec2::new(search_w, 24.0), Sense::hover());
                    ui.painter().rect_filled(s_rect, input_cr, palette.bg);
                    ui.painter().rect_stroke(
                        s_rect,
                        input_cr,
                        Stroke::new(1.0_f32, palette.line),
                        StrokeKind::Inside,
                    );
                    let mut sui = ui.new_child(
                        UiBuilder::new()
                            .max_rect(s_rect.shrink2(Vec2::new(8.0, 3.0)))
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    sui.add(
                        TextEdit::singleline(&mut state.search)
                            .hint_text(
                                egui::RichText::new("Search icons (cannabis, gear, f55f…)")
                                    .font(body_font(11.2))
                                    .color(palette.mute),
                            )
                            .font(body_font(11.6))
                            .text_color(palette.frost)
                            .frame(false)
                            .desired_width(f32::INFINITY),
                    );
                });
            });

            if pack_changed {
                registry.ensure_pack_loaded(ctx, &state.active_pack);
                state.refresh_filtered(registry);
            }

            mui.add_space(6.0);
            let total_in_pack = registry
                .glyphs_for(&state.active_pack)
                .map_or(0, |g| g.primaries.len());
            mui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                tag(
                    ui,
                    palette,
                    style,
                    &format!("Showing {} / {}", state.cached_items.len(), total_in_pack),
                    true,
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new("Click any icon to assign live")
                            .font(body_font(11.0))
                            .color(palette.mute),
                    )
                    .truncate(),
                );
            });

            mui.add_space(7.0);

            // --- Strictly Clipped & Contained Virtualized Icon Grid (ZERO scrollbar/edge overflow!) ---
            let footer_reserve = 38.0_f32;
            let grid_box_h = (inner_rect.bottom() - mui.cursor().top() - footer_reserve).max(110.0);
            let (grid_box_rect, _) =
                mui.allocate_exact_size(Vec2::new(inner_rect.width(), grid_box_h), Sense::hover());

            mui.painter().rect_filled(grid_box_rect, input_cr, palette.bg);
            mui.painter().rect_stroke(
                grid_box_rect,
                input_cr,
                Stroke::new(1.0_f32, palette.line),
                StrokeKind::Inside,
            );

            let scroll_rect = grid_box_rect.shrink2(Vec2::new(8.0, 8.0));
            let mut gui = mui.new_child(
                UiBuilder::new()
                    .max_rect(scroll_rect)
                    .layout(Layout::top_down(Align::LEFT)),
            );
            gui.set_clip_rect(grid_box_rect.shrink(2.0));

            let gap = 6.0_f32;
            let cell_h = (state.preview_size + 36.0).max(60.0);
            let min_cell_w = (state.preview_size + 44.0).max(66.0);
            let total_items = state.cached_items.len();

            let mut clicked_spec: Option<(IconSpec, u32)> = None;

            if total_items == 0 {
                gui.allocate_ui_with_layout(
                    scroll_rect.size(),
                    Layout::centered_and_justified(egui::Direction::TopDown),
                    |ui| {
                        ui.label(
                            egui::RichText::new("No matching icons in this pack.")
                                .font(body_font(12.0))
                                .color(palette.mute),
                        );
                    },
                );
            } else {
                // Account for scrollbar (5px bar + 5px inner + 2px outer = 12px) + 4px breathing gutter
                let usable_w = (scroll_rect.width() - 16.0).max(min_cell_w);
                let cols = ((usable_w + gap) / (min_cell_w + gap)).floor().max(3.0) as usize;
                let cell_w = ((usable_w - gap * (cols.saturating_sub(1)) as f32) / cols as f32)
                    .floor()
                    .max(54.0);
                let total_rows = total_items.div_ceil(cols);

                ScrollArea::vertical()
                    .id_salt("fv_icon_grid_scroll")
                    .max_width(scroll_rect.width())
                    .max_height(scroll_rect.height())
                    .auto_shrink([false, false])
                    .show_rows(&mut gui, cell_h + gap, total_rows, |ui, row_range| {
                        ui.spacing_mut().item_spacing.y = gap;
                        for row in row_range {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for c in 0..cols {
                                    let idx = row * cols + c;
                                    if idx >= total_items {
                                        break;
                                    }
                                    let cp = state.cached_items[idx];
                                    let Some(ch) = char::from_u32(cp) else {
                                        continue;
                                    };
                                    let sec = registry.secondary_for(&state.active_pack, cp);
                                    let spec = IconSpec::new(&state.active_pack, ch, sec);
                                    let is_selected = spec == current_spec;

                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(cell_w, cell_h),
                                        Sense::click(),
                                    );
                                    let resp = resp
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .on_hover_ui(|ui| {
                                            let name = registry.icon_name(cp);
                                            let label = registry.icon_label(cp);
                                            ui.label(
                                                egui::RichText::new(label)
                                                    .font(bold_font(12.0))
                                                    .color(palette.kush),
                                            );
                                            ui.label(
                                                egui::RichText::new(format!("fa-{} (0x{:x})", name, cp))
                                                    .font(data_font(11.0))
                                                    .color(palette.frost),
                                            );
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "Pack: {}{}",
                                                    state.active_pack,
                                                    if sec.is_some() { " · Duotone" } else { "" }
                                                ))
                                                .font(body_font(11.0))
                                                .color(palette.soft),
                                            );
                                        });

                                    let hov = resp.hovered();
                                    let bg = if is_selected {
                                        with_alpha(palette.kush, 0.14)
                                    } else if hov {
                                        palette.panel_2
                                    } else {
                                        palette.panel
                                    };
                                    let border = if is_selected {
                                        palette.kush
                                    } else if hov {
                                        mix(palette.line, palette.kush, 0.65)
                                    } else {
                                        palette.line
                                    };
                                    ui.painter().rect_filled(rect, input_cr, bg);
                                    ui.painter().rect_stroke(
                                        rect,
                                        input_cr,
                                        Stroke::new(1.0_f32, border),
                                        StrokeKind::Inside,
                                    );

                                    let glyph_center = Pos2::new(
                                        rect.center().x,
                                        rect.top() + (cell_h - 16.0) * 0.5,
                                    );
                                    let glyph_rect = Rect::from_center_size(
                                        glyph_center,
                                        Vec2::splat(state.preview_size),
                                    );
                                    let glyph_col = if is_selected || hov {
                                        palette.kush
                                    } else {
                                        palette.frost
                                    };
                                    paint_icon_spec(ui.painter(), glyph_rect, &spec, glyph_col);

                                    let caption_clip = Rect::from_min_max(
                                        Pos2::new(rect.left() + 3.0, rect.bottom() - 16.0),
                                        Pos2::new(rect.right() - 3.0, rect.bottom() - 2.0),
                                    );
                                    let cap_painter = ui.painter().with_clip_rect(caption_clip);
                                    let cap_col = if is_selected {
                                        palette.kush
                                    } else {
                                        palette.mute
                                    };
                                    if let Some(name_ref) = registry.icon_name_str(cp) {
                                        if name_ref.len() <= 11 {
                                            cap_painter.text(
                                                Pos2::new(rect.center().x, rect.bottom() - 9.0),
                                                Align2::CENTER_CENTER,
                                                name_ref,
                                                body_font(9.8),
                                                cap_col,
                                            );
                                        } else {
                                            let prefix: String = name_ref.chars().take(9).collect();
                                            cap_painter.text(
                                                Pos2::new(rect.center().x, rect.bottom() - 9.0),
                                                Align2::CENTER_CENTER,
                                                format!("{}..", prefix),
                                                body_font(9.8),
                                                cap_col,
                                            );
                                        }
                                    } else {
                                        cap_painter.text(
                                            Pos2::new(rect.center().x, rect.bottom() - 9.0),
                                            Align2::CENTER_CENTER,
                                            format!("{:x}", cp),
                                            body_font(9.8),
                                            cap_col,
                                        );
                                    }

                                    if resp.clicked() {
                                        clicked_spec = Some((spec, cp));
                                    }
                                }
                            });
                        }
                    });
            }

            if let Some((spec, cp)) = clicked_spec {
                let name = registry.icon_name(cp);
                style.icons.set(state.target_slot, spec);
                out.changed = true;
                out.status_msg = Some(format!(
                    "Assigned fa-{} ({}) to {}",
                    name,
                    state.active_pack,
                    state.target_slot.label()
                ));
            }

            mui.add_space(9.0);

            // --- Footer Controls (cleanly padded inside inner_rect!) ---
            let mut do_apply_all = false;
            let mut do_reset_slot = false;
            let mut do_reset_all = false;
            let mut do_copy_rust = false;

            mui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ghost_button(ui, palette, style, "Apply All").clicked() {
                    do_apply_all = true;
                }
                if ghost_button(ui, palette, style, "Reset Slot").clicked() {
                    do_reset_slot = true;
                }
                if ghost_button(ui, palette, style, "Reset All").clicked() {
                    do_reset_all = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if primary_button(ui, palette, style, "Done").clicked() {
                        state.open = false;
                    }
                    if ghost_button(ui, palette, style, "Copy Rust").clicked() {
                        do_copy_rust = true;
                    }
                });
            });

            if do_apply_all {
                let n = registry.apply_pack_to_all_slots(ctx, &state.active_pack, &mut style.icons);
                out.changed = true;
                out.status_msg = Some(format!(
                    "Applied '{}' pack to {} UI & Tab icons.",
                    state.active_pack, n
                ));
            }
            if do_reset_slot {
                style.icons.reset_slot(state.target_slot);
                out.changed = true;
                out.status_msg = Some(format!("Reset {} to default.", state.target_slot.label()));
            }
            if do_reset_all {
                style.icons.reset_all();
                out.changed = true;
                out.status_msg = Some("Reset all icons to defaults.".to_owned());
            }
            if do_copy_rust {
                ctx.copy_text(style.icons.to_rust_snippet());
                out.copied_rust = true;
                out.status_msg = Some("Copied IconTheme Rust snippet.".to_owned());
            }
        });

    out
}

// =========================================================================
// Pure-Rust Safe TTF `cmap` Parser (Format 4 + Format 12 + Duotone Plane!)
// =========================================================================

#[inline]
fn be_u16(b: &[u8], off: usize) -> Option<u16> {
    let s = b.get(off..off + 2)?;
    Some(u16::from_be_bytes([s[0], s[1]]))
}

#[inline]
fn be_u32(b: &[u8], off: usize) -> Option<u32> {
    let s = b.get(off..off + 4)?;
    Some(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

pub fn parse_ttf_pua_cmap(bytes: &[u8]) -> (Vec<u32>, HashSet<u32>) {
    let mut primaries: HashSet<u32> = HashSet::new();
    let mut duotone: HashSet<u32> = HashSet::new();

    let Some(num_tables) = be_u16(bytes, 4) else {
        return (Vec::new(), duotone);
    };

    let mut cmap_off = None;
    for i in 0..num_tables as usize {
        let rec = 12 + i * 16;
        if bytes.get(rec..rec + 4) == Some(b"cmap") {
            cmap_off = be_u32(bytes, rec + 8).map(|v| v as usize);
            break;
        }
    }
    let Some(cmap_off) = cmap_off else {
        return (Vec::new(), duotone);
    };
    let Some(num_subtables) = be_u16(bytes, cmap_off + 2) else {
        return (Vec::new(), duotone);
    };

    for i in 0..num_subtables as usize {
        let rec = cmap_off + 4 + i * 8;
        let Some(rel_off) = be_u32(bytes, rec + 4) else {
            continue;
        };
        let sub = cmap_off + rel_off as usize;
        let Some(fmt) = be_u16(bytes, sub) else {
            continue;
        };

        if fmt == 4 {
            let Some(seg_count_x2) = be_u16(bytes, sub + 6) else {
                continue;
            };
            let seg_count = (seg_count_x2 / 2) as usize;
            let end_base = sub + 14;
            let start_base = end_base + seg_count * 2 + 2;
            let delta_base = start_base + seg_count * 2;
            let range_base = delta_base + seg_count * 2;

            for s in 0..seg_count {
                let (Some(start_c), Some(end_c), Some(delta), Some(range_off)) = (
                    be_u16(bytes, start_base + s * 2),
                    be_u16(bytes, end_base + s * 2),
                    be_u16(bytes, delta_base + s * 2),
                    be_u16(bytes, range_base + s * 2),
                ) else {
                    break;
                };
                if start_c == 0xFFFF {
                    break;
                }
                let lo = (start_c as u32).max(PUA_START);
                let hi = (end_c as u32).min(PUA_END);
                if lo <= hi {
                    for cp in lo..=hi {
                        let gid = if range_off == 0 {
                            (cp as u16).wrapping_add(delta)
                        } else {
                            let idx_off = range_base
                                + s * 2
                                + range_off as usize
                                + ((cp - start_c as u32) as usize) * 2;
                            let raw = be_u16(bytes, idx_off).unwrap_or(0);
                            if raw == 0 {
                                0
                            } else {
                                raw.wrapping_add(delta)
                            }
                        };
                        if gid != 0 {
                            primaries.insert(cp);
                        }
                    }
                }
            }
        } else if fmt == 12 {
            let Some(n_groups) = be_u32(bytes, sub + 12) else {
                continue;
            };
            let groups_base = sub + 16;
            for g in 0..(n_groups as usize).min(131_072) {
                let off = groups_base + g * 12;
                let (Some(start_c), Some(end_c), Some(start_gid)) = (
                    be_u32(bytes, off),
                    be_u32(bytes, off + 4),
                    be_u32(bytes, off + 8),
                ) else {
                    break;
                };
                if start_gid == 0 && start_c == end_c {
                    continue;
                }
                let lo = start_c.max(PUA_START);
                let hi = end_c.min(PUA_END);
                if lo <= hi {
                    for cp in lo..=hi {
                        primaries.insert(cp);
                    }
                }
                let duo_lo = start_c.max(PUA_START + DUO_OFFSET);
                let duo_hi = end_c.min(PUA_END + DUO_OFFSET);
                if duo_lo <= duo_hi {
                    for cp in duo_lo..=duo_hi {
                        duotone.insert(cp - DUO_OFFSET);
                    }
                }
            }
        }
    }

    let mut list: Vec<u32> = primaries.into_iter().collect();
    list.sort_unstable();
    (list, duotone)
}

fn build_pack_glyph_index(bytes: &[u8]) -> PackGlyphIndex {
    let (primaries, duotone_set) = parse_ttf_pua_cmap(bytes);
    let primary_set: HashSet<u32> = primaries.iter().copied().collect();
    PackGlyphIndex {
        primaries,
        primary_set,
        duotone_set,
    }
}

// =========================================================================
// Zero-Dependency Fast `fa_names_cache.json` Parser
// =========================================================================

struct JsonCursor<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> JsonCursor<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            b: s.as_bytes(),
            i: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\n' | b'\r' | b'\t') {
            self.i += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.b.get(self.i).copied()
    }

    fn eat(&mut self, expected: u8) -> bool {
        if self.peek() == Some(expected) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn parse_string(&mut self) -> Option<String> {
        if !self.eat(b'"') {
            return None;
        }
        let mut out = String::new();
        while self.i < self.b.len() {
            let c = self.b[self.i];
            self.i += 1;
            if c == b'"' {
                return Some(out);
            }
            if c == b'\\' && self.i < self.b.len() {
                let esc = self.b[self.i];
                self.i += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        if let Some(hex) = self.b.get(self.i..self.i + 4) {
                            self.i += 4;
                            if let Ok(s) = std::str::from_utf8(hex) {
                                if let Ok(v) = u32::from_str_radix(s, 16) {
                                    if let Some(ch) = char::from_u32(v) {
                                        out.push(ch);
                                    }
                                }
                            }
                        }
                    }
                    other => out.push(other as char),
                }
            } else {
                let start = self.i - 1;
                while self.i < self.b.len() && self.b[self.i] != b'"' && self.b[self.i] != b'\\' {
                    self.i += 1;
                }
                if let Ok(seg) = std::str::from_utf8(&self.b[start..self.i]) {
                    out.push_str(seg);
                }
            }
        }
        None
    }

    fn skip_value(&mut self) {
        match self.peek() {
            Some(b'"') => {
                let _ = self.parse_string();
            }
            Some(b'{') => {
                self.i += 1;
                while self.peek().is_some() && !self.eat(b'}') {
                    let _ = self.parse_string();
                    let _ = self.eat(b':');
                    self.skip_value();
                    let _ = self.eat(b',');
                }
            }
            Some(b'[') => {
                self.i += 1;
                while self.peek().is_some() && !self.eat(b']') {
                    self.skip_value();
                    let _ = self.eat(b',');
                }
            }
            _ => {
                while self.i < self.b.len()
                    && !matches!(self.b[self.i], b',' | b'}' | b']' | b' ' | b'\n' | b'\r' | b'\t')
                {
                    self.i += 1;
                }
            }
        }
    }
}

pub fn parse_fa_names_cache(text: &str) -> HashMap<u32, FaIconMeta> {
    let mut map = HashMap::new();
    let mut cur = JsonCursor::new(text);
    if !cur.eat(b'{') {
        return map;
    }

    while cur.peek().is_some() && !cur.eat(b'}') {
        let Some(hex_key) = cur.parse_string() else {
            break;
        };
        if !cur.eat(b':') {
            break;
        }
        let cp_opt = u32::from_str_radix(hex_key.trim(), 16).ok();

        if cur.eat(b'{') {
            let mut name = String::new();
            let mut label = String::new();
            let mut terms: Vec<String> = Vec::new();
            while cur.peek().is_some() && !cur.eat(b'}') {
                let Some(field) = cur.parse_string() else {
                    break;
                };
                if !cur.eat(b':') {
                    break;
                }
                match field.as_str() {
                    "name" => {
                        if let Some(s) = cur.parse_string() {
                            name = s;
                        }
                    }
                    "label" => {
                        if let Some(s) = cur.parse_string() {
                            label = s;
                        }
                    }
                    "terms" => {
                        if cur.eat(b'[') {
                            while cur.peek().is_some() && !cur.eat(b']') {
                                if let Some(t) = cur.parse_string() {
                                    terms.push(t);
                                } else {
                                    cur.skip_value();
                                }
                                let _ = cur.eat(b',');
                            }
                        } else {
                            cur.skip_value();
                        }
                    }
                    _ => cur.skip_value(),
                }
                let _ = cur.eat(b',');
            }

            if let Some(cp) = cp_opt {
                if !name.is_empty() {
                    let mut blob = String::with_capacity(name.len() + label.len() + 32);
                    blob.push_str(&name.to_ascii_lowercase());
                    blob.push(' ');
                    blob.push_str(&label.to_ascii_lowercase());
                    for t in &terms {
                        blob.push(' ');
                        blob.push_str(&t.to_ascii_lowercase());
                    }
                    if label.is_empty() {
                        label = name.clone();
                    }
                    map.insert(
                        cp,
                        FaIconMeta {
                            name,
                            label,
                            search_blob: blob,
                        },
                    );
                }
            }
        } else {
            cur.skip_value();
        }
        let _ = cur.eat(b',');
    }

    map
}

fn seed_fallback_names(map: &mut HashMap<u32, FaIconMeta>) {
    let builtins = [
        (0xf55f, "cannabis", "Cannabis"),
        (0xe196, "grid-2", "Grid 2"),
        (0xf005, "star", "Star"),
        (0xf12e, "puzzle-piece", "Puzzle Piece"),
        (0xf120, "terminal", "Terminal"),
        (0xf1de, "sliders", "Sliders"),
        (0xf00d, "xmark", "Xmark"),
        (0xf068, "minus", "Minus"),
        (0xf002, "magnifying-glass", "Magnifying Glass"),
        (0xf2f7, "shield-check", "Shield Check"),
        (0xf04b, "play", "Play"),
        (0xf084, "key", "Key"),
        (0xf021, "arrows-rotate", "Arrows Rotate"),
        (0xf058, "circle-check", "Circle Check"),
        (0xf071, "triangle-exclamation", "Triangle Exclamation"),
        (0xf0c5, "copy", "Copy"),
        (0xf1f8, "trash", "Trash"),
        (0xf890, "sparkles", "Sparkles"),
        (0xf055, "circle-plus", "Circle Plus"),
    ];
    for (cp, name, label) in builtins {
        map.insert(
            cp,
            FaIconMeta {
                name: name.to_owned(),
                label: label.to_owned(),
                search_blob: format!("{} {}", name, label.to_ascii_lowercase()),
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_names_cache_parses_cleanly() {
        let sample = r#"{"f55f": {"name": "cannabis", "label": "Cannabis", "terms": ["cannabis", "weed", "leaf"]}, "e196": {"name": "grid-2", "label": "Grid 2", "terms": ["grid-2"]}}"#;
        let parsed = parse_fa_names_cache(sample);
        assert_eq!(parsed.len(), 2);
        let c = parsed.get(&0xf55f).expect("cannabis present");
        assert_eq!(c.name, "cannabis");
        assert!(c.search_blob.contains("weed"));
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn bundled_duotone_and_solid_packs_extract_thousands_of_icons() {
        let (duo_cps, duo_secs) = parse_ttf_pua_cmap(crate::theme::BUNDLED_FA_DUOTONE_BYTES);
        assert!(duo_cps.len() > 2000, "expected >2000 duotone icons, got {}", duo_cps.len());
        assert!(!duo_secs.is_empty(), "expected duotone secondary glyphs");
        assert!(duo_cps.contains(&0xf55f)); // cannabis

        let (solid_cps, _) = parse_ttf_pua_cmap(crate::theme::BUNDLED_FA_SOLID_BYTES);
        assert!(solid_cps.len() > 2000, "expected >2000 solid icons, got {}", solid_cps.len());
        assert!(solid_cps.contains(&0xf055)); // circle-plus

        let reg = FontPackRegistry::new();
        assert_eq!(reg.pack_count(), 2);
        assert!(reg.names.len() >= 1000);
    }
}
