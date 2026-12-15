//! Páginas «Cómo funciona» de Texto a voz y Voz a texto: pasos y modelos en lenguaje sencillo.
use super::{Anchor, Item, Page, form::Form, index::destinations};
use crate::{
    i18n::t,
    theme::*,
    ui::{Icon, icon},
};
use gpui::{prelude::*, *};

pub mod stt;
pub mod tts;

/// Paso del recorrido: ícono, título y explicación de una línea o dos.
struct Step(Icon, &'static str, &'static str);
/// Modelo usado: nombre propio, para qué sirve y dónde funciona.
struct Model(&'static str, &'static str, &'static str);

fn steps(steps: &[Step], cx: &App) -> Div {
    let tokens = cx.theme().tokens;
    let mut flow = div().flex().items_start().gap(u(6.)).p(u(16.));
    for (i, Step(glyph, title, detail)) in steps.iter().enumerate() {
        if i > 0 {
            flow = flow.child(div().h(u(44.)).flex().items_center().child(icon(
                Icon::ChevronRight,
                18.,
                tokens.text_dim,
            )));
        }
        flow = flow.child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .items_center()
                .gap(u(8.))
                .child(
                    div()
                        .size(u(44.))
                        .rounded_full()
                        .bg(tokens.accent_soft)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(*glyph, 22., tokens.accent)),
                )
                .child(div().text_center().heading(FONT_MD, 20., cx).child(format!(
                    "{}. {}",
                    i + 1,
                    t(title)
                )))
                .child(
                    div()
                        .text_center()
                        .body(FONT_SM, 18., cx)
                        .text_color(tokens.text_dim)
                        .child(t(detail)),
                ),
        );
    }
    flow
}

fn models(models: &[Model], cx: &App) -> Div {
    let tokens = cx.theme().tokens;
    div()
        .flex()
        .flex_col()
        .children(
            models
                .iter()
                .enumerate()
                .map(|(i, Model(name, role, place))| {
                    div()
                        .px(u(16.))
                        .py(u(12.))
                        .when(i > 0, |d| d.border_t_1().border_color(tokens.border))
                        .child(div().heading(FONT_MD, 20., cx).child(*name))
                        .child(div().body(FONT_SM, 18., cx).child(t(role)))
                        .child(
                            div()
                                .body(FONT_SM, 18., cx)
                                .text_color(tokens.text_dim)
                                .child(t(place)),
                        )
                }),
        )
}

fn note(key: &'static str, cx: &App) -> Div {
    let tokens = cx.theme().tokens;
    div()
        .flex()
        .items_start()
        .gap(u(10.))
        .px(u(16.))
        .py(u(12.))
        .child(icon(Icon::Info, 18., tokens.text_dim))
        .child(
            div()
                .flex_1()
                .body(FONT_SM, 18., cx)
                .text_color(tokens.text_dim)
                .child(t(key)),
        )
}
