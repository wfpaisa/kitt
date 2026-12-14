//! Celdas, cabecera y filas de la tabla.

use super::{
    ListPage,
    data::{ROW_HEIGHT, row_color, row_text},
};
use crate::{
    theme::*,
    ui::{icon, icons, text::selectable},
};
use gpui::{prelude::*, *};

pub fn swatch(i: usize, side: f32, radius: f32) -> Div {
    let [r, g, b] = row_color(i);
    div()
        .flex_none()
        .size(px(side))
        .rounded(px(radius))
        .bg(rgb(u32::from_be_bytes([0, r, g, b])))
}

fn cell(width: f32) -> Div {
    div().flex_none().w(px(width)).flex().items_center()
}

pub fn header(t: Tokens) -> Div {
    div()
        .flex()
        .items_center()
        .flex_none()
        .h(px(TABLE_HEADER))
        .px(px(16.))
        .bg(t.surface_alt)
        .rounded_tl(px(RADIUS_LG))
        .rounded_tr(px(RADIUS_LG))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.text_dim)
        .text_size(px(FONT_XS))
        .child(cell(38.))
        .child(cell(56.).child("#"))
        .child(cell(72.).child("COLOR"))
        .child(cell(106.).child("FILA"))
        .child("PALABRAS")
}

fn check(selected: bool, t: Tokens) -> Div {
    div()
        .size(px(16.))
        .rounded_full()
        .border_1()
        .border_color(t.border_strong)
        .when(selected, |d| {
            d.border_color(t.accent)
                .bg(t.accent)
                .text_color(white())
                .flex()
                .items_center()
                .justify_center()
                .child(icon(icons::CHECK, 12.))
        })
}

impl ListPage {
    pub(super) fn row(&self, i: usize, cx: &Context<Self>) -> Stateful<Div> {
        let t = cx.theme().tokens;
        let selected = self.selected.contains(&i);
        let text = row_text(i);
        let (label, words) = text.split_once(" · ").unwrap();
        let (chip, rest) = words.split_once(' ').unwrap();
        div()
            .id(i)
            .flex()
            .items_center()
            .w_full()
            .h(px(ROW_HEIGHT))
            .px(px(16.))
            .border_b_1()
            .border_color(t.border)
            .cursor_pointer()
            .when(selected, |d| d.bg(t.accent_soft))
            .hover(move |d| d.bg(t.hover))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_row(i, cx)))
            .child(cell(38.).child(check(selected, t)))
            .child(
                cell(56.)
                    .font_family(FONT_MONO)
                    .text_color(t.text_faint)
                    .text_size(px(FONT_SM))
                    .child(selectable(("num", i), i.to_string(), cx)),
            )
            .child(cell(72.).child(swatch(i, 16., 4.)))
            .child(cell(106.).text_color(t.text_dim).child(selectable(
                ("label", i),
                label.to_owned(),
                cx,
            )))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .flex_none()
                            .bg(t.surface_alt)
                            .rounded(px(RADIUS_SM))
                            .px(px(7.))
                            .py(px(1.))
                            .text_size(px(FONT_XS))
                            .child(selectable(("chip", i), chip.to_owned(), cx)),
                    )
                    .child(
                        selectable(("rest", i), rest.to_owned(), cx)
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    ),
            )
    }
}
