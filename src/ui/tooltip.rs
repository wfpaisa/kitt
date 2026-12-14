//! Ayuda breve para un control.
use super::text::selectable;
use crate::theme::*;
use gpui::{prelude::*, *};

pub struct Tooltip(pub &'static str);

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().tokens;
        div()
            .bg(t.surface)
            .text_color(t.text)
            .text_size(u(FONT_SM))
            .rounded(u(RADIUS_MD))
            .border_1()
            .border_color(t.border)
            .shadow_md()
            .px(u(10.))
            .py(u(6.))
            .child(selectable("tooltip", crate::i18n::t(self.0), cx))
    }
}
