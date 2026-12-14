//! Barra de título: zona para arrastrar, cambio de tema y botones de la ventana.

use crate::{
    theme::*,
    ui::{
        Icon,
        button::{caption_button, icon_button},
    },
};
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc};

/// Punto donde empezó un clic en la barra; la ventana se mueve al arrastrar 3 px.
#[derive(Clone, Default)]
pub struct DragState(Rc<Cell<Option<Point<Pixels>>>>);

pub fn titlebar(
    title: &'static str,
    subtitle: Option<&'static str>,
    drag: &DragState,
    window: &Window,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let t = theme.tokens;
    let theme_glyph = if theme.is_light() {
        Icon::Moon
    } else {
        Icon::Sun
    };
    let zoom_glyph = if window.is_maximized() {
        Icon::Restore
    } else {
        Icon::Square
    };
    div()
        .flex()
        .items_center()
        .gap(u(10.))
        .h(u(TOPBAR))
        .flex_none()
        .pl(u(20.))
        // Como el headerbar de GNOME: 6 px entre los botones y el borde.
        .pr(u(CAPTION_EDGE))
        .child(
            drag_area(drag)
                .child(
                    div()
                        .text_size(u(FONT_LG))
                        .line_height(u(22.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .when_some(subtitle, |d, subtitle| {
                    d.child(
                        div()
                            .text_size(u(FONT_SM))
                            .text_color(t.text_dim)
                            .child(subtitle),
                    )
                }),
        )
        .child(
            icon_button("theme", theme_glyph, cx).on_click(|_, window, cx| {
                Theme::toggle(cx);
                window.refresh();
            }),
        )
        .child(div().w(u(1.)).h(u(20.)).bg(t.border_strong).ml(u(3.)))
        // Los botones van pegados: el espacio entre círculos lo da su área de clic.
        .child(
            div()
                .flex()
                .items_center()
                .child(
                    caption_button("minimize", Icon::Minus, false, cx)
                        .on_click(|_, window, _| window.minimize_window()),
                )
                .child(
                    caption_button("zoom", zoom_glyph, false, cx)
                        .on_click(|_, window, _| window.zoom_window()),
                )
                .child(
                    caption_button("close", Icon::Close, true, cx)
                        .on_click(|_, window, _| window.remove_window()),
                ),
        )
}

/// Zona que mueve la ventana al arrastrar y la maximiza con doble clic.
fn drag_area(drag: &DragState) -> Div {
    let (down, up, motion) = (drag.clone(), drag.clone(), drag.clone());
    div()
        .flex_1()
        .h_full()
        .flex()
        .flex_col()
        .justify_center()
        .on_mouse_down(MouseButton::Left, move |event, window, _| {
            down.0
                .set((event.click_count == 1).then_some(event.position));
            if event.click_count == 2 {
                window.zoom_window();
            }
        })
        .on_mouse_up(MouseButton::Left, move |_, _, _| up.0.set(None))
        .on_mouse_move(move |event, window, _| {
            if event.pressed_button != Some(MouseButton::Left) {
                motion.0.set(None);
            } else if let Some(origin) = motion.0.get() {
                let delta = event.position - origin;
                if delta.x.abs().max(delta.y.abs()) >= px(3.) {
                    motion.0.set(None);
                    window.start_window_move();
                }
            }
        })
}
