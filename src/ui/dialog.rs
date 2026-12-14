//! Diálogo modal centrado en la ventana completa.
//!
//! GPUI no desenfoca lo que queda detrás de un elemento (no hay `backdrop-filter`):
//! el fondo se oscurece lo bastante para que la página se lea como apagada.
use super::{Icon, icon, motion, text::selectable};
use crate::{
    theme::*,
    window::{PanelArea, panel_area},
};
use gpui::{prelude::*, *};
use std::rc::Rc;

/// Radio de la tarjeta del diálogo, más redondo que las tarjetas de la página.
const RADIUS_DIALOG: f32 = 20.0;
const PAD: f32 = 24.0;

#[allow(clippy::too_many_arguments)]
pub fn dialog(
    title: &'static str,
    subtitle: &'static str,
    text: &'static str,
    footer: impl IntoElement,
    focus: &FocusHandle,
    close: impl Fn(&mut Window, &mut App) + 'static,
    window: &Window,
    cx: &App,
) -> Deferred {
    let theme = cx.theme();
    let t = theme.tokens;
    // Solo el panel: el margen de la sombra y las esquinas quedan fuera.
    let PanelArea { bounds, corners } = panel_area(window);
    let close = Rc::new(close);
    let escape = close.clone();
    let backdrop = close.clone();
    // Más oscuro en modo oscuro: sin desenfoque, es lo que aparta la página.
    let scrim = black().opacity(if theme.is_light() { 0.35 } else { 0.62 });
    let close_button = div()
        .id("dialog-close")
        .group("dialog-close")
        .flex_none()
        .size(u(34.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(t.border_strong)
        .bg(t.surface_alt)
        .cursor_pointer()
        .hover(move |d| d.bg(t.hover))
        .child(
            icon(Icon::Close, ICON, t.text_dim)
                .group_hover("dialog-close", move |s| s.text_color(t.text)),
        )
        .on_click(move |_, w, cx| close(w, cx));
    let head = div()
        .flex()
        .items_start()
        .justify_between()
        .gap(u(16.))
        .px(u(PAD))
        .pt(u(PAD))
        .pb(u(20.))
        .border_b_1()
        .border_color(t.border)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(u(6.))
                .min_w_0()
                .child(
                    selectable("dialog-title", crate::i18n::t(title), cx).heading(FONT_LG, 24., cx),
                )
                .when(!subtitle.is_empty(), |d| {
                    d.child(
                        selectable("dialog-subtitle", crate::i18n::t(subtitle), cx)
                            .body(FONT_SM, 18., cx)
                            .text_color(t.text_dim),
                    )
                }),
        )
        .child(close_button);
    let card = div()
        .id("dialog-card")
        .flex()
        .flex_col()
        .w(u(460.))
        .bg(t.surface)
        .rounded(u(RADIUS_DIALOG))
        .border_1()
        .border_color(t.border_strong)
        .shadow(vec![
            BoxShadow::new(px(0.), px(24.), black().opacity(0.45))
                .blur_radius(px(48.))
                .spread_radius(px(-12.)),
        ])
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(head)
        .child(
            div()
                .px(u(PAD))
                .py(u(22.))
                .body(FONT_BODY, 21., cx)
                .text_color(t.text_dim)
                .child(selectable("dialog-text", crate::i18n::t(text), cx)),
        )
        .child(
            div()
                .flex()
                .justify_end()
                .gap(u(10.))
                .px(u(PAD))
                .py(u(18.))
                .border_t_1()
                .border_color(t.border)
                .child(footer),
        );
    let layer = div()
        .id("dialog")
        .flex_none()
        .track_focus(focus)
        .occlude()
        .w(bounds.size.width)
        .h(bounds.size.height)
        .rounded_tl(corners.top_left)
        .rounded_tr(corners.top_right)
        .rounded_bl(corners.bottom_left)
        .rounded_br(corners.bottom_right)
        .flex()
        .items_center()
        .justify_center()
        .on_scroll(|_, _, cx| cx.stop_propagation())
        .on_key_down(move |e, window, cx| {
            // Tab no debe enfocar los selectores detrás del diálogo.
            if e.keystroke.key == "tab" {
                cx.stop_propagation();
            } else if e.keystroke.key == "escape" {
                escape(window, cx);
                cx.stop_propagation();
            }
        })
        .on_click(move |_, w, cx| backdrop(w, cx))
        // La tarjeta sube 12 px mientras aparece.
        .child(
            card.with_animation("dialog-card-enter", motion::enter(240), |card, d| {
                card.opacity(d).relative().top(u(12. * (1. - d)))
            }),
        )
        // El fondo oscuro se funde, un poco más rápido que la tarjeta.
        .with_animation("dialog-enter", motion::enter(180), move |layer, d| {
            layer.bg(scrim.opacity(d))
        });
    deferred(anchored().position(bounds.origin).child(layer)).with_priority(2)
}
