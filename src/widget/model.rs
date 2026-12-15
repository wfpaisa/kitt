use crate::kitt::{settings::Settings, tts::Status};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub(crate) voices: Vec<(String, String)>,
    pub(crate) reading: crate::kitt::tts::Reading,
    pub(crate) latest: Option<LastReading>,
    pub(crate) state: &'static str,
    pub(crate) voice: String,
    pub(crate) language: crate::kitt::i18n::Language,
    pub(crate) dictating: crate::kitt::dictation::Capture,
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
            dictating: Default::default(),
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

pub(super) fn seek_position(view: &View, position: f32) -> Option<usize> {
    use crate::kitt::tts::{phrase_at, phrase_ranges};
    // El salto se pondera por caracteres, incluso con la lectura ya terminada.
    let previous;
    let (text, ranges) = if view.busy {
        (&view.reading.text, &view.reading.ranges)
    } else {
        let last = view.latest.as_ref()?;
        previous = phrase_ranges(&last.text);
        (&last.text, &previous)
    };
    (!ranges.is_empty()).then(|| phrase_at(text, ranges, position))
}

#[derive(Clone, Copy)]
pub(super) enum Rate {
    Cycle,
    Up,
    Down,
}
pub(super) fn change_rate(s: &mut Settings, change: Rate) {
    use crate::kitt::settings::PLAYBACK_RATES as RATES;
    let i = RATES
        .iter()
        .position(|r| *r == s.playback_rate)
        .unwrap_or(1);
    s.playback_auto = false;
    s.playback_rate = RATES[match change {
        Rate::Cycle => (i + 1) % RATES.len(),
        Rate::Up => (i + 1).min(RATES.len() - 1),
        Rate::Down => i.saturating_sub(1),
    }];
}

pub(super) fn relative_time(created: i64, now: i64) -> (&'static str, i64) {
    let minutes = now.saturating_sub(created).max(0) / 60;
    match minutes {
        0..60 => ("app.popup.minutes", minutes),
        60..1440 => ("app.popup.hours", minutes / 60),
        _ => ("app.popup.days", minutes / 1440),
    }
}

#[cfg(test)]
mod control_tests {
    use super::*;
    #[test]
    fn tiempo_relativo() {
        for (seconds, key, value) in [
            (-1, "minutes", 0),
            (3599, "minutes", 59),
            (3600, "hours", 1),
            (86399, "hours", 23),
            (86400, "days", 1),
            (172800, "days", 2),
        ] {
            let (unit, n) = relative_time(0, seconds);
            assert_eq!(unit, format!("app.popup.{key}"));
            assert_eq!(n, value);
        }
    }
    #[test]
    fn ciclo_y_pasos() {
        let mut s = Settings {
            playback_auto: true,
            ..Default::default()
        };
        for expected in [1.25, 1.5, 2., 0.8, 1.] {
            change_rate(&mut s, Rate::Cycle);
            assert_eq!(s.playback_rate, expected);
            assert!(!s.playback_auto);
        }
        for (direction, expected) in [
            (Rate::Down, 0.8),
            (Rate::Down, 0.8),
            (Rate::Up, 1.),
            (Rate::Up, 1.25),
            (Rate::Up, 1.5),
            (Rate::Up, 2.),
            (Rate::Up, 2.),
        ] {
            change_rate(&mut s, direction);
            assert_eq!(s.playback_rate, expected);
        }
    }
    #[test]
    fn salto_en_lectura_pausa_y_reposo() {
        let mut v = View::new(&Status::Listo, false, false);
        assert_eq!(seek_position(&v, 0.), None);
        let text = "Esta es la primera frase de prueba. La segunda frase tiene muchos más caracteres para comprobar que la posición se calcula con la longitud del texto. Fin.";
        v.latest = Some(LastReading {
            text: text.into(),
            created: 0,
            duration: 1,
        });
        for (busy, paused) in [(false, false), (true, false), (true, true)] {
            v.busy = busy;
            v.paused = paused;
            if busy {
                v.latest = None;
                v.reading.text = text.into();
                v.reading.ranges = crate::kitt::tts::phrase_ranges(text);
            }
            for (position, index) in [(0., 0), (0.3, 1), (1., 2)] {
                assert_eq!(seek_position(&v, position), Some(index));
            }
        }
    }
}
