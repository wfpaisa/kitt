//! Campos y controles de selección.
use super::{ComponentsPage, STATES, column, group, pair, row};
use crate::ui::{
    alert::Tone,
    button::Button,
    card::card,
    chip::{badge, chip, removable},
    field::field,
    motion,
    segmented::segmented,
    toast,
    toggle::{checkbox, radio, switch},
};
use crate::{
    theme::{ActiveTheme, u},
    ui::text::selectable,
};
use gpui::{prelude::*, *};

impl ComponentsPage {
    pub(super) fn form(&self, cx: &Context<Self>) -> Div {
        let select = field("Estado del pedido", self.select.clone(), "", false, cx);
        let choices =
            column()
                .child(row().child(checkbox(
                    "Recordarme",
                    self.remember,
                    cx.listener(|this, _, _, cx| {
                        this.remember = !this.remember;
                        cx.notify();
                    }),
                    cx,
                )))
                .child(
                    row().children(["Mensual", "Anual"].into_iter().enumerate().map(
                        |(i, label)| {
                            radio(
                                label,
                                self.annual == (i == 1),
                                cx.listener(move |this, _, _, cx| {
                                    this.annual = i == 1;
                                    cx.notify();
                                }),
                                cx,
                            )
                        },
                    )),
                )
                .child(switch(
                    "weekly",
                    "Informe semanal",
                    self.weekly,
                    true,
                    cx.listener(|this, _, _, cx| {
                        this.weekly = !this.weekly;
                        cx.notify();
                    }),
                    cx,
                ));
        let period = segmented(
            "period",
            &["Día", "Semana", "Mes", "Año"],
            self.period,
            cx.processor(|this, i, _, cx| {
                this.period = i;
                cx.notify();
            }),
            cx,
        );
        group(
            "Formulario",
            "Entradas, controles de selección y estados.",
            cx,
        )
        .child(
            card(
                "Campos de texto",
                "Edita los valores o selecciona texto para copiarlo.",
                self.fields(cx),
                cx,
            )
            .id("form-fields")
            .anchor_scroll(Some(self.form_anchor.clone())),
        )
        .child(pair(
            card("Select", "Filtra los pedidos por estado.", select, cx),
            card("Selección", "Preferencias de la cuenta.", choices, cx),
        ))
        .child(pair(
            card(
                "Segmentado",
                "Periodo del informe.",
                div().flex().flex_col().gap(u(14.)).child(period).child(
                    // El texto nuevo entra con un fundido corto, subiendo 4 px.
                    div()
                        .text_color(cx.theme().tokens.text_dim)
                        .child(selectable("period-text", PERIOD_TEXT[self.period], cx))
                        .with_animation(
                            ("period-text", self.period),
                            motion::enter(220),
                            |d, p| d.opacity(p).relative().top(u(4. * (1. - p))),
                        ),
                ),
                cx,
            ),
            card(
                "Chips y estados",
                "Activa filtros o quita etiquetas.",
                self.chips(cx),
                cx,
            ),
        ))
    }

    fn fields(&self, cx: &Context<Self>) -> Div {
        let search = div()
            .flex()
            .flex_1()
            .gap(u(8.))
            .child(self.search.clone())
            .child(
                Button::new("find-order", "Buscar")
                    .primary()
                    .on_click(cx.listener(|this, _, _, cx| {
                        let query = this.search.read(cx).value().trim();
                        let found = query
                            .trim_start_matches('#')
                            .eq_ignore_ascii_case("AR-4821")
                            && this.state <= 1;
                        let filter = STATES[this.state].0;
                        if found {
                            toast::push(cx, Tone::Ok, "Pedido #AR-4821", "Elena Vargas · Pagado");
                        } else {
                            toast::push(
                                cx,
                                Tone::Info,
                                "Sin resultados",
                                format!("No hay coincidencias en «{filter}»."),
                            );
                        }
                    })),
            );
        column()
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(u(16.))
                    .child(field(
                        "Correo del cliente",
                        self.email.clone(),
                        "Enviaremos la factura a esta dirección.",
                        false,
                        cx,
                    ))
                    .child(field(
                        "Correo con error",
                        self.invalid.clone(),
                        "Introduce un dominio completo.",
                        true,
                        cx,
                    ))
                    .child(field(
                        "Identificador",
                        self.account.clone(),
                        "Se asigna al crear la cuenta.",
                        false,
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .child(field("Buscar pedido", search, "", false, cx)),
            )
    }

    fn chips(&self, cx: &Context<Self>) -> Div {
        let filters = row().children(["Pagados", "Pendientes"].into_iter().enumerate().map(
            |(i, label)| {
                chip(label, self.filters[i], cx).on_click(cx.listener(move |this, _, _, cx| {
                    this.filters[i] = !this.filters[i];
                    cx.notify();
                }))
            },
        ));
        let tags = row()
            .children(
                ["Bogotá", "Prioridad alta"]
                    .into_iter()
                    .enumerate()
                    .filter(|(i, _)| self.tags[*i])
                    .map(|(i, label)| {
                        removable(
                            label,
                            cx.listener(move |this, _, _, cx| {
                                this.tags[i] = false;
                                cx.notify();
                            }),
                            cx,
                        )
                    }),
            )
            .when(self.tags != [true, true], |d| {
                d.child(
                    Button::new("restore-tags", "Restablecer")
                        .ghost()
                        .small()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.tags = [true, true];
                            cx.notify();
                        })),
                )
            });
        column().child(filters).child(tags).child(
            row()
                .child(badge("Borrador", None, cx))
                .child(badge("En curso", Some(Tone::Info), cx))
                .child(badge("Listo", Some(Tone::Ok), cx))
                .child(badge("Aviso", Some(Tone::Warning), cx))
                .child(badge("Error", Some(Tone::Error), cx)),
        )
    }
}

/// Lo que muestra cada opción del segmentado.
const PERIOD_TEXT: [&str; 4] = [
    "Ventas y visitas de hoy, actualizadas cada cinco minutos.",
    "Los últimos siete días comparados con la semana anterior.",
    "El mes en curso, con la proyección hasta el cierre.",
    "Los doce meses del año, con el total acumulado.",
];
