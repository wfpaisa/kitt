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
        self.section_with_action(title, rows, None, cx)
    }
    pub fn section_with_action(
        &self,
        title: &'static str,
        rows: Vec<(Anchor, Div)>,
        action: Option<Div>,
        cx: &App,
    ) -> Div {
        let heading = selectable(title, t(title), cx).heading(FONT_LG, 24., cx);

        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(u(8.))
            .map(|d| match action {
                Some(action) => d.child(bar().justify_between().child(heading).child(action)),
                None => d.child(heading),
            })
            .child(self.rows(rows, cx))
    }
    pub fn rows(&self, rows: Vec<(Anchor, Div)>, cx: &App) -> Div {
        let tokens = cx.theme().tokens;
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
            }))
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
                .p(u(20.))
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_col()
                        .w_full()
                        .max_w(u(680.))
                        .gap(u(20.))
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
            .gap(u(12.))
            .px(u(16.))
            .py(u(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(u(2.))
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

use crate::{
    app,
    kitt::voices::VoiceAction,
    ui::{Icon, button::Button, dialog::dialog},
};
/// El texto conserva su propio desplazamiento, incluso en los extremos.
pub fn text_preview(id: &str, text: String, cx: &App) -> Stateful<Div> {
    let tokens = cx.theme().tokens;
    div()
        .id(format!("preview-{id}"))
        .flex_none()
        .min_w_0()
        .rounded(u(RADIUS_MD))
        .border_1()
        .border_color(tokens.border_strong)
        .bg(tokens.field)
        .body(12.5, 18., cx)
        // El hijo desplaza el texto primero. Solo detenemos la rueda para
        // que el arrastre siga llegando a la raíz de selección.
        .on_scroll(|_, _, cx| cx.stop_propagation())
        .child(
            div()
                .id("preview-scroll")
                .max_h(u(158.))
                .overflow_y_scroll()
                .child(div().px(u(12.)).py(u(10.)).child(selectable(
                    format!("text-{id}"),
                    text,
                    cx,
                ))),
        )
}

pub fn bar() -> Div {
    div().flex().items_center().gap(u(8.)).min_h(u(FIELD))
}
pub fn playback_icons(cx: &App) -> Div {
    let status = app::status(cx);
    bar()
        .gap(u(2.))
        .when(status == 0, |d| d.opacity(0.4))
        .child(
            tool(
                "pause",
                if status == 2 { Icon::Play } else { Icon::Pause },
                if status == 2 {
                    "app.resume"
                } else {
                    "app.pauseNow"
                },
                cx,
            )
            .when(status != 0, |d| {
                d.on_click(|_, _, cx| app::action(cx, VoiceAction::Pausa))
            })
            .when(status == 0, |d| d.cursor_default()),
        )
        .child(
            tool("stop", Icon::Stop, "app.stop", cx)
                .when(status != 0, |d| {
                    d.on_click(|_, _, cx| app::action(cx, VoiceAction::Parar))
                })
                .when(status == 0, |d| d.cursor_default()),
        )
}

pub fn confirm(
    title: &'static str,
    focus: &FocusHandle,
    answer: impl Fn(bool, &mut Window, &mut App) + 'static,
    w: &Window,
    cx: &App,
) -> Deferred {
    let answer = std::rc::Rc::new(answer);
    let cancel = answer.clone();
    let yes = answer.clone();
    let footer = bar()
        .child(
            Button::new("cancel", "app.cancel")
                .secondary()
                .on_click(move |_, w, cx| cancel(false, w, cx)),
        )
        .child(
            Button::new("delete", "app.deleteNow")
                .danger()
                .on_click(move |_, w, cx| yes(true, w, cx)),
        );
    dialog(
        title,
        "app.undoWarning",
        "app.deleteDetail",
        footer,
        focus,
        move |w, cx| answer(false, w, cx),
        w,
        cx,
    )
}

pub fn tool(
    id: impl Into<SharedString>,
    icon: crate::ui::Icon,
    key: &'static str,
    cx: &App,
) -> Stateful<Div> {
    crate::ui::button::icon_button(id, icon, cx)
        .tooltip(move |_, cx| cx.new(|_| crate::ui::tooltip::Tooltip(key)).into())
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
