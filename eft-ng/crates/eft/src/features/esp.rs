use dank_ui::prelude::*;
use egui::{Align2, Color32, Id, LayerId, Order, Pos2, Rect, Stroke, StrokeKind};

use crate::bindings::{self, Player, Vec3};

const MAX_PLAYERS: usize = 64;
const HEAD_OFFSET: f32 = 1.75;

pub struct Esp {
    players: Vec<Player>,
    box_col: Color32,
    text_col: Color32,
    max_dist: f32,
    show_dist: bool,
    corners: bool,
}

impl Esp {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            box_col: Color32::from_rgb(120, 220, 140),
            text_col: Color32::from_rgb(235, 240, 235),
            max_dist: 400.0,
            show_dist: true,
            corners: true,
        }
    }
}

impl DankPlugin for Esp {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: "eft.esp",
            name: "Player ESP",
            category: "Visuals",
            description: "Boxes, colour and distance.",
            version: "v1",
            icon: Icon::Sparkles,
            kind: PluginKind::Toggle,
            default_enabled: true,
            default_keybind: Some(egui::Key::F1),
            action_label: "Run",
        }
    }

    fn on_load(&mut self, ctx: &mut PluginContext<'_>) {
        ctx.config.register(ConfigEntry {
            key: "eft.esp.max_dist".into(),
            plugin_id: "eft.esp".into(),
            label: "Max distance".into(),
            description: Some("Metres".into()),
            value: ConfigValue::Float {
                value: 400.0,
                min: 25.0,
                max: 800.0,
                suffix: "m".into(),
            },
        });
        ctx.config.register(ConfigEntry {
            key: "eft.esp.color".into(),
            plugin_id: "eft.esp".into(),
            label: "Box colour".into(),
            description: None,
            value: ConfigValue::Color(self.box_col),
        });
        ctx.config.register(ConfigEntry {
            key: "eft.esp.corners".into(),
            plugin_id: "eft.esp".into(),
            label: "Corner brackets".into(),
            description: Some("Off draws full rectangles.".into()),
            value: ConfigValue::Bool(self.corners),
        });
        ctx.config.register(ConfigEntry {
            key: "eft.esp.show_dist".into(),
            plugin_id: "eft.esp".into(),
            label: "Show distance".into(),
            description: None,
            value: ConfigValue::Bool(self.show_dist),
        });
    }

    fn on_tick(&mut self, ctx: &mut PluginContext<'_>, _dt: f32) {
        if let Some(v) = ctx.config.get_float("eft.esp.max_dist") {
            self.max_dist = v;
        }
        if let Some(c) = ctx.config.get("eft.esp.color").map(|e| e.value.clone()) {
            if let ConfigValue::Color(c) = c {
                self.box_col = c;
            }
        }
        if let Some(b) = ctx.config.get_bool("eft.esp.corners") {
            self.corners = b;
        }
        if let Some(b) = ctx.config.get_bool("eft.esp.show_dist") {
            self.show_dist = b;
        }

        self.players = bindings::players(MAX_PLAYERS);
        self.players.retain(|p| p.distance <= self.max_dist);
    }

    fn render_modal_extra(&mut self, ui: &mut egui::Ui, dank: &DankUi, _ctx: &mut PluginContext<'_>) {
        ui.label(
            egui::RichText::new(format!("{} tracked", self.players.len()))
                .font(data_font(11.0))
                .color(dank.palette().mute),
        );
    }
}

/// Called by the host every frame, menu open or not.
pub fn draw(ctx: &egui::Context, esp: &Esp) {
    if esp.players.is_empty() {
        return;
    }
    let Some(vp) = bindings::view_projection() else {
        return;
    };

    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(LayerId::new(Order::Background, Id::new("eft_esp")));
    let font = body_font(11.0);

    for p in &esp.players {
        let Some(feet) = bindings::project(p.origin, &vp, screen.width(), screen.height()) else {
            continue;
        };
        let head_world: Vec3 = [p.origin[0], p.origin[1] + HEAD_OFFSET, p.origin[2]];
        let Some(head) = bindings::project(head_world, &vp, screen.width(), screen.height()) else {
            continue;
        };

        let h = feet.y - head.y;
        if !(4.0..=screen.height()).contains(&h) {
            continue;
        }
        let w = h * 0.42;
        let rect = Rect::from_min_max(
            Pos2::new(head.x - w * 0.5, head.y),
            Pos2::new(head.x + w * 0.5, feet.y),
        );
        if !screen.intersects(rect) {
            continue;
        }

        let stroke = Stroke::new(1.0, esp.box_col);
        if esp.corners {
            let arm = (h * 0.22).min(w * 0.5);
            for (a, b) in [
                (rect.left_top(), Pos2::new(rect.left() + arm, rect.top())),
                (rect.left_top(), Pos2::new(rect.left(), rect.top() + arm)),
                (rect.right_top(), Pos2::new(rect.right() - arm, rect.top())),
                (rect.right_top(), Pos2::new(rect.right(), rect.top() + arm)),
                (rect.left_bottom(), Pos2::new(rect.left() + arm, rect.bottom())),
                (rect.left_bottom(), Pos2::new(rect.left(), rect.bottom() - arm)),
                (rect.right_bottom(), Pos2::new(rect.right() - arm, rect.bottom())),
                (rect.right_bottom(), Pos2::new(rect.right(), rect.bottom() - arm)),
            ] {
                painter.line_segment([a, b], stroke);
            }
        } else {
            painter.rect_stroke(rect, 0, stroke, StrokeKind::Inside);
        }

        if esp.show_dist {
            painter.text(
                Pos2::new(rect.center().x, rect.top() - 2.0),
                Align2::CENTER_BOTTOM,
                format!("{:.0}m", p.distance),
                font.clone(),
                esp.text_col,
            );
        }
    }
}
