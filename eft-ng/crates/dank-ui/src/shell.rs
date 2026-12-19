use crate::background::paint_background_layer;
use crate::framework::events::FooterNotification;
use crate::framework::global_hotkeys::{is_window_maximized_os, unmaximize_window_os};
use crate::icons::{Icon, paint_icon_themed};
use crate::leaf::leaf_widget;
use crate::theme::{Palette, StyleConfig, body_font, data_font, display_font, tokens, with_alpha};
use crate::widgets::{
    NoticeKind, chrome_icon_button, paint_shell_frame, theme_swatch_bar_rounding,
};
use egui::{
    Align, Area, Color32, Context, CornerRadius, CursorIcon, Frame, Id, Layout, Margin, Order,
    PointerButton, Pos2, Rect, ResizeDirection, Sense, Stroke, StrokeKind, Ui, Vec2,
    ViewportCommand,
};

#[derive(Debug, Clone, Copy, Default)]
enum PendingUnmaxAction {
    #[default]
    None,
    RestoreSize(Vec2),
    RestoreThenDrag(Vec2),
    BeginResize(ResizeDirection),
}

#[derive(Debug, Clone, Copy, Default)]
struct PendingUnmaxState {
    action: PendingUnmaxAction,
    retries: u8,
}

const LAST_NORMAL_SIZE_KEY: &str = "dank_shell_last_normal_size";
const PENDING_UNMAX_KEY: &str = "dank_shell_pending_unmax";

fn is_standalone_maximized(ctx: &Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false)) || is_window_maximized_os()
}

fn queue_unmaximize(ctx: &Context, action: PendingUnmaxAction) {
    unmaximize_window_os();
    ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
    ctx.data_mut(|d| {
        d.insert_temp(
            Id::new(PENDING_UNMAX_KEY),
            PendingUnmaxState { action, retries: 6 },
        );
    });
    ctx.request_repaint();
}

/// Reliably resizes a standalone window to `size` — automatically unmaximizing first if currently
/// maximized so Windows never ignores the resize!
pub fn request_window_resize(ctx: &Context, size: Vec2) {
    if is_standalone_maximized(ctx) {
        queue_unmaximize(ctx, PendingUnmaxAction::RestoreSize(size));
    } else {
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
    }
}

/// How the [`WindowShell`] hosts itself.
#[derive(Debug, Clone)]
pub enum ShellMode {
    /// Frameless transparent desktop window (`eframe` / `winit`).
    /// Titlebar drag issues `ViewportCommand::StartDrag`; 8-way edge/corner drag issues `BeginResize`.
    Standalone,
    /// Floating internal overlay inside any render target (DXGI D3D11/D3D12 SwapChain, OpenGL, etc.).
    Overlay {
        id: Id,
        default_pos: Pos2,
        size: Vec2,
    },
}

/// Configuration for [`show_window_shell`].
#[derive(Debug, Clone)]
pub struct ShellConfig {
    pub brand_white: String,
    pub brand_accent: String,
    pub version: String,
    pub show_leaf: bool,
    pub show_theme_switcher: bool,
    pub show_minimize: bool,
    pub show_close: bool,
    /// When `true`, clicking Close emits `ShellOutput::close_clicked` without closing immediately so the app can show an "Are you sure?" modal.
    pub confirm_close: bool,
    pub resizable: bool,
    pub sidebar_width: f32,
    pub footer_left: String,
    pub footer_right: String,
    pub mode: ShellMode,
}

impl Default for ShellConfig {
    fn default() -> Self {
        Self {
            brand_white: "DANK".to_owned(),
            brand_accent: "UI".to_owned(),
            version: "v0.1.0".to_owned(),
            show_leaf: true,
            show_theme_switcher: true,
            show_minimize: true,
            show_close: true,
            confirm_close: true,
            resizable: true,
            sidebar_width: 58.0,
            footer_left: "Ready".to_owned(),
            footer_right: "DankUI".to_owned(),
            mode: ShellMode::Standalone,
        }
    }
}

/// Events emitted by [`show_window_shell`].
#[derive(Debug, Clone, Copy)]
pub struct ShellOutput {
    pub minimize_clicked: bool,
    pub close_clicked: bool,
    pub theme_changed: bool,
    pub notification_dismissed: bool,
    pub shell_rect: Rect,
}

/// Renders the unified `.dank-win-shell` with exact global rounding (`0..=24`), pluggable
/// `BackgroundLayer`, compact icon sidebar, bottom-footer toast notifications, and 8-way edge/corner resize.
#[allow(clippy::too_many_arguments)]
pub fn show_window_shell(
    ctx: &Context,
    style: &mut StyleConfig,
    config: &ShellConfig,
    notification: Option<&FooterNotification>,
    sidebar: impl FnOnce(&mut Ui, Palette),
    body: impl FnOnce(&mut Ui, Palette),
) -> ShellOutput {
    let mut output = ShellOutput {
        minimize_clicked: false,
        close_clicked: false,
        theme_changed: false,
        notification_dismissed: false,
        shell_rect: ctx.screen_rect(),
    };

    match &config.mode {
        ShellMode::Standalone => {
            let is_maximized = is_standalone_maximized(ctx);
            let screen_sz = ctx.screen_rect().size();
            if !is_maximized && screen_sz.x >= 400.0 && screen_sz.y >= 300.0 {
                ctx.data_mut(|d| d.insert_temp(Id::new(LAST_NORMAL_SIZE_KEY), screen_sz));
            }
            let last_normal_size = ctx
                .data(|d| d.get_temp::<Vec2>(Id::new(LAST_NORMAL_SIZE_KEY)))
                .unwrap_or(Vec2::new(760.0, 590.0));

            // Execute any queued post-unmaximize action (Resize / StartDrag / BeginResize) once restored!
            if let Some(mut pend) = ctx.data(|d| d.get_temp::<PendingUnmaxState>(Id::new(PENDING_UNMAX_KEY))) {
                if is_maximized && pend.retries > 0 {
                    unmaximize_window_os();
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
                    pend.retries -= 1;
                    ctx.data_mut(|d| d.insert_temp(Id::new(PENDING_UNMAX_KEY), pend));
                    ctx.request_repaint_after(std::time::Duration::from_millis(16));
                } else {
                    ctx.data_mut(|d| d.remove_temp::<PendingUnmaxState>(Id::new(PENDING_UNMAX_KEY)));
                    match pend.action {
                        PendingUnmaxAction::None => {}
                        PendingUnmaxAction::RestoreSize(sz) => {
                            ctx.send_viewport_cmd(ViewportCommand::InnerSize(sz));
                        }
                        PendingUnmaxAction::RestoreThenDrag(sz) => {
                            if screen_sz.x > sz.x + 80.0 || screen_sz.y > sz.y + 80.0 {
                                ctx.send_viewport_cmd(ViewportCommand::InnerSize(sz));
                            }
                            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                        }
                        PendingUnmaxAction::BeginResize(dir) => {
                            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
                        }
                    }
                }
            }

            let outer_margin = if is_maximized {
                0
            } else {
                tokens::VIEWPORT_MARGIN
            };
            egui::CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(Color32::TRANSPARENT)
                        .inner_margin(Margin::same(outer_margin)),
                )
                .show(ctx, |ui| {
                    let rect = ui.available_rect_before_wrap();
                    output.shell_rect = rect;
                    render_shell_contents(
                        ui,
                        rect,
                        style,
                        config,
                        notification,
                        &mut output,
                        true,
                        is_maximized,
                        last_normal_size,
                        sidebar,
                        body,
                    );
                });
        }
        ShellMode::Overlay {
            id,
            default_pos,
            size,
        } => {
            let size_key = id.with("overlay_size");
            let current_size = ctx.data(|d| d.get_temp::<Vec2>(size_key)).unwrap_or(*size);
            Area::new(*id)
                .default_pos(*default_pos)
                .order(Order::Middle)
                .movable(true)
                .constrain(true)
                .show(ctx, |ui| {
                    let (rect, _) = ui.allocate_exact_size(current_size, Sense::hover());
                    output.shell_rect = rect;
                    render_shell_contents(
                        ui,
                        rect,
                        style,
                        config,
                        notification,
                        &mut output,
                        false,
                        false,
                        current_size,
                        sidebar,
                        body,
                    );

                    // Overlay corner resize handle
                    if config.resizable {
                        let grip = Rect::from_min_max(
                            Pos2::new(rect.right() - 14.0, rect.bottom() - 14.0),
                            rect.max,
                        );
                        let gresp = ui
                            .interact(grip, id.with("ov_resize"), Sense::drag())
                            .on_hover_cursor(CursorIcon::ResizeNwSe);
                        if gresp.dragged() {
                            let next = (current_size + gresp.drag_delta())
                                .max(Vec2::new(460.0, 380.0));
                            ctx.data_mut(|d| d.insert_temp(size_key, next));
                        }
                    }
                });
        }
    }

    if matches!(config.mode, ShellMode::Standalone) {
        if output.minimize_clicked {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
        if output.close_clicked && !config.confirm_close {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    output
}

#[allow(clippy::too_many_arguments)]
fn render_shell_contents(
    ui: &mut Ui,
    rect: Rect,
    style: &mut StyleConfig,
    config: &ShellConfig,
    notification: Option<&FooterNotification>,
    output: &mut ShellOutput,
    is_standalone: bool,
    is_maximized: bool,
    last_normal_size: Vec2,
    sidebar: impl FnOnce(&mut Ui, Palette),
    body: impl FnOnce(&mut Ui, Palette),
) {
    let palette = style.resolved_palette();
    let shell_r = if is_maximized { 0 } else { style.rounding.shell() };
    let inner_r = shell_r.saturating_sub(1);

    // 1. Pixel-aligned shell shadow, glow, and base fill (flush square edge-to-edge when maximized!)
    if is_maximized {
        ui.painter().rect_filled(rect, CornerRadius::ZERO, palette.panel);
    } else {
        paint_shell_frame(ui.painter(), rect, palette, style, palette.panel);
    }

    let titlebar_h = 44.0;
    let footer_h = 34.0;
    let sidebar_w = config.sidebar_width.max(0.0);

    let title_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), titlebar_h));
    let footer_rect = Rect::from_min_size(
        Pos2::new(rect.left(), rect.bottom() - footer_h),
        Vec2::new(rect.width(), footer_h),
    );
    let mid_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 1.0, title_rect.bottom()),
        Pos2::new(rect.right() - 1.0, footer_rect.top()),
    );
    let sidebar_rect = Rect::from_min_size(mid_rect.min, Vec2::new(sidebar_w, mid_rect.height()));
    let body_rect = Rect::from_min_max(
        Pos2::new(sidebar_rect.right(), mid_rect.top()),
        mid_rect.max,
    );

    // 2. Pluggable Background Layer strictly clipped inside body_rect
    paint_background_layer(ui.ctx(), ui.painter(), body_rect, palette, style.background);

    // 3. Elevated Titlebar (`panel_2`, exact matching top corners)
    ui.painter().rect_filled(
        Rect::from_min_max(
            Pos2::new(title_rect.left() + 1.0, title_rect.top() + 1.0),
            Pos2::new(title_rect.right() - 1.0, title_rect.bottom()),
        ),
        CornerRadius {
            nw: inner_r,
            ne: inner_r,
            sw: 0,
            se: 0,
        },
        palette.panel_2,
    );
    // Subtle inner top highlight line
    if rect.width() > (shell_r as f32) * 2.0 + 4.0 {
        ui.painter().line_segment(
            [
                Pos2::new(rect.left() + shell_r as f32, rect.top() + 1.0),
                Pos2::new(rect.right() - shell_r as f32, rect.top() + 1.0),
            ],
            Stroke::new(1.0_f32, Color32::from_white_alpha(10)),
        );
    }
    ui.painter().line_segment(
        [
            Pos2::new(rect.left() + 1.0, title_rect.bottom()),
            Pos2::new(rect.right() - 1.0, title_rect.bottom()),
        ],
        Stroke::new(1.0_f32, palette.line),
    );

    // 4. Titlebar contents: Larger 28px brand leaf on left, mathematically centered title, right chrome!
    // Track exact left edge of right chrome so `drag_zone` NEVER overlaps Close/Minimize/Restore/Theme!
    let mut right_controls_left = title_rect.right() - 14.0;
    let mut title_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(title_rect.shrink2(Vec2::new(14.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    title_ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if config.show_leaf {
            leaf_widget(ui, palette, 28.0, false, style.ambient_animations);
        }

        // Right chrome: Close, Restore (when maximized), Minimize, Compact Theme Swatches
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if config.show_close {
                let r = chrome_icon_button(ui, palette, style, Icon::Close, palette.ember, "Close");
                right_controls_left = right_controls_left.min(r.rect.left());
                if r.clicked() {
                    output.close_clicked = true;
                }
            }
            if is_standalone && is_maximized {
                let r = chrome_icon_button(
                    ui,
                    palette,
                    style,
                    Icon::Custom('\u{f2d2}'), // window-restore
                    palette.kush,
                    "Restore Window",
                );
                right_controls_left = right_controls_left.min(r.rect.left());
                if r.clicked() {
                    queue_unmaximize(ui.ctx(), PendingUnmaxAction::RestoreSize(last_normal_size));
                }
            }
            if config.show_minimize {
                let r = chrome_icon_button(
                    ui,
                    palette,
                    style,
                    Icon::Minimize,
                    palette.kush,
                    "Minimize",
                );
                right_controls_left = right_controls_left.min(r.rect.left());
                if r.clicked() {
                    output.minimize_clicked = true;
                }
            }
            if config.show_theme_switcher {
                ui.add_space(2.0);
                let rounding_copy = style.rounding;
                let mut strain_tmp = style.strain;
                if theme_swatch_bar_rounding(ui, &mut strain_tmp, palette, rounding_copy) {
                    style.strain = strain_tmp;
                    style.reset_custom_colors();
                    output.theme_changed = true;
                }
                right_controls_left = right_controls_left.min(ui.min_rect().left());
            }
        });
    });

    // Dead-center two-tone brand title + plain version right beside it (painted cleanly, never blocks drag!)
    {
        let f_disp = display_font(15.0);
        let g1 = ui
            .painter()
            .layout_no_wrap(config.brand_white.clone(), f_disp.clone(), Color32::WHITE);
        let g2 = ui
            .painter()
            .layout_no_wrap(config.brand_accent.clone(), f_disp, palette.kush);
        let gv = if !config.version.is_empty() {
            Some(
                ui.painter()
                    .layout_no_wrap(config.version.clone(), data_font(11.5), palette.mute),
            )
        } else {
            None
        };
        let ver_gap = if gv.is_some() { 7.0 } else { 0.0 };
        let ver_w = gv.as_ref().map_or(0.0, |g| g.size().x);
        let total_w = g1.size().x + g2.size().x + ver_gap + ver_w;
        let sx = title_rect.center().x - total_w * 0.5;
        let cy = title_rect.center().y;

        let g1_w = g1.size().x;
        let g2_w = g2.size().x;
        ui.painter()
            .galley(Pos2::new(sx, cy - g1.size().y * 0.5), g1, Color32::WHITE);
        ui.painter().galley(
            Pos2::new(sx + g1_w, cy - g2.size().y * 0.5),
            g2,
            palette.kush,
        );
        if let Some(gv) = gv {
            ui.painter().galley(
                Pos2::new(sx + g1_w + g2_w + ver_gap, cy - gv.size().y * 0.5 + 1.0),
                gv,
                palette.mute,
            );
        }
    }

    // Clean standalone window drag + double-click maximize/restore on titlebar
    // Strictly bounded left of `right_controls_left - 8.0` so buttons & swatches are NEVER blocked!
    if is_standalone {
        let drag_max_x = (right_controls_left - 8.0).max(title_rect.left() + 36.0);
        let drag_zone = Rect::from_min_max(
            Pos2::new(title_rect.left() + 6.0, title_rect.top() + 5.0),
            Pos2::new(drag_max_x, title_rect.bottom() - 2.0),
        );
        let drag_resp = ui.interact(
            drag_zone,
            ui.id().with("dank_title_drag"),
            Sense::click_and_drag(),
        );
        if drag_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        if config.resizable && drag_resp.double_clicked() {
            if is_maximized {
                queue_unmaximize(ui.ctx(), PendingUnmaxAction::RestoreSize(last_normal_size));
            } else {
                ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(true));
            }
        } else if drag_resp.drag_started_by(PointerButton::Primary) {
            if is_maximized {
                queue_unmaximize(
                    ui.ctx(),
                    PendingUnmaxAction::RestoreThenDrag(last_normal_size),
                );
            } else {
                ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
            }
        }
    }

    // 5. Compact Left Icon Sidebar (`panel_2` + crisp 1px right border)
    if sidebar_w > 0.0 {
        ui.painter()
            .rect_filled(sidebar_rect, CornerRadius::ZERO, palette.panel_2);
        ui.painter().line_segment(
            [sidebar_rect.right_top(), sidebar_rect.right_bottom()],
            Stroke::new(1.0_f32, palette.line),
        );

        let mut sb_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(sidebar_rect.shrink2(Vec2::new(4.0, 6.0)))
                .layout(Layout::top_down(Align::Center)),
        );
        sidebar(&mut sb_ui, palette);
    }

    // 6. Main Body Content
    let mut body_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body_rect.shrink2(Vec2::new(14.0, 10.0)))
            .layout(Layout::top_down(Align::LEFT)),
    );
    body(&mut body_ui, style.resolved_palette());

    // 7. Bottom Footer Bar (`panel_2`, exact matching bottom corners) + In-Place Notifications!
    let p = style.resolved_palette();
    ui.painter().rect_filled(
        Rect::from_min_max(
            Pos2::new(footer_rect.left() + 1.0, footer_rect.top()),
            Pos2::new(footer_rect.right() - 1.0, footer_rect.bottom() - 1.0),
        ),
        CornerRadius {
            nw: 0,
            ne: 0,
            sw: inner_r,
            se: inner_r,
        },
        p.panel_2,
    );
    ui.painter().line_segment(
        [
            Pos2::new(rect.left() + 1.0, footer_rect.top()),
            Pos2::new(rect.right() - 1.0, footer_rect.top()),
        ],
        Stroke::new(1.0_f32, p.line),
    );

    let mut footer_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(footer_rect.shrink2(Vec2::new(14.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );

    if let Some(toast) = notification {
        let (ic, col) = match toast.kind {
            NoticeKind::Ok => (Icon::CheckCircle, p.kush),
            NoticeKind::Warn => (Icon::AlertTriangle, p.resin),
            NoticeKind::Err => (Icon::AlertTriangle, p.ember),
        };

        // Subtle hairline countdown bar along top of footer
        let prog_w = (footer_rect.width() - 2.0) * toast.remaining_fraction();
        ui.painter().line_segment(
            [
                Pos2::new(footer_rect.left() + 1.0, footer_rect.top() + 0.5),
                Pos2::new(footer_rect.left() + 1.0 + prog_w, footer_rect.top() + 0.5),
            ],
            Stroke::new(1.5_f32, col),
        );

        footer_ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(17.0), Sense::hover());
            paint_icon_themed(ui.painter(), ic_r, ic, style, col);
            ui.label(
                egui::RichText::new(&toast.message)
                    .font(body_font(12.0))
                    .color(if toast.kind == NoticeKind::Ok { p.frost } else { col }),
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if config.resizable {
                    ui.add_space(10.0);
                }
                let (cr, resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                let resp = resp
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Dismiss");
                paint_icon_themed(
                    ui.painter(),
                    Rect::from_center_size(cr.center(), Vec2::splat(12.0)),
                    Icon::Close,
                    style,
                    if resp.hovered() { p.frost } else { p.mute },
                );
                if resp.clicked() {
                    output.notification_dismissed = true;
                }
            });
        });
    } else {
        footer_ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            let (ic_rect, _) = ui.allocate_exact_size(Vec2::splat(17.0), Sense::hover());
            paint_icon_themed(ui.painter(), ic_rect, Icon::Shield, style, p.kush);
            ui.label(
                egui::RichText::new(&config.footer_left)
                    .font(data_font(12.0))
                    .color(p.frost),
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if config.resizable {
                    ui.add_space(10.0);
                }
                ui.label(
                    egui::RichText::new(&config.footer_right)
                        .font(data_font(12.0))
                        .color(p.kush),
                );
            });
        });
    }

    // Subtle tactical bottom-right resize grip indicator
    if config.resizable {
        let grip_col = with_alpha(p.mute, 0.55);
        let br = rect.max - Vec2::splat(4.0);
        let inset = if shell_r > 8 { 4.0 } else { 1.0 };
        ui.painter().line_segment(
            [
                Pos2::new(br.x - 9.0 - inset, br.y - inset),
                Pos2::new(br.x - inset, br.y - 9.0 - inset),
            ],
            Stroke::new(1.1_f32, grip_col),
        );
        ui.painter().line_segment(
            [
                Pos2::new(br.x - 5.0 - inset, br.y - inset),
                Pos2::new(br.x - inset, br.y - 5.0 - inset),
            ],
            Stroke::new(1.1_f32, grip_col),
        );
    }

    // 8. Crisp 1px hairline outer shell border (exact same CornerRadius as fill & glow!)
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(shell_r),
        Stroke::new(1.0_f32, p.shell_border()),
        StrokeKind::Inside,
    );

    // 9. Clean 8-way edge & corner resizing in Standalone mode (auto-unmaximizes cleanly if maximized!)
    if is_standalone && config.resizable {
        handle_standalone_edge_resize(ui, rect, is_maximized);
    }
}

fn handle_standalone_edge_resize(ui: &mut Ui, rect: Rect, is_maximized: bool) {
    let edge = 5.0_f32;
    let corner = 11.0_f32;

    let zones: [(&str, Rect, ResizeDirection, CursorIcon); 8] = [
        (
            "nw",
            Rect::from_min_max(rect.min - Vec2::splat(2.0), rect.min + Vec2::splat(corner)),
            ResizeDirection::NorthWest,
            CursorIcon::ResizeNwSe,
        ),
        (
            "ne",
            Rect::from_min_max(
                Pos2::new(rect.right() - corner, rect.top() - 2.0),
                Pos2::new(rect.right() + 2.0, rect.top() + corner),
            ),
            ResizeDirection::NorthEast,
            CursorIcon::ResizeNeSw,
        ),
        (
            "sw",
            Rect::from_min_max(
                Pos2::new(rect.left() - 2.0, rect.bottom() - corner),
                Pos2::new(rect.left() + corner, rect.bottom() + 2.0),
            ),
            ResizeDirection::SouthWest,
            CursorIcon::ResizeNeSw,
        ),
        (
            "se",
            Rect::from_min_max(rect.max - Vec2::splat(corner), rect.max + Vec2::splat(2.0)),
            ResizeDirection::SouthEast,
            CursorIcon::ResizeNwSe,
        ),
        (
            "n",
            Rect::from_min_max(
                Pos2::new(rect.left() + corner, rect.top() - 2.0),
                Pos2::new(rect.right() - corner, rect.top() + edge),
            ),
            ResizeDirection::North,
            CursorIcon::ResizeVertical,
        ),
        (
            "s",
            Rect::from_min_max(
                Pos2::new(rect.left() + corner, rect.bottom() - edge),
                Pos2::new(rect.right() - corner, rect.bottom() + 2.0),
            ),
            ResizeDirection::South,
            CursorIcon::ResizeVertical,
        ),
        (
            "w",
            Rect::from_min_max(
                Pos2::new(rect.left() - 2.0, rect.top() + corner),
                Pos2::new(rect.left() + edge, rect.bottom() - corner),
            ),
            ResizeDirection::West,
            CursorIcon::ResizeHorizontal,
        ),
        (
            "e",
            Rect::from_min_max(
                Pos2::new(rect.right() - edge, rect.top() + corner),
                Pos2::new(rect.right() + 2.0, rect.bottom() - corner),
            ),
            ResizeDirection::East,
            CursorIcon::ResizeHorizontal,
        ),
    ];

    for (tag, zrect, dir, cursor) in zones {
        let resp = ui.interact(zrect, ui.id().with(("dank_resize", tag)), Sense::drag());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(cursor);
        }
        if resp.drag_started_by(PointerButton::Primary) {
            if is_maximized {
                queue_unmaximize(ui.ctx(), PendingUnmaxAction::BeginResize(dir));
            } else {
                ui.ctx()
                    .send_viewport_cmd(ViewportCommand::BeginResize(dir));
            }
        }
    }
}
