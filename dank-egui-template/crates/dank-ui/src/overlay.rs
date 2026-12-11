use crate::framework::keybinds::PendingHoverBind;
use crate::icons::{Icon, paint_icon_themed};
use crate::leaf::leaf_widget;
use crate::theme::{Palette, StyleConfig, body_font, bold_font, data_font, display_font, with_alpha};
use crate::widgets::{
    danger_button, divider, ghost_button, paint_shell_frame, primary_button, progress_bar, tag,
};
use egui::{
    Align, Area, Color32, ColorImage, Context, CornerRadius, CursorIcon, Frame, Id, Key, Layout,
    Margin, Mesh, Order, Pos2, Rect, Sense, Shadow, Shape, Stroke, StrokeKind, TextureHandle,
    TextureId, TextureOptions, Ui, Vec2, epaint::Vertex,
};
use std::f32::consts::TAU;
use std::time::Duration;

/// Decodes embedded or disk PNG bytes into an [`egui::TextureHandle`] with full alpha support.
#[cfg(feature = "png-loader")]
pub fn load_png_texture(ctx: &Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let buf_len = reader.output_buffer_size()?;
    let mut buf = vec![0u8; buf_len];
    let info = reader.next_frame(&mut buf).ok()?;
    let raw = &buf[..info.buffer_size()];
    let size = [info.width as usize, info.height as usize];

    let color_image = match info.color_type {
        png::ColorType::Rgba => ColorImage::from_rgba_unmultiplied(size, raw),
        png::ColorType::Rgb => ColorImage::from_rgb(size, raw),
        png::ColorType::GrayscaleAlpha => {
            let mut rgba = Vec::with_capacity(size[0] * size[1] * 4);
            for chunk in raw.chunks_exact(2) {
                rgba.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
            }
            ColorImage::from_rgba_unmultiplied(size, &rgba)
        }
        png::ColorType::Grayscale => {
            let mut rgba = Vec::with_capacity(size[0] * size[1] * 4);
            for &g in raw {
                rgba.extend_from_slice(&[g, g, g, 255]);
            }
            ColorImage::from_rgba_unmultiplied(size, &rgba)
        }
        png::ColorType::Indexed => return None,
    };

    Some(ctx.load_texture(name, color_image, TextureOptions::LINEAR))
}

/// Visual artwork shown rotating in the pre-app [`standalone_splash`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SplashVisual {
    /// Custom rotating PNG/texture (e.g. `sign.png`).
    Image(TextureId),
    /// Vector 7-leaflet cannabis emblem.
    #[default]
    WeedLeaf,
}

/// Visual backdrop style for the pre-app animated [`standalone_splash`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SplashStyle {
    /// 100% transparent backdrop — ONLY the rotating emblem/image, crisp text, and progress bar float on screen!
    #[default]
    TransparentEmblem,
    /// Compact centered floating splash modal card on the transparent viewport.
    FloatingModal,
}

/// Paints a smoothly rotated textured quad centered at `center` with `size`, `angle_rad`, and `tint`.
pub fn paint_rotated_image(
    painter: &egui::Painter,
    tex_id: TextureId,
    center: Pos2,
    size: Vec2,
    angle_rad: f32,
    tint: Color32,
) {
    let hw = size.x * 0.5;
    let hh = size.y * 0.5;
    let (sa, ca) = angle_rad.sin_cos();
    let rot = |x: f32, y: f32| -> Pos2 {
        Pos2::new(center.x + x * ca - y * sa, center.y + x * sa + y * ca)
    };

    let mut mesh = Mesh::with_texture(tex_id);
    mesh.vertices.push(Vertex {
        pos: rot(-hw, -hh),
        uv: Pos2::new(0.0, 0.0),
        color: tint,
    });
    mesh.vertices.push(Vertex {
        pos: rot(hw, -hh),
        uv: Pos2::new(1.0, 0.0),
        color: tint,
    });
    mesh.vertices.push(Vertex {
        pos: rot(hw, hh),
        uv: Pos2::new(1.0, 1.0),
        color: tint,
    });
    mesh.vertices.push(Vertex {
        pos: rot(-hw, hh),
        uv: Pos2::new(0.0, 1.0),
        color: tint,
    });
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(Shape::mesh(mesh));
}

/// Renders the **pre-app animated Splash Screen** BEFORE the main app shell renders.
///
/// Features smooth cubic ease-out fade-in + elastic pop-in, dual counter-rotating segmented neon
/// tech rings + live progress arc around the spinning image/emblem, and pure 100% transparent
/// background (`SplashStyle::TransparentEmblem`).
#[allow(clippy::too_many_arguments)]
pub fn standalone_splash(
    ctx: &Context,
    palette: Palette,
    style: &StyleConfig,
    splash_style: SplashStyle,
    visual: SplashVisual,
    brand_white: &str,
    brand_accent: &str,
    step_label: &str,
    progress: f32,
    fade_in: f32,
    fade_out: f32,
) {
    let fi = fade_in.clamp(0.0, 1.0);
    // Smooth cubic ease-out for fade-in
    let ease_in = 1.0 - (1.0 - fi).powi(3);
    let fo = fade_out.clamp(0.0, 1.0);
    let opacity = (ease_in * (1.0 - fo)).clamp(0.0, 1.0);
    if opacity <= 0.01 {
        return;
    }

    // Subtle elastic pop-in (0.86 -> 1.02 -> 1.0) & gentle scale-up on fade-out
    let pop_scale = if fi < 1.0 {
        0.86 + 0.14 * ease_in + (fi * std::f32::consts::PI).sin() * 0.025
    } else {
        1.0 + fo * 0.04
    };

    let time = ctx.input(|i| i.time) as f32;
    ctx.request_repaint_after(Duration::from_millis(16));

    egui::CentralPanel::default()
        .frame(Frame::new().fill(Color32::TRANSPARENT).inner_margin(Margin::same(0)))
        .show(ctx, |ui| {
            let screen = ui.available_rect_before_wrap();
            let card_size = Vec2::new(340.0, 278.0) * pop_scale;
            let card_rect = Rect::from_center_size(screen.center(), card_size);

            if splash_style == SplashStyle::FloatingModal {
                let mut faded_style = style.clone();
                faded_style.glow.shell_intensity *= opacity;
                faded_style.glow.shell_shadow_alpha *= opacity;
                paint_shell_frame(
                    ui.painter(),
                    card_rect,
                    palette,
                    &faded_style,
                    with_alpha(palette.panel, 0.96 * opacity),
                );
                ui.painter().rect_stroke(
                    card_rect,
                    style.rounding.shell_cr(),
                    Stroke::new(1.0_f32, with_alpha(palette.shell_border(), opacity)),
                    StrokeKind::Inside,
                );
            }

            let mut inner = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(card_rect.shrink2(Vec2::new(24.0, 16.0)))
                    .layout(Layout::top_down(Align::Center)),
            );
            inner.multiply_opacity(opacity);

            let (emblem_rect, _) = inner.allocate_exact_size(Vec2::splat(134.0), Sense::hover());
            let ec = emblem_rect.center();

            // Crisp counter-rotating dual neon tech rings around the rotating emblem!
            let outer_r = 63.0 * pop_scale;
            let inner_r = 55.0 * pop_scale;

            // 1. Subtle track ring
            inner.painter().circle_stroke(
                ec,
                inner_r,
                Stroke::new(1.2_f32, with_alpha(palette.line, 0.70 * opacity)),
            );

            // 2. Live progress arc in `kush` sweeping smoothly from 12 o'clock
            let p_clamped = progress.clamp(0.02, 1.0);
            let arc_segs = ((p_clamped * 44.0).ceil() as usize).max(6);
            let mut arc_pts = Vec::with_capacity(arc_segs + 1);
            for i in 0..=arc_segs {
                let a = -std::f32::consts::FRAC_PI_2 + (p_clamped * TAU) * (i as f32 / arc_segs as f32);
                arc_pts.push(Pos2::new(ec.x + a.cos() * inner_r, ec.y + a.sin() * inner_r));
            }
            inner.painter().add(Shape::line(
                arc_pts,
                Stroke::new(2.2_f32, with_alpha(palette.kush, 0.92 * opacity)),
            ));

            // 3. Outer counter-rotating segmented `haze` + `kush` tech arcs & 4 crisp orbital ticks
            for seg in 0..4 {
                let base_a = -(time * 0.95) + (seg as f32) * std::f32::consts::FRAC_PI_2;
                let col = if seg % 2 == 0 { palette.kush } else { palette.haze };
                let mut seg_pts = Vec::with_capacity(8);
                for k in 0..=7 {
                    let a = base_a + (k as f32 / 7.0) * 0.85;
                    seg_pts.push(Pos2::new(ec.x + a.cos() * outer_r, ec.y + a.sin() * outer_r));
                }
                inner.painter().add(Shape::line(
                    seg_pts,
                    Stroke::new(1.4_f32, with_alpha(col, 0.65 * opacity)),
                ));
                let dot_a = base_a + 1.15;
                inner.painter().circle_filled(
                    Pos2::new(ec.x + dot_a.cos() * outer_r, ec.y + dot_a.sin() * outer_r),
                    2.0,
                    with_alpha(col, 0.85 * opacity),
                );
            }

            // 4. Center rotating custom image or weed leaf
            match visual {
                SplashVisual::Image(tex_id) => {
                    let angle = (time * 1.55) % TAU;
                    let pulse = 0.96 + 0.05 * (time * 3.4).sin().abs();
                    let tint = Color32::from_white_alpha((255.0 * opacity).round() as u8);
                    paint_rotated_image(
                        inner.painter(),
                        tex_id,
                        ec,
                        Vec2::splat(90.0 * pulse * pop_scale),
                        angle,
                        tint,
                    );
                }
                SplashVisual::WeedLeaf => {
                    let leaf_box = Rect::from_center_size(ec, Vec2::splat(88.0 * pop_scale));
                    crate::leaf::paint_leaf(
                        inner.painter(),
                        leaf_box,
                        palette,
                        time,
                        true,
                        true,
                        opacity,
                    );
                }
            }

            inner.add_space(10.0);

            // Crisp brand text with subtle 1px drop shadow — single Galley layout per span (zero duplicate layout!)
            let (title_rect, _) =
                inner.allocate_exact_size(Vec2::new(inner.available_width(), 24.0), Sense::hover());
            let f_disp = display_font(20.0);
            let g1 = inner.painter().layout_no_wrap(
                brand_white.to_owned(),
                f_disp.clone(),
                Color32::PLACEHOLDER,
            );
            let g2 = inner.painter().layout_no_wrap(
                brand_accent.to_owned(),
                f_disp,
                Color32::PLACEHOLDER,
            );
            let g1_w = g1.size().x;
            let total_w = g1_w + g2.size().x;
            let sx = title_rect.center().x - total_w * 0.5;
            let ty = title_rect.center().y - g1.size().y * 0.5;
            let sh_col = Color32::from_black_alpha((195.0 * opacity).round() as u8);
            inner
                .painter()
                .galley(Pos2::new(sx + 1.5, ty + 1.5), std::sync::Arc::clone(&g1), sh_col);
            inner.painter().galley(
                Pos2::new(sx + g1_w + 1.5, ty + 1.5),
                std::sync::Arc::clone(&g2),
                sh_col,
            );
            inner.painter().galley(Pos2::new(sx, ty), g1, Color32::WHITE);
            inner
                .painter()
                .galley(Pos2::new(sx + g1_w, ty), g2, palette.kush);

            inner.add_space(4.0);
            // Crisp step label with subtle shadow (single Galley reused for shadow + text!)
            let (step_rect, _) =
                inner.allocate_exact_size(Vec2::new(inner.available_width(), 16.0), Sense::hover());
            let step_g = inner.painter().layout_no_wrap(
                step_label.to_owned(),
                body_font(12.0),
                Color32::PLACEHOLDER,
            );
            let stx = step_rect.center().x - step_g.size().x * 0.5;
            let sty = step_rect.center().y - step_g.size().y * 0.5;
            inner.painter().galley(
                Pos2::new(stx + 1.0, sty + 1.0),
                std::sync::Arc::clone(&step_g),
                sh_col,
            );
            inner
                .painter()
                .galley(Pos2::new(stx, sty), step_g, palette.frost);

            inner.add_space(12.0);
            let pct = format!("{}%", (progress.clamp(0.0, 1.0) * 100.0).round() as i32);
            progress_bar(&mut inner, palette, style, progress, Some(&pct));
        });
}

/// User decision returned by [`hover_bind_confirm_modal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoverBindDecision {
    None,
    Confirm,
    Unbind,
    Cancel,
}

/// Crisp confirmation modal triggered when the user hovers any bindable GUI element and presses a key.
pub fn hover_bind_confirm_modal(
    ctx: &Context,
    palette: Palette,
    style: &StyleConfig,
    bounds: Rect,
    pending: &PendingHoverBind,
) -> HoverBindDecision {
    let mut decision = HoverBindDecision::None;

    // Keyboard shortcuts inside the prompt: Enter confirms, Esc cancels!
    ctx.input(|i| {
        if i.key_pressed(Key::Enter) {
            decision = HoverBindDecision::Confirm;
        } else if i.key_pressed(Key::Escape) {
            decision = HoverBindDecision::Cancel;
        }
    });
    if decision != HoverBindDecision::None {
        return decision;
    }

    let mut open = true;
    let key_name = pending.proposed_key.name().to_uppercase();

    modal(
        ctx,
        palette,
        style,
        bounds,
        "hover_bind_confirm_modal",
        Some(Icon::Key),
        "BIND HOTKEY",
        &mut open,
        390.0,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(
                    egui::RichText::new("Bind")
                        .font(body_font(12.5))
                        .color(palette.soft),
                );
                tag(ui, palette, style, &key_name, true);
                ui.label(
                    egui::RichText::new("to")
                        .font(body_font(12.5))
                        .color(palette.soft),
                );
                ui.label(
                    egui::RichText::new(&pending.label)
                        .font(bold_font(12.8))
                        .color(palette.frost),
                );
                ui.label(
                    egui::RichText::new("?")
                        .font(body_font(12.5))
                        .color(palette.soft),
                );
            });

            if let Some(prev) = pending.existing_key {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(format!(
                        "Currently bound to [{}]. Confirming will replace it.",
                        prev.name().to_uppercase()
                    ))
                    .font(body_font(11.3))
                    .color(palette.mute),
                );
            }

            if let Some(ref conflict) = pending.conflict_label {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(format!(
                        "Note: [{}] is currently used by '{}' and will be reassigned.",
                        key_name, conflict
                    ))
                    .font(body_font(11.3))
                    .color(palette.resin),
                );
            }

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if pending.existing_key.is_some()
                    && danger_button(ui, palette, style, "Unbind").clicked()
                {
                    decision = HoverBindDecision::Unbind;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if primary_button(ui, palette, style, &format!("Bind {}", key_name)).clicked() {
                        decision = HoverBindDecision::Confirm;
                    }
                    if ghost_button(ui, palette, style, "Cancel").clicked() {
                        decision = HoverBindDecision::Cancel;
                    }
                });
            });
        },
    );

    if !open && decision == HoverBindDecision::None {
        decision = HoverBindDecision::Cancel;
    }

    decision
}

/// Renders a centered, auto-sized, pixel-aligned modal dialog clipped cleanly inside `bounds`,
/// with smooth open fade + scale animation and global rounding alignment.
#[allow(clippy::too_many_arguments)]
pub fn modal(
    ctx: &Context,
    palette: Palette,
    style: &StyleConfig,
    bounds: Rect,
    id_salt: impl std::hash::Hash,
    icon: Option<Icon>,
    title: &str,
    open: &mut bool,
    width: f32,
    content: impl FnOnce(&mut Ui),
) {
    let id = Id::new(id_salt);
    let anim_t = ctx.animate_bool_with_time(id.with("open_anim"), *open, style.anim_speed);
    if !*open && anim_t <= 0.01 {
        return;
    }

    let height_key = id.with("measured_h");
    let prev_h = ctx
        .data(|d| d.get_temp::<f32>(height_key))
        .unwrap_or(140.0);
    let shell_cr = style.rounding.shell_cr();

    Area::new(id)
        .fixed_pos(bounds.min)
        .order(Order::Foreground)
        .show(ctx, |ui| {
            let (backdrop_rect, backdrop_resp) =
                ui.allocate_exact_size(bounds.size(), Sense::click());

            ui.painter().rect_filled(
                backdrop_rect,
                shell_cr,
                Color32::from_black_alpha((186.0 * anim_t).round() as u8),
            );

            let scale = 0.96 + 0.04 * anim_t;
            let modal_w = (width.min(bounds.width() - 36.0)) * scale;
            let max_h = (bounds.height() - 48.0).max(120.0);
            let modal_h = (prev_h.clamp(96.0, max_h)) * scale;
            let modal_rect =
                Rect::from_center_size(backdrop_rect.center(), Vec2::new(modal_w, modal_h));

            if backdrop_resp.clicked() && *open {
                if let Some(pos) = backdrop_resp.interact_pointer_pos() {
                    if !modal_rect.contains(pos) {
                        *open = false;
                    }
                }
            }

            let bg_slot = ui.painter().add(Shape::Noop);

            let pad_x = 18.0;
            let pad_y = 14.0;
            let inner_w = (modal_w - pad_x * 2.0).max(80.0);
            let inner_rect = Rect::from_min_size(
                egui::pos2(modal_rect.left() + pad_x, modal_rect.top() + pad_y),
                Vec2::new(inner_w, (max_h - pad_y * 2.0).max(60.0)),
            );

            let mut modal_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(inner_rect)
                    .layout(Layout::top_down(Align::LEFT)),
            );
            modal_ui.set_clip_rect(modal_rect);
            modal_ui.multiply_opacity(anim_t);

            let body_resp = modal_ui.vertical(|ui| {
                ui.set_width(inner_w);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if let Some(ic) = icon {
                        let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                        paint_icon_themed(ui.painter(), ic_r, ic, style, palette.kush);
                    }
                    ui.label(
                        egui::RichText::new(title)
                            .font(display_font(15.0))
                            .color(palette.frost),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (cr, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                        let col = if resp.hovered() {
                            palette.frost
                        } else {
                            palette.mute
                        };
                        paint_icon_themed(
                            ui.painter(),
                            Rect::from_center_size(cr.center(), Vec2::splat(17.0)),
                            Icon::Close,
                            style,
                            col,
                        );
                        if resp.clicked() {
                            *open = false;
                        }
                    });
                });

                ui.add_space(8.0);
                divider(ui, palette);
                ui.add_space(9.0);

                content(ui);
            });

            if *open {
                let used_h =
                    (body_resp.response.rect.bottom() - inner_rect.top()).max(60.0) + pad_y * 2.0;
                if (used_h - prev_h).abs() > 1.0 {
                    ctx.data_mut(|d| d.insert_temp(height_key, used_h));
                    ctx.request_repaint();
                }
            }

            let final_rect = Rect::from_center_size(
                backdrop_rect.center(),
                Vec2::new(modal_w, (prev_h.clamp(96.0, max_h)) * scale),
            );
            let mut bg_shapes = Vec::with_capacity(4);
            let drop_shadow = Shadow {
                offset: [0, 6],
                blur: 18,
                spread: 0,
                color: Color32::from_black_alpha((125.0 * anim_t).round() as u8),
            };
            bg_shapes.push(Shape::from(drop_shadow.as_shape(final_rect, shell_cr)));
            if style.glow.enabled && style.glow.shell_blur > 0 && style.glow.shell_intensity > 0.005
            {
                let glow_shadow = Shadow {
                    offset: [0, 0],
                    blur: style.glow.shell_blur,
                    spread: 0,
                    color: with_alpha(palette.kush, style.glow.shell_intensity * anim_t),
                };
                bg_shapes.push(Shape::from(glow_shadow.as_shape(final_rect, shell_cr)));
            }
            bg_shapes.push(Shape::rect_filled(
                final_rect,
                shell_cr,
                with_alpha(palette.panel, anim_t),
            ));
            bg_shapes.push(Shape::rect_stroke(
                final_rect,
                shell_cr,
                Stroke::new(1.0_f32, with_alpha(palette.shell_border(), anim_t)),
                StrokeKind::Inside,
            ));
            ui.painter().set(bg_slot, Shape::Vec(bg_shapes));
        });
}

/// Animated spinning-leaf task progress overlay inside `bounds` (below the titlebar).
pub fn loading_overlay(
    ctx: &Context,
    palette: Palette,
    style: &StyleConfig,
    bounds: Rect,
    title: &str,
    step_detail: &str,
    progress: Option<f32>,
    can_cancel: bool,
) -> bool {
    let mut cancelled = false;
    let inner_r = style.rounding.shell().saturating_sub(1);
    let overlay_rect = Rect::from_min_max(
        egui::pos2(bounds.left() + 1.0, bounds.top() + 44.0),
        egui::pos2(bounds.right() - 1.0, bounds.bottom() - 1.0),
    );

    Area::new(Id::new("dank_loading_overlay"))
        .fixed_pos(overlay_rect.min)
        .order(Order::Foreground)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(overlay_rect.size(), Sense::click());
            ui.painter().rect_filled(
                rect,
                CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: inner_r,
                    se: inner_r,
                },
                with_alpha(palette.bg, 0.95),
            );

            let content_w = 280.0_f32.min(rect.width() - 40.0);
            let content_rect = Rect::from_center_size(rect.center(), Vec2::new(content_w, 240.0));
            let mut inner = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(content_rect)
                    .layout(Layout::top_down(Align::Center)),
            );

            leaf_widget(&mut inner, palette, 76.0, true, true);
            inner.add_space(14.0);

            inner.label(
                egui::RichText::new(title)
                    .font(display_font(15.5))
                    .color(palette.kush),
            );
            inner.add_space(4.0);
            inner.label(
                egui::RichText::new(step_detail)
                    .font(body_font(12.0))
                    .color(palette.soft),
            );

            inner.add_space(16.0);
            let frac = progress.unwrap_or_else(|| {
                let t = inner.ctx().input(|i| i.time) as f32;
                0.25 + 0.55 * (0.5 + 0.5 * (t * 2.2).sin())
            });
            let pct_label =
                progress.map(|p| format!("{}%", (p.clamp(0.0, 1.0) * 100.0).round() as i32));
            progress_bar(&mut inner, palette, style, frac, pct_label.as_deref());

            if progress.is_none() {
                inner.add_space(4.0);
                inner.label(
                    egui::RichText::new("WORKING…")
                        .font(data_font(12.0))
                        .color(palette.mute),
                );
            }

            if can_cancel {
                inner.add_space(14.0);
                if ghost_button(&mut inner, palette, style, "Cancel").clicked() {
                    cancelled = true;
                }
            }
        });

    cancelled
}
