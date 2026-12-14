use crate::theme::FONT_ICONS;
use gpui::{prelude::*, *};

/// Glifo de HugeIcons (ver [`super::icons`]) del tamaño dado.
pub fn icon(glyph: &'static str, size: f32) -> Div {
    div()
        .font_family(FONT_ICONS)
        .font_weight(FontWeight::NORMAL)
        .text_size(px(size))
        .line_height(px(size))
        .child(glyph)
}

/// Cruz del botón cerrar dibujada con trazos, como el `window-close` de GNOME:
/// fina, de puntas redondas y centrada. Toma el color del texto del padre.
pub fn close_glyph(size: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let color = window.text_style().color;
            let c = bounds.center();
            let h = px(size * 0.36);
            let mut path = PathBuilder::stroke(px(1.5));
            if let PathStyle::Stroke(options) = &mut path.style {
                options.line_cap = LineCap::Round;
            }
            path.move_to(point(c.x - h, c.y - h));
            path.line_to(point(c.x + h, c.y + h));
            path.move_to(point(c.x + h, c.y - h));
            path.line_to(point(c.x - h, c.y + h));
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(size))
}
