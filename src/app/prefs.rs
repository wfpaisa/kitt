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

const DEFAULT_COLOR: u32 = 0x006cff;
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

    /// Conserva el desenfoque y el grupo Datos abiertos al arrancar.
    pub fn initial() -> Self {
        Self {
            lang: crate::i18n::Lang::detect(),
            custom_accent: crate::ui::color::format_hex(DEFAULT_COLOR),
            font: crate::theme::FONT_UI.into(),
            blur: true,
            scale: 100,
            open_groups: nav::OPEN_GROUPS.iter().map(|id| (*id).to_owned()).collect(),
            ..Self::default()
        }
    }

    pub fn load() -> Self {
        // Un archivo ausente o dañado equivale al primer arranque.
        path()
            .and_then(|p| fs::read(p).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_else(Self::initial)
    }

    pub fn save(&self) {
        // Sin carpeta o sin permisos, los cambios solo duran esta sesión.
        if let Some(file) = path() {
            let _ = self.write_to(&file);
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
            sidebar_collapsed: true,
            page: Page::Reports,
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
    fn missing_and_extra_keys() -> serde_json::Result<()> {
        let prefs: Prefs = serde_json::from_str(r#"{"sidebar_collapsed":true,"extra":42}"#)?;
        assert_eq!(prefs.font, crate::theme::FONT_UI);
        assert_eq!(prefs.lang, crate::i18n::Lang::detect());
        assert!(prefs.sidebar_collapsed && prefs.blur);
        assert!(prefs.open_groups.contains("data"));
        assert_eq!(prefs.page, Page::Components);
        assert_eq!(prefs.appearance, Appearance::Dark);
        assert_eq!(prefs.accent, AccentId::Blue);
        assert_eq!(prefs.custom_accent, "#006CFF");
        assert_eq!(prefs.typography, Typography::default());
        let partial: Prefs = serde_json::from_str(r#"{"typography":{"title_scale":125}}"#)?;
        assert_eq!(partial.typography.title_scale, 125);
        assert_eq!(partial.typography.text_scale, 100);
        let invalid: Prefs = serde_json::from_str(r#"{"custom_accent":"bad","scale":125}"#)?;
        assert_eq!(invalid.custom_accent, "#006CFF");
        assert_eq!(invalid.scale, 125);
        Ok(())
    }
}
