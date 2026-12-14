//! Tarjeta con cabecera y cuerpo.
use super::text::selectable;
use crate::theme::*;
use gpui::{prelude::*, *};

pub fn card(
    title: &'static str,
    description: &'static str,
    body: impl IntoElement,
    cx: &App,
) -> Div {
    let t = cx.theme().tokens;
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .rounded(u(RADIUS_LG))
        .bg(t.surface)
        .border_1()
        .border_color(t.border)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(u(3.))
                .px(u(18.))
                .py(u(14.))
                .border_b_1()
                .border_color(t.border)
                .child(
                    selectable(format!("card-{title}"), crate::i18n::t(title), cx)
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(
                    selectable(format!("desc-{title}"), crate::i18n::t(description), cx)
                        .text_size(u(FONT_SM))
                        .text_color(t.text_dim),
                ),
        )
        .child(div().p(u(18.)).child(body))
}
