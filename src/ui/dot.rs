//! Indicador de estado superpuesto a un control.
use super::alert::Tone;
use crate::theme::*;
use gpui::{prelude::*, *};

pub fn with_dot(content: impl IntoElement, tone: Tone, cx: &App) -> Div {
    let t = cx.theme().tokens;
    let color = match tone {
        Tone::Info => t.accent,
        _ => tone.style(t).1,
    };
    div().relative().child(content).child(
        div()
            .absolute()
            .top(u(-7.))
            .right(u(-7.))
            .size(u(16.))
            .rounded_full()
            .bg(color.opacity(0.2))
            .flex()
            .items_center()
            .justify_center()
            .child(div().size(u(8.)).rounded_full().bg(color)),
    )
}
