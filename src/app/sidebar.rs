//! Barra lateral: logo, navegación entre páginas y panel de estado.

use super::{APP_NAME, shell::Shell};
use crate::{
    pages::Page,
    theme::*,
    ui::{icon, icons, text::selectable},
};
use gpui::{prelude::*, *};

impl Shell {
    pub(super) fn sidebar(&self, frame_ms: String, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let t = theme.tokens;
        let mut side = div()
            .flex_none()
            .w(px(SIDEBAR))
            .h_full()
            .flex()
            .flex_col()
            .bg(theme.glass(t.sidebar))
            .px(px(14.))
            .py(px(16.))
            .gap(px(4.))
            .border_r_1()
            .border_color(t.border)
            .child(brand(cx))
            .child(section_label("NAVEGACIÓN", t));
        for page in Page::ALL {
            side = side.child(self.nav_item(page, cx));
        }
        side.child(div().flex_1()).child(self.status(frame_ms, cx))
    }

    fn nav_item(&self, page: Page, cx: &Context<Self>) -> Stateful<Div> {
        let t = cx.theme().tokens;
        let active = page == self.page;
        div()
            .id(page.label())
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(14.))
            .h(px(NAV_ITEM))
            .rounded(px(RADIUS_MD))
            .cursor_pointer()
            .font_weight(FontWeight::MEDIUM)
            .when(active, |d| d.bg(t.accent_soft).text_color(t.accent_ink))
            .when(!active, |d| {
                d.text_color(t.text_dim)
                    .hover(move |d| d.bg(t.hover).text_color(t.text))
            })
            .on_click(cx.listener(move |this, _, _, cx| this.select_page(page, cx)))
            .child(icon(page.icon(), ICON))
            .child(div().flex_1().child(page.label()))
            .when_some(page.badge(), |d, badge| {
                d.child(
                    div()
                        .font_family(FONT_MONO)
                        .text_size(px(FONT_XS))
                        .bg(if active { t.accent_soft } else { t.surface_alt })
                        .rounded_full()
                        .px(px(6.))
                        .py(px(2.))
                        .child(badge),
                )
            })
    }

    fn status(&self, frame_ms: String, cx: &Context<Self>) -> Div {
        let t = cx.theme().tokens;
        let selected = self.list.read(cx).selected_count();
        div()
            .rounded(px(RADIUS_LG))
            .bg(t.surface)
            .border_1()
            .border_color(t.border)
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(12.))
            .text_size(px(FONT_SM))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(selectable("ft-label", "Frame time", cx))
                    .child(
                        selectable("ft-value", frame_ms, cx)
                            .font_family(FONT_MONO)
                            .text_color(t.accent_ink),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(4.))
                    .text_color(t.text_dim)
                    .child(selectable("sel-label", "Filas seleccionadas:", cx))
                    .child(
                        selectable("sel-value", selected.to_string(), cx).font_family(FONT_MONO),
                    ),
            )
    }
}

fn brand(cx: &App) -> Div {
    let t = cx.theme().tokens;
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(6.))
        .mb(px(24.))
        .child(
            div()
                .size(px(LOGO))
                .rounded(px(RADIUS_MD))
                .bg(t.accent)
                .flex()
                .items_center()
                .justify_center()
                .text_color(white())
                .child(icon(icons::AIRPLANE_TILT, 18.)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .child(
                    selectable("app-name", APP_NAME, cx)
                        .text_size(px(FONT_MD))
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(
                    selectable("app-sub", "lista de 10.000 filas", cx)
                        .text_size(px(FONT_XS))
                        .text_color(t.text_faint),
                ),
        )
}

/// Título de sección en mayúsculas con espaciado entre letras.
fn section_label(label: &'static str, t: Tokens) -> Div {
    div()
        .flex()
        .gap(px(0.66))
        .text_size(px(FONT_XS))
        .text_color(t.text_faint)
        .font_weight(FontWeight::SEMIBOLD)
        .mb(px(4.))
        .children(label.chars().map(|c| div().child(c.to_string())))
}
