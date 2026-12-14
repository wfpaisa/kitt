//! Menú de acciones anclado a un botón.
use super::{Icon, icon, motion};
use crate::{i18n, theme::*};
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc};

pub struct MenuItem {
    pub label: &'static str,
    pub icon: Icon,
    pub danger: bool,
    pub separator: bool,
}
pub struct MenuAction(pub usize);
pub struct ActionMenu {
    label: &'static str,
    items: &'static [MenuItem],
    highlight: Option<usize>,
    focus: FocusHandle,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}
impl EventEmitter<MenuAction> for ActionMenu {}
impl ActionMenu {
    pub fn new(label: &'static str, items: &'static [MenuItem], cx: &mut Context<Self>) -> Self {
        Self {
            label,
            items,
            highlight: None,
            focus: cx.focus_handle().tab_stop(true),
            bounds: Default::default(),
        }
    }
    fn toggle(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.highlight = (self.highlight.is_none() && !self.items.is_empty()).then_some(0);
        w.focus(&self.focus, cx);
        cx.notify();
    }
    pub fn close(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.highlight.is_some() {
            self.toggle(w, cx)
        }
    }
    fn choose(&mut self, i: usize, w: &mut Window, cx: &mut Context<Self>) {
        self.close(w, cx);
        cx.emit(MenuAction(i));
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        match (self.highlight, e.keystroke.key.as_str()) {
            (None, "enter" | "space" | "down") => self.toggle(w, cx),
            (Some(_), "escape") => self.close(w, cx),
            (Some(_), "tab") => {
                self.close(w, cx);
                return;
            }
            (Some(i), "enter") => self.choose(i, w, cx),
            (Some(i), "up") => self.highlight = Some(i.saturating_sub(1)),
            (Some(i), "down") => self.highlight = Some((i + 1).min(self.items.len() - 1)),
            _ => return,
        }
        cx.notify();
        cx.stop_propagation()
    }
    fn list(&self, w: &Window, cx: &Context<Self>) -> Deferred {
        let t = cx.theme().tokens;
        let mut list = div()
            .id("actions-list")
            .min_w(u(220.))
            .p(u(6.))
            .on_mouse_down_out(cx.listener(|s, e: &MouseDownEvent, w, cx| {
                if !s.bounds.get().contains(&e.position) {
                    s.close(w, cx)
                }
            }));
        for (i, item) in self.items.iter().enumerate() {
            if item.separator {
                list = list.child(div().h(u(1.)).my(u(6.)).bg(t.border));
            }
            let color = if item.danger { t.error } else { t.text };
            list = list.child(
                div()
                    .id(i)
                    .h(u(40.))
                    .flex()
                    .items_center()
                    .px(u(10.))
                    .gap(u(10.))
                    .rounded(u(RADIUS_MD))
                    .cursor_pointer()
                    .body(FONT_BODY, 18., cx)
                    .text_color(color)
                    .when(self.highlight == Some(i), |d| d.bg(t.hover))
                    .hover(move |d| d.bg(t.hover))
                    .on_mouse_move(cx.listener(move |s, _, _, cx| {
                        if s.highlight != Some(i) {
                            s.highlight = Some(i);
                            cx.notify()
                        }
                    }))
                    .on_click(cx.listener(move |s, _, w, cx| s.choose(i, w, cx)))
                    .child(icon(item.icon, 18., color))
                    .child(i18n::t(item.label)),
            );
        }
        anchored_list(list, self.bounds.get(), w, cx)
    }
}

pub(super) fn anchored_list(
    list: Stateful<Div>,
    bounds: Bounds<Pixels>,
    w: &Window,
    cx: &App,
) -> Deferred {
    let t = cx.theme().tokens;
    let list = list
        .occlude()
        .flex()
        .flex_col()
        .bg(t.surface)
        .border_1()
        .border_color(t.border)
        .rounded(u(RADIUS_LG))
        .shadow_lg();
    deferred(
        anchored()
            .attach(bounds, Anchor::BottomLeft)
            .offset(point(px(0.), u(4.).to_pixels(w.rem_size())))
            .child(
                list.with_animation("popup-enter", motion::enter(180), |d, p| {
                    d.opacity(p).relative().top(u(-6. * (1. - p)))
                }),
            ),
    )
    .with_priority(1)
}
impl Render for ActionMenu {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().tokens;
        let bounds = self.bounds.clone();
        let open = self.highlight.is_some();
        let mut arrow = icon(Icon::ArrowDown, 14., t.text);
        if open {
            arrow = arrow.with_transformation(Transformation::rotate(percentage(0.5)))
        }
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_children_prepainted(move |children, w, _| {
                if bounds.replace(children[0]) != children[0] && open {
                    w.request_animation_frame()
                }
            })
            .child(
                div()
                    .id("actions")
                    .flex()
                    .gap(u(8.))
                    .items_center()
                    .h(u(36.))
                    .px(u(16.))
                    .rounded_full()
                    .bg(t.surface_alt)
                    .border_1()
                    .border_color(if self.focus.is_focused(w) {
                        t.accent
                    } else {
                        t.border
                    })
                    .heading(FONT_BODY, 18., cx)
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .child(i18n::t(self.label))
                    .child(arrow)
                    .on_click(cx.listener(|s, _, w, cx| s.toggle(w, cx))),
            )
            .when(open, |d| d.child(self.list(w, cx)))
    }
}
