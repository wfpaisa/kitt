//! Una opción activa en una fila de pestañas.
use crate::theme::*;
use gpui::{prelude::*, *};
use std::rc::Rc;

pub fn segmented(
    labels: &[&'static str],
    selected: usize,
    choose: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let t = theme.tokens;
    // Riel hundido y opción activa en relieve, como `.tab-list` de la referencia.
    let (active_bg, active_rim) = if theme.is_light() {
        (t.surface, t.border)
    } else {
        (t.hover, t.border_strong)
    };
    let choose = Rc::new(choose);
    div()
        .flex()
        .flex_none()
        .rounded_full()
        .border_1()
        .border_color(t.border)
        .bg(t.field)
        .p(u(4.))
        .children(labels.iter().enumerate().map(|(i, &label)| {
            let choose = choose.clone();
            div()
                .id(label)
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .h(u(30.))
                .px(u(14.))
                .rounded_full()
                .border_1()
                .border_color(Rgba::default())
                .text_size(u(11.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_dim)
                .hover(move |s| s.text_color(t.text))
                .when(i == selected, |d| {
                    d.text_color(t.text)
                        .bg(active_bg)
                        .border_color(active_rim)
                        .shadow(vec![
                            BoxShadow::new(px(0.), px(1.), t.shadow.into()).blur_radius(px(4.)),
                        ])
                })
                .child(label)
                .on_click(move |_, w, cx| choose(i, w, cx))
        }))
}
