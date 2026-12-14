//! Componentes reutilizables. No dependen de ninguna vista en particular:
//! leen el tema global y reciben lo demás como argumentos.

pub mod button;
mod icon;
#[allow(dead_code)]
pub mod icons;
pub mod text;

pub use icon::{close_glyph, icon};
