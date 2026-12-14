//! Valoración por estrellas con vista previa.
use super::{Icon, icon, motion};
use crate::theme::*;
use gpui::{prelude::*, *};

pub struct RatingChanged(pub u8);
pub struct Rating {
    value: u8,
    max: u8,
    preview: Option<u8>,
    focus: FocusHandle,
    bounce: Option<u8>,
    sequence: usize,
}
impl EventEmitter<RatingChanged> for Rating {}
impl Rating {
    pub fn new(value: u8, max: u8, cx: &mut Context<Self>) -> Self {
        Self {
            value: value.min(max),
            max,
            preview: None,
            focus: cx.focus_handle().tab_stop(true),
            bounce: None,
            sequence: 0,
        }
    }
    pub fn value(&self) -> u8 {
        self.value
    }
    fn choose(&mut self, value: u8, star: u8, cx: &mut Context<Self>) {
        self.preview = None;
        self.bounce = Some(star);
        self.sequence += 1;
        self.value = value;
        cx.emit(RatingChanged(value));
        cx.notify();
    }
}
impl Render for Rating {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().tokens;
        div()
            .id("stars")
            .track_focus(&self.focus)
            .flex()
            .gap(u(4.))
            .rounded(u(RADIUS_SM))
            .when(self.focus.is_focused(w), |d| {
                d.shadow(vec![
                    BoxShadow::new(px(0.), px(0.), t.accent_soft.into())
                        .spread_radius(u(3.).to_pixels(w.rem_size())),
                ])
            })
            .on_hover(cx.listener(|s, over: &bool, _, cx| {
                if !*over {
                    s.preview = None;
                    cx.notify()
                }
            }))
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                let value = match e.keystroke.key.as_str() {
                    "up" | "right" => s.value.saturating_add(1).min(s.max),
                    "left" | "down" => s.value.saturating_sub(1),
                    "home" => 0,
                    "end" => s.max,
                    _ => return,
                };
                s.choose(value, value, cx);
                cx.stop_propagation()
            }))
            .children((1..=self.max).map(|i| {
                let color = if i > self.preview.unwrap_or(self.value()) {
                    t.border_strong
                } else if self.preview.is_some() {
                    t.accent.opacity(0.6)
                } else {
                    t.accent
                };
                let star = icon(Icon::Star, 22., color);
                let glyph = if self.bounce == Some(i) {
                    star.with_spring(
                        ("star", self.sequence),
                        motion::pop().to(1.).from(0.8),
                        |s, p| s.size(u(22. * p)),
                    )
                    .into_any_element()
                } else {
                    star.into_any_element()
                };
                div()
                    .id(i as usize)
                    .size(u(22.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(glyph)
                    .cursor_pointer()
                    .on_mouse_move(cx.listener(move |s, _, _, cx| {
                        if s.preview != Some(i) {
                            s.preview = Some(i);
                            cx.notify()
                        }
                    }))
                    .on_click(cx.listener(move |s, _, w, cx| {
                        w.focus(&s.focus, cx);
                        s.choose(if s.value == i { 0 } else { i }, i, cx)
                    }))
            }))
    }
}
