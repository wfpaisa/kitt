//! Campos y controles de selección.
use super::{ComponentsAnchor, ComponentsPage, STATES, column, pair, row};
use crate::ui::{
    alert::Tone,
    button::Button,
    chip::{badge, chip, removable},
    field::field,
    motion,
    segmented::segmented,
    toast,
    toggle::{checkbox, radio, switch},
};
use crate::{
    theme::{ActiveTheme, TypeStyle, u},
    ui::text::selectable,
};
use gpui::{prelude::*, *};

impl ComponentsPage {
    pub(super) fn form(&self, cx: &Context<Self>) -> Div {
        let delivery = crate::i18n::t("date.delivery").replace("{}", &self.delivery.format());
        let summary = if self.stars == 0 {
            crate::i18n::t("rating.empty").to_string()
        } else {
            crate::i18n::t("rating.summary").replace("{}", &self.stars.to_string())
        };
        let date = column()
            .child(div().w(u(220.)).child(self.date.clone()))
            .child(selectable("delivery", delivery, cx).body(crate::theme::FONT_BODY, 18., cx));
        let rating = column()
            .child(row().child(self.rating.clone()))
            .child(selectable("rating", summary, cx).body(crate::theme::FONT_BODY, 18., cx));
        let select = self.mark(
            ComponentsAnchor::Status,
            field("components.form.status", self.select.clone(), "", false, cx),
            cx,
        );
        let select = column().child(select).child(self.mark(
            ComponentsAnchor::Country,
            field(
                "components.form.country",
                self.country.clone(),
                "",
                false,
                cx,
            ),
            cx,
        ));
        let choices = column()
            .child(self.mark(
                ComponentsAnchor::Remember,
                row().child(checkbox(
                    "components.form.remember",
                    self.remember,
                    cx.listener(|this, _, _, cx| {
                        this.remember = !this.remember;
                        cx.notify();
                    }),
                    cx,
                )),
                cx,
            ))
            .child(
                row().children(
                    ["components.form.monthly", "components.form.annual"]
                        .into_iter()
                        .enumerate()
                        .map(|(i, label)| {
                            self.mark(
                                if i == 0 {
                                    ComponentsAnchor::Monthly
                                } else {
                                    ComponentsAnchor::Annual
                                },
                                row().child(radio(
                                    label,
                                    self.annual == (i == 1),
                                    cx.listener(move |this, _, _, cx| {
                                        this.annual = i == 1;
                                        cx.notify();
                                    }),
                                    cx,
                                )),
                                cx,
                            )
                        }),
                ),
            )
            .child(self.mark(
                ComponentsAnchor::Weekly,
                row().child(switch(
                    "weekly",
                    "components.form.weekly",
                    self.weekly,
                    true,
                    cx.listener(|this, _, _, cx| {
                        this.weekly = !this.weekly;
                        cx.notify();
                    }),
                    cx,
                )),
                cx,
            ));
        let period = segmented(
            "period",
            &[
                "components.form.day",
                "components.form.week",
                "components.form.month",
                "components.form.year",
            ],
            self.period,
            cx.processor(|this, i, _, cx| {
                this.period = i;
                cx.notify();
            }),
            cx,
        );
        self.group(ComponentsAnchor::Form, cx)
            .child(self.card(ComponentsAnchor::Fields, self.fields(cx), cx))
            .child(pair(
                self.card(ComponentsAnchor::Select, select, cx),
                self.card(ComponentsAnchor::Choices, choices, cx),
            ))
            .child(pair(
                self.card(
                    ComponentsAnchor::Period,
                    div().flex().flex_col().gap(u(14.)).child(period).child(
                        // El texto nuevo entra con un fundido corto, subiendo 4 px.
                        div()
                            .text_color(cx.theme().tokens.text_dim)
                            .child(selectable(
                                "period-text",
                                crate::i18n::t(PERIOD_TEXT[self.period]),
                                cx,
                            ))
                            .with_animation(
                                ("period-text", self.period),
                                motion::enter(220),
                                |d, p| d.opacity(p).relative().top(u(4. * (1. - p))),
                            ),
                    ),
                    cx,
                ),
                self.card(ComponentsAnchor::Chips, self.chips(cx), cx),
            ))
            .child(pair(
                self.card(ComponentsAnchor::Date, date, cx),
                self.card(
                    ComponentsAnchor::Notes,
                    field("notes.label", self.notes.clone(), "", false, cx),
                    cx,
                ),
            ))
            .child(pair(
                self.card(ComponentsAnchor::Slider, self.slider.clone(), cx),
                self.card(ComponentsAnchor::Rating, rating, cx),
            ))
    }

    fn fields(&self, cx: &Context<Self>) -> Div {
        let search = div()
            .flex()
            .flex_1()
            .gap(u(8.))
            .child(self.search.clone())
            .child(
                Button::new("find-order", "common.search")
                    .primary()
                    .on_click(cx.listener(|this, _, _, cx| {
                        let query = this.search.read(cx).value().trim();
                        let found = query
                            .trim_start_matches('#')
                            .eq_ignore_ascii_case("AR-4821")
                            && this.state <= 1;
                        let filter = STATES[this.state].0;
                        if found {
                            toast::push(
                                cx,
                                Tone::Ok,
                                "components.form.order",
                                "components.form.customer",
                            );
                        } else {
                            toast::push(
                                cx,
                                Tone::Info,
                                "components.form.empty",
                                toast::Body::Template("components.form.no_match", filter),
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
                    .child(self.mark(
                        ComponentsAnchor::Email,
                        field(
                            "components.form.email.title",
                            self.email.clone(),
                            "components.form.email.help",
                            false,
                            cx,
                        ),
                        cx,
                    ))
                    .child(self.mark(
                        ComponentsAnchor::Invalid,
                        field(
                            "components.form.invalid.title",
                            self.invalid.clone(),
                            "components.form.invalid.help",
                            true,
                            cx,
                        ),
                        cx,
                    ))
                    .child(self.mark(
                        ComponentsAnchor::Id,
                        field(
                            "components.form.id.title",
                            self.account.clone(),
                            "components.form.id.help",
                            false,
                            cx,
                        ),
                        cx,
                    )),
            )
            .child(div().flex().child(self.mark(
                ComponentsAnchor::Search,
                field("components.form.search", search, "", false, cx),
                cx,
            )))
    }

    fn chips(&self, cx: &Context<Self>) -> Div {
        let filters = row().children(
            ["components.orders.paid", "components.orders.pending"]
                .into_iter()
                .enumerate()
                .map(|(i, label)| {
                    chip(label, self.filters[i], cx).on_click(cx.listener(move |this, _, _, cx| {
                        this.filters[i] = !this.filters[i];
                        cx.notify();
                    }))
                }),
        );
        let tags = row()
            .children(
                ["components.form.location", "components.form.priority"]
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
                    Button::new("restore-tags", "common.reset")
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
                .child(badge("components.form.draft", None, cx))
                .child(badge("components.form.active", Some(Tone::Info), cx))
                .child(badge("components.form.ready", Some(Tone::Ok), cx))
                .child(badge("common.warning", Some(Tone::Warning), cx))
                .child(badge("common.error", Some(Tone::Error), cx)),
        )
    }
}

/// Lo que muestra cada opción del segmentado.
const PERIOD_TEXT: [&str; 4] = [
    "components.form.day.help",
    "components.form.week.help",
    "components.form.month.help",
    "components.form.year.help",
];

pub(super) fn amount(value: f32) -> String {
    let mut digits = (value.round() as u64).to_string();
    for i in (1..digits.len()).rev().skip(2).step_by(3) {
        digits.insert(i, '.')
    }
    format!("${digits}")
}
#[cfg(test)]
mod tests {
    use super::amount;
    #[test]
    fn thousands() {
        assert_eq!(amount(0.), "$0");
        assert_eq!(amount(1200.), "$1.200");
        assert_eq!(amount(1234567.), "$1.234.567");
    }
}
