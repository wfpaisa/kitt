//! Escala y grosor de letra que el usuario elige para el texto y los títulos.
//!
//! Cada elemento conserva su tamaño de diseño (el título de la barra es más
//! grande que la etiqueta de una fila) y se multiplica por el porcentaje elegido.
use super::{ActiveTheme, u};
use gpui::{App, FontWeight, Styled};
use serde::{Deserialize, Serialize};

// kitt: tamaño real del 100 % de la letra respecto al diseño.
pub const KITT_TEXT: f32 = 1.1;

/// Pasos de la escala de letra, en por ciento.
pub const TYPE_SCALES: [u16; 7] = [80, 90, 100, 110, 125, 140, 160];
/// Grosores que ofrece el selector, de más fino a más grueso.
pub const WEIGHTS: [u16; 5] = [300, 400, 500, 600, 700];

/// Texto corrido, o títulos, etiquetas y destacados: cada uno con su escala y grosor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeRole {
    Text,
    Title,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Typography {
    /// Escala del texto corrido, en por ciento.
    pub text_scale: u16,
    pub text_weight: u16,
    /// Escala de títulos, etiquetas y destacados, en por ciento.
    pub title_scale: u16,
    pub title_weight: u16,
}

impl Default for Typography {
    fn default() -> Self {
        Self {
            text_scale: 100,
            text_weight: 400,
            title_scale: 100,
            title_weight: 600,
        }
    }
}

impl Typography {
    /// Lleva cada valor al paso permitido más cercano: un `prefs.json` editado a
    /// mano no puede dejar la letra ilegible.
    pub fn snapped(self) -> Self {
        Self {
            text_scale: nearest(&TYPE_SCALES, self.text_scale),
            text_weight: nearest(&WEIGHTS, self.text_weight),
            title_scale: nearest(&TYPE_SCALES, self.title_scale),
            title_weight: nearest(&WEIGHTS, self.title_weight),
        }
    }

    pub fn scale(&self, role: TypeRole) -> u16 {
        match role {
            TypeRole::Text => self.text_scale,
            TypeRole::Title => self.title_scale,
        }
    }

    pub fn weight_value(&self, role: TypeRole) -> u16 {
        match role {
            TypeRole::Text => self.text_weight,
            TypeRole::Title => self.title_weight,
        }
    }

    pub fn set_scale(&mut self, role: TypeRole, scale: u16) {
        let scale = nearest(&TYPE_SCALES, scale);
        match role {
            TypeRole::Text => self.text_scale = scale,
            TypeRole::Title => self.title_scale = scale,
        }
    }

    pub fn set_weight(&mut self, role: TypeRole, weight: u16) {
        let weight = nearest(&WEIGHTS, weight);
        match role {
            TypeRole::Text => self.text_weight = weight,
            TypeRole::Title => self.title_weight = weight,
        }
    }

    /// Medida de diseño `v` escalada según el papel del texto.
    pub fn sized(&self, role: TypeRole, v: f32) -> f32 {
        // kitt: el 100 % de la letra es el 110 % del diseño (compensa el zoom de 90 %).
        v * f32::from(self.scale(role)) / 100. * KITT_TEXT
    }

    pub fn weight(&self, role: TypeRole) -> FontWeight {
        FontWeight(f32::from(self.weight_value(role)))
    }
}

/// Aplica la tipografía elegida a un elemento con texto.
pub trait TypeStyle: Styled + Sized {
    /// Título, etiqueta o destacado: `size` e interlineado `line` de diseño,
    /// escalados, con el grosor de los títulos.
    fn heading(self, size: f32, line: f32, cx: &App) -> Self {
        let ty = cx.theme().typography;
        self.text_size(u(ty.sized(TypeRole::Title, size)))
            .line_height(u(ty.sized(TypeRole::Title, line)))
            .font_weight(ty.weight(TypeRole::Title))
    }

    /// Texto corrido: `size` e interlineado `line` de diseño, escalados. El
    /// grosor se hereda de la raíz de la ventana.
    fn body(self, size: f32, line: f32, cx: &App) -> Self {
        let ty = cx.theme().typography;
        self.text_size(u(ty.sized(TypeRole::Text, size)))
            .line_height(u(ty.sized(TypeRole::Text, line)))
    }
}
impl<T: Styled + Sized> TypeStyle for T {}

/// Paso siguiente o anterior de `TYPE_SCALES` desde `now`, si existe.
pub fn step_type_scale(now: u16, up: bool) -> Option<u16> {
    if up {
        TYPE_SCALES.iter().copied().find(|&s| s > now)
    } else {
        TYPE_SCALES.iter().rev().copied().find(|&s| s < now)
    }
}

fn nearest(steps: &[u16], value: u16) -> u16 {
    steps
        .iter()
        .copied()
        .min_by_key(|s| s.abs_diff(value))
        .unwrap_or(value)
}

#[cfg(test)]
mod tests {
    use super::{KITT_TEXT, TYPE_SCALES, TypeRole, Typography, step_type_scale};

    #[test]
    fn design_values_are_steps() {
        let base = Typography::default();
        assert_eq!(base.snapped(), base);
        // kitt: el 100 % ya trae el 110 % del diseño.
        assert_eq!(base.sized(TypeRole::Title, 18.), 18. * KITT_TEXT);
    }

    #[test]
    fn titles_keep_their_proportions() {
        let mut t = Typography::default();
        t.set_scale(TypeRole::Title, 125);
        assert_eq!(t.sized(TypeRole::Title, 18.), 22.5 * KITT_TEXT);
        assert_eq!(t.sized(TypeRole::Title, 13.5), 16.875 * KITT_TEXT);
        assert_eq!(t.sized(TypeRole::Text, 13.5), 13.5 * KITT_TEXT);
    }

    #[test]
    fn snaps_odd_values() {
        let odd = Typography {
            text_scale: 999,
            text_weight: 650,
            title_scale: 1,
            title_weight: 0,
        }
        .snapped();
        assert_eq!(odd.text_scale, 160);
        assert_eq!(odd.text_weight, 600);
        assert_eq!(odd.title_scale, 80);
        assert_eq!(odd.title_weight, 300);
    }

    #[test]
    fn steps_stop_at_the_ends() {
        assert_eq!(step_type_scale(100, true), Some(110));
        assert_eq!(step_type_scale(100, false), Some(90));
        assert_eq!(step_type_scale(TYPE_SCALES[6], true), None);
        assert_eq!(step_type_scale(TYPE_SCALES[0], false), None);
    }
}
