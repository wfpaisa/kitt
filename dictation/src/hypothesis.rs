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
        let mut words: Vec<_> = text.split_whitespace().map(str::to_owned).collect();
        // Un punto al final de un parcial puede desaparecer al seguir hablando.
        // Confirmar la palabra sin comprometer el signo hasta tener contexto.
        if self.automatic
            && !end
            && let Some(last) = words.last_mut()
        {
            let len = last.trim_end_matches(|c: char| ".,;:!?…".contains(c)).len();
            if len > 0 {
                last.truncate(len);
            }
        }
        let mut result = Update::default();
        // La puntuación puede llegar después de la palabra ya escrita.
        let mut suffix = "";
        if let Some((last, prefix)) = self.sent.split_last()
            && words.starts_with(prefix)
            && let Some(next) = words.get(prefix.len())
            && let Some(tail) = next.strip_prefix(last)
            && !tail.is_empty()
            && tail.chars().all(|c| ".,;:!?…".contains(c))
            && (end || self.previous.get(prefix.len()) == Some(next))
        {
            suffix = tail;
            self.sent = words[..self.sent.len()].to_vec();
        }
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
                common.max(self.sent.len())
            } else {
                0
            };
            result.confirmed = words[self.sent.len()..stable].join(" ");
            if !suffix.is_empty() {
                if !result.confirmed.is_empty() {
                    result.confirmed.insert(0, ' ');
                }
                result.confirmed.insert_str(0, suffix);
            }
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
        assert_eq!(
            h.update("Sí, sí, quiero tres", false).confirmed,
            "Sí, sí, quiero"
        );
        assert_eq!(h.update("Sí, sí, quiero tres.", true).confirmed, "tres.");
        assert_eq!(h.update("Sí, sí.", true).confirmed, "Sí, sí.");
    }
    #[test]
    fn last_word_needs_no_following_word() {
        let mut h = automatic();
        assert_eq!(h.update("Hola", false).confirmed, "");
        assert_eq!(h.update("Hola", false).confirmed, "Hola");
        assert_eq!(h.update("Hola.", true).confirmed, ".");
        assert_eq!(h.update("Sí", true).confirmed, "Sí");
    }
    #[test]
    fn provisional_period_does_not_block_the_next_word() {
        let mut h = automatic();
        h.update("Hola.", false);
        assert_eq!(h.update("Hola.", false).confirmed, "Hola");
        assert_eq!(h.update("Hola mundo.", true).confirmed, "mundo.");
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
