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
    status: u8,
    sample: Option<String>,
    model: crate::hud::model::IndicatorModel,
    preview: Option<Task<()>>,
}
impl Global for Controls {}
pub fn playing(cx: &App) -> bool {
    status(cx) != 0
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

pub(super) fn init(tray: tokio::sync::mpsc::Sender<Action>, cx: &mut App) {
    crate::widget::init(tray.clone(), cx);
    cx.set_global(Controls {
        tray,
        status: 0,
        sample: None,
        preview: None,
        model: Default::default(),
    });
    sync_language(cx);
}
pub(super) fn dispatch(event: UiEvent, cx: &mut App) {
    match event {
        UiEvent::PopupToggle => crate::widget::toggle(cx),
        UiEvent::PopupView(view) => crate::widget::receive(view, cx),
        UiEvent::OpenWindow => open_main_window(cx),
        UiEvent::OpenVoices => show_main(cx, true),
        UiEvent::VoiceError(detail) => {
            let lang = cx.global::<Shared>().get().language;
            toast::push(
                cx,
                Tone::Error,
                "app.operationError",
                crate::kitt::i18n::error_text(lang, &detail).to_owned(),
            );
        }
        UiEvent::HistoryError(detail) => toast::push(cx, Tone::Error, "app.historyError", detail),
        UiEvent::PlaybackStatus(status) => {
            let controls = cx.global_mut::<Controls>();
            controls.status = status;
            if status == 0 {
                controls.sample = None;
            }
            cx.refresh_windows();
        }
        UiEvent::ClearSample => {
            clear_sample(cx);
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

use crate::kitt::voices::VoiceAction;
pub fn status(cx: &App) -> u8 {
    cx.global::<Controls>().status
}
pub fn sample(cx: &App) -> Option<&str> {
    cx.global::<Controls>().sample.as_deref()
}
pub fn clear_sample(cx: &mut App) {
    cx.global_mut::<Controls>().sample = None;
}
pub fn action(cx: &mut App, action: VoiceAction) {
    match &action {
        VoiceAction::Sample(name) => cx.global_mut::<Controls>().sample = Some(name.clone()),
        VoiceAction::Preview(_) | VoiceAction::Parar => clear_sample(cx),
        _ => {}
    }
    enqueue(cx.global::<Shared>(), action);
    cx.refresh_windows();
}
fn enqueue(shared: &Shared, action: VoiceAction) {
    shared
        .actions
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(action);
}
#[core::prelude::v1::test]
fn escuchar_no_selecciona() {
    let shared = Shared::new(Settings::default(), Default::default());
    let before = shared.get();
    enqueue(&shared, VoiceAction::Sample("Noa".into()));
    assert_eq!(before.voice_name, shared.get().voice_name);
    assert_eq!(before.voice_file, shared.get().voice_file);
    assert!(
        matches!(shared.actions.lock().unwrap_or_else(|e|e.into_inner()).first(),Some(VoiceAction::Sample(n)) if n=="Noa")
    );
}
