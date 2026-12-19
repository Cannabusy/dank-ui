use crate::leaf::paint_leaf_rotated;
use crate::theme::{Palette, data_font, mix, with_alpha};
use egui::{Align2, Color32, Context, Id, Painter, Pos2, Rect, Shape, Stroke, TextureId, Vec2};
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Built-in AAA background modes (strictly clipped inside the shell body; zero bleed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackgroundKind {
    /// Pure clean `panel` surface (0% ambient CPU/GPU).
    None,
    /// Interactive drifting node constellation with magnetic mouse links & click shockwaves.
    #[default]
    NeuralConstellation,
    /// Exact 1:1 port of `dank-army/assets/js/ui/background.js`: stateful falling Katakana + digits + 7-leaflet cannabis leaves.
    MatrixLeafRain,
    /// Weed-themed multi-depth parallax canopy of gently drifting & rotating 7-leaflet cannabis leaves.
    LeafDrift,
    /// Trippy hypnotic breathing sacred-geometry mandala tunnel reacting to cursor & clicks.
    PsychedelicVortex,
    /// 3D parallax neon starfield: warps ONLY while holding LMB and stops immediately on release!
    StarfieldWarp,
    /// Custom background image with Cover / Contain / Stretch / Tile / Centered fit + dimming.
    CustomImage,
}

impl BackgroundKind {
    pub const ALL: [BackgroundKind; 7] = [
        BackgroundKind::None,
        BackgroundKind::NeuralConstellation,
        BackgroundKind::MatrixLeafRain,
        BackgroundKind::LeafDrift,
        BackgroundKind::PsychedelicVortex,
        BackgroundKind::StarfieldWarp,
        BackgroundKind::CustomImage,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            BackgroundKind::None => "None (Clean · 0% GPU)",
            BackgroundKind::NeuralConstellation => "Neural Web (Interactive)",
            BackgroundKind::MatrixLeafRain => "Matrix Leaf Rain",
            BackgroundKind::LeafDrift => "Kush Leaf Drift (Parallax)",
            BackgroundKind::PsychedelicVortex => "Psychedelic Mandala (Trippy)",
            BackgroundKind::StarfieldWarp => "Starfield Warp (Hold LMB)",
            BackgroundKind::CustomImage => "Custom Image / Pattern",
        }
    }
}

/// Scaling & tiling modes for [`BackgroundKind::CustomImage`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImageFit {
    #[default]
    Cover,
    Contain,
    Stretch,
    Tile,
    Centered,
}

impl ImageFit {
    pub const ALL: [ImageFit; 5] = [
        ImageFit::Cover,
        ImageFit::Contain,
        ImageFit::Stretch,
        ImageFit::Tile,
        ImageFit::Centered,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            ImageFit::Cover => "Cover (Fill)",
            ImageFit::Contain => "Contain (Fit)",
            ImageFit::Stretch => "Stretch",
            ImageFit::Tile => "Tile Pattern",
            ImageFit::Centered => "Centered",
        }
    }
}

/// Complete configuration for the shell body background layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BackgroundConfig {
    pub kind: BackgroundKind,
    /// Effect visibility / intensity (`0.0..=1.0`).
    pub intensity: f32,
    /// Animation speed multiplier (`0.2..=2.5`).
    pub speed: f32,
    /// Smoothly cycle rainbow RGB chroma hues across the background effect!
    pub rgb_cycle: bool,
    /// Enable interactive mouse-move highlights, hold-LMB warp, and click shockwaves!
    pub interactive: bool,
    /// Master motion toggle (disable for static Calm Mode — 0% idle GPU).
    pub animated: bool,
    /// Custom texture ID & native pixel size when `kind == BackgroundKind::CustomImage`.
    pub image_tex: Option<(TextureId, Vec2)>,
    pub image_fit: ImageFit,
    /// Scale multiplier for `Tile` and `Centered` image modes (`0.25..=3.0`).
    pub image_scale: f32,
    /// Dark overlay dimming (`0.0..=0.90`) over custom images to guarantee UI legibility.
    pub image_dim: f32,
}

impl Default for BackgroundConfig {
    fn default() -> Self {
        Self {
            kind: BackgroundKind::None,
            intensity: 0.55,
            speed: 1.0,
            rgb_cycle: false,
            interactive: true,
            animated: true,
            image_tex: None,
            image_fit: ImageFit::Cover,
            image_scale: 1.0,
            image_dim: 0.55,
        }
    }
}

/// Optional custom background renderer trait for apps supplying bespoke graphics/shaders.
pub trait BackgroundRenderer: Send + Sync {
    fn paint(&self, painter: &Painter, rect: Rect, palette: Palette, time_sec: f32, intensity: f32);
}

#[derive(Debug, Clone, Copy, Default)]
struct ClickRipple {
    pos: Pos2,
    born: f32,
    active: bool,
}

// =========================================================================
// 1:1 Stateful Matrix Leaf Rain (exact algorithm from dank-army/background.js)
// =========================================================================

const MATRIX_FS: f32 = 18.0;
const MATRIX_MAX_COLS: usize = 64;
const MATRIX_MAX_DROPS: usize = 16;

#[derive(Debug, Clone, Copy, Default)]
struct MatrixDrop {
    y_row: i32,
    glyph: u8,
    alpha: f32,
    is_leaf: bool,
    is_frost: bool,
}

#[derive(Debug, Clone, Copy)]
struct MatrixCol {
    y: i32,
    sp: f32,
    t: f32,
    drops: [MatrixDrop; MATRIX_MAX_DROPS],
    next_drop: usize,
}

impl Default for MatrixCol {
    fn default() -> Self {
        Self {
            y: 0,
            sp: 0.5,
            t: 0.0,
            drops: [MatrixDrop::default(); MATRIX_MAX_DROPS],
            next_drop: 0,
        }
    }
}

#[derive(Debug, Clone)]
struct MatrixRainState {
    cols: Vec<MatrixCol>,
    rng: u32,
    accum_sec: f32,
    initialized: bool,
    last_col_count: usize,
}

impl Default for MatrixRainState {
    fn default() -> Self {
        Self {
            cols: Vec::new(),
            rng: 0x4206_9D4B,
            accum_sec: 0.0,
            initialized: false,
            last_col_count: 0,
        }
    }
}

impl MatrixRainState {
    #[inline]
    fn next_u32(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x.max(1);
        x
    }

    #[inline]
    fn next_f32(&mut self) -> f32 {
        (self.next_u32() & 0x00FF_FFFF) as f32 / 16_777_216.0
    }

    fn ensure_init(&mut self, col_count: usize, rows: i32) {
        let count = col_count.clamp(1, MATRIX_MAX_COLS);
        if self.initialized && self.last_col_count == count {
            return;
        }
        self.cols.clear();
        self.cols.reserve(count);
        let r_f = rows.max(12) as f32;
        for _ in 0..count {
            let y = -(self.next_f32() * r_f) as i32;
            let sp = 0.35 + self.next_f32() * 0.65;
            self.cols.push(MatrixCol {
                y,
                sp,
                t: 0.0,
                drops: [MatrixDrop::default(); MATRIX_MAX_DROPS],
                next_drop: 0,
            });
        }
        self.initialized = true;
        self.last_col_count = count;
        self.accum_sec = 0.0;
        // Pre-warm 16 rain ticks so Matrix Leaf Rain looks lush immediately on frame 1
        for _ in 0..16 {
            self.step(rows);
        }
    }

    /// Exact 1:1 `drawRain()` step from `dank-army/assets/js/ui/background.js`:
    /// - Exponential trail fade `alpha *= 0.86` (`rgba(bgRGB, .14)`)
    /// - Per-column accumulator `c.t += c.sp`
    /// - 4% 7-leaflet cannabis leaf, 12% bright frost glyph, 88% kush glyph
    /// - Reset when `y > RH && rand > 0.96`
    fn step(&mut self, rows: i32) {
        let len = self.cols.len();
        for i in 0..len {
            // Decay existing drops in this column
            for d in &mut self.cols[i].drops {
                if d.alpha > 0.0 {
                    d.alpha *= 0.86;
                    if d.alpha < 0.035 {
                        d.alpha = 0.0;
                    }
                }
            }

            self.cols[i].t += self.cols[i].sp;
            if self.cols[i].t < 1.0 {
                continue;
            }
            self.cols[i].t -= 1.0;
            self.cols[i].y += 1;

            let cy = self.cols[i].y;
            if cy >= 0 && cy <= rows + 1 {
                let is_leaf = self.next_f32() < 0.04;
                let is_frost = !is_leaf && self.next_f32() < 0.12;
                // 30 Katakana + 7 digits ("0142069") = 37 glyphs (exact match to background.js!)
                let glyph = (self.next_u32() % 37) as u8;
                let slot = self.cols[i].next_drop % MATRIX_MAX_DROPS;
                self.cols[i].drops[slot] = MatrixDrop {
                    y_row: cy,
                    glyph,
                    alpha: 1.0,
                    is_leaf,
                    is_frost,
                };
                self.cols[i].next_drop = self.cols[i].next_drop.wrapping_add(1);
            }

            if cy > rows && self.next_f32() > 0.96 {
                let reset_y = -((self.next_f32() * 12.0) as i32);
                self.cols[i].y = reset_y;
            }
        }
    }
}

#[derive(Debug, Clone)]
struct BgInteractiveState {
    ripples: [ClickRipple; 6],
    ripple_next: usize,
    last_time: f32,
    // Starfield Warp: strictly LMB-hold driven + integrated clock (zero jump on release!)
    warp_factor: f32,
    star_clock: f32,
    // Psychedelic Vortex: smoothly eased cursor focal offset
    vortex_offset: Vec2,
    // 1:1 Stateful Matrix Leaf Rain
    matrix: MatrixRainState,
}

impl Default for BgInteractiveState {
    fn default() -> Self {
        Self {
            ripples: [ClickRipple::default(); 6],
            ripple_next: 0,
            last_time: 0.0,
            warp_factor: 0.0,
            star_clock: 0.0,
            vortex_offset: Vec2::ZERO,
            matrix: MatrixRainState::default(),
        }
    }
}

/// Fast HSV-to-RGB helper for smooth rainbow/dance/psychedelic chroma cycling.
#[inline]
fn hsv_color(hue_deg: f32, sat: f32, val: f32) -> Color32 {
    let h = hue_deg.rem_euclid(360.0) / 60.0;
    let c = val * sat;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let m = val - c;
    let (r, g, b) = match h as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    Color32::from_rgb(
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}

#[inline]
fn accent_pair(palette: Palette, rgb_cycle: bool, time: f32, offset_deg: f32) -> (Color32, Color32) {
    if rgb_cycle {
        let base = (time * 55.0 + offset_deg) % 360.0;
        (hsv_color(base, 0.85, 1.0), hsv_color(base + 115.0, 0.85, 1.0))
    } else {
        (palette.kush, palette.haze)
    }
}

/// Crisp DPI-independent vector stroke definitions for all 30 halfwidth Katakana glyphs
/// (`ｱｲｳｴｵｶｷｸｹｺｻｼｽｾｿﾀﾁﾂﾃﾄﾅﾆﾇﾈﾉﾊﾋﾌﾍﾎ`) from `dank-army/assets/js/ui/background.js`.
/// Guarantees ZERO missing-glyph `?` characters on every OS and renderer!
const KATAKANA_STROKES: [&[(f32, f32, f32, f32)]; 30] = [
    // 0: ｱ
    &[(-0.38, -0.40, 0.40, -0.40), (0.40, -0.40, 0.14, -0.08), (0.02, -0.16, -0.24, 0.42)],
    // 1: ｲ
    &[(0.34, -0.44, -0.34, 0.06), (0.06, -0.12, 0.06, 0.44)],
    // 2: ｳ
    &[(0.0, -0.46, 0.0, -0.24), (-0.36, -0.24, 0.36, -0.24), (-0.36, -0.24, -0.36, 0.02), (0.36, -0.24, -0.08, 0.44)],
    // 3: ｴ
    &[(-0.34, -0.36, 0.34, -0.36), (0.0, -0.36, 0.0, 0.36), (-0.42, 0.36, 0.42, 0.36)],
    // 4: ｵ
    &[(-0.38, -0.20, 0.38, -0.20), (0.14, -0.44, 0.14, 0.44), (0.14, -0.18, -0.36, 0.34)],
    // 5: ｶ
    &[(-0.36, -0.22, 0.36, -0.22), (0.36, -0.22, 0.22, 0.40), (0.02, -0.44, -0.34, 0.42)],
    // 6: ｷ
    &[(-0.34, -0.22, 0.34, -0.28), (-0.40, 0.06, 0.40, 0.0), (-0.04, -0.44, 0.10, 0.44)],
    // 7: ｸ
    &[(-0.08, -0.44, -0.34, 0.02), (-0.16, -0.26, 0.34, -0.26), (0.34, -0.26, -0.18, 0.44)],
    // 8: ｹ
    &[(-0.14, -0.44, -0.36, 0.02), (-0.22, -0.22, 0.38, -0.22), (0.14, -0.22, -0.08, 0.44)],
    // 9: ｺ
    &[(-0.34, -0.34, 0.34, -0.34), (0.34, -0.34, 0.34, 0.36), (-0.34, 0.36, 0.34, 0.36)],
    // 10: ｻ
    &[(-0.40, -0.16, 0.40, -0.16), (-0.16, -0.42, -0.16, 0.10), (0.18, -0.42, 0.18, 0.08), (0.18, 0.08, -0.08, 0.44)],
    // 11: ｼ
    &[(-0.32, -0.34, -0.10, -0.20), (-0.38, -0.08, -0.14, 0.04), (-0.26, 0.38, 0.38, -0.18)],
    // 12: ｽ
    &[(-0.34, -0.36, 0.32, -0.36), (0.32, -0.36, -0.34, 0.42), (0.04, 0.04, 0.38, 0.40)],
    // 13: ｾ
    &[(-0.40, -0.10, 0.40, -0.20), (0.40, -0.20, 0.14, 0.12), (-0.14, -0.42, -0.14, 0.36), (-0.14, 0.36, 0.34, 0.36)],
    // 14: ｿ
    &[(-0.30, -0.34, -0.12, -0.06), (0.34, -0.36, -0.20, 0.42)],
    // 15: ﾀ
    &[(-0.08, -0.44, -0.36, 0.04), (-0.18, -0.28, 0.34, -0.28), (0.34, -0.28, -0.22, 0.44), (-0.12, -0.06, 0.14, 0.12)],
    // 16: ﾁ
    &[(0.28, -0.42, -0.26, -0.28), (-0.40, -0.04, 0.40, -0.04), (0.04, -0.32, 0.04, 0.12), (0.04, 0.12, -0.22, 0.44)],
    // 17: ﾂ
    &[(-0.34, -0.34, -0.22, -0.08), (-0.06, -0.38, 0.04, -0.12), (0.36, -0.34, -0.16, 0.42)],
    // 18: ﾃ
    &[(-0.30, -0.38, 0.30, -0.38), (-0.40, -0.08, 0.40, -0.08), (0.04, -0.08, -0.14, 0.44)],
    // 19: ﾄ
    &[(-0.10, -0.44, -0.10, 0.44), (-0.10, -0.10, 0.32, 0.12)],
    // 20: ﾅ
    &[(-0.40, -0.14, 0.40, -0.14), (0.06, -0.44, 0.06, 0.06), (0.06, 0.06, -0.22, 0.44)],
    // 21: ﾆ
    &[(-0.28, -0.22, 0.28, -0.22), (-0.40, 0.28, 0.40, 0.28)],
    // 22: ﾇ
    &[(-0.34, -0.36, 0.32, -0.36), (0.32, -0.36, -0.32, 0.42), (-0.22, -0.08, 0.34, 0.34)],
    // 23: ﾈ
    &[(0.0, -0.46, 0.0, -0.26), (-0.34, -0.24, 0.30, -0.24), (0.30, -0.24, -0.36, 0.22), (0.02, -0.02, 0.02, 0.44), (0.02, 0.02, 0.34, 0.22)],
    // 24: ﾉ
    &[(0.32, -0.40, -0.30, 0.42)],
    // 25: ﾊ
    &[(-0.14, -0.32, -0.38, 0.38), (0.14, -0.32, 0.38, 0.38)],
    // 26: ﾋ
    &[(-0.26, -0.06, 0.32, -0.22), (-0.26, -0.42, -0.26, 0.36), (-0.26, 0.36, 0.36, 0.36)],
    // 27: ﾌ
    &[(-0.36, -0.34, 0.34, -0.34), (0.34, -0.34, -0.20, 0.42)],
    // 28: ﾍ
    &[(-0.38, 0.06, -0.06, -0.24), (-0.06, -0.24, 0.40, 0.28)],
    // 29: ﾎ
    &[(-0.38, -0.20, 0.38, -0.20), (0.0, -0.44, 0.0, 0.42), (-0.24, 0.04, -0.38, 0.34), (0.24, 0.04, 0.38, 0.34)],
];

#[inline]
fn paint_katakana_glyph(painter: &Painter, center: Pos2, size: f32, idx: usize, color: Color32) {
    let strokes = KATAKANA_STROKES[idx % KATAKANA_STROKES.len()];
    let stroke = Stroke::new((size * 0.115).clamp(1.1, 1.8), color);
    for &(x0, y0, x1, y1) in strokes {
        painter.line_segment(
            [
                Pos2::new(center.x + x0 * size, center.y + y0 * size),
                Pos2::new(center.x + x1 * size, center.y + y1 * size),
            ],
            stroke,
        );
    }
}

/// Paints the active [`BackgroundConfig`] strictly clipped inside `rect`.
pub fn paint_background_layer(
    ctx: &Context,
    painter: &Painter,
    rect: Rect,
    palette: Palette,
    cfg: BackgroundConfig,
) {
    if matches!(cfg.kind, BackgroundKind::None) || cfg.intensity <= 0.005 {
        return;
    }

    let clipped = painter.with_clip_rect(rect);
    let raw_time = ctx.input(|i| i.time) as f32;
    let speed = cfg.speed.clamp(0.1, 3.0);
    let time = if cfg.animated { raw_time * speed } else { 0.0 };
    let strength = cfg.intensity.clamp(0.0, 1.0);

    // Gather pointer position, LMB hold state, and click events (latest_pos works even while holding LMB!)
    let (pointer_in_rect, primary_pressed, primary_down) = if cfg.interactive {
        ctx.input(|i| {
            let pos = i.pointer.latest_pos().filter(|p| rect.contains(*p));
            let pressed = pos.is_some() && i.pointer.primary_pressed();
            let down = pos.is_some() && i.pointer.primary_down();
            (pos, pressed, down)
        })
    } else {
        (None, false, false)
    };

    // Shared Arc<Mutex<BgInteractiveState>> stored once in ctx temp memory:
    // ZERO per-frame 20KB Vec<MatrixCol> clones!
    let state_id = Id::new("dank_bg_interactive_state_arc");
    let state_arc = ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(state_id, || {
            Arc::new(Mutex::new(BgInteractiveState::default()))
        })
        .clone()
    });
    let Ok(mut state) = state_arc.lock() else {
        return;
    };
    let dt = (raw_time - state.last_time).clamp(0.0, 0.05);
    state.last_time = raw_time;

    let mut has_active_interaction = false;
    if cfg.interactive {
        if primary_pressed && !matches!(cfg.kind, BackgroundKind::StarfieldWarp) {
            if let Some(p) = pointer_in_rect {
                let idx = state.ripple_next % state.ripples.len();
                state.ripples[idx] = ClickRipple {
                    pos: p,
                    born: raw_time,
                    active: true,
                };
                state.ripple_next = state.ripple_next.wrapping_add(1);
            }
        }
        // Expire ripples older than 1.2s
        for r in &mut state.ripples {
            if r.active {
                if raw_time - r.born > 1.25 {
                    r.active = false;
                } else {
                    has_active_interaction = true;
                }
            }
        }
    }

    match cfg.kind {
        BackgroundKind::None => {}

        // 1. NEURAL CONSTELLATION (Interactive magnetic nodes + click shockwave ripples!)
        BackgroundKind::NeuralConstellation => {
            const NODES: usize = 24;
            let mut positions = [Pos2::ZERO; NODES];
            let (c1, c2) = accent_pair(palette, cfg.rgb_cycle, time, 0.0);

            for (i, slot) in positions.iter_mut().enumerate() {
                let fi = i as f32;
                let bx = ((fi * 0.618_034 + 0.11) % 1.0).abs();
                let by = ((fi * 0.381_966 + 0.23) % 1.0).abs();
                let wx = (time * (0.28 + (fi % 4.0) * 0.07) + fi * 1.9).sin() * 0.09;
                let wy = (time * (0.24 + (fi % 5.0) * 0.06) + fi * 2.3).cos() * 0.09;
                let mut p = Pos2::new(
                    rect.left() + rect.width() * (bx + wx).clamp(0.03, 0.97),
                    rect.top() + rect.height() * (by + wy).clamp(0.03, 0.97),
                );

                // Subtle click shockwave push
                for rip in &state.ripples {
                    if rip.active {
                        let age = raw_time - rip.born;
                        let wave_r = age * 280.0;
                        let delta = p - rip.pos;
                        let dist = delta.length().max(1.0);
                        let band = (1.0 - ((dist - wave_r).abs() / 48.0)).clamp(0.0, 1.0);
                        if band > 0.0 {
                            p += (delta / dist) * (band * 14.0 * (1.0 - age / 1.25));
                        }
                    }
                }
                *slot = p;
            }

            let link_dist = 135.0_f32;
            for i in 0..NODES {
                for j in (i + 1)..NODES {
                    let d = positions[i].distance(positions[j]);
                    if d < link_dist {
                        let fade = (1.0 - d / link_dist) * strength;
                        let col = mix(c1, c2, ((i + j) % 5) as f32 / 4.0);
                        clipped.line_segment(
                            [positions[i], positions[j]],
                            Stroke::new(1.0_f32, with_alpha(col, 0.24 * fade)),
                        );
                    }
                }

                if let Some(mp) = pointer_in_rect {
                    let md = positions[i].distance(mp);
                    if md < 165.0 {
                        let fade = (1.0 - md / 165.0) * strength;
                        clipped.line_segment(
                            [positions[i], mp],
                            Stroke::new(1.1_f32, with_alpha(c1, 0.42 * fade)),
                        );
                    }
                }

                let node_col = if i % 3 == 0 { c2 } else { c1 };
                clipped.circle_filled(positions[i], 4.0, with_alpha(node_col, 0.12 * strength));
                clipped.circle_filled(positions[i], 1.8, with_alpha(node_col, 0.55 * strength));
            }

            paint_click_ripples(&clipped, &state.ripples, raw_time, c1, strength);
        }

        // 2. MATRIX LEAF RAIN (Exact 1:1 port of dank-army/assets/js/ui/background.js — ZERO '?'!)
        BackgroundKind::MatrixLeafRain => {
            const DIGITS: [&str; 7] = ["0", "1", "4", "2", "0", "6", "9"];
            let col_count = ((rect.width() / MATRIX_FS).ceil() as usize).clamp(1, MATRIX_MAX_COLS);
            let rows = (rect.height() / MATRIX_FS).ceil() as i32;
            state.matrix.ensure_init(col_count, rows);

            if cfg.animated {
                let step_interval = (0.060 / speed).clamp(0.020, 0.18);
                state.matrix.accum_sec += dt;
                let mut steps = 0;
                while state.matrix.accum_sec >= step_interval && steps < 3 {
                    state.matrix.accum_sec -= step_interval;
                    state.matrix.step(rows);
                    steps += 1;
                }
            }

            let digit_font = data_font(14.0);
            for (ci, col) in state.matrix.cols.iter().enumerate() {
                let x = rect.left() + (ci as f32) * MATRIX_FS + MATRIX_FS * 0.5;
                let (c1, _) = accent_pair(palette, cfg.rgb_cycle, time, (ci as f32) * 10.0);
                let mouse_boost = pointer_in_rect.map_or(0.0, |mp| {
                    (1.0 - ((mp.x - x).abs() / 64.0)).clamp(0.0, 1.0) * 0.22
                });

                for drop in &col.drops {
                    if drop.alpha <= 0.035 {
                        continue;
                    }
                    let y = rect.top() + (drop.y_row as f32) * MATRIX_FS + MATRIX_FS * 0.5;
                    if y < rect.top() - MATRIX_FS || y > rect.bottom() + MATRIX_FS {
                        continue;
                    }
                    let a = (drop.alpha * strength * 0.92 + mouse_boost * drop.alpha).clamp(0.0, 0.96);
                    if drop.is_leaf {
                        paint_leaf_rotated(
                            &clipped,
                            Pos2::new(x, y),
                            MATRIX_FS * 1.05,
                            with_alpha(c1, a),
                            0.0,
                        );
                    } else {
                        let glyph_col = if drop.is_frost {
                            with_alpha(palette.frost, a)
                        } else {
                            with_alpha(c1, a * 0.88)
                        };
                        if (drop.glyph as usize) < KATAKANA_STROKES.len() {
                            paint_katakana_glyph(
                                &clipped,
                                Pos2::new(x, y),
                                MATRIX_FS * 0.68,
                                drop.glyph as usize,
                                glyph_col,
                            );
                        } else {
                            let d_idx = (drop.glyph as usize - KATAKANA_STROKES.len()) % DIGITS.len();
                            clipped.text(
                                Pos2::new(x, y),
                                Align2::CENTER_CENTER,
                                DIGITS[d_idx],
                                digit_font.clone(),
                                glyph_col,
                            );
                        }
                    }
                }
            }
            let (c1, _) = accent_pair(palette, cfg.rgb_cycle, time, 0.0);
            paint_click_ripples(&clipped, &state.ripples, raw_time, c1, strength);
        }

        // 4. KUSH LEAF DRIFT (Weed-themed multi-depth parallax drifting 7-leaflet canopy!)
        BackgroundKind::LeafDrift => {
            const LEAVES: usize = 18;
            for i in 0..LEAVES {
                let fi = i as f32;
                // 3 parallax depth planes (0.38 = distant silhouette, 1.0 = crisp foreground)
                let depth = 0.38 + ((i % 3) as f32) * 0.31;
                let seed_x = ((fi * 0.618_034 + 0.07) % 1.0).abs();
                let seed_y = ((fi * 0.381_966 + 0.19) % 1.0).abs();

                let drift_spd = (0.028 + (fi % 4.0) * 0.008) * depth;
                let ny = 1.12 - ((seed_y + time * drift_spd) % 1.26);
                let sway_x = (time * (0.45 + (fi % 3.0) * 0.18) + fi * 2.1).sin() * 0.055 * depth;
                let mut pos = Pos2::new(
                    rect.left() + rect.width() * (seed_x + sway_x).clamp(-0.06, 1.06),
                    rect.top() + rect.height() * ny,
                );

                // Interactive aerodynamic cursor swirl + click wind push
                let mut extra_spin = 0.0_f32;
                let mut glow_boost = 0.0_f32;
                if let Some(mp) = pointer_in_rect {
                    let delta = pos - mp;
                    let dist = delta.length().max(1.0);
                    if dist < 135.0 {
                        let f = (1.0 - dist / 135.0) * depth;
                        // Tangential swirl + gentle push away from pointer
                        let dir = delta / dist;
                        let tangent = Vec2::new(-dir.y, dir.x);
                        pos += (dir * 18.0 + tangent * 12.0) * f;
                        extra_spin = f * 1.4;
                        glow_boost = f * 0.24;
                    }
                }
                for rip in &state.ripples {
                    if rip.active {
                        let age = raw_time - rip.born;
                        let wave_r = age * 260.0;
                        let delta = pos - rip.pos;
                        let dist = delta.length().max(1.0);
                        let band = (1.0 - ((dist - wave_r).abs() / 54.0)).clamp(0.0, 1.0);
                        if band > 0.0 {
                            pos += (delta / dist) * (band * 22.0 * depth * (1.0 - age / 1.25));
                            extra_spin += band * 1.8;
                        }
                    }
                }

                let (c1, c2) = accent_pair(palette, cfg.rgb_cycle, time, fi * 26.0);
                let leaf_col = match i % 3 {
                    0 => c1,
                    1 => mix(c1, c2, 0.45),
                    _ => mix(c1, palette.frost, 0.22),
                };
                let leaf_size = (20.0 + depth * 32.0) * (0.9 + (fi % 3.0) * 0.08);
                let alpha = ((0.14 + depth * 0.34) * strength + glow_boost * strength).clamp(0.0, 0.78);
                let rot_rad = ((time * (0.35 + (fi % 5.0) * 0.10) * if i % 2 == 0 { 1.0 } else { -1.0 })
                    + fi * 1.15
                    + extra_spin * 1.6)
                    % TAU;

                // Soft bloom behind foreground leaves
                if depth > 0.85 && alpha > 0.12 {
                    clipped.circle_filled(
                        pos,
                        leaf_size * 0.48,
                        with_alpha(leaf_col, alpha * 0.14),
                    );
                }

                paint_leaf_rotated(
                    &clipped,
                    pos,
                    leaf_size,
                    with_alpha(leaf_col, alpha),
                    rot_rad,
                );
            }
            let (c1, _) = accent_pair(palette, cfg.rgb_cycle, time, 0.0);
            paint_click_ripples(&clipped, &state.ripples, raw_time, c1, strength);
        }

        // 5. PSYCHEDELIC MANDALA VORTEX (Trippy hypnotic breathing geometric tunnel!)
        BackgroundKind::PsychedelicVortex => {
            let target_off = pointer_in_rect.map_or(Vec2::ZERO, |mp| {
                (mp - rect.center()) * 0.22
            });
            let f = (dt * 6.0).clamp(0.0, 1.0);
            let cur_off = state.vortex_offset;
            state.vortex_offset = cur_off + (target_off - cur_off) * f;
            let center = rect.center() + state.vortex_offset;
            let max_r = rect.width().hypot(rect.height()) * 0.56;

            let click_surge: f32 = state
                .ripples
                .iter()
                .filter(|r| r.active)
                .map(|r| (1.0 - (raw_time - r.born) / 0.8).clamp(0.0, 1.0))
                .fold(0.0, f32::max);

            // 12 counter-twisting hypnotic spiral spokes
            const SPOKES: usize = 12;
            for s in 0..SPOKES {
                let fs = s as f32;
                let (c1, c2) = accent_pair(palette, cfg.rgb_cycle, time * 1.3, fs * 30.0);
                let col = if s % 2 == 0 { c1 } else { c2 };
                let base_a = (fs / SPOKES as f32) * TAU + time * 0.35;
                let mut pts = Vec::with_capacity(14);
                for k in 1..=14 {
                    let u = k as f32 / 14.0;
                    let r = u * max_r;
                    let twist = u * 1.45 * (time * 0.65).sin() + click_surge * u * 0.8;
                    let a = base_a + twist;
                    pts.push(Pos2::new(center.x + a.cos() * r, center.y + a.sin() * r));
                }
                clipped.add(Shape::line(
                    pts,
                    Stroke::new(1.0_f32, with_alpha(col, 0.16 * strength)),
                ));
            }

            // 8 breathing sacred-geometry mandala rings expanding outward infinitely
            const RINGS: usize = 8;
            const SEGS: usize = 48;
            for ring in 0..RINGS {
                let fr = ring as f32;
                let phase = (fr / RINGS as f32 + time * 0.14) % 1.0;
                // Cubic perspective radius so inner rings emerge smoothly and outer accelerate
                let base_r = 16.0 + phase.powf(1.45) * max_r;
                let edge_fade = (phase * 4.0).min(1.0) * (1.0 - phase).powf(0.55);
                let petals = (5 + (ring % 4)) as f32;
                let rot = time * (0.45 + (ring % 3) as f32 * 0.16) * if ring % 2 == 0 { 1.0 } else { -1.0 };
                let wave_amp = 0.11 + 0.05 * (time * 1.4 + fr).sin() + click_surge * 0.08;

                let (c1, c2) = accent_pair(palette, cfg.rgb_cycle, time * 1.5, fr * 48.0 + phase * 120.0);
                let col = match ring % 3 {
                    0 => c1,
                    1 => c2,
                    _ => if cfg.rgb_cycle { hsv_color(time * 80.0 + fr * 70.0, 0.9, 1.0) } else { palette.resin },
                };

                let mut pts = Vec::with_capacity(SEGS + 1);
                for k in 0..=SEGS {
                    let theta = (k as f32 / SEGS as f32) * TAU;
                    let mod_r = base_r * (1.0 + wave_amp * (petals * theta + rot * 2.0).sin());
                    let a = theta + rot * 0.4;
                    pts.push(Pos2::new(center.x + a.cos() * mod_r, center.y + a.sin() * mod_r));
                }

                let a_core = (0.52 * edge_fade * strength).clamp(0.0, 0.85);
                if a_core > 0.01 {
                    clipped.add(Shape::line(
                        pts.clone(),
                        Stroke::new(4.5_f32, with_alpha(col, a_core * 0.22)),
                    ));
                    clipped.add(Shape::line(
                        pts,
                        Stroke::new(1.4_f32, with_alpha(col, a_core)),
                    ));
                }
            }

            let (c1, _) = accent_pair(palette, cfg.rgb_cycle, time, 0.0);
            paint_click_ripples(&clipped, &state.ripples, raw_time, c1, strength);
        }

        // 5. STARFIELD WARP (Warps strictly on LMB hold and stops IMMEDIATELY on release!)
        BackgroundKind::StarfieldWarp => {
            const STARS: usize = 52;
            if primary_down {
                state.warp_factor = (state.warp_factor + dt * 7.5).min(1.0);
                has_active_interaction = true;
            } else if state.warp_factor > 0.0 {
                state.warp_factor = (state.warp_factor - dt * 11.0).max(0.0);
                if state.warp_factor > 0.005 {
                    has_active_interaction = true;
                }
            }

            // Integrate star clock smoothly so starting/stopping warp NEVER jumps star positions!
            if cfg.animated || state.warp_factor > 0.005 {
                let speed_mul = if cfg.animated {
                    speed * (1.0 + state.warp_factor * 4.8)
                } else {
                    speed * (state.warp_factor * 4.8)
                };
                state.star_clock += dt * speed_mul;
            }

            let (c1, c2) = accent_pair(palette, cfg.rgb_cycle, time, 0.0);
            let parallax = pointer_in_rect.map_or(Vec2::ZERO, |mp| {
                let rel = (mp - rect.center()) / rect.size().max(Vec2::splat(1.0));
                rel * 40.0
            });
            let cx = rect.center().x - parallax.x;
            let cy = rect.center().y - parallax.y;
            let spread = rect.width().max(rect.height()) * 0.58;
            let trail_dz = 0.025 + state.warp_factor * 0.18;

            for i in 0..STARS {
                let fi = i as f32;
                let angle = (fi * 2.399_963) % TAU;
                let seed_z = ((fi * 0.317) % 1.0).abs();
                let z = 1.0 - ((seed_z + state.star_clock * 0.20) % 0.96);
                let prev_z = (z + trail_dz).min(1.0);

                let p_now = Pos2::new(
                    cx + angle.cos() * (spread / z * 0.14),
                    cy + angle.sin() * (spread / z * 0.14),
                );
                let p_prev = Pos2::new(
                    cx + angle.cos() * (spread / prev_z * 0.14),
                    cy + angle.sin() * (spread / prev_z * 0.14),
                );
                if !rect.contains(p_now) && !rect.contains(p_prev) {
                    continue;
                }
                let depth_fade = (1.0 - z).clamp(0.0, 1.0) * strength;
                let col = match i % 3 {
                    0 => c1,
                    1 => c2,
                    _ => palette.frost,
                };
                let boost = 1.0 + state.warp_factor * 0.45;
                clipped.line_segment(
                    [p_prev, p_now],
                    Stroke::new(
                        (1.0 + depth_fade * 1.4) * (1.0 + state.warp_factor * 0.35),
                        with_alpha(col, (0.58 * depth_fade * boost).min(0.95)),
                    ),
                );
                clipped.circle_filled(
                    p_now,
                    1.0 + depth_fade * 1.3,
                    with_alpha(col, (0.78 * depth_fade * boost).min(0.98)),
                );
            }
        }

        // 6. CUSTOM IMAGE (Cover / Contain / Stretch / Tile Pattern / Centered + Dimming!)
        BackgroundKind::CustomImage => {
            if let Some((tex_id, tex_size)) = cfg.image_tex {
                let tint = Color32::from_white_alpha((255.0 * strength).round() as u8);
                let full_uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                let tw = tex_size.x.max(1.0);
                let th = tex_size.y.max(1.0);

                match cfg.image_fit {
                    ImageFit::Stretch => {
                        clipped.image(tex_id, rect, full_uv, tint);
                    }
                    ImageFit::Cover => {
                        let scale = (rect.width() / tw).max(rect.height() / th);
                        let draw_sz = Vec2::new(tw * scale, th * scale);
                        let draw_rect = Rect::from_center_size(rect.center(), draw_sz);
                        clipped.image(tex_id, draw_rect, full_uv, tint);
                    }
                    ImageFit::Contain => {
                        let scale = (rect.width() / tw).min(rect.height() / th);
                        let draw_sz = Vec2::new(tw * scale, th * scale);
                        let draw_rect = Rect::from_center_size(rect.center(), draw_sz);
                        clipped.image(tex_id, draw_rect, full_uv, tint);
                    }
                    ImageFit::Centered => {
                        let draw_sz = Vec2::new(tw, th) * cfg.image_scale.clamp(0.15, 4.0);
                        let draw_rect = Rect::from_center_size(rect.center(), draw_sz);
                        clipped.image(tex_id, draw_rect, full_uv, tint);
                    }
                    ImageFit::Tile => {
                        let tile_sz = (Vec2::new(tw, th) * cfg.image_scale.clamp(0.15, 4.0))
                            .max(Vec2::splat(32.0));
                        let drift_x = if cfg.animated {
                            (time * 14.0) % tile_sz.x
                        } else {
                            0.0
                        };
                        let drift_y = if cfg.animated {
                            (time * 8.0) % tile_sz.y
                        } else {
                            0.0
                        };
                        let mut y = rect.top() - tile_sz.y + drift_y;
                        while y < rect.bottom() {
                            let mut x = rect.left() - tile_sz.x + drift_x;
                            while x < rect.right() {
                                let tile_rect = Rect::from_min_size(Pos2::new(x, y), tile_sz);
                                clipped.image(tex_id, tile_rect, full_uv, tint);
                                x += tile_sz.x;
                            }
                            y += tile_sz.y;
                        }
                    }
                }

                if cfg.image_dim > 0.01 {
                    clipped.rect_filled(
                        rect,
                        0.0,
                        with_alpha(palette.bg, cfg.image_dim.clamp(0.0, 0.95)),
                    );
                }
            }
        }
    }

    drop(state);

    // Performance-smart repaint scheduling: 30fps ambient or 60fps during active interaction, 0fps when static!
    let needs_anim = cfg.animated
        && !matches!(cfg.kind, BackgroundKind::None)
        && (!matches!(cfg.kind, BackgroundKind::CustomImage)
            || matches!(cfg.image_fit, ImageFit::Tile));

    if has_active_interaction {
        ctx.request_repaint_after(Duration::from_millis(16));
    } else if needs_anim {
        ctx.request_repaint_after(Duration::from_millis(33));
    }
}

fn paint_click_ripples(
    painter: &Painter,
    ripples: &[ClickRipple; 6],
    now: f32,
    color: Color32,
    strength: f32,
) {
    for rip in ripples {
        if !rip.active {
            continue;
        }
        let age = (now - rip.born).clamp(0.0, 1.25);
        let t = age / 1.25;
        let radius = 8.0 + t * 220.0;
        let alpha = (1.0 - t) * (1.0 - t) * 0.55 * strength;
        if alpha > 0.005 {
            painter.circle_stroke(rip.pos, radius, Stroke::new(1.5_f32, with_alpha(color, alpha)));
            painter.circle_stroke(
                rip.pos,
                (radius * 0.65).max(2.0),
                Stroke::new(1.0_f32, with_alpha(color, alpha * 0.55)),
            );
        }
    }
}
