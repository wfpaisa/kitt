//! Conexión entre GPUI y el servicio de Kitt.
use super::{open_main_window, show_main};
use crate::{
    kitt::{
        bridge::UiEvent,
        settings::{Settings, Shared},
        tray::Action,
    },
    ui::{alert::Tone, toast},
};
use gpui::*;

impl Global for Shared {}
struct Controls {
    tray: tokio::sync::mpsc::Sender<Action>,
    playing: bool,
    model: crate::hud::model::IndicatorModel,
    preview: Option<Task<()>>,
}
impl Global for Controls {}
pub fn playing(cx: &App) -> bool {
    cx.global::<Controls>().playing
}
pub(super) fn quit(cx: &mut App) {
    if let Some(controls) = cx.try_global::<Controls>() {
        let tx = controls.tray.clone();
        cx.spawn(async move |_| {
            let _ = tx.send(Action::Salir).await;
        })
        .detach();
    } else {
        cx.quit()
    }
}
pub fn save(cx: &mut App, change: impl FnOnce(&mut Settings)) -> bool {
    if let Err(error) = cx.global::<Shared>().update(change) {
        toast::push(cx, Tone::Error, "app.saveError", error.to_string());
        return false;
    }
    true
}
pub(super) fn sync_language(cx: &mut App) {
    use crate::kitt::i18n::Language;
    let lang = if crate::i18n::current() == crate::i18n::Lang::Es {
        Language::Es
    } else {
        Language::En
    };
    if cx.global::<Shared>().get().language != lang {
        save(cx, |s| s.language = lang);
    }
}
// La prueba se interrumpe si empieza una lectura. La etapa 5 dibujará el modelo.
fn handle_hud(event: crate::hud::HudEvent, cx: &mut App) {
    use crate::hud::HudEvent;
    if event == HudEvent::Preview {
        if playing(cx)
            || cx.global::<Shared>().get().indicator_position
                == crate::kitt::settings::IndicatorPosition::Hidden
        {
            return;
        }
        let timer = cx
            .background_executor()
            .timer(std::time::Duration::from_secs(6));
        let task = cx.spawn(async move |cx| {
            timer.await;
            cx.update(|cx| {
                cx.global_mut::<Controls>()
                    .model
                    .handle(HudEvent::Ended, false)
            });
        });
        let controls = cx.global_mut::<Controls>();
        controls.preview = Some(task);
        controls.model.handle(HudEvent::Started, false);
    } else {
        let controls = cx.global_mut::<Controls>();
        if matches!(event, HudEvent::Started | HudEvent::Ended | HudEvent::Reset) {
            controls.preview = None;
        }
        controls.model.handle(event, false);
    }
}

pub(super) fn init(shared: Shared, tray: tokio::sync::mpsc::Sender<Action>, cx: &mut App) {
    cx.set_global(shared);
    cx.set_global(Controls {
        tray,
        playing: false,
        preview: None,
        model: Default::default(),
    });
    sync_language(cx);
}
pub(super) fn dispatch(event: UiEvent, cx: &mut App) {
    match event {
        UiEvent::OpenWindow => open_main_window(cx),
        UiEvent::OpenVoices => show_main(cx, true),
        UiEvent::HistoryError(detail) => toast::push(cx, Tone::Error, "app.historyError", detail),
        UiEvent::PlaybackStatus(status) => {
            cx.global_mut::<Controls>().playing = status != 0;
            cx.refresh_windows();
        }
        UiEvent::Hud(event) => handle_hud(event, cx),
        UiEvent::ConfigureHud(_, _, _, crate::kitt::settings::IndicatorPosition::Hidden) => {
            handle_hud(crate::hud::HudEvent::Reset, cx);
        }
        UiEvent::ShortcutError(detail) => toast::push(cx, Tone::Error, "app.shortcutError", detail),
        UiEvent::SaveError(detail) => toast::push(cx, Tone::Error, "app.saveError", detail),
        UiEvent::Refresh => cx.refresh_windows(),
        _ => {}
    }
}
