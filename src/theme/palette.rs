//! Colores del tema claro y oscuro.
//!
//! Paleta base: 006CFF (acento), 1B1B1B, 2C2C2C, 2F2F2F (oscuros) y E6E8EF (claro).
//! Oscuro: la barra lateral es más clara que el contenido y las tarjetas resaltan sobre él.
//! Claro: la barra lateral es gris (E6E8EF), el contenido blanco y las tarjetas se
//! separan del fondo con el borde.

use super::Appearance;
use gpui::{Rgba, rgb, rgba};
use serde::{Deserialize, Serialize};

/// Color escrito como en CSS: `hex("#EC0D4E")` o, con opacidad, `hex("#EC0D4E22")`
/// (las dos últimas cifras: `ff` opaco, `80` la mitad).
pub const fn hex(code: &str) -> Rgba {
    const fn digit(c: u8) -> u32 {
        match c {
            b'0'..=b'9' => (c - b'0') as u32,
            b'a'..=b'f' => (c - b'a' + 10) as u32,
            b'A'..=b'F' => (c - b'A' + 10) as u32,
            _ => panic!("Color con una cifra que no es hexadecimal"),
        }
    }
    let bytes = code.as_bytes();
    let len = bytes.len();
    assert!(
        (len == 7 || len == 9) && bytes[0] == b'#',
        "El color va como #RRGGBB o #RRGGBBAA"
    );
    let mut value = 0;
    let mut i = 1;
    while i < len {
        value = (value << 4) | digit(bytes[i]);
        i += 1;
    }
    if len == 7 {
        value = (value << 8) | 0xff;
    }
    Rgba {
        r: ((value >> 24) & 0xff) as f32 / 255.,
        g: ((value >> 16) & 0xff) as f32 / 255.,
        b: ((value >> 8) & 0xff) as f32 / 255.,
        a: (value & 0xff) as f32 / 255.,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccentId {
    #[default]
    Blue,
    Violet,
    Pink,
    Red,
    Orange,
    Green,
    Turquoise,
    Graphite,
    Custom,
}

impl AccentId {
    pub const OPTIONS: [(Self, &'static str); 8] = [
        (Self::Blue, "accent.blue"),
        (Self::Violet, "accent.violet"),
        (Self::Pink, "accent.pink"),
        (Self::Red, "accent.red"),
        (Self::Orange, "accent.orange"),
        (Self::Green, "accent.green"),
        (Self::Turquoise, "accent.turquoise"),
        (Self::Graphite, "accent.graphite"),
    ];

    pub fn color_with(self, custom: u32) -> Rgba {
        rgb(if self == Self::Custom {
            custom
        } else {
            ACCENTS[self as usize].base
        })
    }
}

pub struct Accent {
    base: u32,
    dark_hover: u32,
    dark_ink: u32,
    light_hover: u32,
    light_ink: u32,
}

impl Accent {
    pub fn derive(base: u32) -> Self {
        // Redondear hacia el blanco al aclarar y hacia el negro al oscurecer.
        let mix = |percent: u32, white: bool| {
            let channel = |shift: u32| {
                let value = (base >> shift) & 255;
                if white {
                    value + ((255 - value) * percent).div_ceil(100)
                } else {
                    value * (100 - percent) / 100
                }
            };
            channel(16) << 16 | channel(8) << 8 | channel(0)
        };
        Self::new(
            base,
            mix(15, true),
            mix(35, true),
            mix(12, false),
            mix(22, false),
        )
    }

    const fn new(
        base: u32,
        dark_hover: u32,
        dark_ink: u32,
        light_hover: u32,
        light_ink: u32,
    ) -> Self {
        Self {
            base,
            dark_hover,
            dark_ink,
            light_hover,
            light_ink,
        }
    }
}

const ACCENTS: [Accent; 8] = [
    // Azul de planer: oklch(60% 0.3 256), y oklch(52% 0.3 256) para el hover.
    Accent::new(0x006cff, 0x004dff, 0x56a5ff, 0x004dff, 0x0059dc), // Azul (por defecto)
    Accent::new(0x8b5cf6, 0x9f78f8, 0xb597f9, 0x7a51d8, 0x6c48c0), // Violeta
    Accent::new(0xec4899, 0xef67aa, 0xf38abe, 0xd03f87, 0xb83877), // Rosa
    Accent::new(0xef4444, 0xf26464, 0xf58787, 0xd23c3c, 0xba3535), // Rojo
    Accent::new(0xf97316, 0xfa8b3e, 0xfba56a, 0xdb6513, 0xc25a11), // Naranja
    Accent::new(0x10b981, 0x39c596, 0x66d2ae, 0x0ea372, 0x0c9065), // Verde
    Accent::new(0x06b6d4, 0x30c2db, 0x60d0e3, 0x05a0bb, 0x058ea5), // Turquesa
    Accent::new(0x64748b, 0x7e8c9f, 0x9ca6b5, 0x58667a, 0x4e5a6c), // Grafito
];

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
    /// Fondo de campos, checks y radios: un poco más oscuro que lo que tienen debajo.
    pub field: Rgba,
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
    pub ok_soft: Rgba,
    pub warning_soft: Rgba,
    pub warning: Rgba,
    pub error: Rgba,
    pub error_soft: Rgba,
    pub shadow: Rgba,
    pub window_border: Rgba,
    /// Fondo del texto seleccionado.
    pub selection: Rgba,
}

impl Tokens {
    pub fn new(appearance: Appearance, accent: AccentId, custom: u32) -> Self {
        let accent = match accent {
            AccentId::Custom => &Accent::derive(custom),
            fixed => &ACCENTS[fixed as usize],
        };
        match appearance {
            Appearance::Dark => Self::dark(accent),
            Appearance::Light => Self::light(accent),
        }
    }
    fn dark(accent: &Accent) -> Self {
        Self {
            bg: rgba(0x1b1b1bff),
            sidebar: rgba(0x2c2c2cff),
            surface: rgba(0x2f2f2fff),
            surface_alt: rgba(0xe6e8ef0f),
            sunken: rgba(0x1b1b1bff),
            field: rgba(0x1b1b1b80),
            border: rgba(0xe6e8ef14),
            border_strong: rgba(0xe6e8ef29),
            hover: rgba(0xe6e8ef14),
            text: rgba(0xe6e8efff),
            text_dim: rgba(0xe6e8efa6),
            text_faint: rgba(0xe6e8ef70),
            accent: rgb(accent.base),
            accent_hover: rgb(accent.dark_hover),
            accent_soft: rgba((accent.base << 8) | 0x2e),
            accent_ink: rgb(accent.dark_ink),
            ok: rgba(0x34d399ff),
            ok_soft: rgba(0x34d39922),
            warning_soft: rgba(0xfbbf2422),
            warning: rgba(0xfbbf24ff),
            error: hex("#FE3051"),
            error_soft: hex("#EC0D4E22"),
            shadow: rgba(0x0000005a),
            window_border: rgba(0xe6e8ef1f),
            selection: rgba((accent.base << 8) | 0x66),
        }
    }
    fn light(accent: &Accent) -> Self {
        Self {
            bg: rgba(0xffffffff),
            sidebar: rgba(0xe6e8efff),
            surface: rgba(0xffffffff),
            surface_alt: rgba(0x1b1b1b0a),
            sunken: rgba(0xf5f6f9ff),
            field: rgba(0xf5f6f9ff),
            border: rgba(0x1b1b1b17),
            border_strong: rgba(0x1b1b1b29),
            hover: rgba(0x1b1b1b0f),
            text: rgba(0x1b1b1bff),
            text_dim: rgba(0x1b1b1bb0),
            text_faint: rgba(0x1b1b1b80),
            accent: rgb(accent.base),
            accent_hover: rgb(accent.light_hover),
            accent_soft: rgba((accent.base << 8) | 0x1f),
            accent_ink: rgb(accent.light_ink),
            ok: rgba(0x059669ff),
            ok_soft: rgba(0x0596691a),
            warning_soft: rgba(0xc484041a),
            warning: rgba(0xc48404ff),
            error: rgba(0xdc2626ff),
            error_soft: rgba(0xdc26261a),
            shadow: rgba(0x00000016),
            window_border: rgba(0x1b1b1b2e),
            selection: rgba((accent.base << 8) | 0x47),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn derived_violet() {
        let v = &super::ACCENTS[super::AccentId::Violet as usize];
        let d = super::Accent::derive(v.base);
        for (a, b) in [
            (d.dark_hover, v.dark_hover),
            (d.dark_ink, v.dark_ink),
            (d.light_hover, v.light_hover),
            (d.light_ink, v.light_ink),
        ] {
            for shift in [0u32, 8, 16] {
                assert!(((a >> shift) & 255u32).abs_diff((b >> shift) & 255) <= 3);
            }
        }
    }

    use super::{AccentId, Appearance, Tokens};
    use gpui::rgba;

    #[test]
    fn blue_and_soft_colors() {
        let dark = Tokens::new(Appearance::Dark, AccentId::Blue, 0);
        assert_eq!(dark.accent, rgba(0x006cffff));
        assert_eq!(dark.accent_hover, rgba(0x004dffff));
        assert_eq!(dark.accent_ink, rgba(0x56a5ffff));
        assert_eq!(dark.accent_soft, rgba(0x006cff2e));
        assert_eq!(dark.selection, rgba(0x006cff66));

        assert_eq!(super::hex("#006CFF"), rgba(0x006cffff));
        assert_eq!(super::hex("#006cff2e"), rgba(0x006cff2e));

        let light = Tokens::new(Appearance::Light, AccentId::Blue, 0);
        assert_eq!(light.accent_hover, rgba(0x004dffff));
        assert_eq!(light.accent_ink, rgba(0x0059dcff));
        assert_eq!(light.accent_soft, rgba(0x006cff1f));
        assert_eq!(light.selection, rgba(0x006cff47));
        for t in [dark, light] {
            assert_eq!(t.ok_soft.a, t.error_soft.a);
            assert_eq!(t.warning_soft.a, t.error_soft.a);
        }
    }
}
