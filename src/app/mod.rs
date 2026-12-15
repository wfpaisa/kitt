//! Arranque de la aplicación: fuentes, tema, atajos y ventana principal.

mod assets;
// kitt: adaptador de eventos y ajustes del servicio.
mod desktop;
pub use desktop::{action, clear_sample, playing, sample, save, status};
use desktop::{quit, sync_language};
pub mod extension;
pub mod launcher;
mod nav;
pub mod prefs;
mod search;
mod shell;
mod sidebar;
mod tray;

use crate::{
    theme::Theme,
    ui::{input, text, toast},
};
pub use assets::APP_ICON;
use gpui::*;
use shell::Shell;

pub use crate::identity::APP_NAME;

// kitt: el arranque del base conserva la ventana y la bandeja originales.
#[allow(dead_code)]
pub fn run() {
    gpui_platform::application()
        .with_assets(assets::Assets)
        .run(|cx| {
            init(cx);
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            open_main_window(cx);
            tray::start(cx);
        });
}

// kitt: inicialización común incluso sin ventanas.
fn init(cx: &mut App) {
    assets::load_fonts(cx);
    text::init(cx);
    input::init(cx);
    toast::init(cx);
    let prefs = prefs::Prefs::load(cx);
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
}

// kitt: un handle cerrado deja de admitir actualizaciones y se reemplaza al reabrir.
#[derive(Clone, Copy)]
enum MainWindow {
    Opening(Option<crate::pages::Page>),
    Open(WindowHandle<Shell>),
    Closed,
}
impl Global for MainWindow {}
pub fn open_main_window(cx: &mut App) {
    show_main(cx, None);
}
pub(crate) fn show_main(cx: &mut App, page: Option<crate::pages::Page>) {
    match cx.try_global::<MainWindow>().copied() {
        Some(MainWindow::Opening(old)) => {
            cx.set_global(MainWindow::Opening(page.or(old)));
            return;
        }
        Some(MainWindow::Open(handle))
            if handle
                .update(cx, |shell, window, cx| {
                    window.activate_window();
                    if let Some(page) = page {
                        shell.select_page(page, cx)
                    }
                })
                .is_ok() =>
        {
            return;
        }
        _ => {}
    }
    cx.set_global(MainWindow::Opening(page));
    let prefs = prefs::Prefs::load(cx);
    let allow_blur = std::env::var("PLANE_BLUR").as_deref() != Ok("0");
    let blur = allow_blur && prefs.blur;
    // kitt: más chica que en el base (1200×760); incluye los 28 px de la sombra.
    let bounds = Bounds::centered(None, size(px(908.), px(651.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(880.), px(560.))),
        window_decorations: Some(WindowDecorations::Client),
        titlebar: None,
        app_id: Some(crate::identity::APP_ID.into()),
        window_background: background(blur),
        ..Default::default()
    };
    let pending = cx.open_window(options, move |window, cx| {
        window.set_window_title(env!("CARGO_PKG_NAME"));
        cx.new(|cx| Shell::new(prefs, allow_blur, window, cx))
    });
    cx.spawn(async move |cx| {
        let state = match pending.await {
            Ok(handle) => MainWindow::Open(handle),
            Err(error) => {
                tracing::error!(%error,"No se pudo abrir la ventana");
                MainWindow::Closed
            }
        };
        cx.update(|cx| {
            let requested = *cx.global::<MainWindow>();
            cx.set_global(state);
            if let MainWindow::Opening(Some(page)) = requested
                && let MainWindow::Open(handle) = state
            {
                let _ = handle.update(cx, |shell, _, cx| shell.select_page(page, cx));
            }
        });
    })
    .detach();
}

// kitt: el servicio controla la salida aunque se cierre la última ventana.
pub fn run_kitt(
    events: async_channel::Receiver<crate::kitt::bridge::UiEvent>,
    shared: crate::kitt::settings::Shared,
    tray: tokio::sync::mpsc::Sender<crate::kitt::tray::Action>,
    hud: tokio::sync::mpsc::Sender<crate::hud::HudAction>,
    runtime: tokio::runtime::Handle,
) {
    use crate::kitt::bridge::UiEvent;
    gpui_platform::application()
        .with_assets(assets::Assets)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            cx.set_global(shared);
            init(cx);
            crate::widget::init(tray.clone(), runtime.clone(), cx);
            desktop::init(tray, cx);
            crate::hud::window::init(hud, runtime, cx);
            cx.spawn(async move |cx| {
                while let Ok(event) = events.recv().await {
                    if matches!(event, UiEvent::Quit) {
                        break;
                    }
                    cx.update(|cx| desktop::dispatch(event, cx));
                }
                // Si el canal se llenó al salir, también se cierra al perder el último emisor.
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
}

fn background(blur: bool) -> WindowBackgroundAppearance {
    if blur {
        WindowBackgroundAppearance::Blurred
    } else {
        WindowBackgroundAppearance::Opaque
    }
}
