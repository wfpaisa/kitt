//! Componentes reutilizables. No dependen de ninguna vista en particular:
//! leen el tema global y reciben lo demás como argumentos.

pub mod accordion;
pub mod alert;
pub mod breadcrumbs;
pub mod button;
pub mod card;
pub mod chip;
pub mod color;
pub mod date;
pub mod dialog;
pub mod dot;
pub mod field;
mod icon;
pub mod input;
pub mod loading;
pub mod menu;
pub mod motion;
pub mod progress;
pub mod rating;
pub mod segmented;
pub mod select;
pub mod shortcut;
pub mod slider;
pub mod text;
pub mod textarea;
pub mod toast;
pub mod toggle;
pub mod tooltip;

pub use icon::{ICON_FILES, Icon, icon};
