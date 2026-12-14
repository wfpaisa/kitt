//! Búsqueda de páginas y contenido desde la barra lateral: compara sin mayúsculas ni tildes.

use super::nav::{self, Entry};
use crate::{
    i18n::t,
    pages::{Item, Page, items},
};
#[derive(Clone, Copy, Debug)]
pub enum Hit {
    Page(Page),
    Item(&'static Item),
}
impl Hit {
    pub fn page(self) -> Page {
        match self {
            Self::Page(page) => page,
            Self::Item(item) => item.page,
        }
    }
}

/// Minúsculas y sin tildes, para que «medicion» encuentre «Medición».
fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter(|c| !('\u{0300}'..='\u{036f}').contains(c))
        .map(|c| match c {
            'ç' => 'c',
            'ñ' => 'n',
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            c => c,
        })
        .collect::<String>()
        .replace('œ', "oe")
}

/// Todas las páginas del menú con el nombre de su grupo, en el orden del menú.
fn pages() -> Vec<(Page, Option<&'static str>)> {
    let mut all = Vec::new();
    for section in nav::SECTIONS {
        for entry in section.entries {
            match entry {
                Entry::Page(page) => all.push((*page, None)),
                Entry::Group(group) => all.extend(
                    group
                        .pages
                        .iter()
                        .map(|p| (*p, Some(crate::i18n::t(group.label)))),
                ),
            }
        }
    }
    all.extend(nav::FOOTER.iter().map(|p| (*p, None)));
    all
}

fn item_rank(item: &Item, words: &[&str]) -> Option<u8> {
    let title = fold(t(item.label));
    let more = [Some(item.keywords), item.detail, Some(item.section)]
        .map(|key| key.map_or_else(String::new, |k| fold(t(k))));
    // Cada palabra es obligatoria, pero la mejor coincidencia decide el rango.
    let mut rank = 5;
    for &word in words {
        if title.split_whitespace().any(|part| part.starts_with(word)) {
            rank = 3;
        } else if title.contains(word) {
            rank = rank.min(4);
        } else if !more.iter().any(|field| field.contains(word)) {
            return None;
        }
    }
    Some(rank)
}

pub fn find(query: &str) -> Vec<Hit> {
    let query = fold(query.trim());
    let words: Vec<_> = query.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut ranked: Vec<_> = pages()
        .into_iter()
        .filter_map(|(page, group)| {
            let label = fold(page.label());
            let rank = if label.starts_with(&query) {
                0
            } else if label.contains(&query) {
                1
            } else if group.is_some_and(|g| fold(g).contains(&query)) {
                2
            } else {
                return None;
            };
            Some((rank, Hit::Page(page)))
        })
        .collect();
    ranked.extend(items().filter_map(|item| Some((item_rank(item, &words)?, Hit::Item(item)))));
    // Orden estable de menú y pantalla dentro de cada rango.
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().take(12).map(|(_, hit)| hit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ignores_case_and_accents() {
        assert_eq!(page_hits("MEDICION"), vec![Page::Metrics]);
        assert_eq!(page_hits("  doc "), vec![Page::Help]);
    }

    fn prefix_first_then_contains_then_group() {
        // «Medición» y «Mensajes» empiezan por «me» y van primero; después, en
        // el orden del menú, las que solo lo contienen.
        assert_eq!(
            page_hits("me"),
            vec![
                Page::Metrics,
                Page::Messages,
                Page::Overview,
                Page::Reports,
                Page::Help
            ]
        );
        assert_eq!(page_hits("datos"), vec![Page::Reports, Page::Metrics]);
        assert!(page_hits("zzz").is_empty());
        assert!(page_hits("   ").is_empty());
    }

    fn page_hits(query: &str) -> Vec<Page> {
        find(query)
            .into_iter()
            .filter_map(|hit| match hit {
                Hit::Page(p) => Some(p),
                _ => None,
            })
            .collect()
    }
    fn first_item(query: &str) -> Option<&'static str> {
        find(query).into_iter().find_map(|hit| match hit {
            Hit::Item(i) => Some(t(i.label)),
            _ => None,
        })
    }

    #[test]
    fn localized_search() {
        use crate::i18n::{self, Lang};
        let previous = i18n::current();
        i18n::set(Lang::Es);
        ignores_case_and_accents();
        prefix_first_then_contains_then_group();
        assert_eq!(fold("ÇA Ñ œ E\u{301} 中文 हिन्दी"), "ca n oe e 中文 हिन्दी");
        for q in [
            "desenfoque",
            "DESENFOQUE",
            "blur",
            "transparencia",
            "fondo",
            "fondo vidrio",
        ] {
            assert_eq!(first_item(q), Some("Desenfoque de fondo"), "{q}");
        }
        assert!(matches!(
            find("ajustes").first(),
            Some(Hit::Page(Page::Settings))
        ));
        assert_eq!(first_item("color acento"), Some("Color de acento"));
        assert_eq!(first_item("interruptor"), Some("Informe semanal"));
        assert_eq!(first_item("casilla"), Some("Recordarme"));
        assert!(find("color vidrio").is_empty());
        assert_eq!(find("a").len(), 12);
        for lang in Lang::ALL {
            i18n::set(lang);
            for item in items() {
                for key in [
                    Some(item.section),
                    Some(item.label),
                    item.detail,
                    Some(item.keywords),
                ]
                .into_iter()
                .flatten()
                {
                    assert_ne!(t(key), key);
                }
            }
            assert_eq!(
                first_item("blur"),
                Some(t("settings.appearance.blur.title"))
            );
        }
        i18n::set(Lang::En);
        assert_eq!(first_item("blur"), Some("Background blur"));
        assert!(find("ajustes").is_empty());
        i18n::set(previous);
    }
}
