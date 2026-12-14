//! Colores del tema claro y oscuro.
//!
//! Paleta base: 007DFF (acento), 1B1B1B, 2C2C2C, 2F2F2F (oscuros) y E6E8EF (claro).
//! Oscuro: la barra lateral es más clara que el contenido y las tarjetas resaltan sobre él.
//! Claro: la barra lateral es gris (E6E8EF), el contenido blanco y las tarjetas se
//! separan del fondo con el borde.

use super::Appearance;
use gpui::{Rgba, rgba};

#[derive(Clone, Copy)]
// La paleta completa se conserva aunque algunas vistas aún no usen todos los colores.
#[allow(dead_code)]
pub struct Tokens {
    /// Fondo del contenido.
    pub bg: Rgba,
    pub sidebar: Rgba,
    /// Tarjetas y tablas sobre el contenido.
    pub surface: Rgba,
    /// Relleno sutil sobre cualquier fondo: chips, cabeceras, botones redondos.
    pub surface_alt: Rgba,
    pub sunken: Rgba,
    pub border: Rgba,
    pub border_strong: Rgba,
    pub hover: Rgba,
    pub text: Rgba,
    pub text_dim: Rgba,
    pub text_faint: Rgba,
    pub accent: Rgba,
    pub accent_hover: Rgba,
    pub accent_soft: Rgba,
    pub accent_ink: Rgba,
    pub ok: Rgba,
    pub warning: Rgba,
    pub error: Rgba,
    pub error_soft: Rgba,
    pub shadow: Rgba,
    pub window_border: Rgba,
    /// Fondo del texto seleccionado.
    pub selection: Rgba,
}

impl Tokens {
    pub fn for_appearance(appearance: Appearance) -> Self {
        match appearance {
            Appearance::Dark => Self::dark(),
            Appearance::Light => Self::light(),
        }
    }
    pub fn dark() -> Self {
        Self {
            bg: rgba(0x1b1b1bff),
            sidebar: rgba(0x2c2c2cff),
            surface: rgba(0x2f2f2fff),
            surface_alt: rgba(0xe6e8ef0f),
            sunken: rgba(0x1b1b1bff),
            border: rgba(0xe6e8ef14),
            border_strong: rgba(0xe6e8ef29),
            hover: rgba(0xe6e8ef14),
            text: rgba(0xe6e8efff),
            text_dim: rgba(0xe6e8efa6),
            text_faint: rgba(0xe6e8ef70),
            accent: rgba(0x007dffff),
            accent_hover: rgba(0x2b93ffff),
            accent_soft: rgba(0x007dff2e),
            accent_ink: rgba(0x5caaffff),
            ok: rgba(0x34d399ff),
            warning: rgba(0xfbbf24ff),
            error: rgba(0xf87171ff),
            error_soft: rgba(0xf8717122),
            shadow: rgba(0x0000005a),
            window_border: rgba(0xe6e8ef1f),
            selection: rgba(0x007dff66),
        }
    }
    pub fn light() -> Self {
        Self {
            bg: rgba(0xffffffff),
            sidebar: rgba(0xe6e8efff),
            surface: rgba(0xffffffff),
            surface_alt: rgba(0x1b1b1b0a),
            sunken: rgba(0xf5f6f9ff),
            border: rgba(0x1b1b1b17),
            border_strong: rgba(0x1b1b1b29),
            hover: rgba(0x1b1b1b0f),
            text: rgba(0x1b1b1bff),
            text_dim: rgba(0x1b1b1bb0),
            text_faint: rgba(0x1b1b1b80),
            accent: rgba(0x007dffff),
            accent_hover: rgba(0x006ae0ff),
            accent_soft: rgba(0x007dff1f),
            accent_ink: rgba(0x0062c8ff),
            ok: rgba(0x059669ff),
            warning: rgba(0xc48404ff),
            error: rgba(0xdc2626ff),
            error_soft: rgba(0xdc26261a),
            shadow: rgba(0x00000016),
            window_border: rgba(0x1b1b1b2e),
            selection: rgba(0x007dff47),
        }
    }
}
