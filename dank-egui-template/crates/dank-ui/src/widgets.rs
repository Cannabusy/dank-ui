use crate::framework::config::{ConfigEntry, ConfigValue};
use crate::framework::events::LogEntry;
use crate::framework::keybinds::{KeybindMode, KeybindRegistry};
use crate::icons::{Icon, paint_icon_themed, paint_rotated_chevron};
use crate::theme::{
    Palette, Strain, StyleConfig, body_font, bold_font, brighten, data_font, mix, with_alpha,
};
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, Pos2, Rect,
    Response, Sense, Shadow, Shape, Stroke, StrokeKind, TextEdit, Ui, Vec2,
};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Status badge variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    Online,
    Updating,
    Offline,
    Vip,
    Info,
}

/// Notification / log severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Ok,
    Warn,
    Err,
}

/// Paints a pixel-aligned shell frame where shadow, neon glow, surface fill, and crisp 1px border
/// all share the EXACT same `epaint::CornerRadius` tessellation (perfect alignment from `0px` square to `24px` rounded!).
pub fn paint_shell_frame(
    painter: &egui::Painter,
    rect: Rect,
    palette: Palette,
    style: &StyleConfig,
    fill: Color32,
) {
    let cr = style.rounding.shell_cr();
    let glow = style.glow;

    // 1. Ambient drop shadow (exact matching CornerRadius)
    if glow.shell_shadow_alpha > 0.005 {
        let drop_shadow = Shadow {
            offset: [0, 3],
            blur: glow.shell_blur.clamp(6, 15),
            spread: 0,
            color: Color32::from_black_alpha(
                (glow.shell_shadow_alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
            ),
        };
        painter.add(drop_shadow.as_shape(rect, cr));
    }

    // 2. Configurable feathered neon glow (exact matching CornerRadius, clamped strictly inside viewport margin)
    if glow.enabled && glow.shell_blur > 0 && glow.shell_intensity > 0.005 {
        let neon_shadow = Shadow {
            offset: [0, 0],
            blur: glow.shell_blur.min(16),
            spread: 0,
            color: with_alpha(palette.kush, glow.shell_intensity),
        };
        painter.add(neon_shadow.as_shape(rect, cr));
    }

    // 3. Exact rounded/square base fill
    painter.rect_filled(rect, cr, fill);
}

/// Primary neon button (`.btn-kush`) respecting global rounding and configurable button glow.
pub fn primary_button(ui: &mut Ui, palette: Palette, style: &StyleConfig, label: &str) -> Response {
    primary_button_ex(ui, palette, style, None, label, None)
}

/// Primary neon button with a larger crisp leading vector [`Icon`].
pub fn primary_button_icon(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    icon: Icon,
    label: &str,
) -> Response {
    primary_button_ex(ui, palette, style, Some(icon), label, None)
}

pub fn primary_button_ex(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    icon: Option<Icon>,
    label: &str,
    min_width: Option<f32>,
) -> Response {
    let font = bold_font(12.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, palette.ink);
    let icon_space = if icon.is_some() { 19.0 } else { 0.0 };
    let pad = Vec2::new(15.0, 6.5);
    let desired = Vec2::new(
        (galley.size().x + icon_space + pad.x * 2.0).max(min_width.unwrap_or(0.0)),
        (galley.size().y + pad.y * 2.0).max(30.0),
    );
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);

    if ui.is_rect_visible(rect) {
        let enabled = ui.is_enabled();
        let hover_t = ui.ctx().animate_bool_responsive(
            response.id.with("hover"),
            response.hovered() && enabled,
        );
        let press_t = ui.ctx().animate_bool_responsive(
            response.id.with("press"),
            response.is_pointer_button_down_on() && enabled,
        );

        let lift = -1.2 * hover_t * (1.0 - press_t);
        let shrink = 0.8 * press_t;
        let draw_rect = rect.translate(Vec2::new(0.0, lift)).shrink(shrink);
        let radius = style.rounding.control_cr(draw_rect.height());

        let glow = style.glow;
        if enabled && glow.enabled && glow.button_blur > 0 && glow.button_intensity > 0.005 {
            let shadow = Shadow {
                offset: [0, 2],
                blur: (glow.button_blur as f32 + 4.0 * hover_t).round() as u8,
                spread: 0,
                color: with_alpha(palette.kush, glow.button_intensity + 0.12 * hover_t),
            };
            ui.painter().add(shadow.as_shape(draw_rect, radius));
        }

        let fill = if !enabled {
            with_alpha(palette.kush, 0.38)
        } else {
            brighten(palette.kush, 1.0 + 0.06 * hover_t)
        };
        ui.painter().rect_filled(draw_rect, radius, fill);

        let content_w = galley.size().x + icon_space;
        let start_x = draw_rect.center().x - content_w * 0.5;
        if let Some(ic) = icon {
            let icon_rect = Rect::from_center_size(
                Pos2::new(start_x + 7.5, draw_rect.center().y),
                Vec2::splat(15.5),
            );
            paint_icon_themed(ui.painter(), icon_rect, ic, style, palette.ink);
        }
        ui.painter().galley(
            Pos2::new(
                start_x + icon_space,
                draw_rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            palette.ink,
        );
    }

    response
}

/// Secondary translucent button (`.btn-ghost-dank`).
pub fn ghost_button(ui: &mut Ui, palette: Palette, style: &StyleConfig, label: &str) -> Response {
    ghost_button_ex(ui, palette, style, None, None, label, None)
}

/// Secondary button with a crisp leading vector [`Icon`].
pub fn ghost_button_icon(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    icon: Icon,
    icon_color: Option<Color32>,
    label: &str,
) -> Response {
    ghost_button_ex(ui, palette, style, Some(icon), icon_color, label, None)
}

pub fn ghost_button_ex(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    icon: Option<Icon>,
    icon_color: Option<Color32>,
    label: &str,
    min_width: Option<f32>,
) -> Response {
    let font = bold_font(12.0);
    let measure = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), palette.frost);
    let icon_space = if icon.is_some() { 19.0 } else { 0.0 };
    let pad = Vec2::new(13.0, 6.0);
    let desired = Vec2::new(
        (measure.size().x + icon_space + pad.x * 2.0).max(min_width.unwrap_or(0.0)),
        (measure.size().y + pad.y * 2.0).max(29.0),
    );
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);

    if ui.is_rect_visible(rect) {
        let enabled = ui.is_enabled();
        let hover_t = ui.ctx().animate_bool_responsive(
            response.id.with("hover"),
            response.hovered() && enabled,
        );
        let press_t = ui.ctx().animate_bool_responsive(
            response.id.with("press"),
            response.is_pointer_button_down_on() && enabled,
        );

        let draw_rect = rect
            .translate(Vec2::new(0.0, -0.7 * hover_t * (1.0 - press_t)))
            .shrink(0.6 * press_t);
        let radius = style.rounding.control_cr(draw_rect.height());

        let glow = style.glow;
        if enabled && glow.enabled && glow.button_blur > 0 && hover_t > 0.02 {
            let shadow = Shadow {
                offset: [0, 0],
                blur: glow.button_blur,
                spread: 0,
                color: with_alpha(palette.kush, glow.button_intensity * 0.75 * hover_t),
            };
            ui.painter().add(shadow.as_shape(draw_rect, radius));
        }

        let fill = with_alpha(palette.panel_2, if enabled { 0.85 } else { 0.45 });
        let border_col = mix(palette.line, palette.kush, hover_t);
        let text_col = if enabled {
            mix(palette.frost, palette.kush, hover_t)
        } else {
            palette.mute
        };

        ui.painter().rect_filled(draw_rect, radius, fill);
        ui.painter().rect_stroke(
            draw_rect,
            radius,
            Stroke::new(1.0_f32, border_col),
            StrokeKind::Inside,
        );

        let galley = ui.painter().layout_no_wrap(label.to_owned(), font, text_col);
        let content_w = galley.size().x + icon_space;
        let start_x = draw_rect.center().x - content_w * 0.5;
        if let Some(ic) = icon {
            let ic_col = if enabled {
                icon_color.unwrap_or(palette.kush)
            } else {
                palette.mute
            };
            let icon_rect = Rect::from_center_size(
                Pos2::new(start_x + 7.5, draw_rect.center().y),
                Vec2::splat(15.5),
            );
            paint_icon_themed(ui.painter(), icon_rect, ic, style, ic_col);
        }
        ui.painter().galley(
            Pos2::new(
                start_x + icon_space,
                draw_rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            text_col,
        );
    }

    response
}

/// Destructive / danger button tinted with `ember`.
pub fn danger_button(ui: &mut Ui, palette: Palette, style: &StyleConfig, label: &str) -> Response {
    let font = bold_font(12.0);
    let measure = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), palette.ember);
    let pad = Vec2::new(14.0, 6.0);
    let desired = Vec2::new(
        measure.size().x + pad.x * 2.0,
        (measure.size().y + pad.y * 2.0).max(29.0),
    );
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);

    if ui.is_rect_visible(rect) {
        let hover_t = ui
            .ctx()
            .animate_bool_responsive(response.id.with("hover"), response.hovered());
        let press_t = ui.ctx().animate_bool_responsive(
            response.id.with("press"),
            response.is_pointer_button_down_on(),
        );
        let draw_rect = rect.shrink(0.6 * press_t);
        let radius = style.rounding.control_cr(draw_rect.height());
        let bg = mix(with_alpha(palette.ember, 0.12), palette.ember, hover_t);
        let fg = mix(palette.ember, Color32::WHITE, hover_t);

        ui.painter().rect_filled(draw_rect, radius, bg);
        ui.painter().rect_stroke(
            draw_rect,
            radius,
            Stroke::new(1.0_f32, with_alpha(palette.ember, 0.60)),
            StrokeKind::Inside,
        );
        let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
        ui.painter()
            .galley(draw_rect.center() - galley.size() * 0.5, galley, fg);
    }

    response
}

/// Chrome icon button (minimize / close) with larger crisp `16.5px` vector icon & outline glow.
pub fn chrome_icon_button(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    icon: Icon,
    hover_accent: Color32,
    tooltip: &str,
) -> Response {
    let size = Vec2::splat(28.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let response = response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tooltip);

    if ui.is_rect_visible(rect) {
        let hover_t = ui
            .ctx()
            .animate_bool_responsive(response.id.with("hover"), response.hovered());
        let border_col = mix(palette.line, hover_accent, hover_t);
        let fg_col = mix(palette.mute, palette.frost, hover_t);
        let cr = style.rounding.control_cr(rect.height());

        ui.painter().rect_filled(rect, cr, palette.bg);
        ui.painter()
            .rect_stroke(rect, cr, Stroke::new(1.0_f32, border_col), StrokeKind::Inside);

        paint_icon_themed(
            ui.painter(),
            Rect::from_center_size(rect.center(), Vec2::splat(16.5)),
            icon,
            style,
            fg_col,
        );
    }

    response
}

/// Compact inline Strain Theme Swatch Bar — tight exact-width container so titlebar remains draggable.
pub fn theme_swatch_bar(
    ui: &mut Ui,
    strain: &mut Strain,
    palette: Palette,
    style: &StyleConfig,
) -> bool {
    theme_swatch_bar_rounding(ui, strain, palette, style.rounding)
}

/// Zero-clone inner variant taking only `Copy` [`crate::theme::RoundingConfig`] (used by `shell.rs`).
pub fn theme_swatch_bar_rounding(
    ui: &mut Ui,
    strain: &mut Strain,
    palette: Palette,
    rounding: crate::theme::RoundingConfig,
) -> bool {
    let mut changed = false;
    let label_galley = ui
        .painter()
        .layout_no_wrap("THEME".to_owned(), data_font(11.0), palette.mute);
    let dot_step = 18.0;
    let dots_w = (Strain::ALL.len() as f32) * dot_step;
    let pad_x = 11.0;
    let gap = 8.0;
    let total_w = pad_x * 2.0 + label_galley.size().x + gap + dots_w - 4.0;
    let height = 26.0;

    let (pill_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::hover());
    let cr = rounding.control_cr(height);
    ui.painter().rect_filled(pill_rect, cr, palette.bg);
    ui.painter().rect_stroke(
        pill_rect,
        cr,
        Stroke::new(1.0_f32, palette.line),
        StrokeKind::Inside,
    );

    let text_pos = Pos2::new(
        pill_rect.left() + pad_x,
        pill_rect.center().y - label_galley.size().y * 0.5,
    );
    let dots_start_x = text_pos.x + label_galley.size().x + gap;
    ui.painter().galley(text_pos, label_galley, palette.mute);

    for (i, candidate) in Strain::ALL.iter().copied().enumerate() {
        let cx = dots_start_x + i as f32 * dot_step + 6.0;
        let cy = pill_rect.center().y;
        let hit = Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(16.0));
        let resp = ui
            .interact(hit, ui.id().with(("strain_dot", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!("Theme: {}", candidate.name()));

        if resp.clicked() {
            *strain = candidate;
            changed = true;
        }

        let is_active = *strain == candidate;
        let hov_t = ui
            .ctx()
            .animate_bool_responsive(resp.id.with("h"), resp.hovered() || is_active);
        let radius = 4.4 + 1.1 * hov_t;
        let dot_color = candidate.palette().kush;
        let fill = with_alpha(dot_color, 0.65 + 0.35 * hov_t);
        ui.painter().circle_filled(Pos2::new(cx, cy), radius, fill);
        if is_active {
            ui.painter().circle_stroke(
                Pos2::new(cx, cy),
                radius + 1.4,
                Stroke::new(1.1_f32, palette.frost),
            );
        }
    }

    changed
}

/// Compact icon-only vertical sidebar descriptor.
pub struct SidebarTab<'a, T: Copy + PartialEq> {
    pub value: T,
    pub bind_id: &'a str,
    pub tooltip: &'a str,
    pub icon: Icon,
}

#[derive(Debug, Clone, Copy)]
struct Spring1D {
    pos: f32,
    vel: f32,
}

/// Compact icon-only sidebar with:
/// - Larger crisp `23px` vector icons
/// - Fast, rubbery, bouncy damped-spring transition (`stiffness=520, damping=23`) with subtle stretch
/// - Clean **outline-only** neon glow on the active tab (never an overpowering filled blob!)
/// - Universal **Hover-to-Keybind**: hovering any tab + pressing a key offers to bind that hotkey for instant tab switching!
pub fn icon_sidebar<T: Copy + PartialEq>(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    keybinds: &mut KeybindRegistry,
    id_salt: impl std::hash::Hash,
    active: &mut T,
    tabs: &[SidebarTab<'_, T>],
) -> bool {
    let mut changed = false;
    let id = ui.make_persistent_id(("dank_sidebar", id_salt));
    let item_size = Vec2::new(44.0, 40.0);
    let mut item_rects = Vec::with_capacity(tabs.len());
    let mut active_idx = 0usize;

    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.add_space(6.0);

        for (idx, tab) in tabs.iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(item_size, Sense::click());
            let bound_str = keybinds
                .key_of(tab.bind_id)
                .map(|k| format!(" [{}]", k.name().to_uppercase()))
                .unwrap_or_default();
            let tip = format!("{}{} · Hover + key to bind", tab.tooltip, bound_str);
            let resp = resp
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(tip);

            if resp.hovered() {
                keybinds.report_hovered(
                    tab.bind_id,
                    "nav",
                    format!("Open {} Tab", tab.tooltip),
                    KeybindMode::Action,
                );
            }

            if *active == tab.value {
                active_idx = idx;
            }
            if resp.clicked() && *active != tab.value {
                *active = tab.value;
                active_idx = idx;
                changed = true;
            }
            item_rects.push((rect, resp.hovered(), resp.is_pointer_button_down_on()));
        }
    });

    if item_rects.is_empty() {
        return changed;
    }

    // Restored lively rubbery damped-harmonic spring with soft outer-edge rebound clamp:
    // keeps full reactive bounciness while preventing top-to-bottom jumps from shooting off the bar!
    let target_y = item_rects[active_idx].0.center().y;
    let min_bound_y = item_rects.first().map_or(target_y, |(r, _, _)| r.center().y) - 9.0;
    let max_bound_y = item_rects.last().map_or(target_y, |(r, _, _)| r.center().y) + 9.0;
    let spring_id = id.with("spring_y");
    let mut spring = ui.ctx().data(|d| {
        d.get_temp::<Spring1D>(spring_id).unwrap_or(Spring1D {
            pos: target_y,
            vel: 0.0,
        })
    });
    let dt = ui.ctx().input(|i| i.unstable_dt).clamp(0.001, 0.033);
    let stiffness = 540.0_f32;
    let damping = 19.5_f32; // Expressive rubbery bounce (zeta ~ 0.42)
    let disp = target_y - spring.pos;
    let accel = disp * stiffness - spring.vel * damping;
    spring.vel += accel * dt;
    spring.pos += spring.vel * dt;

    // Soft elastic outer-bound clamp (±9px past top/bottom tab) so big jumps stay bouncy without escaping
    if spring.pos < min_bound_y {
        spring.pos = min_bound_y;
        if spring.vel < 0.0 {
            spring.vel = -spring.vel * 0.38;
        }
    } else if spring.pos > max_bound_y {
        spring.pos = max_bound_y;
        if spring.vel > 0.0 {
            spring.vel = -spring.vel * 0.38;
        }
    }

    let moving = disp.abs() > 0.12 || spring.vel.abs() > 1.2;
    if !moving {
        spring.pos = target_y;
        spring.vel = 0.0;
    } else {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
    }
    ui.ctx().data_mut(|d| d.insert_temp(spring_id, spring));

    // Expressive rubbery stretch along motion axis
    let stretch = (spring.vel.abs() * 0.00042).min(0.15);
    let animated_size = Vec2::new(
        item_size.x * (1.0 - stretch * 0.38),
        item_size.y * (1.0 + stretch),
    );
    let active_rect = Rect::from_center_size(
        Pos2::new(item_rects[active_idx].0.center().x, spring.pos),
        animated_size,
    );
    let cr = style.rounding.input_cr();

    // Clean outline-only neon glow on the active tab (no left side bar/dot — outline alone is sleek!)
    if style.glow.enabled && style.glow.icon_blur > 0 && style.glow.icon_intensity > 0.005 {
        let shadow = Shadow {
            offset: [0, 0],
            blur: style.glow.icon_blur,
            spread: 0,
            color: with_alpha(palette.kush, style.glow.icon_intensity * 0.85),
        };
        ui.painter().add(shadow.as_shape(active_rect, cr));
    }
    ui.painter().rect_filled(active_rect, cr, palette.bg);
    ui.painter().rect_stroke(
        active_rect,
        cr,
        Stroke::new(1.3_f32, palette.kush),
        StrokeKind::Inside,
    );

    // Paint each 23px vector icon on top (clean outline aesthetic — zero stray dots!)
    for (idx, tab) in tabs.iter().enumerate() {
        let (rect, hovered, pressed) = item_rects[idx];
        let is_sel = idx == active_idx;
        let hov_t = ui
            .ctx()
            .animate_bool_responsive(id.with(("h", idx)), hovered && !is_sel);
        let press_t = ui
            .ctx()
            .animate_bool_responsive(id.with(("p", idx)), pressed);

        if hov_t > 0.02 {
            ui.painter()
                .rect_filled(rect, cr, with_alpha(palette.bg, 0.55 * hov_t));
            ui.painter().rect_stroke(
                rect,
                cr,
                Stroke::new(1.0_f32, with_alpha(palette.kush, 0.45 * hov_t)),
                StrokeKind::Inside,
            );
        }

        let col = if is_sel {
            palette.kush
        } else {
            mix(palette.mute, palette.frost, hov_t)
        };
        let icon_sz = 23.0 - 1.5 * press_t + 1.0 * hov_t;
        paint_icon_themed(
            ui.painter(),
            Rect::from_center_size(rect.center(), Vec2::splat(icon_sz)),
            tab.icon,
            style,
            col,
        );
    }

    changed
}

/// One-line helper attaching universal **Hover-to-Keybind** to ANY widget's [`Response`].
pub fn attach_hover_bind(
    response: &Response,
    keybinds: &mut KeybindRegistry,
    id: impl Into<String>,
    plugin_id: impl Into<String>,
    label: impl Into<String>,
    mode: KeybindMode,
) {
    if response.hovered() {
        keybinds.report_hovered(id, plugin_id, label, mode);
    }
}

/// Highlights a freshly jumped-to setting row from Fuzzy Global Search with a smooth pulsing neon frame.
pub fn paint_focus_highlight(
    ui: &mut Ui,
    rect: Rect,
    palette: Palette,
    style: &StyleConfig,
    strength: f32,
) {
    if strength <= 0.01 {
        return;
    }
    let cr = style.rounding.input_cr();
    ui.painter().rect_stroke(
        rect.expand(1.5),
        cr,
        Stroke::new(1.6_f32, with_alpha(palette.kush, strength)),
        StrokeKind::Outside,
    );
    if style.glow.enabled {
        let shadow = Shadow {
            offset: [0, 0],
            blur: 12,
            spread: 0,
            color: with_alpha(palette.kush, 0.25 * strength),
        };
        ui.painter().add(shadow.as_shape(rect, cr));
    }
}

/// Reactive card container respecting global rounding and card hover glow.
pub fn card<R>(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    id_salt: impl std::hash::Hash,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> (Response, R) {
    let id = ui.make_persistent_id(id_salt);
    let was_hovered = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(id.with("hov")).unwrap_or(false));
    let hover_t = ui.ctx().animate_bool_responsive(id.with("anim"), was_hovered);

    let border_col = mix(palette.line, palette.card_hover_border(), hover_t);
    let bg_col = mix(palette.panel, palette.panel_2, 0.22 * hover_t);
    let cr = style.rounding.card_cr();

    let shadow_idx = ui.painter().add(Shape::Noop);

    let inner = Frame::new()
        .fill(bg_col)
        .stroke(Stroke::new(1.0_f32, border_col))
        .corner_radius(cr)
        .inner_margin(Margin::symmetric(13, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui)
        });

    let rect = inner.response.rect;
    let is_hovered = ui.rect_contains_pointer(rect);
    ui.ctx()
        .data_mut(|d| d.insert_temp(id.with("hov"), is_hovered));

    let glow = style.glow;
    if glow.enabled && glow.card_blur > 0 && glow.card_intensity > 0.005 && hover_t > 0.02 && ui.is_rect_visible(rect) {
        let shadow = Shadow {
            offset: [0, 3],
            blur: glow.card_blur,
            spread: 0,
            color: with_alpha(palette.kush, glow.card_intensity * hover_t),
        };
        ui.painter().set(shadow_idx, shadow.as_shape(rect, cr));
    }

    (inner.response, inner.inner)
}

/// Recessed section box (`bg` fill, global rounding, crisp 1px border) with uppercase mono title.
pub fn section_box<R>(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    title: &str,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    Frame::new()
        .fill(palette.bg)
        .stroke(Stroke::new(1.0_f32, palette.line))
        .corner_radius(style.rounding.input_cr())
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() {
                ui.label(
                    egui::RichText::new(title.to_uppercase())
                        .font(bold_font(10.5))
                        .color(palette.mute),
                );
                ui.add_space(5.0);
            }
            add_contents(ui)
        })
        .inner
}

/// Circular readiness progress ring (e.g. `100%`).
pub fn readiness_ring(ui: &mut Ui, palette: Palette, style: &StyleConfig, fraction: f32, size: f32) {
    let frac = fraction.clamp(0.0, 1.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

    let c = rect.center();
    let r = size * 0.42;
    let stroke_w = (size * 0.085).clamp(3.0, 5.0);

    ui.painter()
        .circle_stroke(c, r, Stroke::new(stroke_w, palette.line));

    if frac > 0.001 {
        let segs = ((frac * 48.0).ceil() as usize).max(6);
        let pts: Vec<Pos2> = (0..=segs)
            .map(|i| {
                let a = -FRAC_PI_2 + (frac * TAU) * (i as f32 / segs as f32);
                Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r)
            })
            .collect();
        if style.glow.enabled && style.glow.icon_intensity > 0.01 {
            ui.painter().add(Shape::line(
                pts.clone(),
                Stroke::new(stroke_w + 3.0, with_alpha(palette.kush, style.glow.icon_intensity * 0.75)),
            ));
        }
        ui.painter()
            .add(Shape::line(pts, Stroke::new(stroke_w, palette.kush)));
    }

    let pct = format!("{}%", (frac * 100.0).round() as i32);
    ui.painter().text(
        c,
        Align2::CENTER_CENTER,
        pct,
        bold_font((size * 0.23).clamp(10.0, 15.0)),
        palette.frost,
    );
}

/// Numbered check/diagnostic row with left neon accent bar, larger `17px` icon, status badge, and action button.
#[allow(clippy::too_many_arguments)]
pub fn check_row(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    index: usize,
    icon: Icon,
    title: &str,
    detail: &str,
    status: StatusKind,
    status_label: &str,
    action_label: &str,
) -> bool {
    let mut clicked = false;
    let accent = match status {
        StatusKind::Online => palette.kush,
        StatusKind::Updating | StatusKind::Vip => palette.resin,
        StatusKind::Offline => palette.ember,
        StatusKind::Info => palette.accent_blue,
    };

    let resp = Frame::new()
        .fill(palette.bg)
        .stroke(Stroke::new(1.0_f32, palette.line))
        .corner_radius(style.rounding.input_cr())
        .inner_margin(Margin {
            left: 14,
            right: 12,
            top: 8,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(
                    egui::RichText::new(format!("{:02}", index))
                        .font(data_font(12.5))
                        .color(palette.mute),
                );
                let (ic_rect, _) = ui.allocate_exact_size(Vec2::splat(19.0), Sense::hover());
                paint_icon_themed(ui.painter(), ic_rect, icon, style, accent);

                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(
                            egui::RichText::new(title)
                                .font(bold_font(12.5))
                                .color(palette.frost),
                        );
                        status_badge(ui, palette, style, status, status_label);
                    });
                    ui.label(
                        egui::RichText::new(detail)
                            .font(body_font(11.3))
                            .color(palette.soft),
                    );
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ghost_button_icon(
                        ui,
                        palette,
                        style,
                        Icon::Refresh,
                        Some(palette.kush),
                        action_label,
                    )
                    .clicked()
                    {
                        clicked = true;
                    }
                });
            });
        });

    let r = resp.response.rect;
    let bar = Rect::from_min_max(
        Pos2::new(r.left() + 1.0, r.top() + 7.0),
        Pos2::new(r.left() + 3.5, r.bottom() - 7.0),
    );
    ui.painter().rect_filled(
        bar,
        CornerRadius::same(if style.rounding.global == 0 { 0 } else { 2 }),
        accent,
    );

    clicked
}

/// High-contrast solid-kush toggle switch respecting global rounding & configurable toggle glow.
pub fn toggle_switch(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    value: &mut bool,
) -> Response {
    let desired = Vec2::new(38.0, 20.0);
    let (rect, mut response) = ui.allocate_exact_size(desired, Sense::click());
    response = response.on_hover_cursor(CursorIcon::PointingHand);

    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let on_t = ui.ctx().animate_bool_responsive(response.id, *value);
        let cr = style.rounding.control_cr(rect.height());
        let glow = style.glow;

        if glow.enabled && glow.toggle_blur > 0 && glow.toggle_intensity > 0.005 && on_t > 0.05 {
            let shadow = Shadow {
                offset: [0, 0],
                blur: glow.toggle_blur,
                spread: 0,
                color: with_alpha(palette.kush, glow.toggle_intensity * on_t),
            };
            ui.painter().add(shadow.as_shape(rect, cr));
        }

        let track_bg = mix(palette.bg, palette.kush, on_t);
        let track_border = if response.hovered() || *value {
            palette.kush
        } else {
            palette.line
        };
        ui.painter().rect_filled(rect, cr, track_bg);
        ui.painter().rect_stroke(
            rect,
            cr,
            Stroke::new(1.0_f32, track_border),
            StrokeKind::Inside,
        );

        let pad = 3.5;
        let knob_d = rect.height() - pad * 2.0;
        let x0 = rect.left() + pad + knob_d * 0.5;
        let x1 = rect.right() - pad - knob_d * 0.5;
        let cx = egui::lerp(x0..=x1, on_t);
        let knob_col = mix(
            if response.hovered() {
                palette.frost
            } else {
                palette.mute
            },
            palette.ink,
            on_t,
        );

        if style.rounding.global == 0 {
            let knob_rect =
                Rect::from_center_size(Pos2::new(cx, rect.center().y), Vec2::splat(knob_d));
            ui.painter().rect_filled(knob_rect, CornerRadius::ZERO, knob_col);
        } else {
            ui.painter()
                .circle_filled(Pos2::new(cx, rect.center().y), knob_d * 0.5, knob_col);
        }
    }

    response
}

/// Full-width reactive toggle row (title + optional subtitle + vertically centered switch).
pub fn toggle_row(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    value: &mut bool,
    title: &str,
    subtitle: Option<&str>,
) -> Response {
    let row_id = ui.id().with(("dank_toggle_row", title));
    let was_hov = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(row_id.with("hov")).unwrap_or(false));
    let hov_t = ui.ctx().animate_bool_responsive(row_id.with("h"), was_hov);
    let border_col = mix(palette.line, palette.card_hover_border(), hov_t);

    let frame_resp = Frame::new()
        .fill(palette.bg)
        .stroke(Stroke::new(1.0_f32, border_col))
        .corner_radius(style.rounding.input_cr())
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(
                        egui::RichText::new(title)
                            .font(bold_font(12.2))
                            .color(palette.frost),
                    );
                    if let Some(sub) = subtitle {
                        ui.label(
                            egui::RichText::new(sub)
                                .font(body_font(11.0))
                                .color(palette.mute),
                        );
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    toggle_switch(ui, palette, style, value)
                })
                .inner
            })
            .inner
        });

    let rect = frame_resp.response.rect;
    let row_click = ui
        .interact(rect, row_id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let mut changed = frame_resp.inner.changed();
    if row_click.clicked() && !frame_resp.inner.clicked() {
        *value = !*value;
        changed = true;
    }

    let is_hov = ui.rect_contains_pointer(rect);
    ui.ctx()
        .data_mut(|d| d.insert_temp(row_id.with("hov"), is_hov));

    let mut resp = frame_resp.response;
    if changed {
        resp.mark_changed();
    }
    resp
}

/// Custom-painted neon slider row respecting global rounding and toggle/button glow.
pub fn slider_row(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    label: &str,
    suffix: &str,
) -> Response {
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(f32::EPSILON);

    Frame::new()
        .fill(palette.bg)
        .stroke(Stroke::new(1.0_f32, palette.line))
        .corner_radius(style.rounding.input_cr())
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(label)
                        .font(bold_font(12.0))
                        .color(palette.frost),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let formatted = if (value.fract()).abs() < 0.05 {
                        format!("{:.0}{}", *value, suffix)
                    } else {
                        format!("{:.1}{}", *value, suffix)
                    };
                    ui.label(
                        egui::RichText::new(formatted)
                            .font(data_font(12.5))
                            .color(palette.kush),
                    );
                });
            });

            ui.add_space(4.0);

            let desired = Vec2::new(ui.available_width(), 16.0);
            let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click_and_drag());
            resp = resp.on_hover_cursor(CursorIcon::Grab);

            if let Some(pos) = resp.interact_pointer_pos() {
                if resp.dragged() || resp.clicked() {
                    let t = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
                    let next = min + t * span;
                    if (next - *value).abs() > f32::EPSILON {
                        *value = next;
                        resp.mark_changed();
                    }
                }
            }

            if ui.is_rect_visible(rect) {
                let t = ((*value - min) / span).clamp(0.0, 1.0);
                let hov_t = ui.ctx().animate_bool_responsive(
                    resp.id.with("hov"),
                    resp.hovered() || resp.dragged(),
                );

                let track_h = 5.0;
                let track =
                    Rect::from_center_size(rect.center(), Vec2::new(rect.width(), track_h));
                let track_r = CornerRadius::same(if style.rounding.global == 0 { 0 } else { 3 });

                ui.painter().rect_filled(track, track_r, palette.panel_2);
                ui.painter().rect_stroke(
                    track,
                    track_r,
                    Stroke::new(1.0_f32, palette.line),
                    StrokeKind::Inside,
                );

                let fill_w = (track.width() * t).max(if t > 0.0 { track_h } else { 0.0 });
                if fill_w > 0.0 {
                    let fill_rect = Rect::from_min_size(track.min, Vec2::new(fill_w, track_h));
                    ui.painter().rect_filled(fill_rect, track_r, palette.kush);
                }

                let thumb_x = track.left() + track.width() * t;
                let thumb_pos = Pos2::new(thumb_x, track.center().y);
                let thumb_r = 5.8 + 1.0 * hov_t;

                if style.glow.enabled && style.glow.toggle_intensity > 0.005 {
                    ui.painter().circle_filled(
                        thumb_pos,
                        thumb_r + 2.5,
                        with_alpha(palette.kush, style.glow.toggle_intensity * (0.7 + 0.5 * hov_t)),
                    );
                }
                if style.rounding.global == 0 {
                    ui.painter().rect_filled(
                        Rect::from_center_size(thumb_pos, Vec2::splat(thumb_r * 1.9)),
                        CornerRadius::ZERO,
                        palette.kush,
                    );
                } else {
                    ui.painter().circle_filled(thumb_pos, thumb_r, palette.kush);
                    ui.painter()
                        .circle_filled(thumb_pos, thumb_r * 0.42, palette.ink);
                }
            }

            resp
        })
        .inner
}

/// Styled single-line text input (selectable & copyable!).
pub fn text_input(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    value: &mut String,
    label: &str,
    placeholder: &str,
    password: bool,
) -> Response {
    if !label.is_empty() {
        ui.label(
            egui::RichText::new(label)
                .font(bold_font(11.5))
                .color(palette.soft),
        );
        ui.add_space(3.0);
    }

    let id = ui.make_persistent_id(("dank_input", label));
    let focused = ui.memory(|m| m.has_focus(id));
    let border_col = if focused { palette.kush } else { palette.line };

    Frame::new()
        .fill(palette.bg)
        .stroke(Stroke::new(1.0_f32, border_col))
        .corner_radius(style.rounding.input_cr())
        .inner_margin(Margin::symmetric(12, 7))
        .show(ui, |ui| {
            ui.add(
                TextEdit::singleline(value)
                    .id(id)
                    .hint_text(
                        egui::RichText::new(placeholder)
                            .font(body_font(12.2))
                            .color(palette.mute),
                    )
                    .font(body_font(12.5))
                    .text_color(palette.frost)
                    .password(password)
                    .frame(false)
                    .desired_width(f32::INFINITY),
            )
        })
        .inner
}

/// Styled dropdown row.
pub fn combo_row<T: Copy + PartialEq>(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    id_salt: impl std::hash::Hash,
    label: &str,
    selected: &mut T,
    options: &[(T, &str)],
) -> bool {
    let mut changed = false;
    let current_text = options
        .iter()
        .find(|(v, _)| *v == *selected)
        .map(|(_, s)| *s)
        .unwrap_or("—");

    Frame::new()
        .fill(palette.bg)
        .stroke(Stroke::new(1.0_f32, palette.line))
        .corner_radius(style.rounding.input_cr())
        .inner_margin(Margin::symmetric(12, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(label)
                        .font(bold_font(12.0))
                        .color(palette.frost),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    egui::ComboBox::from_id_salt(id_salt)
                        .selected_text(
                            egui::RichText::new(current_text)
                                .font(bold_font(11.5))
                                .color(palette.kush),
                        )
                        .show_ui(ui, |ui| {
                            for &(val, text) in options {
                                if ui.selectable_value(selected, val, text).changed() {
                                    changed = true;
                                }
                            }
                        });
                });
            });
        });

    changed
}

/// Compact color picker row for live theme/accent customization.
pub fn color_row(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    label: &str,
    color: &mut Color32,
) -> bool {
    let mut changed = false;
    Frame::new()
        .fill(palette.bg)
        .stroke(Stroke::new(1.0_f32, palette.line))
        .corner_radius(style.rounding.input_cr())
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(label)
                        .font(bold_font(12.0))
                        .color(palette.frost),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.color_edit_button_srgba(color).changed() {
                        changed = true;
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "#{:02X}{:02X}{:02X}",
                            color.r(),
                            color.g(),
                            color.b()
                        ))
                        .font(data_font(11.5))
                        .color(palette.mute),
                    );
                });
            });
        });
    changed
}

/// Automatically renders any dynamic [`ConfigEntry`] inside a popup modal or settings panel!
pub fn render_config_entry(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    entry: &mut ConfigEntry,
) -> bool {
    let label = entry.label.clone();
    let desc = entry.description.clone();
    let key = entry.key.clone();

    match &mut entry.value {
        ConfigValue::Bool(v) => toggle_row(ui, palette, style, v, &label, desc.as_deref()).changed(),
        ConfigValue::Float {
            value,
            min,
            max,
            suffix,
        } => slider_row(ui, palette, style, value, *min..=*max, &label, suffix).changed(),
        ConfigValue::Int {
            value,
            min,
            max,
            suffix,
        } => {
            let mut f = *value as f32;
            let ch = slider_row(ui, palette, style, &mut f, (*min as f32)..=(*max as f32), &label, suffix).changed();
            if ch {
                *value = f.round() as i32;
            }
            ch
        }
        ConfigValue::Text {
            value,
            placeholder,
            secret,
        } => text_input(ui, palette, style, value, &label, placeholder, *secret).changed(),
        ConfigValue::Choice { selected, options } => {
            let opts: Vec<(usize, &str)> = options
                .iter()
                .enumerate()
                .map(|(i, s)| (i, s.as_str()))
                .collect();
            combo_row(ui, palette, style, ("cfg_choice", key), &label, selected, &opts)
        }
        ConfigValue::Color(c) => color_row(ui, palette, style, &label, c),
    }
}

/// Status badge with dot (`Online`, `Updating`, `Offline`, `VIP`, `Info`).
pub fn status_badge(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    kind: StatusKind,
    text: &str,
) {
    let (dot_col, text_col, border_col, bg_col) = match kind {
        StatusKind::Online => (
            palette.kush,
            palette.soft,
            palette.line,
            with_alpha(palette.bg, 0.85),
        ),
        StatusKind::Updating => (
            palette.resin,
            palette.resin,
            with_alpha(palette.resin, 0.50),
            with_alpha(palette.bg, 0.85),
        ),
        StatusKind::Offline => (
            palette.ember,
            palette.ember,
            with_alpha(palette.ember, 0.50),
            with_alpha(palette.bg, 0.85),
        ),
        StatusKind::Vip => (
            palette.resin,
            palette.resin,
            with_alpha(palette.resin, 0.55),
            with_alpha(palette.resin, 0.16),
        ),
        StatusKind::Info => (
            palette.accent_blue,
            palette.accent_blue,
            with_alpha(palette.accent_blue, 0.55),
            with_alpha(palette.accent_blue, 0.16),
        ),
    };

    Frame::new()
        .fill(bg_col)
        .stroke(Stroke::new(1.0_f32, border_col))
        .corner_radius(style.rounding.control_cr(18.0))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if !matches!(kind, StatusKind::Vip | StatusKind::Info) {
                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
                    ui.painter().circle_filled(dot_rect.center(), 2.8, dot_col);
                }
                ui.label(
                    egui::RichText::new(text.to_uppercase())
                        .font(bold_font(9.5))
                        .color(text_col),
                );
            });
        });
}

/// Compact pill tag.
pub fn tag(ui: &mut Ui, palette: Palette, style: &StyleConfig, text: &str, accent: bool) {
    Frame::new()
        .fill(palette.bg)
        .stroke(Stroke::new(1.0_f32, palette.line))
        .corner_radius(style.rounding.control_cr(18.0))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(text)
                    .font(data_font(11.5))
                    .color(if accent { palette.kush } else { palette.soft }),
            );
        });
}

/// Glowing neon progress bar.
pub fn progress_bar(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    fraction: f32,
    label: Option<&str>,
) {
    let frac = fraction.clamp(0.0, 1.0);
    let desired = Vec2::new(ui.available_width(), 9.0);
    let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());

    if ui.is_rect_visible(rect) {
        let r = CornerRadius::same(if style.rounding.global == 0 { 0 } else { 5 });
        let inner_r = CornerRadius::same(if style.rounding.global == 0 { 0 } else { 3 });
        ui.painter().rect_filled(rect, r, palette.bg);
        ui.painter()
            .rect_stroke(rect, r, Stroke::new(1.0_f32, palette.line), StrokeKind::Inside);

        let inner = rect.shrink(2.0);
        let fill_w = (inner.width() * frac).max(if frac > 0.0 { 6.0 } else { 0.0 });
        if fill_w > 0.0 {
            let fill_rect = Rect::from_min_size(inner.min, Vec2::new(fill_w, inner.height()));
            if style.glow.enabled && style.glow.button_intensity > 0.01 {
                let shadow = Shadow {
                    offset: [0, 0],
                    blur: style.glow.button_blur.min(10),
                    spread: 0,
                    color: with_alpha(palette.kush, style.glow.button_intensity * 1.4),
                };
                ui.painter().add(shadow.as_shape(fill_rect, inner_r));
            }
            ui.painter().rect_filled(fill_rect, inner_r, palette.kush);
        }
    }

    if let Some(txt) = label {
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(txt)
                .font(data_font(12.0))
                .color(palette.kush),
        );
    }
}

/// Crisp 1px horizontal divider in `palette.line`.
pub fn divider(ui: &mut Ui, palette: Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, palette.line),
    );
}

/// Compact collapsible category header with smoothly rotating `12px` vector chevron (`0° -> 90°`).
pub fn collapsible_category(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    id_salt: impl std::hash::Hash,
    title: &str,
    collapsed: &mut bool,
    count: Option<usize>,
) -> bool {
    let id = ui.make_persistent_id(("dank_cat", id_salt));
    let desired = Vec2::new(ui.available_width(), 22.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);

    if resp.clicked() {
        *collapsed = !*collapsed;
    }

    let open_t = ui
        .ctx()
        .animate_bool_with_time(id.with("open"), !*collapsed, style.anim_speed);
    let hov_t = ui
        .ctx()
        .animate_bool_responsive(id.with("hov"), resp.hovered());

    if ui.is_rect_visible(rect) {
        let chevron_center = Pos2::new(rect.left() + 8.0, rect.center().y);
        let col = mix(palette.kush, brighten(palette.kush, 1.15), hov_t);
        paint_rotated_chevron(
            ui.painter(),
            chevron_center,
            4.8,
            open_t * FRAC_PI_2,
            Stroke::new(1.7_f32, col),
        );

        ui.painter().text(
            Pos2::new(rect.left() + 20.0, rect.center().y),
            Align2::LEFT_CENTER,
            title.to_uppercase(),
            bold_font(11.0),
            col,
        );

        if let Some(n) = count {
            ui.painter().text(
                Pos2::new(rect.right() - 2.0, rect.center().y),
                Align2::RIGHT_CENTER,
                format!("{}", n),
                data_font(11.0),
                mix(palette.mute, palette.soft, hov_t),
            );
        }
    }

    !*collapsed
}

/// Compact pill/button with optional leading crisp `14px` vector [`Icon`] and reactive hover/press.
#[allow(clippy::too_many_arguments)]
pub fn pill_button_icon(
    ui: &mut Ui,
    style: &StyleConfig,
    icon: Option<Icon>,
    label: &str,
    font_id: egui::FontId,
    text_color: Color32,
    fill: Color32,
    stroke: Stroke,
    min_width: f32,
    height: f32,
    pad_x: f32,
    hover_border: Color32,
) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font_id, text_color);
    let icon_space = if icon.is_some() { 17.0 } else { 0.0 };
    let width = (galley.size().x + icon_space + pad_x * 2.0).max(min_width);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);

    if ui.is_rect_visible(rect) {
        let hov_t = ui
            .ctx()
            .animate_bool_responsive(response.id.with("hov"), response.hovered());
        let press_t = ui.ctx().animate_bool_responsive(
            response.id.with("press"),
            response.is_pointer_button_down_on(),
        );

        let draw_rect = rect
            .translate(Vec2::new(0.0, -0.7 * hov_t * (1.0 - press_t)))
            .shrink(0.65 * press_t);

        let draw_stroke = if stroke != Stroke::NONE {
            Stroke::new(stroke.width, mix(stroke.color, hover_border, hov_t))
        } else {
            stroke
        };
        let draw_fill = if fill != Color32::TRANSPARENT {
            brighten(fill, 1.0 + 0.05 * hov_t)
        } else {
            fill
        };
        let cr = style.rounding.control_cr(draw_rect.height());
        if draw_fill != Color32::TRANSPARENT {
            ui.painter().rect_filled(draw_rect, cr, draw_fill);
        }
        if draw_stroke != Stroke::NONE {
            ui.painter()
                .rect_stroke(draw_rect, cr, draw_stroke, StrokeKind::Inside);
        }

        let content_w = galley.size().x + icon_space;
        let start_x = draw_rect.center().x - content_w * 0.5;
        if let Some(ic) = icon {
            let ic_rect = Rect::from_center_size(
                Pos2::new(start_x + 6.0, draw_rect.center().y),
                Vec2::splat(13.0),
            );
            paint_icon_themed(ui.painter(), ic_rect, ic, style, text_color);
        }
        ui.painter().galley(
            Pos2::new(
                start_x + icon_space,
                draw_rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            text_color,
        );
    }

    response
}

/// Global search input bar with leading crisp `15px` search icon and inline `×` clear button.
pub fn global_search_input(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    query: &mut String,
    hint: &str,
) {
    let id = ui.make_persistent_id("dank_global_search");
    let focused = ui.memory(|m| m.has_focus(id));
    let border = if focused { palette.kush } else { palette.line };

    Frame::new()
        .fill(palette.bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(style.rounding.control_cr(30.0))
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(17.0), Sense::hover());
                paint_icon_themed(
                    ui.painter(),
                    ic_r,
                    Icon::Search,
                    style,
                    if focused { palette.kush } else { palette.mute },
                );

                let text_w =
                    (ui.available_width() - if query.is_empty() { 4.0 } else { 26.0 }).max(80.0);
                ui.add(
                    TextEdit::singleline(query)
                        .id(id)
                        .hint_text(
                            egui::RichText::new(hint)
                                .font(body_font(12.2))
                                .color(palette.mute),
                        )
                        .font(body_font(12.5))
                        .text_color(palette.frost)
                        .frame(false)
                        .desired_width(text_w),
                );

                if !query.is_empty() {
                    let (clr_rect, clr_resp) =
                        ui.allocate_exact_size(Vec2::splat(19.0), Sense::click());
                    let clr_resp = clr_resp
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text("Clear search");
                    let cr = style.rounding.control_cr(19.0);
                    ui.painter().rect_filled(clr_rect, cr, palette.panel_2);
                    ui.painter().rect_stroke(
                        clr_rect,
                        cr,
                        Stroke::new(
                            1.0_f32,
                            if clr_resp.hovered() {
                                palette.kush
                            } else {
                                palette.line
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    paint_icon_themed(
                        ui.painter(),
                        Rect::from_center_size(clr_rect.center(), Vec2::splat(11.0)),
                        Icon::Close,
                        style,
                        if clr_resp.hovered() {
                            palette.frost
                        } else {
                            palette.mute
                        },
                    );
                    if clr_resp.clicked() {
                        query.clear();
                    }
                }
            });
        });
}

/// Control mode for a reactive [`feature_card`].
pub enum FeatureControl<'a> {
    Toggle(&'a mut bool),
    Action(&'a str),
    LockedOn(&'a str),
}

/// Output from [`feature_card`].
#[derive(Debug, Clone, Copy, Default)]
pub struct FeatureCardOutput {
    /// `true` when clicking the card body (opens the DankLoader-style popup modal!).
    pub clicked: bool,
    /// `true` while the pointer is hovering anywhere on this card (used for Hover-to-Keybind!).
    pub hovered: bool,
    pub toggled: bool,
    pub action_clicked: bool,
    pub favorite_toggled: bool,
    pub keybind_clicked: bool,
    pub keybind_cleared: bool,
}

/// Reactive Plugin / Template Card:
/// - Vertically centered `17px` vector favorite star + optional `18px` plugin icon
/// - Vertically centered right-side controls (`Bind` pill + solid `toggle_switch` / `Action` / `LockedOn`)
/// - Click card body (`out.clicked`) to open a clean DankLoader-style popup modal!
#[allow(clippy::too_many_arguments)]
pub fn feature_card(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    id_salt: &str,
    icon: Option<Icon>,
    title: &str,
    description: &str,
    favorite: Option<&mut bool>,
    keybind_label: Option<(&str, bool)>,
    control: FeatureControl<'_>,
) -> FeatureCardOutput {
    let mut out = FeatureCardOutput::default();
    let card_id = ui.make_persistent_id(("dank_fcard", id_salt));

    let is_active = match &control {
        FeatureControl::Toggle(on) => **on,
        FeatureControl::LockedOn(_) => true,
        FeatureControl::Action(_) => false,
    };

    let was_hov = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(card_id.with("hov")).unwrap_or(false));
    let hov_t = ui.ctx().animate_bool_responsive(card_id.with("anim"), was_hov);

    let base_border = if is_active {
        with_alpha(palette.kush, 0.52)
    } else {
        palette.line
    };
    let card_border = mix(base_border, palette.card_hover_border(), hov_t * 0.75);
    let base_fill = if is_active { palette.panel_2 } else { palette.bg };
    let card_fill = mix(base_fill, palette.panel_2, 0.35 * hov_t);
    let cr = style.rounding.card_cr();

    let shadow_slot = ui.painter().add(Shape::Noop);
    let mut interacted_child = false;

    let frame_resp = Frame::new()
        .fill(card_fill)
        .stroke(Stroke::new(1.0_f32, card_border))
        .corner_radius(cr)
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            let inner_w = ui.available_width();
            ui.set_width(inner_w);

            let header_h = 38.0;
            let (header_rect, _) =
                ui.allocate_exact_size(Vec2::new(inner_w, header_h), Sense::hover());
            let cy = header_rect.center().y;
            let title_y = cy - 8.5;
            let desc_y = cy + 8.5;

            let mut cursor_x = header_rect.min.x;

            // 1. Vertically centered 17px vector Favorite Star
            if let Some(fav) = favorite {
                let star_rect = Rect::from_center_size(Pos2::new(cursor_x + 10.0, cy), Vec2::splat(22.0));
                let star_resp = ui
                    .interact(star_rect, card_id.with("fav"), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Save to Favorites");
                if star_resp.clicked() {
                    *fav = !*fav;
                    out.favorite_toggled = true;
                    interacted_child = true;
                }
                if ui.is_rect_visible(header_rect) {
                    let ic = if *fav {
                        Icon::StarFilled
                    } else {
                        Icon::StarOutline
                    };
                    let star_col = if star_resp.hovered() {
                        palette.kush
                    } else if *fav {
                        palette.resin
                    } else {
                        palette.mute
                    };
                    paint_icon_themed(
                        ui.painter(),
                        Rect::from_center_size(star_rect.center(), Vec2::splat(18.0)),
                        ic,
                        style,
                        star_col,
                    );
                }
                cursor_x += 29.0;
            }

            // 2. Optional vertically centered crisp 19.5px plugin icon (smooth color change when enabled, zero circle blob!)
            if let Some(ic) = icon {
                let act_t = ui
                    .ctx()
                    .animate_bool_responsive(card_id.with("act_ic"), is_active);
                let ic_rect = Rect::from_center_size(Pos2::new(cursor_x + 10.0, cy), Vec2::splat(19.5));
                let ic_col = mix(palette.soft, palette.kush, act_t);
                paint_icon_themed(ui.painter(), ic_rect, ic, style, ic_col);
                cursor_x += 28.0;
            } else if cursor_x == header_rect.min.x {
                cursor_x += 2.0;
            }

            // 3. Vertically centered right-side controls
            let controls_resp = ui.allocate_new_ui(
                egui::UiBuilder::new()
                    .max_rect(header_rect)
                    .layout(Layout::right_to_left(Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;

                    match control {
                        FeatureControl::LockedOn(label) => {
                            let badge_w = 92.0;
                            let badge_h = 23.0;
                            let (badge_rect, _) = ui.allocate_exact_size(
                                Vec2::new(badge_w, badge_h),
                                Sense::hover(),
                            );
                            if ui.is_rect_visible(badge_rect) {
                                let bcr = style.rounding.control_cr(badge_h);
                                ui.painter().rect_filled(
                                    badge_rect,
                                    bcr,
                                    with_alpha(palette.kush, 0.13),
                                );
                                ui.painter().rect_stroke(
                                    badge_rect,
                                    bcr,
                                    Stroke::new(1.0_f32, with_alpha(palette.kush, 0.48)),
                                    StrokeKind::Inside,
                                );
                                ui.painter().circle_filled(
                                    Pos2::new(badge_rect.left() + 11.0, badge_rect.center().y),
                                    3.0,
                                    palette.kush,
                                );
                                ui.painter().text(
                                    Pos2::new(badge_rect.left() + 20.0, badge_rect.center().y),
                                    Align2::LEFT_CENTER,
                                    label,
                                    bold_font(10.0),
                                    palette.kush,
                                );
                            }
                        }
                        FeatureControl::Action(label) => {
                            let r = pill_button_icon(
                                ui,
                                style,
                                Some(Icon::Play),
                                label,
                                bold_font(11.5),
                                palette.ink,
                                palette.kush,
                                Stroke::NONE,
                                66.0,
                                24.0,
                                10.0,
                                palette.kush,
                            );
                            if r.clicked() {
                                out.action_clicked = true;
                                interacted_child = true;
                            }
                        }
                        FeatureControl::Toggle(on) => {
                            let r = toggle_switch(ui, palette, style, on);
                            if r.changed() {
                                out.toggled = true;
                                interacted_child = true;
                            }
                        }
                    }

                    // Dynamic keybind pill
                    if let Some((kb_text, capturing_or_bound)) = keybind_label {
                        let resp = pill_button_icon(
                            ui,
                            style,
                            None,
                            kb_text,
                            data_font(11.5),
                            if capturing_or_bound {
                                palette.kush
                            } else {
                                palette.mute
                            },
                            palette.panel,
                            Stroke::new(
                                1.0_f32,
                                if kb_text == "Press Key..." {
                                    palette.kush
                                } else {
                                    palette.line
                                },
                            ),
                            48.0,
                            23.0,
                            9.0,
                            palette.kush,
                        )
                        .on_hover_text("Left-click to bind hotkey · Right-click or Esc to clear");

                        if resp.clicked() {
                            out.keybind_clicked = true;
                            interacted_child = true;
                        } else if resp.secondary_clicked() {
                            out.keybind_cleared = true;
                            interacted_child = true;
                        }
                    }
                },
            );

            // 4. Clipped title & description + clickable body region (opens popup modal)
            if ui.is_rect_visible(header_rect) {
                let controls_left = controls_resp.response.rect.left();
                let text_clip = Rect::from_min_max(
                    Pos2::new(cursor_x, header_rect.min.y),
                    Pos2::new((controls_left - 8.0).max(cursor_x + 30.0), header_rect.max.y),
                );
                let text_painter = ui.painter().with_clip_rect(text_clip);
                text_painter.text(
                    Pos2::new(cursor_x, title_y),
                    Align2::LEFT_CENTER,
                    title,
                    bold_font(12.8),
                    palette.frost,
                );
                text_painter.text(
                    Pos2::new(cursor_x, desc_y),
                    Align2::LEFT_CENTER,
                    description,
                    body_font(11.3),
                    palette.soft,
                );

                let body_resp = ui
                    .interact(text_clip, card_id.with("body_click"), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Click to configure");
                if body_resp.clicked() && !interacted_child {
                    out.clicked = true;
                }
            }
        });

    let rect = frame_resp.response.rect;
    let is_hov = ui.rect_contains_pointer(rect);
    out.hovered = is_hov;
    ui.ctx()
        .data_mut(|d| d.insert_temp(card_id.with("hov"), is_hov));

    let glow = style.glow;
    if glow.enabled && glow.card_blur > 0 && glow.card_intensity > 0.005 && hov_t > 0.02 {
        let shadow = Shadow {
            offset: [0, 3],
            blur: glow.card_blur,
            spread: 0,
            color: with_alpha(palette.kush, glow.card_intensity * hov_t),
        };
        ui.painter().set(shadow_slot, shadow.as_shape(rect, cr));
    }

    out
}

/// Virtualized ring-buffer log monitor console (O(visible rows) — handles 10,000+ entries at 60fps!).
pub fn log_console<'a>(
    ui: &mut Ui,
    palette: Palette,
    style: &StyleConfig,
    id_salt: impl std::hash::Hash,
    entries: impl Iterator<Item = &'a LogEntry>,
    max_height: f32,
) {
    let rows: Vec<&'a LogEntry> = entries.collect();
    let row_h = 18.0_f32;
    Frame::new()
        .fill(palette.bg)
        .stroke(Stroke::new(1.0_f32, palette.line))
        .corner_radius(style.rounding.input_cr())
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
                .id_salt(id_salt)
                .max_height(max_height)
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .show_rows(ui, row_h, rows.len(), |ui, range| {
                    for entry in &rows[range] {
                        let col = match entry.kind {
                            NoticeKind::Ok => palette.kush,
                            NoticeKind::Warn => palette.resin,
                            NoticeKind::Err => palette.ember,
                        };
                        ui.horizontal(|ui| {
                            ui.set_min_height(row_h);
                            ui.spacing_mut().item_spacing.x = 7.0;
                            ui.label(
                                egui::RichText::new(&entry.timestamp)
                                    .font(data_font(11.0))
                                    .color(palette.mute),
                            );
                            let (d, _) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
                            ui.painter().circle_filled(d.center(), 2.6, col);
                            ui.label(
                                egui::RichText::new(format!("[{}]", entry.source))
                                    .font(bold_font(11.0))
                                    .color(col),
                            );
                            ui.label(
                                egui::RichText::new(&entry.message)
                                    .font(body_font(11.5))
                                    .color(palette.frost),
                            );
                        });
                    }
                });
        });
}

/// Floating top-left overlay watermark pill (for internal DXGI game overlays).
pub fn watermark_pill(
    ctx: &egui::Context,
    palette: Palette,
    style: &StyleConfig,
    brand_white: &str,
    brand_accent: &str,
    status_text: &str,
    offset: Vec2,
) {
    let time = if style.ambient_animations {
        ctx.input(|i| i.time) as f32
    } else {
        0.0
    };
    egui::Area::new(egui::Id::new("dank_watermark_pill"))
        .order(egui::Order::Foreground)
        .anchor(Align2::LEFT_TOP, offset)
        .interactable(false)
        .show(ctx, |ui| {
            Frame::new()
                .fill(with_alpha(palette.panel, 0.92))
                .stroke(Stroke::new(1.0_f32, with_alpha(palette.kush, 0.43)))
                .corner_radius(style.rounding.control_cr(28.0))
                .inner_margin(Margin::symmetric(14, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (leaf_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                        crate::leaf::paint_leaf(
                            ui.painter(),
                            leaf_rect,
                            palette,
                            time,
                            false,
                            style.ambient_animations,
                            1.0,
                        );
                        if style.ambient_animations {
                            ui.ctx()
                                .request_repaint_after(std::time::Duration::from_millis(33));
                        }

                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.label(
                            egui::RichText::new(brand_white)
                                .font(bold_font(13.0))
                                .color(Color32::WHITE),
                        );
                        ui.label(
                            egui::RichText::new(brand_accent)
                                .font(bold_font(13.0))
                                .color(palette.kush),
                        );
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new("·")
                                .font(body_font(13.0))
                                .color(palette.mute),
                        );
                        ui.label(
                            egui::RichText::new(status_text)
                                .font(data_font(12.0))
                                .color(palette.soft),
                        );
                    });
                });
        });
}

/// Crisp custom software cursor overlay (for DXGI games that hide the hardware cursor).
pub fn render_cursor_overlay(ctx: &egui::Context, palette: Palette) {
    let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) else {
        return;
    };
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::new("dank_cursor_overlay"),
    ));
    let tip = pos;
    let p1 = Pos2::new(tip.x, tip.y + 15.0);
    let p2 = Pos2::new(tip.x + 4.2, tip.y + 11.5);
    let p3 = Pos2::new(tip.x + 10.5, tip.y + 11.5);
    painter.add(Shape::convex_polygon(
        vec![tip, p1, p2, p3],
        palette.kush,
        Stroke::new(1.2_f32, palette.ink),
    ));
}
