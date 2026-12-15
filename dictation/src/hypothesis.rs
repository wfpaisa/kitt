//! Los parciales pueden cambiar. Nunca reenviar ni borrar el prefijo ya entregado.
#[derive(Default)]
pub struct Hypothesis {
    pub automatic: bool,
    previous: Vec<String>,
    sent: Vec<String>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Update {
    pub confirmed: String,
    pub preview: String,
    pub review: bool,
}

impl Hypothesis {
    pub fn update(&mut self, text: &str, end: bool) -> Update {
        let words: Vec<_> = text.split_whitespace().map(str::to_owned).collect();
        let mut result = Update::default();
        if !words.starts_with(&self.sent) {
            // La discrepancia puede desaparecer en la siguiente hipótesis.
            // Si persiste al cerrar la frase, ofrecer la versión final completa.
            result.review = end;
            result.preview = words.join(" ");
        } else {
            let stable = if end {
                words.len()
            } else if self.automatic {
                let common = words
                    .iter()
                    .zip(&self.previous)
                    .take_while(|(a, b)| a == b)
                    .count();
                common
                    .min(words.len().saturating_sub(2))
                    .max(self.sent.len())
            } else {
                0
            };
            result.confirmed = words[self.sent.len()..stable].join(" ");
            result.preview = words[stable..].join(" ");
            self.sent = words[..stable].to_vec();
        }
        self.previous = words;
        if end {
            self.previous.clear();
            self.sent.clear();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn automatic() -> Hypothesis {
        Hypothesis {
            automatic: true,
            ..Default::default()
        }
    }
    #[test]
    fn repeated_words_are_preserved_once_per_position() {
        let mut h = automatic();
        assert_eq!(h.update("Sí, sí, quiero dos", false).confirmed, "");
        assert_eq!(h.update("Sí, sí, quiero tres", false).confirmed, "Sí, sí,");
        assert_eq!(
            h.update("Sí, sí, quiero tres.", true).confirmed,
            "quiero tres."
        );
        assert_eq!(h.update("Sí, sí.", true).confirmed, "Sí, sí.");
    }
    #[test]
    fn divergence_never_rewrites_another_application() {
        let mut h = automatic();
        h.update("Es lunes por la tarde", false);
        h.update("Es lunes por la mañana", false);
        let change = h.update("Es martes por la mañana.", true);
        assert!(change.review);
        assert!(change.confirmed.is_empty());
        assert_eq!(change.preview, "Es martes por la mañana.");
    }
    #[test]
    fn manual_waits_for_final() {
        let mut h = Hypothesis::default();
        for _ in 0..3 {
            assert!(h.update("Hoy hace mucho sol", false).confirmed.is_empty());
        }
        assert_eq!(
            h.update("Hoy hace mucho sol.", true).confirmed,
            "Hoy hace mucho sol."
        );
    }
}
