// Tokens de diseño: paletas, tipografía y proporciones de toda la interfaz.
use egui::{Color32, FontFamily, FontId, Stroke};

#[derive(Clone, Copy)]
pub struct Tokens {
    /// Fondo del área de contenido.
    pub bg: Color32,
    /// Fondo de la barra lateral de navegación.
    pub sidebar: Color32,
    /// Tarjetas y diálogos.
    pub surface: Color32,
    /// Cabeceras de tabla, chips y botones secundarios.
    pub surface_alt: Color32,
    /// Controles hundidos: inputs, editor y logs.
    pub sunken: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub hover: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub accent_ink: Color32,
    pub on_accent: Color32,
    pub ok: Color32,
    pub ok_soft: Color32,
    pub warning: Color32,
    pub warning_soft: Color32,
    pub error: Color32,
    pub error_soft: Color32,
    /// Segmentos del consumo de VRAM: pesos, KV cache, overhead y VRAM ya en uso.
    pub series: [Color32; 4],
    /// Grupos de métricas del historial: escritura, lectura y especulativo.
    pub groups: [Color32; 3],
    pub shadow: Color32,
    /// Borde exterior de la ventana, algo más claro que el fondo.
    pub window_border: Color32,
    pub backdrop: Color32,
    pub transparent: Color32,
}
impl Tokens {
    pub fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(21, 22, 28),
            sidebar: Color32::from_rgb(16, 17, 22),
            surface: Color32::from_rgb(28, 30, 37),
            surface_alt: Color32::from_rgb(36, 38, 47),
            sunken: Color32::from_rgb(18, 19, 24),
            border: Color32::from_rgb(41, 44, 54),
            border_strong: Color32::from_rgb(56, 60, 73),
            hover: Color32::from_rgb(40, 43, 53),
            text: Color32::from_rgb(233, 235, 241),
            text_dim: Color32::from_rgb(154, 160, 176),
            text_faint: Color32::from_rgb(105, 111, 128),
            accent: Color32::from_rgb(124, 108, 246),
            accent_hover: Color32::from_rgb(143, 129, 250),
            accent_soft: Color32::from_rgba_unmultiplied(124, 108, 246, 42),
            accent_ink: Color32::from_rgb(196, 188, 255),
            on_accent: Color32::WHITE,
            ok: Color32::from_rgb(52, 211, 153),
            ok_soft: Color32::from_rgba_unmultiplied(52, 211, 153, 32),
            warning: Color32::from_rgb(251, 191, 36),
            warning_soft: Color32::from_rgba_unmultiplied(251, 191, 36, 32),
            error: Color32::from_rgb(248, 113, 113),
            error_soft: Color32::from_rgba_unmultiplied(248, 113, 113, 34),
            groups: [
                Color32::from_rgb(56, 132, 248),
                Color32::from_rgb(150, 92, 246),
                Color32::from_rgb(232, 136, 40),
            ],
            series: [
                Color32::from_rgb(124, 108, 246),
                Color32::from_rgb(56, 189, 248),
                Color32::from_rgb(244, 114, 182),
                Color32::from_rgb(88, 94, 110),
            ],
            shadow: Color32::from_black_alpha(90),
            window_border: Color32::from_white_alpha(34),
            backdrop: Color32::from_black_alpha(150),
            transparent: Color32::TRANSPARENT,
        }
    }
    pub fn light() -> Self {
        Self {
            bg: Color32::from_rgb(247, 248, 250),
            sidebar: Color32::from_rgb(239, 240, 244),
            surface: Color32::WHITE,
            surface_alt: Color32::from_rgb(243, 244, 247),
            sunken: Color32::from_rgb(248, 249, 251),
            border: Color32::from_rgb(226, 229, 235),
            border_strong: Color32::from_rgb(208, 212, 221),
            hover: Color32::from_rgb(234, 236, 242),
            text: Color32::from_rgb(24, 26, 33),
            text_dim: Color32::from_rgb(90, 97, 112),
            text_faint: Color32::from_rgb(140, 146, 160),
            accent: Color32::from_rgb(99, 82, 232),
            accent_hover: Color32::from_rgb(84, 67, 218),
            accent_soft: Color32::from_rgba_unmultiplied(99, 82, 232, 30),
            accent_ink: Color32::from_rgb(78, 60, 205),
            on_accent: Color32::WHITE,
            ok: Color32::from_rgb(5, 150, 105),
            ok_soft: Color32::from_rgba_unmultiplied(5, 150, 105, 28),
            warning: Color32::from_rgb(196, 132, 4),
            warning_soft: Color32::from_rgba_unmultiplied(234, 179, 8, 36),
            error: Color32::from_rgb(220, 38, 38),
            error_soft: Color32::from_rgba_unmultiplied(220, 38, 38, 26),
            groups: [
                Color32::from_rgb(37, 99, 235),
                Color32::from_rgb(124, 58, 237),
                Color32::from_rgb(217, 119, 6),
            ],
            series: [
                Color32::from_rgb(99, 82, 232),
                Color32::from_rgb(14, 165, 233),
                Color32::from_rgb(219, 39, 119),
                Color32::from_rgb(170, 176, 190),
            ],
            shadow: Color32::from_black_alpha(22),
            window_border: Color32::from_black_alpha(46),
            backdrop: Color32::from_black_alpha(70),
            transparent: Color32::TRANSPARENT,
        }
    }
    /// Color que `Painter::galley` reemplaza por el color de tinta que se le pase.
    pub const INK: Color32 = Color32::PLACEHOLDER;

    /// Ventana de la vista ampliada; nunca más grande que el monitor (`MONITOR_MARGIN`).
    pub const WINDOW_SIZE: [f32; 2] = [1600., 1000.];
    pub const WINDOW_MIN: [f32; 2] = [880., 560.];
    /// Ventana compacta de la vista simple.
    pub const COMPACT_SIZE: [f32; 2] = [900., 600.];
    pub const COMPACT_MIN: [f32; 2] = [360., 260.];
    /// Lo que se deja libre del monitor al limitar la ventana: barra superior y sombra.
    pub const MONITOR_MARGIN: f32 = 64.;
    /// Margen transparente alrededor de la ventana donde se pinta su sombra.
    pub const WINDOW_SHADOW: f32 = 14.;
    pub const WINDOW_RADIUS: u8 = 12;
    /// Opacidad del fondo con el desenfoque activado.
    pub const GLASS_ALPHA: f32 = 0.76;

    pub const S1: f32 = 4.;
    pub const S2: f32 = 8.;
    pub const S3: f32 = 12.;
    pub const S4: f32 = 16.;
    pub const S5: f32 = 20.;
    pub const S6: f32 = 24.;
    pub const S8: f32 = 32.;

    pub const RADIUS_SM: u8 = 6;
    pub const RADIUS_MD: u8 = 8;
    pub const RADIUS_LG: u8 = 12;
    pub const RADIUS_FULL: u8 = 255;

    pub const FONT_XS: f32 = 11.;
    pub const FONT_SM: f32 = 12.;
    pub const FONT_BODY: f32 = 13.5;
    pub const FONT_MD: f32 = 15.;
    pub const FONT_LG: f32 = 18.;
    pub const FONT_XL: f32 = 22.;
    pub const FONT_KPI: f32 = 28.;
    pub const TRACKING: f32 = 0.06;

    pub const BORDER: f32 = 1.;
    pub const CONTROL: f32 = 30.;
    pub const CONTROL_LG: f32 = 40.;
    pub const ICON: f32 = 16.;
    pub const ICON_LG: f32 = 20.;
    pub const DOT: f32 = 4.;
    pub const BAR: f32 = 6.;
    pub const BAR_LG: f32 = 12.;
    pub const TOGGLE: [f32; 2] = [32., 18.];

    pub const SIDEBAR: f32 = 232.;
    pub const SIDEBAR_COLLAPSED: f32 = 64.;
    pub const NAV_ITEM: f32 = 36.;
    pub const TOPBAR: f32 = 56.;
    pub const CAPTION: [f32; 2] = [32., 30.];
    /// Diámetro del círculo de los botones de ventana.
    pub const CAPTION_DOT: f32 = 24.;
    pub const RESIZE: f32 = 6.;
    /// Lado de las zonas de las esquinas, por dentro del margen de la sombra.
    pub const RESIZE_CORNER: f32 = 18.;
    /// Ancho del contenido a partir del cual las páginas usan dos columnas.
    pub const TWO_COLUMNS: f32 = 900.;
    pub const SIDE_COLUMN: f32 = 0.38;

    pub const DIALOG_INSET: f32 = 64.;
    pub const DIALOG_MIN: f32 = 320.;
    pub const DIALOG_SM: f32 = 440.;
    pub const DIALOG_MD: f32 = 560.;
    pub const DIALOG_LG: f32 = 1100.;
    pub const DIALOG_RESERVED: f32 = 190.;
    /// Alto de la cabecera del diálogo y del margen que el modal deja con la ventana.
    pub const DIALOG_CHROME: f32 = 160.;
    pub const DIALOG_FOOTER: f32 = 88.;
    /// Entrada de los diálogos: duración (s) y desplazamiento inicial hacia abajo.
    pub const DIALOG_FADE: f32 = 0.18;
    pub const DIALOG_SLIDE: f32 = 12.;
    /// Carga simulada del modelo: constante de tiempo (s) y tope antes de quedar listo.
    pub const LOAD_PACE: f32 = 6.;
    pub const LOAD_MAX: f32 = 0.95;
    pub const TOAST_WIDTH: f32 = 360.;
    pub const SEARCH_WIDTH: f32 = 240.;
    pub const SEARCH_NARROW: f32 = 150.;
    /// Ancho a partir del cual las barras de herramientas muestran todas las etiquetas.
    pub const TOOLBAR_FULL: f32 = 840.;
    pub const EDITOR_ROWS: usize = 16;
    pub const PROMPT_ROWS: usize = 6;
    pub const RESPONSE_HEIGHT: f32 = 320.;
    pub const LOG_ROW: f32 = 18.;
    pub const LOG_GUTTER: f32 = 56.;
    pub const ROW: f32 = 36.;
    pub const TABLE_HEADER: f32 = 34.;
    pub const CHECK_WIDTH: f32 = 36.;
    pub const INDEX_WIDTH: f32 = 36.;
    pub const ACTIONS_WIDTH: f32 = 44.;
    /// Columna de acciones del historial: cargar en el editor y guardar como script.
    pub const HISTORY_ACTIONS: f32 = 76.;
    pub const MODEL_WIDTH: f32 = 260.;
    pub const RATING_WIDTH: f32 = 150.;
    pub const COLUMN_WIDTH: f32 = 120.;
    pub const COLUMN_MIN: f32 = 48.;
    /// Margen a cada lado del contenido de una celda de tabla.
    pub const CELL_PAD: f32 = 8.;
    pub const STAT_MIN: f32 = 150.;
    pub const COMPARE_LABEL: f32 = 150.;
    pub const COMPARE_COLUMN: f32 = 170.;
    pub const CHART_HEIGHT: f32 = 420.;
    pub const VALUE_WIDTH: f32 = 72.;
    /// Espacio del botón «Recargar dispositivos» junto a los datos del modelo.
    pub const RELOAD_WIDTH: f32 = 220.;
    pub const ROW_LG: f32 = 40.;
    pub const ROW_HUB: f32 = 56.;
    pub const ACTION_SLOT: f32 = 104.;
    pub const HUB_LIST: f32 = 380.;
    pub const LOGO: f32 = 28.;
    pub const SWATCH: f32 = 24.;
    pub const SIZE_WIDTH: f32 = 64.;
    pub const DIALOG_XL: f32 = 760.;
    pub const COMPACT_BAR: f32 = 40.;
    /// Ancho de fila por debajo del cual Scripts deja los botones solo con icono.
    pub const ROW_NARROW: f32 = 600.;
    /// Ancho que el nombre de un script conserva antes de dejar etiquetas fuera.
    pub const NAME_MIN: f32 = 140.;

    pub fn get(ctx: &egui::Context) -> Self {
        WEIGHTS.set(ctx.fonts(|f| f.definitions().families.contains_key(&semibold())));
        Self::of(ctx.theme())
    }
    /// Paleta de un tema con el color de acento elegido en Ajustes.
    pub fn of(theme: egui::Theme) -> Self {
        let dark = theme == egui::Theme::Dark;
        let mut t = if dark { Self::dark() } else { Self::light() };
        let accent = accent();
        if accent != Accent::default() {
            t.with_accent(accent.color(dark), dark);
        }
        if glass() {
