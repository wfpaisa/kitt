//! Botones de solo ícono.

use crate::theme::*;
use gpui::{prelude::*, *};

/// Botón cuadrado transparente que se marca al pasar el mouse.
pub fn icon_button(id: impl Into<ElementId>, content: impl IntoElement, cx: &App) -> Stateful<Div> {
    let t = cx.theme().tokens;
    div()
        .id(id)
        .size(px(CONTROL))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_MD))
        .text_color(t.text_dim)
        .cursor_pointer()
        .hover(move |d| d.bg(t.hover).text_color(t.text))
        .child(content)
}

/// Botón redondo de la barra de título (minimizar, maximizar, cerrar), como los
/// de GNOME: un círculo dentro de un área de clic más grande que lo rodea.
/// Con `danger` se pone rojo al pasar el mouse.
pub fn caption_button(
    id: &'static str,
    content: impl IntoElement,
    danger: bool,
    cx: &App,
) -> Stateful<Div> {
    let t = cx.theme().tokens;
    div()
        .id(id)
        .group(id)
        .size(px(CAPTION_HIT))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .child(
            div()
                .size(px(CAPTION_DOT))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(t.surface_alt)
                .text_color(t.text_dim)
                .group_hover(id, move |d| {
                    if danger {
                        d.bg(t.error_soft).text_color(t.error)
                    } else {
                        d.bg(t.hover).text_color(t.text)
                    }
                })
                .child(content),
        )
}
