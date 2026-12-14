//! Selector de una opción. La lista se ancla al botón incluso dentro del scroll.
use super::{Icon, button::Control, icon, motion};
use crate::theme::*;
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc};

use crate::i18n::{self, Lang};
pub struct Selected(pub usize);

pub struct Select {
    options: &'static [(&'static str, bool)],
    selected: usize,
    native: bool,
    open: bool,
    focus: FocusHandle,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}
impl EventEmitter<Selected> for Select {}

impl Select {
    pub fn new(
        options: &'static [(&'static str, bool)],
        selected: usize,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            options,
            selected,
            native: false,
            open: false,
            focus: cx.focus_handle(),
            bounds: Default::default(),
        }
    }

    pub fn languages(cx: &mut Context<Self>) -> Self {
        static NAMES: std::sync::LazyLock<[(&str, bool); 5]> =
            std::sync::LazyLock::new(|| Lang::ALL.map(|lang| (lang.native_name(), true)));
        Self {
            native: true,
            ..Self::new(&*NAMES, i18n::current() as usize, cx)
        }
    }
    fn label(&self, key: &'static str) -> &'static str {
        if self.native { key } else { i18n::t(key) }
    }
    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.open = false;
        cx.notify();
    }

    fn menu(&self, cx: &Context<Self>) -> Deferred {
        let t = cx.theme().tokens;
        let bounds = self.bounds.get();
        let list = div()
            .id("options")
            .flex_none()
            .occlude()
            .w(bounds.size.width)
            .flex()
            .flex_col()
            .gap(u(2.))
            .bg(t.surface)
            .border_1()
            .border_color(t.border_strong)
            .rounded(u(11.))
            .p(u(5.))
            // Flota sobre la tarjeta, que es del mismo color: la sombra la despega.
            .shadow(if cx.theme().is_light() {
                vec![
                    BoxShadow::new(px(0.), px(2.), black().opacity(0.06)).blur_radius(px(3.)),
                    BoxShadow::new(px(0.), px(12.), black().opacity(0.14)).blur_radius(px(16.)),
                ]
            } else {
                vec![
                    BoxShadow::new(px(0.), px(2.), black().opacity(0.3)).blur_radius(px(3.)),
                    BoxShadow::new(px(0.), px(12.), black().opacity(0.5)).blur_radius(px(16.)),
                ]
            })
            .on_mouse_down_out(cx.listener(|this, e: &MouseDownEvent, _, cx| {
                if !this.bounds.get().contains(&e.position) {
                    this.close(cx);
                }
            }))
            .children(
                self.options
                    .iter()
                    .enumerate()
                    .map(|(i, &(label, enabled))| {
                        let active = i == self.selected;
                        div()
                            .id(i)
                            .flex()
                            .items_center()
                            .justify_between()
                            .h(u(32.))
                            .px(u(8.))
                            .rounded(u(RADIUS_SM))
                            .when(active, |d| d.text_color(t.accent_ink).bg(t.accent_soft))
                            .when(!enabled, |d| d.opacity(0.45))
                            .when(enabled, |d| {
                                d.cursor_pointer().hover(move |s| s.bg(t.hover)).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.selected = i;
                                        this.close(cx);
                                        cx.emit(Selected(i));
                                    }),
                                )
                            })
                            .child(self.label(label))
                            .when(active, |d| d.child(icon(Icon::Tick, 16., t.accent_ink)))
                    }),
            );
        deferred(
            anchored()
                .attach(bounds, Anchor::BottomLeft)
                .offset(point(px(0.), px(4.)))
                // Entra con fundido bajando 6 px hasta su sitio.
                .child(
                    list.with_animation("select-enter", motion::enter(180), |list, d| {
                        list.opacity(d).relative().top(u(-6. * (1. - d)))
                    }),
                ),
        )
        .with_priority(1)
    }
}

impl Render for Select {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().tokens;
        let bounds = self.bounds.clone();
        let open = self.open;
        let label = self
            .options
            .get(self.selected)
            .map_or_else(|| i18n::t("common.choose"), |o| self.label(o.0));
        let control = Control::new(cx);
        let (fill_hover, edge_hover) = (control.fill_hover, control.edge_hover);
        let button = div()
            .id("select")
            .flex()
            .items_center()
            .justify_between()
            .h(u(38.))
            .pl(u(12.))
            .pr(u(10.))
            .rounded(u(11.))
            .border_1()
            .border_color(if open { edge_hover } else { control.edge })
            .bg(control.fill)
            .shadow(control.shadows)
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .hover(move |d| d.bg(fill_hover).border_color(edge_hover))
            .child(label)
            .child(icon(Icon::ChevronDown, 14., t.text_faint))
            .on_click(cx.listener(|this, _, window, cx| {
                window.focus(&this.focus, cx);
                this.open = !this.open;
                cx.notify();
            }));
        div()
            .flex_1()
            .min_w_0()
            .text_size(u(14.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                if this.open && e.keystroke.key == "escape" {
                    this.close(cx);
                    cx.stop_propagation();
                }
            }))
            .on_children_prepainted(move |children, window, _| {
                // Si se desplaza el botón, vuelve a anclar la lista.
                if bounds.replace(children[0]) != children[0] && open {
                    window.request_animation_frame();
                }
            })
            .child(button)
            .when(self.open, |d| d.child(self.menu(cx)))
    }
}
