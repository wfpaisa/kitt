//! Acciones de la galería.
use super::{ComponentsPage, Dialog, column, group, pair, row};
use crate::theme::u;
use crate::ui::{
    Icon,
    alert::Tone,
    button::{Button, ICON_BUTTON, icon_button, icon_button_filled},
    card::card,
    toast,
};
use gpui::{prelude::*, *};

impl ComponentsPage {
    pub(super) fn buttons(&self, cx: &Context<Self>) -> Div {
        let variants = column()
            .child(
                row()
                    .child(
                        Button::new("primary", "Primario")
                            .primary()
                            .on_click(|_, _, cx| {
                                toast::push(cx, Tone::Ok, "Acción principal", "Cambios guardados.")
                            }),
                    )
                    .child(
                        Button::new("secondary", "Secundario").secondary().on_click(
                            cx.listener(|this, _, w, cx| this.open(Dialog::Details, w, cx)),
                        ),
                    ),
            )
            .child(
                row()
                    .child(
                        Button::new("ghost", "Fantasma")
                            .ghost()
                            .on_click(|_, _, cx| {
                                toast::push(cx, Tone::Info, "Fantasma", "Acción sin fondo.")
                            }),
                    )
                    .child(
                        Button::new("danger", "Peligro").danger().on_click(
                            cx.listener(|this, _, w, cx| this.open(Dialog::Delete, w, cx)),
                        ),
                    )
                    .child(
                        Button::new("warning", "Aviso")
                            .warning()
                            .on_click(|_, _, cx| {
                                toast::push(cx, Tone::Warning, "Aviso", "Hay cambios pendientes.")
                            }),
                    ),
            )
            .child(row().child(Button::new("disabled", "Deshabilitado").disabled()));
        let icons = column()
            .child(
                row()
                    .child(
                        Button::new("new", "Nuevo")
                            .primary()
                            .icon(Icon::Add)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.tags = [true, true];
                                cx.notify();
                                toast::push(
                                    cx,
                                    Tone::Ok,
                                    "Nuevo borrador",
                                    "Se restablecieron las etiquetas.",
                                );
                            })),
                    )
                    .child(
                        Button::new("export", "Exportar")
                            .icon(Icon::Download)
                            .on_click(|_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    "Pedido,Cliente,Estado\nAR-4821,Elena Vargas,Pagado".into(),
                                ));
                                toast::push(
                                    cx,
                                    Tone::Ok,
                                    "Exportación CSV",
                                    "Datos copiados al portapapeles.",
                                );
                            }),
                    )
                    .child(Button::new("small", "Sm").small().on_click(|_, _, cx| {
                        toast::push(cx, Tone::Info, "Botón pequeño", "Altura de 32 px.")
                    })),
            )
            .child(
                row()
                    .child(
                        icon_button_filled("edit", Icon::Edit, cx).on_click(cx.listener(
                            |this, _, window, cx| {
                                this.form_anchor.scroll_to(window, cx);
                                window.focus(&this.email.focus_handle(cx), cx);
                            },
                        )),
                    )
                    .child(
                        icon_button("copy", Icon::Copy, cx)
                            .size(u(ICON_BUTTON))
                            .on_click(|_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string("#AR-4821".into()));
                                toast::push(cx, Tone::Ok, "Pedido copiado", "#AR-4821");
                            }),
                    )
                    .child(
                        icon_button("delete", Icon::Delete, cx)
                            .size(u(ICON_BUTTON))
                            .on_click(
                                cx.listener(|this, _, w, cx| this.open(Dialog::Delete, w, cx)),
                            ),
                    ),
            );
        group(
            "Botones",
            "Acciones principales, secundarias y de riesgo.",
            cx,
        )
        .child(pair(
            card("Variantes", "Color y énfasis de cada acción.", variants, cx),
            card(
                "Con ícono y tamaños",
                "Acciones con texto o solo con ícono.",
                icons,
                cx,
            ),
        ))
    }
}
