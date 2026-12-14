//! Ejemplos de progreso, identidad, ayuda y acordeón.
use super::{ComponentsAnchor, ComponentsPage, Dialog, column, pair, row};
use crate::{
    theme::*,
    ui::{
        Icon, accordion::accordion, button::icon_button, progress::progress, text::selectable,
        tooltip::Tooltip,
    },
};
use gpui::{prelude::*, *};

const FAQ: &[(&str, &str)] = &[
    (
        "components.misc.billing.question",
        "components.misc.billing.answer",
    ),
    (
        "components.misc.change.question",
        "components.misc.change.answer",
    ),
    (
        "components.misc.limit.question",
        "components.misc.limit.answer",
    ),
];

impl ComponentsPage {
    pub(super) fn misc(&self, cx: &Context<Self>) -> Div {
        let t = cx.theme().tokens;
        let bars = column()
            .child(progress("components.misc.events", 74, cx))
            .child(progress("components.misc.storage", 31, cx));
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
                .tooltip(|_, cx| cx.new(|_| Tooltip("components.misc.details")).into())
                .on_click(cx.listener(|this, _, w, cx| this.open(Dialog::Details, w, cx))),
        );
        self.group(ComponentsAnchor::Misc, cx)
            .child(pair(
                self.card(ComponentsAnchor::Progress, bars, cx),
                self.card(ComponentsAnchor::Identity, identity, cx),
            ))
            .child(pair(
                self.card(ComponentsAnchor::Shortcuts, self.shortcut_list(cx), cx),
                self.card(ComponentsAnchor::Tooltip, tip, cx),
            ))
            .child(
                self.card(
                    ComponentsAnchor::Faq,
                    accordion(
                        "faq",
                        FAQ,
                        &(0..FAQ.len())
                            .map(|i| self.faq == Some(i))
                            .collect::<Vec<_>>(),
                        cx.processor(|this, i, _, cx| {
                            this.faq = if this.faq == Some(i) { None } else { Some(i) };
                            cx.notify();
                        }),
                        cx,
                    ),
                    cx,
                ),
            )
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
                            .child(selectable(
                                format!("shortcut-{name}"),
                                crate::i18n::t(name),
                                cx,
                            ))
                            .child(recorder.clone())
                    }),
            )
    }
}
