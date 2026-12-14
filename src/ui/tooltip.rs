//! Ayuda breve para un control.
use super::text::selectable;
use crate::theme::*;
use gpui::{prelude::*, *};

pub struct Tooltip(pub &'static str);

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().tokens;
        div()
            .font_family(cx.theme().font.clone())
            .font_weight(cx.theme().typography.weight(TypeRole::Text))
            .bg(t.surface)
            .text_color(t.text)
            .body(FONT_SM, 18., cx)
            .rounded(u(RADIUS_MD))
            .border_1()
            .border_color(t.border)
            .shadow_md()
            .px(u(10.))
            .py(u(6.))
            .child(selectable("tooltip", crate::i18n::t(self.0), cx))
    }
}
