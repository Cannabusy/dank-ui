pub mod esp;
pub mod fps;

use dank_ui::prelude::*;

pub fn register(rt: &mut AppRuntime) {
    rt.plugins
        .register_catalog("eft.fps", "FPS", "Frame counter canary.", || {
            Box::new(fps::Fps::new())
        });
    rt.plugins
        .register_catalog("eft.esp", "Player ESP", "Boxes and distance.", || {
            Box::new(esp::Esp::new())
        });

    rt.with_plugin_ctx(|reg, pctx| {
        reg.load_from_catalog("eft.fps", pctx);
        reg.load_from_catalog("eft.esp", pctx);
    });
}
