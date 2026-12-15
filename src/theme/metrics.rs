//! Medidas, radios y tamaños de letra compartidos.

pub const FONT_UI: &str = "Inter 18pt";
pub const FONT_MONO: &str = "IBM Plex Mono";

pub const WINDOW_SHADOW: f32 = 14.0;
pub const WINDOW_RADIUS: f32 = 12.0;
pub const GLASS_ALPHA: f32 = 0.76;
pub const RESIZE: f32 = 6.0;
pub const RESIZE_CORNER: f32 = 18.0;

pub const RADIUS_SM: f32 = 6.0;
pub const RADIUS_MD: f32 = 8.0;
pub const RADIUS_LG: f32 = 12.0;

pub const FONT_XS: f32 = 11.0;
pub const FONT_SM: f32 = 12.0;
pub const FONT_BODY: f32 = 13.5;
pub const FONT_MD: f32 = 15.0;
pub const FONT_LG: f32 = 18.0;

pub const CONTROL: f32 = 30.0;
/// Alto de los campos de texto y fecha.
pub const FIELD: f32 = 38.0;
pub const ICON: f32 = 16.0;
// kitt: un 20 % más angosta que en el base (264).
pub const SIDEBAR: f32 = 211.0;
/// Barra lateral plegada: solo íconos.
pub const SIDEBAR_RAIL: f32 = 72.0;
pub const NAV_ITEM: f32 = 40.0;
pub const ICON_NAV: f32 = 18.0;
pub const SEARCH_FIELD: f32 = 40.0;
pub const AVATAR: f32 = 26.0;
/// Alto de la barra de título, igual al headerbar de GNOME.
pub const TOPBAR: f32 = 47.0;
/// Botones de la ventana, con las medidas de libadwaita: círculo de 24 px dentro
/// de un área de clic de 34 px, sin espacio entre áreas, a 6 px del borde.
pub const CAPTION_DOT: f32 = 24.0;
pub const CAPTION_HIT: f32 = 34.0;
pub const CAPTION_EDGE: f32 = 6.0;
pub const CAPTION_ICON: f32 = 12.0;

/// Tamaño base del rem. Todas las medidas de la interfaz se escriben con `u()` en
/// píxeles de diseño (a escala 100 %) y GPUI las multiplica por el rem de la
/// ventana, que Shell fija según el zoom elegido.
pub const REM: f32 = 16.0;

/// Medida que sigue al zoom de la interfaz: `u(38.)` mide 38 px al 100 %.
pub fn u(v: f32) -> gpui::Rems {
    gpui::rems(v / REM)
}
