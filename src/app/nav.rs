//! Estructura de la navegación de la barra lateral. Cambiar el menú es cambiar
//! estas listas; la barra lateral las dibuja tal cual.

use crate::{pages::Page, ui::Icon};

/// Bloque de entradas con un título en mayúsculas.
pub struct Section {
    pub label: &'static str,
    pub entries: &'static [Entry],
}

pub enum Entry {
    Page(Page),
    /// Entrada que se despliega y muestra sus páginas en árbol.
    Group(Group),
}

pub struct Group {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: Icon,
    pub pages: &'static [Page],
}

pub const SECTIONS: &[Section] = &[
    Section {
        label: "nav.section.main",
        entries: &[
            Entry::Page(Page::Overview),
            Entry::Page(Page::Components),
            Entry::Group(Group {
                id: "data",
                label: "nav.group.data",
                icon: Icon::Data,
                pages: &[Page::Reports, Page::Metrics],
            }),
            Entry::Page(Page::Messages),
        ],
    },
    Section {
        label: "nav.settings",
        entries: &[Entry::Page(Page::Settings)],
    },
];

/// Entradas fijas abajo, antes de «Salir».
pub const FOOTER: &[Page] = &[Page::Help];

/// Grupos abiertos al arrancar.
pub const OPEN_GROUPS: &[&str] = &["data"];
