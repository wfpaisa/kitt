//! Selector numérico por pasos con arrastre y teclado.
use super::text::selectable;
use crate::{i18n, theme::*};
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc};

pub struct SliderChanged(pub f32);
pub struct Slider {
    min: f32,
    max: f32,
    step: f32,
    value: f32,
    label: &'static str,
    format: fn(f32) -> String,
    focus: FocusHandle,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    dragging: bool,
}
impl EventEmitter<SliderChanged> for Slider {}
fn snap(value: f32, min: f32, max: f32, step: f32) -> f32 {
    if value >= max {
        return max;
    }
    (min + ((value - min) / step).round() * step).clamp(min, max)
}
impl Slider {
    pub fn new(min: f32, max: f32, step: f32, value: f32, cx: &mut Context<Self>) -> Self {
        let max = max.max(min);
        let step = if step > 0. { step } else { 1. };
        Self {
            min,
            max,
            step,
            value: snap(value, min, max, step),
            label: "",
            format: |v| v.to_string(),
            focus: cx.focus_handle().tab_stop(true),
            bounds: Default::default(),
            dragging: false,
        }
    }
    pub fn label(mut self, label: &'static str) -> Self {
        self.label = label;
        self
    }
    pub fn format(mut self, format: fn(f32) -> String) -> Self {
        self.format = format;
        self
    }
    pub fn value(&self) -> f32 {
        self.value
    }
    fn set(&mut self, value: f32, cx: &mut Context<Self>) {
        let value = snap(value, self.min, self.max, self.step);
        if self.value != value {
            let change = SliderChanged(value);
            self.value = change.0;
            cx.emit(change);
            cx.notify()
        }
    }
    fn drag(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let track = self.bounds.get();
        let fraction = ((x - track.left()) / track.size.width.max(px(1.))).clamp(0., 1.);
        self.set(self.min + fraction * (self.max - self.min), cx);
    }
}
impl Render for Slider {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().tokens;
        let ratio = (self.value() - self.min) / (self.max - self.min).max(f32::EPSILON);
        let focused = self.focus.is_focused(w);
        let active = focused || self.dragging;
        let bounds = self.bounds.clone();
        let weak = cx.weak_entity();
        div()
            .flex()
            .items_center()
            .gap(u(8.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                let value = match e.keystroke.key.as_str() {
                    "left" | "down" => s.value - s.step,
                    "right" | "up" => s.value + s.step,
                    "pageup" => s.value + 10. * s.step,
                    "pagedown" => s.value - 10. * s.step,
                    "home" => s.min,
                    "end" => s.max,
                    _ => return,
                };
                s.set(value, cx);
                cx.stop_propagation()
            }))
            .when(!self.label.is_empty(), |d| {
                d.child(
                    selectable("slider-label", i18n::t(self.label), cx)
                        .heading(FONT_SM, 18., cx)
                        .text_color(t.text_dim),
                )
            })
            .child(
                div()
                    .flex_1()
                    .h(u(32.))
                    .px(u(10.))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|s, e: &MouseDownEvent, w, cx| {
                            w.focus(&s.focus, cx);
                            s.dragging = true;
                            s.drag(e.position.x, cx);
                            cx.notify()
                        }),
                    )
                    .on_children_prepainted(move |children, _, _| bounds.set(children[0]))
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h(u(6.))
                            .child(
                                div()
                                    .absolute()
                                    .size_full()
                                    .rounded_full()
                                    .border_1()
                                    .border_color(t.border)
                                    .bg(t.surface_alt),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .h_full()
                                    .rounded_full()
                                    .w(relative(ratio))
                                    .bg(t.accent),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(relative(ratio))
                                    .ml(u(-10.))
                                    .top(u(-7.))
                                    .size(u(20.))
                                    .rounded_full()
                                    .bg(t.accent)
                                    // Aro del color de la tarjeta: separa la perilla de la pista.
                                    .border_2()
                                    .border_color(t.surface)
                                    .when(active, |d| {
                                        d.shadow(vec![
                                            BoxShadow::new(
                                                px(0.),
                                                px(0.),
                                                t.accent.opacity(0.15).into(),
                                            )
                                            .spread_radius(u(4.).to_pixels(w.rem_size())),
                                        ])
                                    }),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .min_w(u(48.))
                    .flex_shrink_0()
                    .justify_end()
                    .heading(FONT_SM, 18., cx)
                    .child(
                        selectable("slider-value", (self.format)(self.value), cx)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.accent_ink),
                    ),
            )
            // Puede soltarse antes de que se dibuje el primer cuadro del arrastre.
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, w, _| {
                        let release = weak.clone();
                        w.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture
                                && e.pressed_button == Some(MouseButton::Left)
                            {
                                let _ = weak.update(cx, |s, cx| {
                                    if s.dragging {
                                        s.drag(e.position.x, cx)
                                    }
                                });
                            }
                        });
                        w.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture && e.button == MouseButton::Left {
                                let _ = release.update(cx, |s, cx| {
                                    if s.dragging {
                                        s.drag(e.position.x, cx);
                                        s.dragging = false;
                                        cx.notify()
                                    }
                                });
                            }
                        });
                    },
                )
                .absolute(),
            )
    }
}
#[cfg(test)]
mod tests {
    use super::snap;
    #[test]
    fn steps() {
        assert_eq!(snap(126., 0., 200., 50.), 150.);
        assert_eq!(snap(-1., 0., 200., 50.), 0.);
        assert_eq!(snap(301., 0., 201., 50.), 201.);
    }
}
