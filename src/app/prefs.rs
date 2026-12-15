//! Preferencias locales. La ventana sigue funcionando si falla el guardado.

use super::nav;
use crate::{
    pages::Page,
    theme::{AccentId, Appearance, Typography},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default = "Prefs::initial")]
pub struct Prefs {
    pub lang: crate::i18n::Lang,
    pub font: String,
    pub appearance: Appearance,
    pub accent: AccentId,
    #[serde(deserialize_with = "read_color")]
    pub custom_accent: String,
    pub blur: bool,
    /// Zoom de la interfaz en por ciento.
    pub scale: u16,
    /// Tamaño y grosor del texto y de los títulos.
    pub typography: Typography,
    pub skip_bridge_notice: bool,
    pub sidebar_collapsed: bool,
    pub page: Page,
    pub open_groups: BTreeSet<String>,
}

pub fn path() -> Option<PathBuf> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| env::home_dir().map(|home| home.join(".config")))?;
    Some(base.join(crate::identity::APP_ID).join("prefs.json"))
}

// kitt: rojo de Kitt (#F42734) como acento por defecto; el base usa 0x006cff.
const DEFAULT_COLOR: u32 = 0xf42734;
fn read_color<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(crate::ui::color::format_hex(
        value
            .as_str()
            .and_then(crate::ui::color::parse_hex)
            .unwrap_or(DEFAULT_COLOR),
    ))
}
impl Prefs {
    pub fn custom_rgb(&self) -> u32 {
        crate::ui::color::parse_hex(&self.custom_accent).unwrap_or(DEFAULT_COLOR)
    }

    /// Preferencias para el primer arranque.
    pub fn initial() -> Self {
        Self {
            lang: crate::i18n::Lang::detect(),
            custom_accent: crate::ui::color::format_hex(DEFAULT_COLOR),
            // kitt: el acento por defecto es el color propio, no el azul del base.
            accent: AccentId::Custom,
            font: crate::theme::FONT_UI.into(),
            blur: true,
            scale: 100,
            open_groups: nav::OPEN_GROUPS.iter().map(|id| (*id).to_owned()).collect(),
            ..Self::default()
        }
    }

    /// Los auxiliares externos se inician desde el servicio, fuera de GPUI.
    pub fn saved() -> Self {
        Self::load_from(path().as_deref(), None)
    }

    pub fn load(cx: &gpui::App) -> Self {
        let language = cx
            .try_global::<crate::kitt::settings::Shared>()
            .map(|shared| shared.get().language);
        Self::load_from(path().as_deref(), language)
    }

    fn load_from(file: Option<&Path>, language: Option<crate::kitt::i18n::Language>) -> Self {
        let mut prefs = match file.map(fs::read) {
            Some(Ok(bytes)) => serde_json::from_slice(&bytes).unwrap_or_else(|_| Self::initial()),
            Some(Err(error)) if error.kind() != io::ErrorKind::NotFound => Self::initial(),
            _ => {
                let mut prefs = Self::initial();
                if let Some(language) = language {
                    prefs.lang = match language {
                        crate::kitt::i18n::Language::Es => crate::i18n::Lang::Es,
                        crate::kitt::i18n::Language::En => crate::i18n::Lang::En,
                    };
                }
                prefs
            }
        };
        // kitt: una sesión de desarrollo puede haber guardado Componentes.
        if !cfg!(debug_assertions) && prefs.page == Page::Components {
            prefs.page = Page::General;
        }
        prefs
    }

    // kitt: avisar si los cambios solo duran esta sesión.
    pub fn save(&self, cx: &mut gpui::App) {
        let result = path()
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
            .and_then(|file| self.write_to(&file));
        if let Err(error) = result {
            crate::ui::toast::push(
                cx,
                crate::ui::alert::Tone::Error,
                "app.saveError",
                error.to_string(),
            );
        }
    }

    fn write_to(&self, file: &Path) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self)?;
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
        let mut out = fs::File::create_new(&tmp)?;
        let result = out.write_all(&bytes).and_then(|_| fs::rename(&tmp, file));
        if result.is_err() {
            // La limpieza no debe ocultar el error de escritura.
            let _ = fs::remove_file(tmp);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::{AccentId, Appearance, Page, Prefs, Typography};

    #[test]
    fn idioma_inicial() -> anyhow::Result<()> {
        use crate::{i18n::Lang, kitt::i18n::Language};
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("prefs.json");
        for (language, expected) in [(Language::Es, Lang::Es), (Language::En, Lang::En)] {
            assert_eq!(Prefs::load_from(Some(&file), Some(language)).lang, expected);
        }
        Prefs {
            lang: Lang::Fr,
            ..Prefs::initial()
        }
        .write_to(&file)?;
        assert_eq!(
            Prefs::load_from(Some(&file), Some(Language::Es)).lang,
            Lang::Fr
        );
        Ok(())
    }
    #[test]
    fn json_round_trip() -> serde_json::Result<()> {
        let prefs = Prefs {
            lang: crate::i18n::Lang::Fr,
            appearance: Appearance::Light,
            accent: AccentId::Custom,
            custom_accent: "#ABCDEF".into(),
            font: "Arial".into(),
            blur: false,
            scale: 125,
            typography: Typography {
                text_scale: 110,
                text_weight: 500,
                title_scale: 125,
                title_weight: 700,
            },
            skip_bridge_notice: true,
            sidebar_collapsed: true,
            page: Page::History,
            open_groups: ["data".to_owned()].into(),
        };
        let json = serde_json::to_vec(&prefs)?;
        assert_eq!(serde_json::from_slice::<Prefs>(&json)?, prefs);
        Ok(())
    }

    #[test]
    fn replace_preferences() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("plane-prefs-{}", std::process::id()));
        std::fs::create_dir(&dir)?;
        let file = dir.join("prefs.json");
        let mut prefs = Prefs::initial();
        prefs.write_to(&file)?;
        prefs.open_groups.clear();
        prefs.blur = false;
        prefs.write_to(&file)?;
        let saved = std::fs::read(&file)?;
        std::fs::remove_file(file)?;
        std::fs::remove_dir(dir)?;
        assert_eq!(serde_json::from_slice::<Prefs>(&saved)?, prefs);
        Ok(())
    }

    #[test]
    fn legacy_page() -> serde_json::Result<()> {
        let prefs: Prefs = serde_json::from_str(r#"{"page":"Reports","scale":125}"#)?;
        assert_eq!(prefs.page, Page::General);
        assert_eq!(prefs.scale, 125);
        Ok(())
    }

    #[test]
    fn missing_and_extra_keys() -> serde_json::Result<()> {
        let prefs: Prefs = serde_json::from_str(r#"{"sidebar_collapsed":true,"extra":42}"#)?;
        assert_eq!(prefs.font, crate::theme::FONT_UI);
        assert_eq!(prefs.lang, crate::i18n::Lang::detect());
        assert!(prefs.sidebar_collapsed && prefs.blur);
        assert!(prefs.open_groups.is_empty());
        assert_eq!(prefs.page, Page::General);
        assert_eq!(prefs.appearance, Appearance::Dark);
        assert_eq!(prefs.accent, AccentId::Custom);
        assert_eq!(prefs.custom_accent, "#F42734");
        assert_eq!(prefs.typography, Typography::default());
        let partial: Prefs = serde_json::from_str(r#"{"typography":{"title_scale":125}}"#)?;
        assert_eq!(partial.typography.title_scale, 125);
        assert_eq!(partial.typography.text_scale, 100);
        let invalid: Prefs = serde_json::from_str(r#"{"custom_accent":"bad","scale":125}"#)?;
        assert_eq!(invalid.custom_accent, "#F42734");
        assert_eq!(invalid.scale, 125);
        Ok(())
    }
}
