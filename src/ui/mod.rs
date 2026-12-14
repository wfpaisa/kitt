//! Componentes reutilizables. No dependen de ninguna vista en particular:
//! leen el tema global y reciben lo demás como argumentos.

pub mod accordion;
pub mod alert;
pub mod button;
pub mod card;
pub mod chip;
pub mod color;
pub mod dialog;
pub mod field;
mod icon;
pub mod input;
pub mod motion;
pub mod progress;
pub mod segmented;
pub mod select;
pub mod shortcut;
pub mod text;
pub mod toast;
pub mod toggle;
pub mod tooltip;

pub use icon::{ICON_FILES, Icon, icon};
