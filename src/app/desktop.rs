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
pub(super) fn init(tray: tokio::sync::mpsc::Sender<Action>, cx: &mut App) {
    cx.set_global(Controls {
        tray,
        status: 0,
        sample: None,
    });
    sync_language(cx);
}
pub(super) fn dispatch(event: UiEvent, cx: &mut App) {
    match event {
        UiEvent::DictationText { text, copy, srt } => {
            // Some(true) pide los subtítulos; sin tiempos se copia el texto.
            if let Some(as_srt) = copy {
                let value = srt
                    .clone()
                    .filter(|_| as_srt)
                    .unwrap_or_else(|| text.clone());
                // La barra no tiene foco ni un evento de teclado de Wayland.
                // Mantener el contenido disponible desde el servicio de Kitt.
                if crate::kitt::clipboard::own_text(&value).is_none() {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                }
            }
            crate::pages::dictations::reload(cx);
            crate::widget::remember_dictation(text, srt, cx);
        }
        // kitt: acciones propias de los dos iconos SNI.
        UiEvent::SniPopup(dictation, point) => {
            crate::widget::toggle_card(dictation, None, point, cx)
        }
        UiEvent::DictationSettings => show_main(cx, Some(crate::pages::Page::Dictation)),
        UiEvent::CopyDictation(directory) => crate::widget::copy_last(directory, cx),
        UiEvent::HideDictationPopup => crate::widget::hide_dictation(cx),
        UiEvent::DictationPopup => crate::widget::toggle_dictation(cx),
        UiEvent::PopupToggle => crate::widget::toggle(cx),
        UiEvent::OverlayProvider(provider) => crate::hud::window::set_provider(provider, cx),
        UiEvent::PanelDismiss(generation) => crate::widget::dismiss_panel(generation, cx),
        UiEvent::PanelClick(dictation, request) => {
            crate::widget::panel_click(dictation, request, cx)
        }
        UiEvent::PopupView(view) => crate::widget::receive(view, cx),
        UiEvent::OpenWindow => open_main_window(cx),
        UiEvent::OpenVoices => show_main(cx, Some(crate::pages::Page::Voices)),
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
        UiEvent::Hud(event) => crate::hud::window::receive(event, cx),
        UiEvent::ConfigureHud(style, color, size, position, monitor, click_through) => {
            crate::hud::window::configure(style, color, size, position, monitor, click_through, cx)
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
