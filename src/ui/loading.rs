//! Indicadores animados de actividad.
use super::{Icon, icon};
use crate::theme::*;
use gpui::{prelude::*, *};
use std::time::Duration;

pub fn spinner(size: f32, cx: &App) -> impl IntoElement {
    icon(Icon::Spinner, size, cx.theme().tokens.accent).with_animation(
        "spinner",
        Animation::new(Duration::from_secs(1)).repeat(),
        |s, d| s.with_transformation(Transformation::rotate(percentage(d))),
    )
}

pub fn dots(cx: &App) -> impl IntoElement {
    let color = cx.theme().tokens.accent;
    div().flex().gap(u(5.)).children((0..3usize).map(move |i| {
        div().size(u(7.)).rounded_full().bg(color).with_animation(
            ("pulse", i),
            Animation::new(Duration::from_millis(1200)).repeat(),
            move |dot, d| {
                let phase = (d - i as f32 / 3.) * std::f32::consts::TAU;
                dot.opacity(0.65 - 0.35 * phase.cos())
            },
        )
    }))
}
