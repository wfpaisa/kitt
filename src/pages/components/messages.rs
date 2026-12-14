//! Avisos, notificaciones y diálogos de ejemplo.
use super::{ComponentsPage, Dialog, column, group, pair, row};
use crate::ui::{
    alert::{Tone, alert},
    button::Button,
    card::card,
    dialog::dialog,
    toast,
};
use gpui::{prelude::*, *};

impl ComponentsPage {
    pub(super) fn messages(&self, cx: &Context<Self>) -> Div {
        let alerts = column()
            .child(alert(
                Tone::Info,
                "Sincronización programada",
                "Los datos se actualizarán esta noche a las 03:00.",
                cx,
            ))
            .child(alert(
                Tone::Ok,
                "Todo correcto",
                "El informe se exportó sin incidencias.",
                cx,
            ))
            .child(alert(
                Tone::Warning,
                "Cuota al 74 %",
                "Quedan 258 mil eventos este mes.",
                cx,
            ))
            .child(alert(
                Tone::Error,
                "Pago rechazado",
                "Revisa el método de pago del cliente.",
                cx,
            ));
        let notices = row().children(
            [
                (
                    "Éxito",
                    Tone::Ok,
                    "Cambios guardados",
                    "El informe se actualizó correctamente.",
                ),
                (
                    "Info",
                    Tone::Info,
                    "Sincronización en curso",
                    "Terminará en menos de un minuto.",
                ),
                (
                    "Aviso",
                    Tone::Warning,
                    "Cuota casi agotada",
                    "Quedan 258 mil eventos este mes.",
                ),
                (
                    "Error",
                    Tone::Error,
                    "No se pudo exportar",
                    "Revisa la conexión e inténtalo de nuevo.",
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
                Button::new("open-dialog", "Abrir")
                    .primary()
                    .on_click(cx.listener(|this, _, w, cx| this.open(Dialog::Details, w, cx))),
            )
            .child(
                Button::new("open-delete", "Borrar…")
                    .on_click(cx.listener(|this, _, w, cx| this.open(Dialog::Delete, w, cx))),
            );
        group(
            "Mensajes",
            "Avisos fijos, notificaciones y confirmaciones.",
            cx,
        )
        .child(card(
            "Avisos",
            "Mensajes de estado dentro del contenido.",
            alerts,
            cx,
        ))
        .child(pair(
            card(
                "Toast",
                "Cierra el aviso o espera cuatro segundos.",
                notices,
                cx,
            ),
            card("Diálogo", "Pulsa Escape para volver.", dialogs, cx),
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
                "Pedido #AR-4821",
                "Creado el 12 de marzo · Elena Vargas",
                "El pago de los tres artículos está confirmado y el envío sale mañana.",
                Button::new("accept", "Aceptar").primary(),
            ),
            Dialog::Delete => (
                "¿Borrar las etiquetas del borrador?",
                "Borrador de ejemplo · 2 etiquetas",
                "Se quitarán las etiquetas del borrador de ejemplo. Puedes restablecerlas en el formulario.",
                Button::new("confirm-delete", "Borrar").danger(),
            ),
        };
        let actions = row()
            .child(
                Button::new("cancel", "Volver")
                    .on_click(cx.listener(|this, _, w, cx| this.close(w, cx))),
            )
            .child(confirm.on_click(cx.listener(move |this, _, w, cx| {
                if matches!(kind, Dialog::Delete) {
                    this.tags = [false, false];
                    toast::push(
                        cx,
                        Tone::Ok,
                        "Etiquetas eliminadas",
                        "Se quitaron las etiquetas del ejemplo.",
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
