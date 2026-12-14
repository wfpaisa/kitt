use crate::kitt::{settings::Settings, tts::Status};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub(crate) voices: Vec<(String, String)>,
    pub(crate) reading: crate::kitt::tts::Reading,
    pub(crate) latest: Option<LastReading>,
    pub(crate) state: &'static str,
    pub(crate) voice: String,
    pub(crate) language: crate::kitt::i18n::Language,
    pub(crate) busy: bool,
    pub(crate) paused: bool,
    pub(crate) last: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LastReading {
    pub text: String,
    pub created: i64,
    pub duration: u64,
}
impl View {
    pub fn new(status: &Status, busy: bool, last: bool) -> Self {
        Self {
            voices: Vec::new(),
            reading: Default::default(),
            latest: None,
            voice: "Iker".into(),
            language: Default::default(),
            state: match status {
                Status::Cargando => "cargando",
                Status::Hablando => "hablando",
                Status::Pausa => "en pausa",
                Status::Listo => "listo",
                Status::Error(_) => "error",
            },
            busy,
            paused: matches!(status, Status::Pausa),
            last,
        }
    }
    pub fn language(mut self, language: crate::kitt::i18n::Language) -> Self {
        self.language = language;
        self
    }
    pub fn voice(mut self, voice: &str) -> Self {
        self.voice = voice.into();
        self
    }
}
fn candidates(
    s: &Settings,
    catalog: &[crate::kitt::voices::Voice],
) -> Vec<crate::kitt::voices::Voice> {
    if s.favorite_voices.is_empty() {
        catalog.iter().take(4).cloned().collect()
    } else {
        catalog
            .iter()
            .filter(|v| s.favorite_voices.contains(&v.name))
            .cloned()
            .collect()
    }
}

pub(crate) fn initials(name: &str) -> String {
    let words: Vec<_> = name.split_whitespace().collect();
    if words.len() > 1 {
        words
            .iter()
            .take(2)
            .filter_map(|w| w.chars().next())
            .flat_map(char::to_uppercase)
            .collect()
    } else {
        name.chars().take(2).flat_map(char::to_uppercase).collect()
    }
}
pub(crate) fn reader_voices(
    s: &Settings,
    catalog: &[crate::kitt::voices::Voice],
) -> Vec<crate::kitt::voices::Voice> {
    if !s.favorite_voices.is_empty() {
        return candidates(s, catalog).into_iter().take(3).collect();
    }
    if catalog.is_empty() {
        return Vec::new();
    }
    let start = catalog
        .iter()
        .position(|v| v.name == s.voice_name)
        .unwrap_or(0);
    (0..catalog.len().min(3))
        .map(|i| catalog[(start + i) % catalog.len()].clone())
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    fn example_voice(name: &str) -> crate::kitt::voices::Voice {
        crate::kitt::voices::Voice {
            name: name.into(),
            path: format!("/voces/{name}.safetensors").into(),
            accent: "España",
            gender: String::new(),
            own: false,
        }
    }

    #[test]
    fn iniciales_y_orden_con_y_sin_favoritas() {
        assert_eq!(initials("Ana María"), "AM");
        assert_eq!(initials("Íker"), "ÍK");
        let catalog: [crate::kitt::voices::Voice; 4] = ["A", "B", "C", "D"].map(example_voice);
        let mut s = Settings {
            voice_name: "C".into(),
            favorite_voices: vec![],
            ..Default::default()
        };
        let names = |s: &Settings| {
            reader_voices(s, &catalog)
                .into_iter()
                .map(|v| v.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&s), ["C", "D", "A"]);
        s.favorite_voices = vec!["D".into(), "B".into()];
        assert_eq!(names(&s), ["B", "D"]);
    }
}
