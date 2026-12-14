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
    Overview,
    Reports,
    Metrics,
    #[default]
    Components,
    Messages,
    Settings,
    Help,
}

impl Page {
    pub fn label(self) -> &'static str {
        crate::i18n::t(self.label_key())
    }
    pub fn label_key(self) -> &'static str {
        match self {
            Page::Overview => "nav.overview",
            Page::Reports => "nav.reports",
            Page::Metrics => "nav.metrics",
            Page::Components => "nav.components",
            Page::Messages => "nav.messages",
            Page::Settings => "nav.settings",
            Page::Help => "nav.help",
        }
    }
    pub fn icon(self) -> Icon {
        match self {
            Page::Overview => Icon::Overview,
            Page::Reports => Icon::Reports,
            Page::Metrics => Icon::Metrics,
            Page::Components => Icon::Components,
            Page::Messages => Icon::Messages,
            Page::Settings => Icon::Settings,
            Page::Help => Icon::Help,
        }
    }
    /// Línea bajo el título en la barra de título.
    pub fn subtitle(self) -> Option<&'static str> {
        None
    }
    /// Contador a la derecha en la barra lateral (avisos sin leer, por ejemplo).
    pub fn badge(self) -> Option<&'static str> {
        match self {
            Page::Messages => Some("3"),
            _ => None,
        }
    }
}

/// Contenido para las páginas que aún no tienen vista.
pub fn placeholder(cx: &App) -> Div {
    div()
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .text_color(cx.theme().tokens.text_dim)
        .child(selectable("empty", crate::i18n::t("nav.empty"), cx))
}
