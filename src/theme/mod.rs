//! Tema global. Cualquier vista lee los colores con `cx.theme()`.

mod metrics;
mod palette;

pub use metrics::*;
pub use palette::{AccentId, Tokens};

use gpui::{App, Global, Pixels, Rgba, px};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum Appearance {
    Light,
    #[default]
    Dark,
}

pub struct Theme {
    pub accent: AccentId,
    pub appearance: Appearance,
    /// Fondo translúcido con el blur de GNOME detrás.
    pub blur: bool,
    /// Zoom de la interfaz en por ciento (100 = tamaño de diseño).
    pub scale: u16,
    pub tokens: Tokens,
}
impl Global for Theme {}

/// Pasos de zoom de la interfaz, en por ciento.
pub const SCALES: [u16; 6] = [80, 90, 100, 110, 125, 150];

fn clamp_scale(scale: u16) -> u16 {
    scale.clamp(SCALES[0], SCALES[SCALES.len() - 1])
}

impl Theme {
    pub fn init(cx: &mut App, appearance: Appearance, accent: AccentId, blur: bool, scale: u16) {
        cx.set_global(Self {
            appearance,
            accent,
            blur,
            scale: clamp_scale(scale),
            tokens: Tokens::new(appearance, accent),
        });
    }

    pub fn set_appearance(cx: &mut App, appearance: Appearance) {
        let theme = cx.global_mut::<Self>();
        theme.appearance = appearance;
        theme.tokens = Tokens::new(appearance, theme.accent);
    }

    pub fn set_accent(cx: &mut App, accent: AccentId) {
        let theme = cx.global_mut::<Self>();
        theme.accent = accent;
        theme.tokens = Tokens::new(theme.appearance, accent);
    }

    pub fn set_scale(cx: &mut App, scale: u16) {
        cx.global_mut::<Self>().scale = clamp_scale(scale);
    }

    /// Sube o baja un paso de `SCALES` desde el zoom actual.
    pub fn step_scale(cx: &mut App, up: bool) {
        let now = cx.theme().scale;
        let next = if up {
            SCALES.iter().copied().find(|&s| s > now)
        } else {
            SCALES.iter().rev().copied().find(|&s| s < now)
        };
        if let Some(next) = next {
            Self::set_scale(cx, next);
        }
    }

    /// Tamaño del rem para la ventana: lo que hace crecer todo lo medido con `u()`.
    pub fn rem_size(&self) -> Pixels {
        px(REM * f32::from(self.scale) / 100.)
    }

    pub fn set_blur(cx: &mut App, on: bool) {
        cx.global_mut::<Self>().blur = on;
    }

    pub fn toggle(cx: &mut App) {
        let next = match cx.theme().appearance {
            Appearance::Light => Appearance::Dark,
            Appearance::Dark => Appearance::Light,
        };
        Self::set_appearance(cx, next);
    }
    pub fn is_light(&self) -> bool {
        self.appearance == Appearance::Light
    }
    /// Color de un fondo grande: translúcido si hay blur.
    pub fn glass(&self, color: Rgba) -> Rgba {
        if self.blur {
            color.opacity(GLASS_ALPHA)
        } else {
            color
        }
    }
}

pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
}
impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        self.global::<Theme>()
    }
}
