use super::{
    Anchor, Item, Page,
    form::{Form, bar, playback, row},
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
    "app.normalizer" => {
        Engine => ("app.engine", Some("app.engineInfo"), "app.ptts"),
        Copy => ("app.copySelection", Some("app.copyInfo"), "app.copy"),
    }
    "app.translation" => {
        Translate => ("app.translate", Some("app.translateInfo"), "app.translation"),
        Target => ("app.target", None, "app.translation"),
        Inventory => ("app.languages", None, "app.download"),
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
    "app.try" => {
        Test => ("app.readNow", None, "app.testText"),
    }
}

const KEYS: &[&str] = &[
    "markdown",
    "emojis",
    "correos",
    "urls",
    "abreviaturas",
    "horas",
    "fechas",
    "monedas",
    "unidades",
    "ordinales",
    "siglas",
    "atajos",
    "numeros",
];
pub struct ReadingPage {
    form: Form,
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
        use ReadingAnchor::*;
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
        let enabled = s.normalizer == Normalizer::Plane;
        let rules = KEYS
            .iter()
            .enumerate()
            .map(|(i, &key)| {
                let control = switch(
                    key,
                    "",
                    s.normalize_rules.enabled(key),
                    enabled,
                    cx.listener(move |_, _, _, cx| {
                        if enabled {
                            app::save(cx, |s| s.normalize_rules.toggle(key));
                            clear(cx);
                            cx.notify();
                        }
                    }),
                    cx,
                );
                let (a, d) = row(&ITEMS[Markdown as usize + i], control, cx);
                (a, d.when(!enabled, |d| d.opacity(0.5)))
            })
            .collect();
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
        let target = div().w(u(180.)).map(|d| {
            if s.translate {
                d.child(self.target.clone())
            } else {
                d.opacity(0.5).child(TARGETS[selected(cx)].1)
            }
        });
        let status = match shared.translator.state() {
            State::Downloading => t("app.download").to_owned(),
            State::Error(e) => format!(
                "{} · {}",
                t("app.translateError"),
                crate::kitt::i18n::error_text(s.language, &e)
            ),
            _ => match shared.translator.inventory() {
                Ok((pairs, bytes)) if !pairs.is_empty() => format!(
                    "{} · {pairs} · {:.1} MB",
                    t("app.ready"),
                    bytes as f64 / 1e6
                ),
                Ok(_) => t("app.noLanguages").to_owned(),
                Err(e) => e.to_string(),
            },
        };
        let input = self.text.read(cx).value();
        let output = {
            let preview = shared.preview.lock().unwrap_or_else(|e| e.into_inner());
            (s.translate
                && preview.input == input
                && preview.target == s.translate_to
                && !preview.output.is_empty())
            .then(|| preview.output.clone())
        }
        .unwrap_or_else(|| normalize::configured(input, &s));
        let read = Button::new("read", "app.readNow")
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
                    .child(if input.trim().is_empty() {
                        read.disabled()
                    } else {
                        read
                    })
                    .child(playback(cx)),
            )
            .child(selectable("output", output, cx));
        self.form.content([
            self.form.section(
                "app.normalizer",
                vec![
                    row(&ITEMS[Engine as usize], engine, cx),
                    with_help(Copy, copy, "app.copyHelp"),
                ],
                cx,
            ),
            self.form.section(
                "app.translation",
                vec![
                    with_help(Translate, translate, "app.translateHelp"),
                    row(&ITEMS[Target as usize], target, cx),
                    row(
                        &ITEMS[Inventory as usize],
                        div().max_w(u(320.)).child(status),
                        cx,
                    ),
                ],
                cx,
            ),
            self.form.section("app.rules", rules, cx),
            self.form
                .section("app.try", vec![(Anchor::Reading(Test), test)], cx),
        ])
    }
}
