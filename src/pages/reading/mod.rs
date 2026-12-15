use super::{
    Anchor, Item, Page,
    form::{Form, bar, playback_icons, row, text_preview, tool},
    index::destinations,
};
use crate::{
    app,
    i18n::t,
    kitt::{settings::Shared, voices::VoiceAction},
    theme::*,
    ui::{button::Button, segmented::segmented},
};
use crate::{
    kitt::{
        normalize::{self, Normalizer},
        translate::{State, TARGETS},
    },
    ui::{
        Icon,
        accordion::chevron,
        input::InputChanged,
        select::{Select, Selected},
        text::selectable,
        textarea::TextArea,
        toggle::switch,
    },
};
use gpui::{prelude::*, *};

destinations! {
    Reading, ReadingAnchor,
    "app.translation" => {
        Translate => ("app.translate", Some("app.translateInfo"), "app.translation"),
        Target => ("app.target", None, "app.translation"),
        Inventory => ("app.languages", None, "app.download"),
    }
    "app.normalizer" => {
        Engine => ("app.engine", Some("app.engineInfo"), "app.ptts"),
        Rules => ("app.rules", None, "app.resetRules"),
        Copy => ("app.copySelection", Some("app.copyInfo"), "app.copy"),
    }
    "app.rules" => {
        Markdown => ("app.markdown", Some("app.markdownEx"), "app.rules"),
        Emojis => ("app.emojis", Some("app.emojisEx"), "app.rules"),
        Correos => ("app.correos", Some("app.correosEx"), "app.rules"),
        Urls => ("app.urls", Some("app.urlsEx"), "app.rules"),
        Abreviaturas => ("app.abreviaturas", Some("app.abreviaturasEx"), "app.rules"),
        Horas => ("app.horas", Some("app.horasEx"), "app.rules"),
        Fechas => ("app.fechas", Some("app.fechasEx"), "app.rules"),
        Monedas => ("app.monedas", Some("app.monedasEx"), "app.rules"),
        Unidades => ("app.unidades", Some("app.unidadesEx"), "app.rules"),
        Ordinales => ("app.ordinales", Some("app.ordinalesEx"), "app.rules"),
        Siglas => ("app.siglas", Some("app.siglasEx"), "app.rules"),
        Atajos => ("app.atajos", Some("app.atajosEx"), "app.rules"),
        Numeros => ("app.numeros", Some("app.numerosEx"), "app.rules"),
    }
    "app.testReading" => {
        Test => ("app.readNow", None, "app.testText"),
    }
}

use ReadingAnchor::*;
type RuleGroup = (&'static str, &'static [(ReadingAnchor, &'static str)]);
const GROUPS: &[RuleGroup] = &[
    (
        "app.ruleFormat",
        &[
            (Markdown, "markdown"),
            (Emojis, "emojis"),
            (Correos, "correos"),
            (Urls, "urls"),
        ],
    ),
    (
        "app.ruleNumbers",
        &[
            (Numeros, "numeros"),
            (Horas, "horas"),
            (Fechas, "fechas"),
            (Monedas, "monedas"),
            (Unidades, "unidades"),
            (Ordinales, "ordinales"),
        ],
    ),
    (
        "app.ruleLanguage",
        &[
            (Abreviaturas, "abreviaturas"),
            (Siglas, "siglas"),
            (Atajos, "atajos"),
        ],
    ),
];

pub struct ReadingPage {
    form: Form,
    rules_open: bool,
    inventory_open: bool,
    detail: Option<ReadingAnchor>,
    target: Entity<Select>,
    text: Entity<TextArea>,
}
fn selected(cx: &App) -> usize {
    let s = cx.global::<Shared>().get();
    TARGETS
        .iter()
        .position(|(k, _)| *k == s.translate_to)
        .unwrap_or(0)
}
impl ReadingPage {
    pub fn reveal(&mut self, anchor: ReadingAnchor, w: &mut Window, cx: &mut Context<Self>) {
        let s = cx.global::<Shared>().get();
        let anchor = match anchor {
            Target if !s.translate => Translate,
            Inventory => {
                self.inventory_open = true;
                Inventory
            }
            a if a == Rules
                || GROUPS
                    .iter()
                    .any(|(_, rules)| rules.iter().any(|(r, _)| *r == a)) =>
            {
                if s.normalizer == Normalizer::Plane {
                    self.rules_open = true;
                    a
                } else {
                    Engine
                }
            }
            _ => anchor,
        };
        self.form
            .targets
            .reveal(Anchor::Reading(anchor), w, cx, |p| &mut p.form.targets)
    }
    pub fn new(cx: &mut Context<Self>) -> Self {
        static NAMES: std::sync::LazyLock<Vec<(&str, bool)>> =
            std::sync::LazyLock::new(|| TARGETS.iter().map(|(_, name)| (*name, true)).collect());
        let target = cx.new(|cx| Select::native(&NAMES, selected(cx), cx));
        cx.subscribe(&target, |_, entity, e: &Selected, cx| {
            if !cx.global::<Shared>().get().translate
                || !app::save(cx, |s| s.translate_to = TARGETS[e.0].0.into())
            {
                entity.update(cx, |v, cx| v.set_selected(selected(cx), cx));
            }
            cx.notify();
        })
        .detach();
        let text = cx.new(|cx| TextArea::new("", "app.testText", cx).rows(3, 8));
        cx.subscribe(&text, |_, _, _: &InputChanged, cx| {
            clear(cx);
            cx.notify();
        })
        .detach();
        Self {
            rules_open: false,
            inventory_open: false,
            detail: None,
            form: Form::new(ITEMS),
            target,
            text,
        }
    }
}
fn clear(cx: &App) {
    *cx.global::<Shared>()
        .preview
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Default::default();
}
impl Render for ReadingPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shared = cx.global::<Shared>();
        let s = shared.get();
        let modes = [Normalizer::Plane, Normalizer::Ptts, Normalizer::Ninguno];
        let engine = segmented(
            "engine",
            &["app.nav.section", "app.ptts", "app.none"],
            modes.iter().position(|v| *v == s.normalizer).unwrap_or(0),
            cx.processor(move |_, i, _, cx| {
                app::save(cx, |s| s.normalizer = modes[i]);
                clear(cx);
                cx.notify();
            }),
            cx,
        );
        let copy = switch(
            "copy-selection",
            "",
            s.copy_selection,
            true,
            cx.listener(|_, _, _, cx| {
                if app::save(cx, |s| s.copy_selection = !s.copy_selection)
                    && cx.global::<Shared>().get().copy_selection
                {
                    crate::kitt::keyboard::warm_up();
                }
                cx.notify();
            }),
            cx,
        );
        let with_help = |a: ReadingAnchor, control: Stateful<Div>, key: &'static str| {
            let open = self.detail == Some(a);
            let toggle = super::form::tool(key, Icon::Info, "app.moreInfo", cx).on_click(
                cx.listener(move |p, _, _, cx| {
                    p.detail = (!open).then_some(a);
                    cx.notify();
                }),
            );
            let (anchor, d) = row(&ITEMS[a as usize], bar().child(toggle).child(control), cx);
            (
                anchor,
                div().child(d).when(open, |d| {
                    d.child(
                        div().px(u(20.)).pb(u(16.)).child(
                            selectable(key, t(key), cx)
                                .body(FONT_SM, 19., cx)
                                .text_color(cx.theme().tokens.text_dim),
                        ),
                    )
                }),
            )
        };
        let translate = switch(
            "translate",
            "",
            s.translate,
            true,
            cx.listener(|_, _, _, cx| {
                app::save(cx, |s| s.translate = !s.translate);
                clear(cx);
                cx.notify();
            }),
            cx,
        );
        let mut translation = vec![with_help(Translate, translate, "app.translateHelp")];
        if s.translate {
            translation.push(row(
                &ITEMS[Target as usize],
                div().w(u(180.)).child(self.target.clone()),
                cx,
            ));
        }
        let tokens = cx.theme().tokens;
        let mut inventory = div()
            .px(u(16.))
            .pb(u(12.))
            .body(FONT_SM, 18., cx)
            .text_color(tokens.text_dim);
        let count = match shared.translator.inventory() {
            Ok((pairs, bytes)) => {
                if pairs.is_empty() {
                    inventory = inventory.child(t("app.noLanguages"));
                } else if self.inventory_open {
                    inventory = inventory.child(format!(
                        "{} · {:.1} MB",
                        pairs
                            .iter()
                            .map(|pair| pair.replace('-', " → "))
                            .collect::<Vec<_>>()
                            .join(", "),
                        bytes as f64 / 1e6
                    ));
                }
                pairs.len().to_string()
            }
            Err(e) => {
                inventory = inventory.child(e.to_string());
                "—".to_owned()
            }
        };
        let state = match shared.translator.state() {
            State::Downloading => Some(t("app.download").to_owned()),
            State::Error(e) => Some(format!(
                "{} · {}",
                t("app.translateError"),
                crate::kitt::i18n::error_text(s.language, &e)
            )),
            _ => None,
        };
        let disclosure = |id: &'static str, anchor: ReadingAnchor, count: String, open: bool| {
            bar()
                .id(id)
                .px(u(16.))
                .py(u(8.))
                .cursor_pointer()
                .hover(move |d| d.bg(tokens.hover))
                .child(
                    div()
                        .flex_1()
                        .heading(FONT_BODY, 18., cx)
                        .child(t(ITEMS[anchor as usize].label)),
                )
                .child(div().text_color(tokens.text_dim).child(count))
                .child(chevron(id, open, 18., tokens.text_dim))
                .on_click(cx.listener(move |p, _, _, cx| {
                    if anchor == Inventory {
                        p.inventory_open = !open;
                    } else {
                        p.rules_open = !open;
                    }
                    cx.notify();
                }))
        };
        translation.push((
            Anchor::Reading(Inventory),
            div()
                .child(disclosure(
                    "reading-inventory",
                    Inventory,
                    count,
                    self.inventory_open,
                ))
                .when_some(state, |d, msg| {
                    d.child(
                        div()
                            .px(u(16.))
                            .pb(u(12.))
                            .body(FONT_SM, 18., cx)
                            .child(msg),
                    )
                })
                .when(self.inventory_open, |d| d.child(inventory)),
        ));
        let mut processing = vec![row(&ITEMS[Engine as usize], engine, cx)];
        if s.normalizer == Normalizer::Plane {
            let rules = GROUPS.iter().flat_map(|(_, group)| group.iter());
            let total = rules.clone().count();
            let enabled = rules
                .filter(|(_, key)| s.normalize_rules.enabled(key))
                .count();
            let section = div()
                .child(disclosure(
                    "reading-rules",
                    Rules,
                    format!("{enabled} / {total}"),
                    self.rules_open,
                ))
                .when(self.rules_open, |mut d| {
                    for &(title, group) in GROUPS {
                        d = d.child(
                            div()
                                .px(u(16.))
                                .pt(u(12.))
                                .pb(u(4.))
                                .heading(FONT_SM, 18., cx)
                                .text_color(tokens.text_dim)
                                .child(t(title)),
                        );
                        for &(anchor, key) in group {
                            let item = &ITEMS[anchor as usize];
                            let toggle = switch(
                                key,
                                "",
                                s.normalize_rules.enabled(key),
                                true,
                                cx.listener(move |_, _, _, cx| {
                                    app::save(cx, |s| s.normalize_rules.toggle(key));
                                    clear(cx);
                                    cx.notify();
                                }),
                                cx,
                            );
                            let line = bar()
                                .px(u(16.))
                                .py(u(4.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_x(u(16.))
                                        .child(div().min_w(u(180.)).child(t(item.label)))
                                        .when_some(item.detail, |d, key| {
                                            d.child(
                                                div()
                                                    .body(FONT_SM, 18., cx)
                                                    .text_color(tokens.text_dim)
                                                    .child(t(key)),
                                            )
                                        }),
                                )
                                .child(toggle);
                            d = d.child(self.form.targets.mark(item.anchor, line, cx));
                        }
                    }
                    d.child(
                        bar().justify_end().px(u(12.)).py(u(8.)).child(
                            Button::new("reset-rules", "app.resetRules")
                                .ghost()
                                .icon(Icon::Reset)
                                .on_click(cx.listener(|_, _, _, cx| {
                                    app::save(cx, |s| s.normalize_rules = Default::default());
                                    clear(cx);
                                    cx.notify();
                                })),
                        ),
                    )
                });
            processing.push((Anchor::Reading(Rules), section));
        }
        processing.push(with_help(Copy, copy, "app.copyHelp"));
        let input = self.text.read(cx).value();
        let has_text = !input.trim().is_empty();
        let output = if !has_text {
            String::new()
        } else {
            {
                let preview = shared.preview.lock().unwrap_or_else(|e| e.into_inner());
                (s.translate
                    && preview.input == input
                    && preview.target == s.translate_to
                    && !preview.output.is_empty())
                .then(|| preview.output.clone())
            }
            .unwrap_or_else(|| normalize::configured(input, &s))
        };
        let read = Button::new("read", "app.readNow")
            .icon(Icon::Play)
            .primary()
            .on_click(cx.listener(|p, _, _, cx| {
                clear(cx);
                let text = p.text.read(cx).value().into();
                app::action(cx, VoiceAction::Preview(text));
                cx.notify();
            }));
        let test = div()
            .flex()
            .flex_col()
            .p(u(16.))
            .gap(u(12.))
            .child(self.text.clone())
            .child(
                bar()
                    .flex_wrap()
                    .child(if !has_text { read.disabled() } else { read })
                    .child(playback_icons(cx))
                    .child(div().flex_1())
                    .when(has_text, |d| {
                        d.child(
                            tool("clear-text", Icon::Delete, "app.clearText", cx).on_click(
                                cx.listener(|p, _, _, cx| {
                                    p.text.update(cx, |text, cx| text.set_value("", cx))
                                }),
                            ),
                        )
                    }),
            )
            .when(has_text, |d| {
                let copy = output.clone();
                d.child(
                    bar()
                        .border_t_1()
                        .border_color(tokens.border)
                        .pt(u(8.))
                        .justify_between()
                        .child(
                            div()
                                .heading(FONT_SM, 18., cx)
                                .text_color(tokens.text_dim)
                                .child(t("app.readingPreview")),
                        )
                        .child(
                            tool("copy-output", Icon::Copy, "app.copyText", cx).on_click(
                                move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))
                                },
                            ),
                        ),
                )
                .child(text_preview("output", output, cx))
            });
        self.form.content([
            self.form.section("app.translation", translation, cx),
            self.form.section("app.normalizer", processing, cx),
            self.form
                .section("app.testReading", vec![(Anchor::Reading(Test), test)], cx),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::{GROUPS, ITEMS, normalize::Reglas};
    use std::collections::HashSet;

    #[test]
    fn grouped_rules_match_settings() {
        let mut keys = HashSet::new();
        let mut anchors = HashSet::new();
        let mut settings = Reglas::default();
        for &(anchor, key) in GROUPS.iter().flat_map(|(_, rules)| rules.iter()) {
            assert!(keys.insert(key));
            assert!(anchors.insert(anchor));
            assert_eq!(ITEMS[anchor as usize].label, format!("app.{key}"));
            let before = settings.enabled(key);
            settings.toggle(key);
            assert_ne!(settings.enabled(key), before);
        }
        assert_eq!(keys.len(), 13);
    }
}
