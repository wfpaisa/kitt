pub mod model;
mod view;

use crate::{kitt::tray::Action, theme::Theme};
use gpui::*;
use model::View;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::Sender;

// Medidas de diseño compartidas por la ventana, el contenido y el área de salto.
const SCALE: f32 = 0.8;
fn scaled(value: f32) -> Pixels {
    px(value * SCALE)
}
const WIDTH: f32 = 440.;
const PADDING: f32 = 18.;
const BORDER: f32 = 1.;
const GAP: f32 = 14.;
const TOP: f32 = 40.;
const PROGRESS: f32 = 66.;
const FOOTER: f32 = 52.;
const HEIGHT: f32 = 2. * (PADDING + BORDER) + TOP + PROGRESS + FOOTER + 2. * GAP;

#[derive(Default)]
struct Visibility {
    visible: bool,
    hidden_at: Option<Instant>,
}
impl Visibility {
    fn toggle(&mut self, now: Instant) -> bool {
        if self.visible {
            self.hide(now);
        } else if self
            .hidden_at
            .is_none_or(|at| now.duration_since(at) >= Duration::from_millis(300))
        {
            self.visible = true;
        }
        self.visible
    }
    fn hide(&mut self, now: Instant) {
        self.visible = false;
        self.hidden_at = Some(now);
    }
}

pub(crate) struct Popup {
    dictation: bool,
    visibility: Visibility,
    handle: Option<WindowHandle<Card>>,
    generation: u64,
    last_dictation: Option<String>,
    last_srt: Option<String>,
    view: View,
    tray: Sender<Action>,
    runtime: tokio::runtime::Handle,
}
impl Global for Popup {}
pub(crate) fn source_ms(generation: u64, cx: &App) -> u64 {
    cx.try_global::<Popup>()
        .map(|p| &p.view.reading)
        .filter(|r| r.generation == generation)
        .map_or(0, |r| r.source_ms)
}

pub fn init(tray: Sender<Action>, runtime: tokio::runtime::Handle, cx: &mut App) {
    cx.set_global(Popup {
        dictation: false,
        visibility: Visibility::default(),
        handle: None,
        generation: 0,
        last_dictation: None,
        last_srt: None,
        view: View::new(&crate::kitt::tts::Status::Listo, false, false),
        tray,
        runtime,
    });
}
pub fn remember_dictation(text: String, srt: Option<String>, cx: &mut App) {
    let popup = cx.global_mut::<Popup>();
    popup.last_dictation = Some(text);
    popup.last_srt = srt;
    if let Some(handle) = popup.handle {
        let _ = handle.update(cx, |_, _, cx| cx.notify());
    }
}
pub fn receive(view: View, cx: &mut App) {
    let popup = cx.global_mut::<Popup>();
    popup.view = view;
    if let Some(handle) = popup.handle {
        let _ = handle.update(cx, |_, _, cx| cx.notify());
    }
}
fn close(window: &mut Window, cx: &mut App) {
    let popup = cx.global_mut::<Popup>();
    popup.visibility.hide(Instant::now());
    popup.handle = None;
    window.remove_window();
}

pub fn toggle(cx: &mut App) {
    toggle_card(false, None, None, cx);
}
pub fn hide_dictation(cx: &mut App) {
    let popup = cx.global::<Popup>();
    if popup.dictation && popup.visibility.visible {
        toggle_card(true, None, None, cx);
    }
}

pub fn toggle_dictation(cx: &mut App) {
    toggle_card(true, None, None, cx);
}
pub fn dismiss_panel(generation: u64, cx: &mut App) {
    let popup = cx.global_mut::<Popup>();
    if popup.generation == generation && popup.visibility.visible {
        popup.visibility.hide(Instant::now());
        if let Some(handle) = popup.handle.take() {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        }
    }
}

pub fn panel_click(dictation: bool, request: crate::kitt::gnomekit::Open, cx: &mut App) {
    toggle_card(dictation, Some(request), None, cx);
}
pub fn copy_last(directory: std::path::PathBuf, cx: &App) {
    let popup = cx.global::<Popup>();
    let last = popup.last_dictation.clone();
    popup.runtime.spawn_blocking(move || {
        if let Some(text) = last.or_else(|| {
            crate::kitt::dictations::list(&directory)
                .into_iter()
                .next()
                .map(|entry| entry.text)
        }) {
            crate::kitt::clipboard::own_text(&text);
        }
    });
}
pub fn toggle_card(
    dictation: bool,
    request: Option<crate::kitt::gnomekit::Open>,
    point: Option<(i32, i32)>,
    cx: &mut App,
) {
    if cx.global::<Popup>().dictation != dictation {
        let popup = cx.global_mut::<Popup>();
        popup.dictation = dictation;
        popup.generation += 1;
        popup.visibility = Visibility::default();
        if let Some(handle) = popup.handle.take() {
            let _ = handle.update(cx, |_, w, _| w.remove_window());
        }
    }
    let popup = cx.global_mut::<Popup>();
    if !popup.visibility.toggle(Instant::now()) {
        if let Some(handle) = popup.handle.take() {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        }
        return;
    }
    popup.generation += 1;
    let generation = popup.generation;
    if let Some(request) = request {
        let (proceed, reserved) = tokio::sync::oneshot::channel();
        let _ = request.send(proceed);
        cx.spawn(async move |cx| {
            let ack = reserved.await.ok();
            cx.update(|cx| {
                let popup = cx.global_mut::<Popup>();
                if popup.generation != generation || !popup.visibility.visible {
                    return;
                }
                if let Some(ack) = ack.filter(|a| !a.is_closed()) {
                    open_card(dictation, generation, Some(ack), None, false, cx);
                } else {
                    popup.visibility.hide(Instant::now());
                }
            });
        })
        .detach();
        return;
    }
    open_card(
        dictation,
        generation,
        None,
        point,
        crate::kitt::data_control::layer_shell(),
        cx,
    );
}
fn open_card(
    dictation: bool,
    generation: u64,
    ack: Option<crate::kitt::gnomekit::WindowCreated>,
    click: Option<(i32, i32)>,
    layer: bool,
    cx: &mut App,
) {
    let popup = cx.global::<Popup>();
    // El título único evita que un reintento mueva el popup de la apertura siguiente.
    let title = format!("kitt-popup-{generation}");
    let (ready, placement) = if ack.is_none() && !layer {
        let (ready, mapped) = tokio::sync::oneshot::channel();
        let task = popup.runtime.spawn(crate::kitt::shell_bridge::place_widget(
            title.clone(),
            if dictation { "kitt-dictation" } else { "kitt" },
            mapped,
        ));
        (Some(ready), Some(task))
    } else {
        (None, None)
    };
    let size = size(scaled(WIDTH), scaled(HEIGHT));
    let mut options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size, cx))),
        window_min_size: Some(size),
        window_decorations: Some(WindowDecorations::Client),
        // La extensión ubica el widget bajo el ícono buscándolo por título al aparecer.
        titlebar: Some(TitlebarOptions {
            title: Some(title.clone().into()),
            ..Default::default()
        }),
        is_resizable: false,
        app_id: Some(crate::identity::APP_ID.into()),
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    if layer {
        use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
        let mut right = px(8.);
        if let Some((x, y)) = click {
            let pos = point(px(x as f32), px(y as f32));
            if let Some(display) = cx
                .displays()
                .into_iter()
                .find(|d| d.bounds().contains(&pos))
            {
                options.display_id = Some(display.id());
                let bounds = display.bounds();
                right = (bounds.right() - pos.x - size.width / 2.).clamp(
                    px(8.),
                    (bounds.size.width - size.width - px(8.)).max(px(8.)),
                );
            }
        }
        options.kind = WindowKind::LayerShell(LayerShellOptions {
            namespace: "kitt-popup".into(),
            layer: Layer::Top,
            anchor: Anchor::BOTTOM | Anchor::RIGHT,
            keyboard_interactivity: KeyboardInteractivity::OnDemand,
            margin: Some((px(0.), right, px(8.), px(0.))),
            ..Default::default()
        });
    }
    let pending = cx.open_window(options, move |window, cx| {
        if let Some(ready) = ready {
            crate::kitt::shell_bridge::after_map(window, ready);
        }
        window.set_window_title(&title);
        // El desenfoque de GNOME cubre la ventana entera: con el radio de la tarjeta
        // queda redondeado como ella y no asoman esquinas rectas.
        window.set_client_corner_radii(Corners::all(scaled(view::RADIUS)));
        cx.new(|cx| {
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            cx.observe_window_activation(window, move |_: &mut Card, window, cx| {
                if window.is_window_active()
                    || cx.global::<Popup>().generation != generation
                    || !cx.global::<Popup>().visibility.visible
                {
                    return;
                }
                close(window, cx);
            })
            .detach();
            cx.on_release(move |_, cx| {
                let popup = cx.global_mut::<Popup>();
                if popup.generation == generation && popup.visibility.visible {
                    popup.visibility.hide(Instant::now());
                    popup.handle = None;
                }
            })
            .detach();
            let refresh = cx.spawn(async move |card, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    if card.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            });
            Card {
                focus,
                expanded: false,
                translation: Translation::default(),
                opened: None,
                pointer: None,
                dragging: false,
                _refresh: refresh,
            }
        })
    });
    cx.spawn(async move |cx| {
        let result = pending.await;
        if layer && result.is_err() {
            cx.update(|cx| {
                let p = cx.global::<Popup>();
                if p.generation == generation && p.visibility.visible {
                    open_card(dictation, generation, None, None, false, cx);
                }
            });
            return;
        }
        if let Some(ack) = ack {
            let _ = ack.send(result.is_ok().then_some(generation));
        }
        cx.update(|cx| {
            let popup = cx.global_mut::<Popup>();
            // Un segundo clic puede llegar mientras el compositor crea la ventana.
            match result {
                Ok(handle) if popup.generation == generation && popup.visibility.visible => {
                    popup.handle = Some(handle);
                }
                Ok(handle) => {
                    let _ = handle.update(cx, |_, w, _| w.remove_window());
                }
                Err(error) => {
                    if popup.generation == generation {
                        popup.visibility.hide(Instant::now());
                    }
                    tracing::error!(%error,"No se pudo abrir el widget");
                }
            }
        });
        if let Some(placement) = placement
            && let Ok(Err(error)) = placement.await
        {
            tracing::debug!(%error, "No se pudo ubicar el widget bajo el icono");
        }
        cx.update(|cx| {
            let popup = cx.global::<Popup>();
            if popup.generation == generation
                && let Some(handle) = popup.handle
            {
                let _ = handle.update(cx, |card, window, cx| {
                    if cx.global::<Theme>().blur {
                        window.set_background_appearance(WindowBackgroundAppearance::Blurred);
                    }
                    card.opened = Some(Instant::now());
                    cx.notify();
                });
            }
        });
    })
    .detach();
}

/// Estado de «Traducir y copiar» del widget de dictado.
#[derive(Clone, Default, PartialEq)]
pub(crate) enum Translation {
    #[default]
    Idle,
    /// Lista de idiomas visible en lugar de las opciones.
    Menu,
    /// Traduciendo al idioma con este nombre.
    Working(&'static str),
    Failed(String),
}

struct Card {
    focus: FocusHandle,
    expanded: bool,
    translation: Translation,
    opened: Option<Instant>,
    pointer: Option<f32>,
    dragging: bool,
    _refresh: Task<()>,
}

#[cfg(test)]
mod tests {
    use super::{Duration, Instant, Visibility};
    #[test]
    fn click_que_cierra_no_reabre_en_300_ms() {
        let now = Instant::now();
        let mut v = Visibility::default();
        assert!(v.toggle(now));
        v.hide(now);
        assert!(!v.toggle(now + Duration::from_millis(299)));
        assert!(v.toggle(now + Duration::from_millis(300)));
        assert!(!v.toggle(now + Duration::from_millis(700)));
    }
}
