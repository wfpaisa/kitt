//! Arranque de la aplicación: fuentes, tema, atajos y ventana principal.

mod assets;
pub mod launcher;
mod nav;
pub mod prefs;
mod search;
mod shell;
mod sidebar;

use crate::{
    theme::Theme,
    ui::{input, text, toast},
};
pub use assets::APP_ICON;
use gpui::*;
use shell::Shell;

/// Nombre que se muestra en la barra lateral.
pub const APP_NAME: &str = "Plane base";

pub fn run() {
    gpui_platform::application()
        .with_assets(assets::Assets)
        .run(|cx| {
            assets::load_fonts(cx);
            text::init(cx);
            input::init(cx);
            toast::init(cx);
            let prefs = prefs::Prefs::load();
            crate::i18n::set(prefs.lang);
            let allow_blur = std::env::var("PLANE_BLUR").as_deref() != Ok("0");
            let blur = allow_blur && prefs.blur;
            Theme::init(
                cx,
                prefs.appearance,
                prefs.accent,
                prefs.custom_rgb(),
                blur,
                prefs.scale,
                crate::theme::resolve_font(cx, &prefs.font),
            );
            Theme::set_typography(cx, prefs.typography);
            cx.on_window_closed(|cx, _| cx.quit()).detach();

            let bounds = Bounds::centered(None, size(px(1200.), px(760.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(880.), px(560.))),
                window_decorations: Some(WindowDecorations::Client),
                titlebar: None,
                app_id: Some("plane-rust-base".into()),
                window_background: background(blur),
                ..Default::default()
            };
            cx.open_window(options, move |window, cx| {
                window.set_window_title(env!("CARGO_PKG_NAME"));
                cx.new(|cx| Shell::new(prefs, allow_blur, window, cx))
            })
            .detach_and_log_err(cx);
        });
}

fn background(blur: bool) -> WindowBackgroundAppearance {
    if blur {
        WindowBackgroundAppearance::Blurred
    } else {
        WindowBackgroundAppearance::Opaque
    }
}
