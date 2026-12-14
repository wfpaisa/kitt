//! Ruta navegable con los niveles intermedios abreviados.
use super::{Icon, icon, text::selectable};
use crate::theme::*;
use gpui::{prelude::*, *};
use std::rc::Rc;

pub fn breadcrumbs(
    id: &'static str,
    items: &[&'static str],
    on_select: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let t = cx.theme().tokens;
    let select = Rc::new(on_select);
    let mut row = div()
        .flex()
        .items_center()
        .gap(u(4.))
        .body(FONT_BODY, 18., cx);
    for (i, &label) in items.iter().enumerate() {
        if items.len() >= 5 && i > 1 && i < items.len() - 2 {
            continue;
        }
        if i > 0 {
            row = row.child(icon(Icon::ArrowRight, 12., t.text_faint));
        }
        if i + 1 == items.len() {
            row = row.child(
                selectable(id, label, cx)
                    .heading(FONT_BODY, 18., cx)
                    .text_color(t.text),
            );
        } else if items.len() >= 5 && i == 1 {
            row = row.child("…");
        } else {
            let select = select.clone();
            row = row.child(
                div()
                    .id((id, i))
                    .text_color(t.text_dim)
                    .cursor_pointer()
                    .rounded(u(RADIUS_SM))
                    .px(u(6.))
                    .hover(move |d| d.text_color(t.text).bg(t.hover))
                    .child(label)
                    .on_click(move |_, w, cx| select(i, w, cx)),
            );
        }
    }
    row
}
