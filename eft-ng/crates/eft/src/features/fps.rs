use dank_ui::prelude::*;

pub struct Fps {
    frames: u32,
    acc: f32,
    fps: f32,
}

impl Fps {
    pub fn new() -> Self {
        Self {
            frames: 0,
            acc: 0.0,
            fps: 0.0,
        }
    }
}

impl DankPlugin for Fps {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: "eft.fps",
            name: "FPS",
            category: "Diagnostics",
            description: "Render-path canary.",
            version: "v1",
            icon: Icon::Terminal,
            kind: PluginKind::AlwaysOn,
            default_enabled: true,
            default_keybind: None,
            action_label: "Run",
        }
    }

    fn on_tick(&mut self, _ctx: &mut PluginContext<'_>, dt: f32) {
        self.frames += 1;
        self.acc += dt;
        if self.acc >= 0.5 {
            self.fps = self.frames as f32 / self.acc;
            self.frames = 0;
            self.acc = 0.0;
        }
    }

    fn render_modal_extra(&mut self, ui: &mut egui::Ui, dank: &DankUi, _ctx: &mut PluginContext<'_>) {
        ui.label(
            egui::RichText::new(format!("{:.0} fps", self.fps))
                .font(data_font(11.0))
                .color(dank.palette().frost),
        );
    }
}
