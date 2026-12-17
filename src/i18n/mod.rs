//! Idioma compartido por las vistas y las funciones sin contexto de GPUI.
mod app;
mod en;
mod es;
mod fr;
mod hi;
mod zh;

use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{
        LazyLock,
        atomic::{AtomicU8, Ordering},
    },
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[repr(u8)]
pub enum Lang {
    #[default]
    Es,
    En,
    Zh,
    Hi,
    Fr,
}

impl Lang {
    pub const ALL: [Self; 5] = [Self::Es, Self::En, Self::Zh, Self::Hi, Self::Fr];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Es => "es",
            Self::En => "en",
            Self::Zh => "zh",
            Self::Hi => "hi",
            Self::Fr => "fr",
        }
    }

    pub const fn native_name(self) -> &'static str {
        match self {
            Self::Es => "Español",
            Self::En => "English",
            Self::Zh => "中文",
            Self::Hi => "हिन्दी",
            Self::Fr => "Français",
        }
    }

    pub fn detect() -> Self {
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|s| !s.is_empty())
            .unwrap_or_default();
        Self::ALL
            .into_iter()
            .find(|lang| {
                locale
                    .get(..2)
                    .is_some_and(|code| code.eq_ignore_ascii_case(lang.code()))
            })
            .unwrap_or(Self::Es)
    }

    /// Textos propios de la app (`app.rs`), aparte de los del base.
    fn app_strings(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Es => app::ES,
            Self::En => app::EN,
            Self::Zh => app::ZH,
            Self::Hi => app::HI,
            Self::Fr => app::FR,
        }
    }

    fn strings(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Es => es::STRINGS,
            Self::En => en::STRINGS,
            Self::Zh => zh::STRINGS,
            Self::Hi => hi::STRINGS,
            Self::Fr => fr::STRINGS,
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(Lang::Es as u8);
pub fn set(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}
pub fn current() -> Lang {
    Lang::ALL[CURRENT.load(Ordering::Relaxed) as usize]
}

type Table = HashMap<&'static str, &'static str>;
static TABLES: LazyLock<[Table; 5]> = LazyLock::new(|| {
    Lang::ALL.map(|lang| {
        lang.strings()
            .iter()
            .chain(lang.app_strings())
            .copied()
            .collect()
    })
});

pub fn t(key: &'static str) -> &'static str {
    t_in(current(), key)
}
// kitt: la bandeja puede construir un menú sin cambiar el idioma global.
pub(crate) fn t_in(lang: Lang, key: &'static str) -> &'static str {
    if let Some(value) = TABLES[lang as usize]
        .get(key)
        .or_else(|| TABLES[Lang::Es as usize].get(key))
    {
        return value;
    }
    #[cfg(debug_assertions)]
    {
        use std::{collections::HashSet, sync::Mutex};
        static MISSING: LazyLock<Mutex<HashSet<&str>>> = LazyLock::new(Default::default);
        if MISSING.lock().is_ok_and(|mut keys| keys.insert(key)) {
            eprintln!("Falta la traducción de {key}");
        }
    }
    key
}

#[cfg(test)]
mod tests {
    use super::{Lang, TABLES, app, es};
    #[test]
    fn translations_are_complete() {
        for (index, lang) in Lang::ALL.into_iter().enumerate() {
            assert_eq!(index, lang as usize);
            let table = &TABLES[index];
            assert_eq!(
                table.len(),
                lang.strings().len() + lang.app_strings().len(),
                "Clave repetida en {lang:?}"
            );
            assert_eq!(table.len(), es::STRINGS.len() + app::ES.len(), "{lang:?}");
            for &(key, source) in es::STRINGS.iter().chain(app::ES) {
                let value = table
                    .get(key)
                    .unwrap_or_else(|| panic!("Falta {key} en {lang:?}"));
                assert!(!value.trim().is_empty(), "{lang:?} {key}");
                assert_eq!(
                    value.matches("{}").count(),
                    source.matches("{}").count(),
                    "{lang:?} {key}"
                );
            }
        }
    }
}
