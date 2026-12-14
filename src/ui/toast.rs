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

struct Notice {
    id: usize,
    tone: Tone,
    title: SharedString,
    text: SharedString,
}

pub fn init(cx: &mut App) {
    let stack = cx.new(|_| Toasts::default());
    cx.set_global(Stack(stack));
}

pub fn stack(cx: &App) -> Entity<Toasts> {
    cx.global::<Stack>().0.clone()
}

pub fn push(
    cx: &mut App,
    tone: Tone,
    title: impl Into<SharedString>,
    text: impl Into<SharedString>,
) {
    stack(cx).update(cx, |this, cx| {
        let id = this.next_id;
        this.next_id += 1;
        this.items.push(Notice {
            id,
            tone,
            title: title.into(),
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
                                selectable(("toast-title", id), n.title.clone(), cx)
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(
                                selectable(("toast-body", id), n.text.clone(), cx)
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
