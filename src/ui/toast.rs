//! Notificaciones compartidas por todas las páginas.
use super::{Icon, alert::Tone, button::icon_button, icon, text::selectable};
use crate::theme::*;
use gpui::{prelude::*, *};
use std::time::Duration;

struct Stack(Entity<Toasts>);
impl Global for Stack {}

#[derive(Default)]
pub struct Toasts {
    next_id: usize,
    items: Vec<Notice>,
}

use crate::i18n::t as translate;
pub enum Body {
    Key(&'static str),
    Template(&'static str, &'static str),
    Literal(String),
}
impl From<&'static str> for Body {
    fn from(key: &'static str) -> Self {
        Self::Key(key)
    }
}
impl From<String> for Body {
    fn from(value: String) -> Self {
        Self::Literal(value)
    }
}
impl Body {
    fn render(&self) -> SharedString {
        match self {
            Self::Key(key) => translate(key).into(),
            Self::Template(key, value) => translate(key).replacen("{}", translate(value), 1).into(),
            Self::Literal(value) => value.clone().into(),
        }
    }
}
struct Notice {
    id: usize,
    tone: Tone,
    title: &'static str,
    text: Body,
}

pub fn init(cx: &mut App) {
    let stack = cx.new(|_| Toasts::default());
    cx.set_global(Stack(stack));
}

pub fn stack(cx: &App) -> Entity<Toasts> {
    cx.global::<Stack>().0.clone()
}

pub fn push(cx: &mut App, tone: Tone, title: &'static str, text: impl Into<Body>) {
    stack(cx).update(cx, |this, cx| {
        let id = this.next_id;
        this.next_id += 1;
        this.items.push(Notice {
            id,
            tone,
            title,
            text: text.into(),
        });
        cx.notify();
        let timer = cx.background_executor().timer(Duration::from_secs(4));
        cx.spawn(async move |weak, cx| {
            timer.await;
            let _ = weak.update(cx, |this, cx| this.dismiss(id, cx));
        })
        .detach();
    });
}

impl Toasts {
    fn dismiss(&mut self, id: usize, cx: &mut Context<Self>) {
        self.items.retain(|n| n.id != id);
        cx.notify();
    }
    fn notice(&self, n: &Notice, cx: &Context<Self>) -> Stateful<Div> {
        let t = cx.theme().tokens;
        let (glyph, ink, bg) = n.tone.style(t);
        let id = n.id;
        div()
            .id(("toast", id))
            .occlude()
            .w(u(340.))
            .rounded(u(RADIUS_MD))
            .bg(t.surface)
            .shadow_lg()
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(u(10.))
                    .p(u(12.))
                    .rounded(u(RADIUS_MD))
                    .border_1()
                    .border_color(ink.opacity(0.22))
                    .bg(bg)
                    .text_color(ink)
                    .child(icon(glyph, 18., ink))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                selectable(("toast-title", id), translate(n.title), cx)
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(
                                selectable(("toast-body", id), n.text.render(), cx)
                                    .text_size(u(FONT_SM)),
                            ),
                    )
                    .child(
                        icon_button(format!("close-toast-{id}"), Icon::Close, cx)
                            .on_click(cx.listener(move |this, _, _, cx| this.dismiss(id, cx))),
                    ),
            )
    }
}

impl Render for Toasts {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Arriba a la derecha, bajo la barra de título y dentro del panel (fuera
        // queda el margen de la sombra). Las medidas siguen al zoom.
        let rem = window.rem_size() / REM;
        let panel = crate::window::panel_area(window).bounds;
        let pos = point(
            panel.right() - rem * 20.,
            panel.top() + rem * (TOPBAR + 12.),
        );
        div().absolute().when(!self.items.is_empty(), |d| {
            d.child(
                deferred(
                    anchored()
                        .anchor(Anchor::TopRight)
                        .position(pos)
                        .snap_to_window()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(u(10.))
                                // El más nuevo arriba, junto a la esquina.
                                .children(
                                    self.items.iter().rev().map(|item| self.notice(item, cx)),
                                ),
                        ),
                )
                .with_priority(3),
            )
        })
    }
}
