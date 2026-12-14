//! Página de la lista: barra de herramientas y tabla virtualizada de 10.000 filas.

pub mod data;
mod table;

use crate::{
    theme::*,
    ui::text::{TextSelection, selectable},
};
use data::{COLOR_NAMES, ROWS};
use gpui::{prelude::*, *};
use std::collections::HashSet;

#[derive(Default)]
pub struct ListPage {
    clicks: usize,
    selected: HashSet<usize>,
    scroll: UniformListScrollHandle,
}

impl ListPage {
    pub fn selected_count(&self) -> usize {
        self.selected.len()
    }
    pub fn scroll_handle(&self) -> UniformListScrollHandle {
        self.scroll.clone()
    }
    fn toggle_row(&mut self, i: usize, cx: &mut Context<Self>) {
        // Arrastrar sobre el texto lo selecciona; no marca la fila.
        if TextSelection::has_selection(cx) {
            return;
        }
        if !self.selected.remove(&i) {
            self.selected.insert(i);
        }
        cx.notify();
    }

    fn toolbar(&self, cx: &Context<Self>) -> Div {
        let t = cx.theme().tokens;
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(8.))
            .flex_none()
            .child(
                div()
                    .id("clicks")
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .h(px(CONTROL))
                    .px(px(12.))
                    .gap(px(4.))
                    .rounded(px(RADIUS_MD))
                    .bg(t.surface_alt)
                    .border_1()
                    .border_color(t.border_strong)
                    .font_weight(FontWeight::SEMIBOLD)
                    .hover(move |d| d.bg(t.hover))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.clicks += 1;
                        cx.notify();
                    }))
                    .child("Clics:")
                    .child(div().font_family(FONT_MONO).child(self.clicks.to_string())),
            )
            .children(COLOR_NAMES.into_iter().enumerate().map(|(i, name)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .h(px(CONTROL))
                    .px(px(3.))
                    .text_size(px(FONT_SM))
                    .text_color(t.text_dim)
                    .child(table::swatch(i, 12., 3.))
                    .child(selectable(("color", i), name, cx))
            }))
    }
}

impl Render for ListPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().tokens;
        let list = uniform_list(
            "rows",
            ROWS,
            cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                range.map(|i| this.row(i, cx)).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .flex_1()
        .min_h_0();
        let footer = div()
            .flex()
            .items_center()
            .h(px(40.))
            .flex_none()
            .border_t_1()
            .border_color(t.border)
            .px(px(16.))
            .text_size(px(FONT_SM))
            .text_color(t.text_dim)
            .child(selectable("footer", "Mostrando 1–10.000 de 10.000", cx));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .px(px(20.))
            .pt(px(12.))
            .pb(px(16.))
            .gap(px(16.))
            .child(self.toolbar(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .bg(t.surface)
                    .border_1()
                    .border_color(t.border)
                    .rounded(px(RADIUS_LG))
                    .overflow_hidden()
                    .child(table::header(t))
                    .child(list)
                    .child(footer),
            )
    }
}
