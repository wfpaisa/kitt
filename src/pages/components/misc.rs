//! Ejemplos de progreso, identidad, ayuda y acordeón.
use super::{ComponentsAnchor, ComponentsPage, Dialog, column, pair, row};
use crate::{
    theme::*,
    ui::{
        Icon, accordion::accordion, alert::Tone, breadcrumbs::breadcrumbs, button::Button,
        button::icon_button, dot::with_dot, loading, progress::progress, text::selectable,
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
                    .child(selectable("customer", "Elena Vargas", cx).heading(FONT_BODY, 18., cx))
                    .child(
                        selectable("address", "elena@empresa.com", cx)
                            .text_color(t.text_dim)
                            .body(FONT_SM, 18., cx),
                    ),
            );
        let tip = row().child(
            icon_button("order-info", Icon::Info, cx)
                .tooltip(|_, cx| cx.new(|_| Tooltip("components.misc.details")).into())
                .on_click(cx.listener(|this, _, w, cx| this.open(Dialog::Details, w, cx))),
        );
        let activity = row()
            .gap(u(16.))
            .child(loading::spinner(28., cx))
            .child(loading::dots(cx))
            .child(
                selectable("loading", crate::i18n::t("loading.label"), cx)
                    .text_color(t.text_dim)
                    .body(FONT_BODY, 18., cx),
            );
        let dots = row().gap(u(16.)).children(
            [
                ("dots.ok", Tone::Ok),
                ("dots.warning", Tone::Warning),
                ("common.error", Tone::Error),
            ]
            .map(|(label, tone)| with_dot(Button::new(label, label).secondary(), tone, cx)),
        );
        let labels = super::PATH.map(crate::i18n::t);
        let path = row()
            .justify_between()
            .child(breadcrumbs(
                "folders",
                &labels[..self.depth],
                cx.processor(|s, i: usize, _, cx| {
                    s.depth = i + 1;
                    cx.notify()
                }),
                cx,
            ))
            .child(
                icon_button("reset-path", Icon::Refresh, cx)
                    .tooltip(|_, cx| cx.new(|_| Tooltip("breadcrumbs.reset")).into())
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.depth = super::PATH.len();
                        cx.notify()
                    })),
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
            .child(pair(
                self.card(ComponentsAnchor::Loading, activity, cx),
                self.card(ComponentsAnchor::Dots, dots, cx),
            ))
            .child(pair(
                self.card(ComponentsAnchor::Breadcrumbs, path, cx),
                self.card(
                    ComponentsAnchor::Actions,
                    row().child(self.actions.clone()),
                    cx,
                ),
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
