//! Páginas de la app. Para agregar una: sumar la variante a [`Page`], ubicarla
//! en la navegación (`app/nav.rs`) y mostrar su vista en `Shell::render`.

mod components;
mod index;
use index::Targets;
pub use index::{Anchor, Item, items};
mod settings;
pub use components::ComponentsPage;
#[cfg(debug_assertions)]
pub use components::PreviewBridge;
pub use settings::{LanguageChanged, ResetPreferences, SettingsAnchor, SettingsPage, bridge_link};

use crate::ui::Icon;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    HowTts,
    HowStt,
    Dictation,
    DictationHistory,
    Voices,
    Phonon,
    Reading,
    History,
    Indicator,
    Settings,
    Components,
    #[default]
    #[serde(other)]
    General,
}

impl Page {
    pub fn label(self) -> &'static str {
        crate::i18n::t(self.label_key())
    }
    pub fn label_key(self) -> &'static str {
        match self {
            Self::HowTts => "app.nav.howTts",
            Self::HowStt => "app.nav.howStt",
            Self::Dictation => "app.nav.dictation",
            Self::DictationHistory => "app.nav.dictationHistory",
            Self::General => "app.nav.general",
            Self::Voices => "app.nav.voices",
            Self::Phonon => "app.nav.phonon",
            Self::Reading => "app.nav.reading",
            Self::History => "app.nav.history",
            Self::Indicator => "app.nav.indicator",
            Self::Settings => "nav.settings",
            Self::Components => "nav.components",
        }
    }
    pub fn icon(self) -> Icon {
        match self {
            Self::HowTts | Self::HowStt => Icon::Info,
            Self::Dictation => Icon::Microphone,
            Self::DictationHistory => Icon::Reports,
            Self::General => Icon::Overview,
            Self::Voices => Icon::Messages,
            Self::Phonon => Icon::Metrics,
            Self::Reading => Icon::Help,
            Self::History => Icon::Reports,
            Self::Indicator => Icon::AudioLines,
            Self::Settings => Icon::Settings,
            Self::Components => Icon::Components,
        }
    }
    pub fn subtitle(self) -> Option<&'static str> {
        None
    }
    pub fn badge(self) -> Option<&'static str> {
        None
    }
}

mod form;
mod general;
mod indicator;
pub use general::GeneralPage;
pub(crate) use general::shortcut_caps;
pub use indicator::IndicatorPage;

mod voices;
pub use voices::VoicesPage;
mod reading;
pub use reading::ReadingPage;
mod history;
pub use history::HistoryPage;
pub(crate) mod dictations;
pub use dictations::DictationHistoryPage;
mod guide;
pub use guide::{stt::HowSttPage, tts::HowTtsPage};
mod phonon;
pub use phonon::PhononPage;
