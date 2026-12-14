//! Páginas de la app. Para agregar una: sumar la variante a [`Page`] y su vista en `Shell::render`.

pub mod list;

pub use list::ListPage;

use crate::{
    theme::ActiveTheme,
    ui::{icons, text::selectable},
};
use gpui::{prelude::*, *};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    List,
    Metrics,
    Settings,
}

impl Page {
    pub const ALL: [Page; 3] = [Page::List, Page::Metrics, Page::Settings];

    pub fn label(self) -> &'static str {
        match self {
            Page::List => "Lista",
            Page::Metrics => "Medición",
            Page::Settings => "Ajustes",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Page::List => icons::LIST_BULLETS,
            Page::Metrics => icons::GAUGE,
            Page::Settings => icons::GEAR_SIX,
        }
    }
    /// Línea bajo el título en la barra de título.
    pub fn subtitle(self) -> Option<&'static str> {
        match self {
            Page::List => Some("10.000 filas"),
            _ => None,
        }
    }
    /// Etiqueta pequeña a la derecha en la barra lateral.
    pub fn badge(self) -> Option<&'static str> {
        match self {
            Page::List => Some("10k"),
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
        .child(selectable("empty", "Sin contenido", cx))
}
