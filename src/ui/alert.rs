//! Tonos compartidos por avisos y notificaciones.
use super::{Icon, icon, text::selectable};
use crate::theme::*;
use gpui::{prelude::*, *};

#[derive(Clone, Copy)]
pub enum Tone {
    Info,
    Ok,
    Warning,
    Error,
}

impl Tone {
    pub(super) fn style(self, t: Tokens) -> (Icon, Rgba, Rgba) {
        match self {
            Self::Info => (Icon::Info, t.accent_ink, t.accent_soft),
            Self::Ok => (Icon::Success, t.ok, t.ok_soft),
            Self::Warning => (Icon::Warning, t.warning, t.warning_soft),
            Self::Error => (Icon::CancelCircle, t.error, t.error_soft),
        }
    }
}

pub fn alert(tone: Tone, title: &'static str, text: &'static str, cx: &App) -> Div {
    let (glyph, ink, bg) = tone.style(cx.theme().tokens);
    div()
        .flex()
        .items_start()
        .gap(u(10.))
        .p(u(12.))
        .rounded(u(RADIUS_LG))
        .bg(bg)
        .border_1()
        .border_color(ink.opacity(0.22))
        .text_color(ink)
        .text_size(u(FONT_SM))
        .child(icon(glyph, 18., ink))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_wrap()
                .gap_x(u(5.))
                .child(
                    selectable(title, crate::i18n::t(title), cx).font_weight(FontWeight::SEMIBOLD),
                )
                .child(selectable(
                    format!("alert-{title}"),
                    crate::i18n::t(text),
                    cx,
                )),
        )
}
