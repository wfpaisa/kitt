//! Decoraciones propias de la ventana (Mutter no dibuja las de GPUI).

mod frame;
mod titlebar;

pub use frame::{PanelArea, frame, panel_area};
pub use titlebar::{DragState, titlebar};
