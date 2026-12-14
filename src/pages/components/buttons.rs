//! Acciones de la galería.
use super::{ComponentsAnchor, ComponentsPage, Dialog, column, pair, row};
use crate::theme::u;
use crate::ui::{
    Icon,
    alert::Tone,
    button::{Button, ICON_BUTTON, icon_button, icon_button_filled},
    toast,
};
use gpui::{prelude::*, *};

impl ComponentsPage {
    pub(super) fn buttons(&self, cx: &Context<Self>) -> Div {
        let variants = column()
            .child(
                row()
                    .child(
                        Button::new("primary", "components.buttons.primary")
                            .primary()
                            .on_click(|_, _, cx| {
                                toast::push(
                                    cx,
                                    Tone::Ok,
                                    "components.buttons.action",
                                    "components.buttons.saved",
                                )
                            }),
                    )
                    .child(
                        Button::new("secondary", "components.buttons.secondary")
                            .secondary()
                            .on_click(
                                cx.listener(|this, _, w, cx| this.open(Dialog::Details, w, cx)),
                            ),
                    ),
            )
            .child(
                row()
                    .child(
                        Button::new("ghost", "components.buttons.ghost")
                            .ghost()
                            .on_click(|_, _, cx| {
                                toast::push(
                                    cx,
                                    Tone::Info,
                                    "components.buttons.ghost",
                                    "components.buttons.transparent",
                                )
                            }),
                    )
                    .child(
                        Button::new("danger", "components.buttons.danger")
                            .danger()
                            .on_click(
                                cx.listener(|this, _, w, cx| this.open(Dialog::Delete, w, cx)),
                            ),
                    )
                    .child(Button::new("warning", "common.warning").warning().on_click(
                        |_, _, cx| {
                            toast::push(
                                cx,
                                Tone::Warning,
                                "common.warning",
                                "components.buttons.pending",
                            )
                        },
                    )),
            )
            .child(row().child(Button::new("disabled", "components.buttons.disabled").disabled()));
        let icons = column()
            .child(
                row()
                    .child(
                        Button::new("new", "components.buttons.new")
                            .primary()
                            .icon(Icon::Add)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.tags = [true, true];
                                cx.notify();
                                toast::push(
                                    cx,
                                    Tone::Ok,
                                    "components.buttons.draft",
                                    "components.buttons.restored",
                                );
                            })),
                    )
                    .child(
                        Button::new("export", "components.orders.export")
                            .icon(Icon::Download)
                            .on_click(|_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    crate::i18n::t("components.buttons.csv").into(),
                                ));
                                toast::push(
                                    cx,
                                    Tone::Ok,
                                    "components.buttons.export",
                                    "components.buttons.copied",
                                );
                            }),
                    )
                    .child(
                        Button::new("small", "components.buttons.small")
                            .small()
                            .on_click(|_, _, cx| {
                                toast::push(
                                    cx,
                                    Tone::Info,
                                    "components.buttons.size",
                                    "components.buttons.height",
                                )
                            }),
                    ),
            )
            .child(
                row()
                    .child(
                        icon_button_filled("edit", Icon::Edit, cx).on_click(cx.listener(
                            |this, _, window, cx| {
                                this.targets.scroll_to(
                                    super::Anchor::Components(ComponentsAnchor::Fields),
                                    window,
                                    cx,
                                );
                                window.focus(&this.email.focus_handle(cx), cx);
                            },
                        )),
                    )
                    .child(
                        icon_button("copy", Icon::Copy, cx)
                            .size(u(ICON_BUTTON))
                            .on_click(|_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string("#AR-4821".into()));
                                toast::push(
                                    cx,
                                    Tone::Ok,
                                    "components.buttons.order_copied",
                                    "#AR-4821".to_owned(),
                                );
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
        self.group(ComponentsAnchor::Buttons, cx).child(pair(
            self.card(ComponentsAnchor::Variants, variants, cx),
            self.card(ComponentsAnchor::Icons, icons, cx),
        ))
    }
}
