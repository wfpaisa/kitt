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
    // kitt: el buscador y la barra del base admiten grupos aunque el menú actual sea plano.
    #[allow(dead_code)]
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
        label: "app.nav.section",
        entries: &[
            Entry::Page(Page::HowTts),
            Entry::Page(Page::General),
            Entry::Page(Page::Voices),
            Entry::Page(Page::Phonon),
            Entry::Page(Page::Reading),
            Entry::Page(Page::History),
            Entry::Page(Page::Indicator),
        ],
    },
    Section {
        label: "app.stt",
        entries: &[
            Entry::Page(Page::HowStt),
            Entry::Page(Page::Dictation),
            Entry::Page(Page::DictationHistory),
        ],
    },
    Section {
        label: "nav.settings",
        entries: &[
            Entry::Page(Page::Settings),
            #[cfg(debug_assertions)]
            Entry::Page(Page::Components),
        ],
    },
];
pub const FOOTER: &[Page] = &[];
pub const OPEN_GROUPS: &[&str] = &[];

#[test]
fn components_only_in_debug() {
    assert_eq!(
        SECTIONS
            .iter()
            .flat_map(|s| s.entries)
            .any(|e| matches!(e, Entry::Page(Page::Components))),
        cfg!(debug_assertions)
    );
}
