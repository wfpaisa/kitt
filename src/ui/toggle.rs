//! Casilla, opción exclusiva e interruptor.
use super::{Icon, icon, motion};
use crate::theme::*;
use gpui::{prelude::*, *};

fn choice(label: &'static str, indicator: impl IntoElement, cx: &App) -> Div {
    let t = cx.theme().tokens;
    div()
        .flex()
        .items_center()
        .gap(u(10.))
        .cursor_pointer()
        .text_color(t.text_dim)
        .text_size(u(14.))
        .hover(move |s| s.text_color(t.text))
        .child(indicator)
        .child(crate::i18n::t(label))
}

/// Caja de una casilla o un radio como la nativa de planer (`accent-color`):
/// anillo gris de 1,5 px sobre el campo hundido; marcada, todo del acento.
fn mark(checked: bool, cx: &App) -> Div {
    let t = cx.theme().tokens;
    let ring = if cx.theme().is_light() {
        rgba(0x1b1b1b66)
    } else {
        rgba(0xffffff40)
    };
    let mut d = div()
        .flex_none()
        .size(u(18.))
        .flex()
        .items_center()
        .justify_center()
        .border_color(if checked { t.accent } else { ring })
        .bg(if checked { t.accent } else { t.field });
    d.style().border_widths = EdgesRefinement {
        top: Some(u(1.5).into()),
        right: Some(u(1.5).into()),
        bottom: Some(u(1.5).into()),
        left: Some(u(1.5).into()),
    };
    d
}

pub fn checkbox(
    label: &'static str,
    checked: bool,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    // La marca entra creciendo con un rebote corto.
    let mark = mark(checked, cx).rounded(u(4.)).when(checked, |d| {
        d.child(
            div()
                .child(icon(Icon::Tick, 14., white().into()))
                .with_spring(
                    SharedString::from(format!("tick-{label}")),
                    motion::pop().to(1.).from(0.),
                    |d, p| d.opacity(p.clamp(0., 1.)).size(u(14. * p.max(0.))),
                ),
        )
    });
    choice(label, mark, cx).id(label).on_click(click)
}

pub fn radio(
    label: &'static str,
    checked: bool,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    // Marcado: disco del acento con un punto blanco al centro.
    let mark = mark(checked, cx).rounded_full().when(checked, |d| {
        d.child(div().size(u(7.)).rounded_full().bg(white()))
    });
    choice(label, mark, cx).id(label).on_click(click)
}

pub fn switch(
    id: &'static str,
    label: &'static str,
    on: bool,
    enabled: bool,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let t = cx.theme().tokens;
    let track = div()
        .flex_none()
        .w(u(46.))
        .h(u(26.))
        .flex()
        .items_center()
        .px(u(4.))
        .rounded_full()
        // Sin borde: con uno translúcido el riel apagado parecía más chico que
        // el encendido. El relleno marca el mismo contorno en los dos estados.
        .with_spring(
            SharedString::from(format!("switch-{id}")),
            motion::firm().to(if on { 1. } else { 0. }),
            move |track, p| {
                // La bolita recorre 20 px (46 de riel, 4 de margen a cada lado y
                // 18 de bolita) y el riel pasa del gris al acento.
                track.bg(motion::mix(t.border_strong, t.accent, p)).child(
                    div()
                        .ml(u(20. * p.clamp(0., 1.)))
                        .size(u(18.))
                        .rounded_full()
                        .bg(white())
                        .shadow(vec![
                            BoxShadow::new(px(0.), px(1.), black().opacity(0.25))
                                .blur_radius(px(2.)),
                        ]),
                )
            },
        );
    let control = if label.is_empty() {
        div().id(id).child(track)
    } else {
        choice(label, track, cx).id(id)
    };
    if enabled {
        control.cursor_pointer().on_click(click)
    } else {
        control.opacity(0.45).cursor_default()
    }
}
