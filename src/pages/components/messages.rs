//! Avisos, notificaciones y diálogos de ejemplo.
use super::{ComponentsAnchor, ComponentsPage, Dialog, column, pair, row};
use crate::ui::{
    alert::{Tone, alert},
    button::Button,
    dialog::dialog,
    toast,
};
use gpui::{prelude::*, *};

impl ComponentsPage {
    pub(super) fn messages(&self, cx: &Context<Self>) -> Div {
        let alerts = column()
            .child(alert(
                Tone::Info,
                "components.messages.sync.title",
                "components.messages.sync.help",
                cx,
            ))
            .child(alert(
                Tone::Ok,
                "components.messages.ok.title",
                "components.messages.ok.help",
                cx,
            ))
            .child(alert(
                Tone::Warning,
                "components.messages.quota.title",
                "components.messages.quota.help",
                cx,
            ))
            .child(alert(
                Tone::Error,
                "components.messages.payment.title",
                "components.messages.payment.help",
                cx,
            ));
        let notices = row().children(
            [
                (
                    "components.messages.success",
                    Tone::Ok,
                    "components.messages.saved",
                    "components.messages.updated",
                ),
                (
                    "components.messages.info",
                    Tone::Info,
                    "components.messages.syncing",
                    "components.messages.soon",
                ),
                (
                    "common.warning",
                    Tone::Warning,
                    "components.messages.low",
                    "components.messages.quota.help",
                ),
                (
                    "common.error",
                    Tone::Error,
                    "components.messages.failed",
                    "components.messages.retry",
                ),
            ]
            .into_iter()
            .map(|(label, tone, title, text)| {
                Button::new(label, label)
                    .on_click(move |_, _, cx| toast::push(cx, tone, title, text))
            }),
        );
        let dialogs = row()
            .child(
                Button::new("open-dialog", "components.messages.open")
                    .primary()
                    .on_click(cx.listener(|this, _, w, cx| this.open(Dialog::Details, w, cx))),
            )
            .child(
                Button::new("open-delete", "components.messages.delete")
                    .on_click(cx.listener(|this, _, w, cx| this.open(Dialog::Delete, w, cx))),
            );
        #[cfg(debug_assertions)]
        let dialogs = dialogs.child(
            Button::new("preview-bridge", "bridge.preview")
                .on_click(cx.listener(|_, _, _, cx| cx.emit(super::PreviewBridge))),
        );
        self.group(ComponentsAnchor::Messages, cx)
            .child(self.card(ComponentsAnchor::Alerts, alerts, cx))
            .child(pair(
                self.card(ComponentsAnchor::Toast, notices, cx),
                self.card(ComponentsAnchor::Dialog, dialogs, cx),
            ))
    }

    pub(super) fn open(&mut self, kind: Dialog, window: &mut Window, cx: &mut Context<Self>) {
        self.previous_focus = window.focused(cx);
        self.dialog = Some(kind);
        window.focus(&self.dialog_focus, cx);
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dialog = None;
        if let Some(focus) = self.previous_focus.take() {
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    pub(super) fn modal(&self, kind: Dialog, window: &Window, cx: &Context<Self>) -> Deferred {
        let (title, subtitle, body, confirm) = match kind {
            Dialog::Details => (
                "components.form.order",
                "components.messages.created",
                "components.messages.shipping",
                Button::new("accept", "components.messages.accept").primary(),
            ),
            Dialog::Delete => (
                "components.messages.confirm",
                "components.messages.example",
                "components.messages.restore",
                Button::new("confirm-delete", "components.messages.remove").danger(),
            ),
        };
        let actions = row()
            .child(
                Button::new("cancel", "components.messages.back")
                    .on_click(cx.listener(|this, _, w, cx| this.close(w, cx))),
            )
            .child(confirm.on_click(cx.listener(move |this, _, w, cx| {
                if matches!(kind, Dialog::Delete) {
                    this.tags = [false, false];
                    toast::push(
                        cx,
                        Tone::Ok,
                        "components.messages.deleted",
                        "components.messages.removed",
                    );
                }
                this.close(w, cx);
            })));
        let close = cx.processor(|this, (), w, cx| this.close(w, cx));
        dialog(
            title,
            subtitle,
            body,
            actions,
            &self.dialog_focus,
            move |w, cx| close((), w, cx),
            window,
            cx,
        )
    }
}
