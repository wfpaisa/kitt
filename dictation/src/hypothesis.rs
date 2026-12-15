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
}

// Buscar el prefijo que corresponde al texto ya entregado. Una corrección
// puede añadir o quitar palabras antes del cursor. En empates conservar el
// número de palabras para no reenviar una sustitución como si fuera nueva.
fn committed_boundary(sent: &[String], words: &[String]) -> usize {
    let mut costs: Vec<usize> = (0..=words.len()).collect();
    for (i, old) in sent.iter().enumerate() {
        let mut diagonal = costs[0];
        costs[0] = i + 1;
        for (j, new) in words.iter().enumerate() {
            let above = costs[j + 1];
            let substitution = diagonal + usize::from(old != new);
            costs[j + 1] = substitution.min(1 + above.min(costs[j]));
            diagonal = above;
        }
    }
    (0..=words.len())
        .min_by_key(|&i| (costs[i], i.abs_diff(sent.len())))
        .unwrap_or(0)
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
        let stable = if end {
            words.len()
        } else if self.automatic {
            words
                .iter()
                .zip(&self.previous)
                .take_while(|(a, b)| a == b)
                .count()
        } else {
            0
        };
        let boundary = if words.starts_with(&self.sent) {
            self.sent.len()
        } else {
            committed_boundary(&self.sent, &words)
        };
        // Esperar si la hipótesis provisional aún no alcanza el texto escrito.
        if stable > boundary || end || !suffix.is_empty() {
            let until = stable.max(boundary);
            result.confirmed = words[boundary..until].join(" ");
            if !suffix.is_empty() {
                if !result.confirmed.is_empty() {
                    result.confirmed.insert(0, ' ');
                }
                result.confirmed.insert_str(0, suffix);
            }
            self.sent = words[..until].to_vec();
        }
        result.preview = words[stable.max(boundary)..].join(" ");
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
        assert_eq!(change.confirmed, "mañana.");
        assert_eq!(h.update("Continuamos.", true).confirmed, "Continuamos.");
    }
    #[test]
    fn changed_prefix_keeps_only_new_tail() {
        for (old, new) in [
            ("por las islas", "por todas las islas Británicas"),
            ("por todas las islas", "por las islas Británicas"),
            ("por las islas", "por las Islas Británicas"),
        ] {
            let mut h = automatic();
            h.update(old, false);
            assert_eq!(h.update(old, false).confirmed, old);
            assert_eq!(h.update(new, true).confirmed, "Británicas");
        }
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
