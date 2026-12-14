//! Ejemplos de progreso, identidad y ayuda.
use super::{ComponentsPage, Dialog, column, group, pair, row};
use crate::{
    theme::*,
    ui::{
        Icon, button::icon_button, card::card, progress::progress, text::selectable,
        tooltip::Tooltip,
    },
};
use gpui::{prelude::*, *};

impl ComponentsPage {
    pub(super) fn misc(&self, cx: &Context<Self>) -> Div {
        let t = cx.theme().tokens;
        let bars = column()
            .child(progress("Eventos del plan", 74, cx))
            .child(progress("Almacenamiento", 31, cx));
        let identity = row()
            .child(
                div()
                    .size(u(40.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(t.accent_soft)
                    .text_color(t.accent_ink)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(selectable("initials", "EV", cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        selectable("customer", "Elena Vargas", cx)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        selectable("address", "elena@empresa.com", cx)
                            .text_color(t.text_dim)
                            .text_size(u(FONT_SM)),
                    ),
            );
        let tip = row().child(
            icon_button("order-info", Icon::Info, cx)
                .tooltip(|_, cx| cx.new(|_| Tooltip("Ver detalles del pedido")).into())
                .on_click(cx.listener(|this, _, w, cx| this.open(Dialog::Details, w, cx))),
        );
        group(
            "Varios",
            "Indicadores, datos de usuario y ayuda contextual.",
            cx,
        )
        .child(pair(
            card("Progreso", "Consumo del plan mensual.", bars, cx),
            card("Identidad", "Cliente del pedido.", identity, cx),
        ))
        .child(pair(
            card(
                "Atajos de teclado",
                "Haz clic en una combinación y pulsa la nueva. Esc cancela.",
                self.shortcut_list(cx),
                cx,
            ),
            card("Tooltip", "Pasa el cursor sobre el ícono.", tip, cx),
        ))
    }
}

impl ComponentsPage {
    /// Una fila por acción: el nombre a la izquierda y su grabador a la derecha.
    fn shortcut_list(&self, cx: &Context<Self>) -> Div {
        let t = cx.theme().tokens;
        div()
            .flex()
            .flex_col()
            .children(
                self.shortcuts
                    .iter()
                    .enumerate()
                    .map(|(i, (name, recorder))| {
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(u(12.))
                            .py(u(8.))
                            .when(i > 0, |d| d.border_t_1().border_color(t.border))
                            .child(selectable(format!("shortcut-{name}"), *name, cx))
                            .child(recorder.clone())
                    }),
            )
    }
}
