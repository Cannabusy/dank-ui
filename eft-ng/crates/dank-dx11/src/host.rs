use egui::Context;

/// Factory for the consumer's overlay root. Called once, on the first `Present`.
pub type HostFactory = fn(&Context) -> Box<dyn OverlayHost>;

/// Implemented by the consumer's UI state. Called once per `Present`.
pub trait OverlayHost: Send {
    fn render(&mut self, ctx: &Context, menu_open: bool);
}
