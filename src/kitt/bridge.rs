use super::settings::{
    IndicatorColor, IndicatorMonitor, IndicatorPosition, IndicatorSize, IndicatorStyle,
};
use crate::{hud::HudEvent, widget::model::View};

pub enum UiEvent {
    OpenWindow,
    OpenVoices,
    Refresh,
    ClearSample,
    PlaybackStatus(u8),
    HistoryError(String),
    VoiceError(String),
    ShortcutError(String),
    SaveError(String),
    DictationText {
        srt: Option<String>,
        text: String,
        /// Copia al portapapeles: `Some(true)` como SRT, `Some(false)` como texto.
        copy: Option<bool>,
    },
    SniPopup(bool, Option<(i32, i32)>),
    DictationSettings,
    CopyDictation(std::path::PathBuf),
    DictationPopup,
    HideDictationPopup,
    PopupToggle,
    PanelDismiss(u64),
    OverlayProvider(Option<super::gnomekit::OverlayProvider>),
    PanelClick(bool, super::gnomekit::Open),
    PopupView(View),
    Hud(HudEvent),
    ConfigureHud(
        IndicatorStyle,
        IndicatorColor,
        IndicatorSize,
        IndicatorPosition,
        IndicatorMonitor,
        bool,
    ),
    Quit,
}

#[derive(Clone)]
pub struct UiHandle(async_channel::Sender<UiEvent>);
impl UiHandle {
    pub fn channel() -> (Self, async_channel::Receiver<UiEvent>) {
        let (tx, rx) = async_channel::bounded(128);
        (Self(tx), rx)
    }
    pub fn send(&self, event: UiEvent) {
        let _ = self.0.try_send(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puente_no_bloquea_con_cola_llena_o_cerrada() {
        let (tx, rx) = async_channel::bounded(1);
        let ui = UiHandle(tx);
        ui.send(UiEvent::OpenWindow);
        ui.send(UiEvent::Refresh);
        assert!(matches!(rx.try_recv(), Ok(UiEvent::OpenWindow)));
        assert!(rx.is_empty());
        rx.close();
        ui.send(UiEvent::Quit);
    }

    #[test]
    fn desactivar_hud_afecta_a_todas_las_copias() {
        let (ui, rx) = UiHandle::channel();
        let hud = crate::hud::HudSender::new(ui);
        hud.send(HudEvent::Started);
        assert!(matches!(rx.try_recv(), Ok(UiEvent::Hud(HudEvent::Started))));
        hud.clone().disable();
        hud.send(HudEvent::Ended);
        assert!(rx.is_empty());
    }
}
