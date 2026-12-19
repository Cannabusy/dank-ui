use crate::theme::{Palette, with_alpha};
use egui::{Color32, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use std::f32::consts::TAU;
use std::sync::OnceLock;
use std::time::Duration;

/// Exact 7-leaflet geometry from `CannabisLeafGraphic.tsx`: `(angle_deg, length, width)`.
const LEAFLETS: [(f32, f32, f32); 7] = [
    (0.0, 96.0, 13.0),
    (28.0, 80.0, 12.0),
    (-28.0, 80.0, 12.0),
    (58.0, 60.0, 10.0),
    (-58.0, 60.0, 10.0),
    (96.0, 34.0, 7.0),
    (-96.0, 34.0, 7.0),
];

/// Precomputed unit-space (origin-shifted) vertices for all 7 cubic-Bezier leaflets (12 pts each).
/// Computed ONCE per process so painting any number of leaves costs ZERO Bezier math & ZERO per-leaflet trig!
fn unit_leaf_polys() -> &'static [[Vec2; 12]; 7] {
    static CACHE: OnceLock<[[Vec2; 12]; 7]> = OnceLock::new();
    CACHE.get_or_init(|| {
        let cubic = |p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), t: f32| -> (f32, f32) {
            let u = 1.0 - t;
            let uu = u * u;
            let tt = t * t;
            (
                uu * u * p0.0 + 3.0 * uu * t * p1.0 + 3.0 * u * tt * p2.0 + tt * t * p3.0,
                uu * u * p0.1 + 3.0 * uu * t * p1.1 + 3.0 * u * tt * p2.1 + tt * t * p3.1,
            )
        };

        let origin = Vec2::new(0.0, 47.5);
        let mut out = [[Vec2::ZERO; 12]; 7];
        for (li, &(angle_deg, l, w)) in LEAFLETS.iter().enumerate() {
            let (sa, ca) = angle_deg.to_radians().sin_cos();
            let rot = |x: f32, y: f32| -> Vec2 {
                Vec2::new(x * ca - y * sa, x * sa + y * ca) + origin
            };
            let mut k = 0;
            for i in 0..=6 {
                let t = i as f32 / 6.0;
                let (x, y) = cubic((0.0, 0.0), (w, -l * 0.3), (w * 0.9, -l * 0.75), (0.0, -l), t);
                out[li][k] = rot(x, y);
                k += 1;
            }
            for i in 1..6 {
                let t = i as f32 / 6.0;
                let (x, y) = cubic((0.0, -l), (-w * 0.9, -l * 0.75), (-w, -l * 0.3), (0.0, 0.0), t);
                out[li][k] = rot(x, y);
                k += 1;
            }
        }
        out
    })
}

/// Paints ALL 7 leaflets + stem as anti-aliased convex polygons (crisp edges at every size, 0 Bezier math!).
#[inline]
fn paint_leaf_mesh(painter: &Painter, center: Pos2, scale: f32, rot_rad: f32, color: Color32) {
    let polys = unit_leaf_polys();
    let (sin_r, cos_r) = rot_rad.sin_cos();

    let to_screen = |p: Vec2| -> Pos2 {
        let sx = p.x * scale;
        let sy = p.y * scale;
        Pos2::new(
            center.x + sx * cos_r - sy * sin_r,
            center.y + sx * sin_r + sy * cos_r,
        )
    };

    for poly in polys {
        let pts: Vec<Pos2> = poly.iter().map(|&pt| to_screen(pt)).collect();
        painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
    }

    // Stem quad (unit coordinates: x in [-hw, +hw], y in [47.0, 58.5])
    let hw = (1.9_f32).max(0.6 / scale.max(0.05));
    let stem = vec![
        to_screen(Vec2::new(-hw, 47.0)),
        to_screen(Vec2::new(hw, 47.0)),
        to_screen(Vec2::new(hw, 58.5)),
        to_screen(Vec2::new(-hw, 58.5)),
    ];
    painter.add(Shape::convex_polygon(stem, color, Stroke::NONE));
}

/// Renders the animated 7-leaflet vector emblem into `ui` at `size` x `size` logical pixels.
///
/// Performance-friendly: throttles repaints (~30fps for ambient sway, ~60fps when spinning,
/// and 0 repaints when `animate == false`).
pub fn leaf_widget(
    ui: &mut Ui,
    palette: Palette,
    size: f32,
    spinning: bool,
    animate: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if ui.is_rect_visible(rect) {
        let time = if animate || spinning {
            ui.ctx().input(|i| i.time) as f32
        } else {
            0.0
        };
        paint_leaf(ui.painter(), rect, palette, time, spinning, animate, 1.0);
        if spinning {
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        } else if animate {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
    }
    response
}

/// Paints the exact 7-leaflet vector emblem directly into any `rect` using a single precomputed [`Mesh`].
#[inline]
pub fn paint_leaf(
    painter: &Painter,
    rect: Rect,
    palette: Palette,
    time_sec: f32,
    spinning: bool,
    sway: bool,
    opacity: f32,
) {
    let center = rect.center();
    let scale_base = rect.width().min(rect.height()) / 115.0;

    let (rot_rad, pulse_scale) = if spinning {
        let phase = (time_sec / 2.8) % 1.0;
        let angle = phase * TAU;
        let pulse = 0.96 + 0.08 * (phase * TAU).sin().abs();
        (angle, pulse)
    } else if sway {
        let phase = (time_sec / 4.0) * TAU;
        let angle = (3.8_f32 * phase.sin()).to_radians();
        let pulse = 1.0 + 0.012 * (1.0 - phase.cos());
        (angle, pulse)
    } else {
        (0.0, 1.0)
    };

    let scale = scale_base * pulse_scale;

    // Soft glow halo + dashed haze ring when spinning
    if spinning && opacity >= 0.4 {
        let glow_r = 46.0 * scale;
        painter.circle_filled(
            center,
            glow_r * 1.15,
            with_alpha(palette.kush, 0.07 * opacity),
        );
        painter.circle_filled(
            center,
            glow_r * 0.78,
            with_alpha(palette.kush, 0.11 * opacity),
        );

        let ring_r = 50.0 * scale;
        let segments = 24;
        let ring_color = with_alpha(palette.haze, 0.65 * opacity);
        for i in (0..segments).step_by(2) {
            let a0 = rot_rad + (i as f32 / segments as f32) * TAU;
            let a1 = rot_rad + ((i as f32 + 0.62) / segments as f32) * TAU;
            let mut pts = Vec::with_capacity(4);
            for k in 0..=3 {
                let a = a0 + (a1 - a0) * (k as f32 / 3.0);
                pts.push(Pos2::new(
                    center.x + a.cos() * ring_r,
                    center.y + a.sin() * ring_r,
                ));
            }
            painter.add(Shape::line(
                pts,
                Stroke::new((2.2 * scale).max(1.2), ring_color),
            ));
        }
    }

    paint_leaf_mesh(painter, center, scale, rot_rad, with_alpha(palette.kush, opacity));
}

/// Paints a pure rotated 7-leaflet cannabis leaf silhouette as a single precomputed [`Mesh`] —
/// zero Bezier math and zero loading rings, ideal for `MatrixLeafRain` and `LeafDrift`.
#[inline]
pub fn paint_leaf_rotated(
    painter: &Painter,
    center: Pos2,
    size: f32,
    color: Color32,
    rot_rad: f32,
) {
    paint_leaf_mesh(painter, center, size / 115.0, rot_rad, color);
}

/// Procedurally rasterizes the exact 7-leaflet brand cannabis leaf into an anti-aliased RGBA
/// [`egui::IconData`] for standalone OS window / taskbar icons (zero external `.ico` needed!).
pub fn rasterize_leaf_icon(size: u32, palette: Palette) -> egui::IconData {
    let size = size.clamp(16, 256);
    let mut rgba = vec![0u8; (size * size * 4) as usize];

    let scale = (size as f32) / 118.0;
    let cx = (size as f32) * 0.5;
    let cy = (size as f32) * 0.5;
    let origin_local = Vec2::new(0.0, 47.5);
    let to_px = |x: f32, y: f32| -> (f32, f32) {
        (cx + (x + origin_local.x) * scale, cy + (y + origin_local.y) * scale)
    };
    let cubic = |p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), t: f32| -> (f32, f32) {
        let u = 1.0 - t;
        let uu = u * u;
        let tt = t * t;
        (
            uu * u * p0.0 + 3.0 * uu * t * p1.0 + 3.0 * u * tt * p2.0 + tt * t * p3.0,
            uu * u * p0.1 + 3.0 * uu * t * p1.1 + 3.0 * u * tt * p2.1 + tt * t * p3.1,
        )
    };

    let mut polys: Vec<Vec<(f32, f32)>> = Vec::with_capacity(7);
    for (angle_deg, l, w) in LEAFLETS {
        let (sa, ca) = angle_deg.to_radians().sin_cos();
        let rot = |x: f32, y: f32| -> (f32, f32) { to_px(x * ca - y * sa, x * sa + y * ca) };
        let mut pts = Vec::with_capacity(20);
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            let (x, y) = cubic((0.0, 0.0), (w, -l * 0.3), (w * 0.9, -l * 0.75), (0.0, -l), t);
            pts.push(rot(x, y));
        }
        for i in 1..10 {
            let t = i as f32 / 10.0;
            let (x, y) = cubic((0.0, -l), (-w * 0.9, -l * 0.75), (-w, -l * 0.3), (0.0, 0.0), t);
            pts.push(rot(x, y));
        }
        polys.push(pts);
    }

    let point_in_poly = |px: f32, py: f32, poly: &[(f32, f32)]| -> bool {
        let mut inside = false;
        let mut j = poly.len() - 1;
        for i in 0..poly.len() {
            let (xi, yi) = poly[i];
            let (xj, yj) = poly[j];
            if ((yi > py) != (yj > py)) && (px < (xj - xi) * (py - yi) / (yj - yi + 1e-6) + xi) {
                inside = !inside;
            }
            j = i;
        }
        inside
    };

    let stem_top = to_px(0.0, -2.0);
    let stem_bot = to_px(0.0, 12.0);
    let stem_hw = (2.1 * scale).max(1.2);
    let leaf_col = palette.kush;

    // 2x2 supersampled anti-aliasing for razor-sharp taskbar/window icon
    for y in 0..size {
        for x in 0..size {
            let mut hits = 0u32;
            for sy in 0..2 {
                for sx in 0..2 {
                    let px = x as f32 + (sx as f32 + 0.5) * 0.5;
                    let py = y as f32 + (sy as f32 + 0.5) * 0.5;
                    let in_stem = (px - stem_top.0).abs() <= stem_hw
                        && py >= stem_top.1
                        && py <= stem_bot.1;
                    if in_stem || polys.iter().any(|poly| point_in_poly(px, py, poly)) {
                        hits += 1;
                    }
                }
            }
            if hits > 0 {
                let idx = ((y * size + x) * 4) as usize;
                rgba[idx] = leaf_col.r();
                rgba[idx + 1] = leaf_col.g();
                rgba[idx + 2] = leaf_col.b();
                rgba[idx + 3] = ((hits as f32 / 4.0) * 255.0).round() as u8;
            }
        }
    }

    egui::IconData {
        rgba,
        width: size,
        height: size,
    }
}
