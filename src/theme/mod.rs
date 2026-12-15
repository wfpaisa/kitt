//! Tema global. Cualquier vista lee los colores con `cx.theme()`.

mod fonts;
mod metrics;
mod palette;
mod typography;

pub use fonts::*;
pub use metrics::*;
pub use palette::{AccentId, Tokens};
pub use typography::*;

use gpui::{App, Global, Pixels, Rgba, SharedString, px};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum Appearance {
    Light,
    #[default]
    Dark,
}

pub struct Theme {
    pub font: SharedString,
    pub accent: AccentId,
    pub custom_accent: u32,
    pub appearance: Appearance,
    /// Fondo translúcido con el blur de GNOME detrás.
    pub blur: bool,
    /// Zoom de la interfaz en por ciento (100 = tamaño de diseño).
    pub scale: u16,
    /// Tamaño y grosor del texto y de los títulos.
    pub typography: Typography,
    pub tokens: Tokens,
}
impl Global for Theme {}

// kitt: tamaño real del 100 % de la interfaz respecto al diseño.
pub const KITT_ZOOM: f32 = 0.9;

/// Pasos de zoom de la interfaz, en por ciento.
pub const SCALES: [u16; 6] = [80, 90, 100, 110, 125, 150];

fn clamp_scale(scale: u16) -> u16 {
    scale.clamp(SCALES[0], SCALES[SCALES.len() - 1])
}

impl Theme {
    pub fn init(
        cx: &mut App,
        appearance: Appearance,
        accent: AccentId,
        custom_accent: u32,
        blur: bool,
        scale: u16,
        font: SharedString,
    ) {
        cx.set_global(Self {
            font,
            appearance,
            accent,
            custom_accent,
            blur,
            scale: clamp_scale(scale),
            typography: Typography::default(),
            tokens: Tokens::new(appearance, accent, custom_accent),
        });
    }

    pub fn set_appearance(cx: &mut App, appearance: Appearance) {
        let theme = cx.global_mut::<Self>();
        theme.appearance = appearance;
        theme.tokens = Tokens::new(appearance, theme.accent, theme.custom_accent);
    }

    pub fn set_accent(cx: &mut App, accent: AccentId) {
        let theme = cx.global_mut::<Self>();
        theme.accent = accent;
        theme.tokens = Tokens::new(theme.appearance, accent, theme.custom_accent);
    }

    pub fn set_custom_accent(cx: &mut App, rgb: u32) {
        cx.global_mut::<Self>().custom_accent = rgb;
        Self::set_accent(cx, AccentId::Custom);
    }
    pub fn set_font(cx: &mut App, font: SharedString) {
        cx.global_mut::<Self>().font = font;
    }

    pub fn set_typography(cx: &mut App, typography: Typography) {
        cx.global_mut::<Self>().typography = typography.snapped();
    }

    pub fn set_type_weight(cx: &mut App, role: TypeRole, weight: u16) {
        cx.global_mut::<Self>().typography.set_weight(role, weight);
    }

    /// Sube o baja un paso la escala del texto o de los títulos.
    pub fn step_type_scale(cx: &mut App, role: TypeRole, up: bool) {
        let now = cx.theme().typography.scale(role);
        if let Some(next) = step_type_scale(now, up) {
            cx.global_mut::<Self>().typography.set_scale(role, next);
        }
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
        // kitt: el 100 % que ve el usuario es el 90 % del diseño del base.
        px(REM * f32::from(self.scale) / 100. * KITT_ZOOM)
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
