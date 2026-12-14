//! Filas compartidas por los formularios de Kitt.
use super::{Anchor, Item, Targets};
use crate::{i18n::t, theme::*, ui::text::selectable};
use gpui::{prelude::*, *};

pub struct Form {
    scroll: ScrollHandle,
    pub targets: Targets,
}
impl Form {
    pub fn new(items: &[Item]) -> Self {
        let scroll = ScrollHandle::new();
        let targets = Targets::new(&scroll, items);
        Self { scroll, targets }
    }
    pub fn section(&self, title: &'static str, rows: Vec<(Anchor, Div)>, cx: &App) -> Div {
        let tokens = cx.theme().tokens;
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(u(12.))
            .child(selectable(title, t(title), cx).heading(FONT_LG, 24., cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .rounded(u(RADIUS_LG))
                    .bg(tokens.surface)
                    .border_1()
                    .border_color(tokens.border)
                    .children(rows.into_iter().enumerate().map(|(i, (anchor, d))| {
                        self.targets.mark(
                            anchor,
                            d.when(i > 0, |d| d.border_t_1().border_color(tokens.border)),
                            cx,
                        )
                    })),
            )
    }
    pub fn content(&self, sections: impl IntoIterator<Item = Div>) -> Div {
        div().flex_1().min_h_0().relative().child(
            div()
                .id("form")
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .p(u(24.))
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_col()
                        .w_full()
                        .max_w(u(680.))
                        .gap(u(28.))
                        .children(sections),
                ),
        )
    }
}
pub fn row(item: &Item, control: impl IntoElement, cx: &App) -> (Anchor, Div) {
    (
        item.anchor,
        div()
            .flex()
            .items_center()
            .gap(u(16.))
            .px(u(20.))
            .py(u(18.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(u(4.))
                    .child(selectable(item.label, t(item.label), cx).heading(FONT_BODY, 18., cx))
                    .when_some(item.detail, |d, key| {
                        d.child(
                            selectable(key, t(key), cx)
                                .body(FONT_SM, 18., cx)
                                .text_color(cx.theme().tokens.text_dim),
                        )
                    }),
            )
            .child(
                div()
                    .flex_none()
                    .min_h(u(FIELD))
                    .flex()
                    .items_center()
                    .child(control),
            ),
    )
}

#[cfg(test)]
mod tests {
    use crate::kitt::settings::{IndicatorPosition, Settings, Shared};
    #[test]
    fn volume_and_position_persist() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.json");
        let shared = Shared::new(Settings::default(), path.clone());
        let mut changes = shared.subscribe();
        shared.update(|s| s.gain = 1.35)?;
        shared.update(|s| s.indicator_position = IndicatorPosition::Bottom)?;
        assert!(changes.has_changed()?);
        assert_eq!(
            changes.borrow_and_update().indicator_position,
            IndicatorPosition::Bottom
        );
        assert_eq!(shared.get().gain, 1.35);
        let saved = Settings::load(&path);
        assert_eq!(saved.gain, 1.35);
        assert_eq!(saved.indicator_position, IndicatorPosition::Bottom);
        Ok(())
    }
}
