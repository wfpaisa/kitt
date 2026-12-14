//! Tema global. Cualquier vista lee los colores con `cx.theme()`.

mod metrics;
mod palette;

pub use metrics::*;
pub use palette::Tokens;

use gpui::{App, Global, Rgba};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

pub struct Theme {
    pub appearance: Appearance,
    /// Fondo translúcido con el blur de GNOME detrás.
    pub blur: bool,
    pub tokens: Tokens,
}
impl Global for Theme {}

impl Theme {
    pub fn init(cx: &mut App, appearance: Appearance, blur: bool) {
        cx.set_global(Self {
            appearance,
            blur,
            tokens: Tokens::for_appearance(appearance),
        });
    }
    /// Cambia entre claro y oscuro. Quien llama refresca la ventana.
    pub fn toggle(cx: &mut App) {
        let theme = cx.global_mut::<Self>();
        theme.appearance = match theme.appearance {
            Appearance::Light => Appearance::Dark,
            Appearance::Dark => Appearance::Light,
        };
        theme.tokens = Tokens::for_appearance(theme.appearance);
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
