//! Arranque de la aplicación: fuentes, tema, atajos y ventana principal.

mod assets;
mod shell;
mod sidebar;

use crate::{
    theme::{Appearance, Theme},
    ui::text,
};
use gpui::*;
use shell::Shell;

/// Nombre que se muestra en la barra lateral.
pub const APP_NAME: &str = "Plane base";

pub fn run() {
    gpui_platform::application().run(|cx| {
        assets::load_fonts(cx);
        text::init(cx);
        let blur = std::env::var("PLANE_BLUR").as_deref() != Ok("0");
        Theme::init(cx, Appearance::Dark, blur);
        cx.on_window_closed(|cx, _| cx.quit()).detach();

        let bounds = Bounds::centered(None, size(px(1200.), px(760.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(880.), px(560.))),
            window_decorations: Some(WindowDecorations::Client),
            titlebar: None,
            window_background: if blur {
                WindowBackgroundAppearance::Blurred
            } else {
                WindowBackgroundAppearance::Opaque
            },
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            window.set_window_title(env!("CARGO_PKG_NAME"));
            cx.new(|cx| Shell::new(window, cx))
        })
        .detach_and_log_err(cx);
    });
}
