//! Filtros, etiquetas extraíbles y estados.
use super::{Icon, alert::Tone, icon, text::selectable};
use crate::theme::*;
use gpui::{prelude::*, *};

fn pill() -> Div {
    div()
        .flex()
        .items_center()
        .gap(u(6.))
        .h(u(28.))
        .px(u(10.))
        .rounded_full()
        .text_size(u(11.5))
        .font_weight(FontWeight::SEMIBOLD)
}

pub fn chip(label: &'static str, selected: bool, cx: &App) -> Stateful<Div> {
    let t = cx.theme().tokens;
    pill()
        .id(label)
        .cursor_pointer()
        .bg(t.surface_alt)
        .text_color(t.text_dim)
        .when(selected, |d| d.bg(t.accent_soft).text_color(t.accent_ink))
        .hover(move |s| s.text_color(t.text))
        .child(crate::i18n::t(label))
}

pub fn removable(
    label: &'static str,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let t = cx.theme().tokens;
    pill()
        .bg(t.surface_alt)
        .child(selectable(
            format!("tag-{label}"),
            crate::i18n::t(label),
            cx,
        ))
        .child(
            div()
                .id(label)
                .group(label)
                .cursor_pointer()
                .rounded_full()
                .p(u(2.))
                .hover(move |s| s.bg(t.hover))
                .on_click(click)
                .child(
                    icon(Icon::Close, 12., t.text_dim)
                        .group_hover(label, move |s| s.text_color(t.text)),
                ),
        )
}

pub fn badge(label: &'static str, tone: Option<Tone>, cx: &App) -> Div {
    let t = cx.theme().tokens;
    let (ink, bg) = match tone {
        None => (t.text_dim, t.surface_alt),
        Some(tone) => {
            let (_, ink, bg) = tone.style(t);
            (ink, bg)
        }
    };
    pill().text_color(ink).bg(bg).child(selectable(
        format!("badge-{label}"),
        crate::i18n::t(label),
        cx,
    ))
}
