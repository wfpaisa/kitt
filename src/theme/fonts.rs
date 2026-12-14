//! Familias disponibles para el texto de la interfaz.
use super::FONT_UI;
use gpui::{App, SharedString};

pub fn font_choices(names: impl IntoIterator<Item = String>) -> Vec<SharedString> {
    let mut fonts: Vec<SharedString> = names
        .into_iter()
        .filter(|name| !name.starts_with('.') && !name.eq_ignore_ascii_case(FONT_UI))
        .map(SharedString::from)
        .collect();
    fonts.sort_by_cached_key(|name| name.to_lowercase());
    fonts.dedup_by(|a, b| a.to_lowercase() == b.to_lowercase());
    fonts.insert(0, FONT_UI.into());
    fonts
}

pub fn available_fonts(cx: &App) -> Vec<SharedString> {
    font_choices(cx.text_system().all_font_names())
}

pub fn resolve_font(cx: &App, saved: &str) -> SharedString {
    available_fonts(cx)
        .into_iter()
        .find(|name| name.as_ref() == saved)
        .unwrap_or_else(|| FONT_UI.into())
}

pub fn font_label(name: &str) -> &str {
    if name == FONT_UI { "Inter" } else { name }
}

#[cfg(test)]
mod tests {
    use super::{FONT_UI, font_choices};

    #[test]
    fn inter_first_even_when_absent() {
        assert_eq!(font_choices([])[0].as_ref(), FONT_UI);
    }

    #[test]
    fn sorted_unique_visible_families() {
        let fonts =
            font_choices(["Zulu", ".Interna", "arial", FONT_UI, "Zulu", "Beta"].map(String::from));
        assert_eq!(
            fonts.iter().map(|s| s.as_ref()).collect::<Vec<&str>>(),
            [FONT_UI, "arial", "Beta", "Zulu"]
        );
    }
}
