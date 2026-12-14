//! Etiqueta y ayuda de un control.
use super::{Icon, icon, text::selectable};
use crate::theme::*;
use gpui::{prelude::*, *};

pub fn field(
    label: &'static str,
    control: impl IntoElement,
    hint: &'static str,
    error: bool,
    cx: &App,
) -> Div {
    let t = cx.theme().tokens;
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(u(7.))
        .child(
            selectable(label, crate::i18n::t(label), cx)
                .text_size(u(FONT_XS))
                .line_height(u(14.))
                .font_weight(FontWeight::BOLD)
                .text_color(if error { t.error } else { t.text_dim }),
        )
        .child(div().flex().min_w_0().child(control))
        .when(!hint.is_empty(), |d| {
            d.child(
                div()
                    .flex()
                    .gap(u(4.))
                    .text_size(u(FONT_XS))
                    .line_height(u(15.))
                    .text_color(if error { t.error } else { t.text_faint })
                    .when(error, |d| d.child(icon(Icon::AlertCircle, 14., t.error)))
                    .child(
                        selectable(format!("hint-{label}"), crate::i18n::t(hint), cx)
                            .min_w_0()
                            .flex_1(),
                    ),
            )
        })
}
