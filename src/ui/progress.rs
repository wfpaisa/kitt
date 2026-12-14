//! Progreso con valor porcentual.
use super::text::selectable;
use crate::theme::*;
use gpui::{prelude::*, *};

pub fn progress(label: &'static str, percent: u8, cx: &App) -> Div {
    let t = cx.theme().tokens;
    let percent = percent.min(100);
    div()
        .flex()
        .flex_col()
        .gap(u(8.))
        .text_size(u(FONT_SM))
        .child(
            div()
                .flex()
                .justify_between()
                .child(selectable(label, crate::i18n::t(label), cx))
                .child(
                    selectable(
                        format!("pct-{label}"),
                        crate::i18n::t("common.percent").replacen("{}", &percent.to_string(), 1),
                        cx,
                    )
                    .text_color(t.text_dim),
                ),
        )
        .child(
            div().h(u(6.)).rounded_full().bg(t.surface_alt).child(
                div()
                    .h_full()
                    .w(relative(percent as f32 / 100.))
                    .rounded_full()
                    .bg(t.accent),
            ),
        )
}
