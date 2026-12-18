// Basado en Hex (https://github.com/anomalyco/hex, licencia MIT).
pub mod dot_scope;
pub mod feeder;
pub mod interaction;
pub mod model;
pub mod spring;
use crate::kitt::{
    bridge::{UiEvent, UiHandle},
    settings::Settings,
};
pub use interaction::HudAction;
pub use model::HudEvent;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
#[derive(Clone)]
pub struct HudSender {
    ui: UiHandle,
    enabled: Arc<AtomicBool>,
}
impl HudSender {
    pub fn new(ui: UiHandle) -> Self {
        Self {
            ui,
            enabled: Arc::new(AtomicBool::new(true)),
        }
    }
    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Acquire)
    }
    pub fn disable(&self) {
        self.enabled.store(false, Ordering::Release);
    }
    pub fn configure(&self, s: &Settings) {
        self.ui.send(UiEvent::ConfigureHud(
            s.indicator_style,
            s.indicator_color,
            s.indicator_size,
            s.indicator_position,
            s.indicator_monitor,
            s.indicator_click_through,
        ));
    }
    pub fn send(&self, event: HudEvent) {
        if self.enabled() {
            self.ui.send(UiEvent::Hud(event));
        }
    }
}
mod draw;
mod region;
mod waves;
pub mod window;
