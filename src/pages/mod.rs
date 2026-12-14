//! Páginas de la app. Para agregar una: sumar la variante a [`Page`], ubicarla
//! en la navegación (`app/nav.rs`) y mostrar su vista en `Shell::render`.

mod components;
mod index;
use index::Targets;
pub use index::{Anchor, Item, items};
mod settings;
pub use components::ComponentsPage;
pub use settings::{LanguageChanged, ResetPreferences, SettingsPage};

use crate::{
    theme::ActiveTheme,
    ui::{Icon, text::selectable},
};
use gpui::{prelude::*, *};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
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
            Self::General => Icon::Overview,
            Self::Voices => Icon::Messages,
            Self::Phonon => Icon::Metrics,
            Self::Reading => Icon::Help,
            Self::History => Icon::Reports,
            Self::Indicator => Icon::Notification,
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
pub use indicator::IndicatorPage;

pub struct Placeholder(pub Page);
impl Render for Placeholder {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .text_color(cx.theme().tokens.text_dim)
            .child(selectable("title", self.0.label(), cx))
    }
}
