//! Barra lateral: marca, buscador, navegación por secciones y accesos de abajo.
//! Se pliega a una columna de íconos con el botón de la esquina.

use super::{
    APP_NAME,
    nav::{self, Entry, Group},
    search::Hit,
    shell::Shell,
};
use crate::{
    i18n::t as translate,
    pages::Page,
    theme::*,
    ui::{
        Icon,
        accordion::{chevron, collapsible},
        button::icon_button,
        icon, motion,
    },
};
use gpui::{prelude::*, *};

impl Shell {
    pub(super) fn sidebar(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let t = theme.tokens;
        let collapsed = self.prefs.sidebar_collapsed;
        // El contenido tiene su ancho final desde el primer cuadro: mientras el
        // ancho cambia, la barra lo recorta en vez de reacomodarlo, y aparece con
        // un fundido corto.
        let content = div().h_full().flex().flex_col().py(u(18.));
        let content = if collapsed {
            content
                .w(u(SIDEBAR_RAIL))
                .items_center()
                .child(self.rail(cx))
        } else {
            content.w(u(SIDEBAR)).px(u(16.)).child(self.expanded(cx))
        }
        .with_animation(
            if collapsed {
                "sidebar-rail"
            } else {
                "sidebar-full"
            },
            motion::enter(220),
            |d, p| d.opacity(p),
        );
        let side = div()
            .h_full()
            .overflow_hidden()
            .border_r_1()
            .border_color(t.border);
        div()
            .flex_none()
            .h_full()
            .bg(theme.glass(t.sidebar))
            .child(side.with_spring(
                "sidebar-width",
                motion::firm().to(if collapsed { 0. } else { 1. }),
                move |side, p| {
                    let p = p.clamp(0., 1.);
                    side.w(u(SIDEBAR_RAIL + (SIDEBAR - SIDEBAR_RAIL) * p))
                        .child(content)
                },
            ))
    }

    // ----- barra abierta -----

    fn expanded(&self, cx: &Context<Self>) -> Div {
        let t = cx.theme().tokens;
        let body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(self.brand(cx))
            .child(
                div()
                    .mb(u(8.))
                    .flex()
                    .on_key_down(cx.listener(Self::search_key))
                    .child(self.search.clone()),
            );
        if !self.search.read(cx).value().trim().is_empty() {
            return body.child(self.results(cx));
        }
        let mut menu = div()
            .id("menu-body")
            .gap(u(2.))
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_y_scroll();
        for section in nav::SECTIONS {
            menu = menu.child(section_label(section.label, t, cx));
            for entry in section.entries {
                menu = match entry {
                    Entry::Page(page) => menu.child(self.nav_row(*page, cx)),
                    Entry::Group(group) => menu.child(self.group(group, cx)),
                };
            }
        }
        body.gap(u(2.))
            .child(menu)
            .children(nav::FOOTER.iter().map(|page| self.nav_row(*page, cx)))
            .child(logout_row(false, cx))
    }

    /// Lista que reemplaza al menú mientras se escribe en el buscador.
    fn results(&self, cx: &Context<Self>) -> Div {
        let t = cx.theme().tokens;
        let results = self.search_results(cx);
        let list = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(section_label("nav.results", t, cx));
        if results.is_empty() {
            return list.child(div().px(u(12.)).py(u(6.)).text_color(t.text_dim).child(
                crate::ui::text::selectable(
                    "no-results",
                    translate("nav.no_results").replacen(
                        "{}",
                        self.search.read(cx).value().trim(),
                        1,
                    ),
                    cx,
                ),
            ));
        }
        list.child(
            div()
                .id("search-results")
                .gap(u(2.))
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .track_scroll(&self.results_scroll)
                .children(results.into_iter().enumerate().map(|(i, hit)| {
                    let page = hit.page();
                    let picked = i == self.search_pick;
                    let active = matches!(hit, Hit::Page(_)) && page == self.prefs.page;
                    let result = nav_item(("result", i).into(), active, t)
                        .flex_none()
                        .gap(u(12.))
                        .px(u(12.))
                        .when(picked && !active, |d| d.bg(t.hover))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_result(hit, window, cx)
                        }));
                    match hit {
                        Hit::Page(page) => result
                            .child(nav_icon(page.icon(), active, t))
                            .child(div().flex_1().child(page.label()))
                            .child(
                                div()
                                    .text_size(u(FONT_XS))
                                    .text_color(t.text_faint)
                                    .when(!picked, |d| d.invisible())
                                    .child(translate("keys.enter")),
                            ),
                        Hit::Item(item) => {
                            let path = translate("nav.result_path")
                                .replacen("{}", page.label(), 1)
                                .replacen("{}", translate(item.section), 1);
                            result
                                .h(u(52.))
                                .child(icon(page.icon(), ICON_NAV, t.text_faint))
                                .child(
                                    div()
                                        .min_w_0()
                                        .flex_1()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .truncate()
                                                .line_height(u(19.))
                                                .child(translate(item.label)),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .line_height(u(16.))
                                                .text_size(u(FONT_XS))
                                                .text_color(t.text_faint)
                                                .child(path),
                                        ),
                                )
                        }
                    }
                })),
        )
    }

    fn brand(&self, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap(u(10.))
            .pl(u(6.))
            .mb(u(20.))
            // kitt: el ícono de voz en el color de acento en vez del ícono de la app.
            .child(
                svg()
                    .path(super::assets::KITT_MARK)
                    .flex_none()
                    .size(u(AVATAR))
                    .text_color(cx.theme().tokens.accent),
            )
            .child(div().flex_1().heading(FONT_MD, 18., cx).child(APP_NAME))
            .child(self.collapse_button(cx))
    }

    fn collapse_button(&self, cx: &Context<Self>) -> Stateful<Div> {
        icon_button("sidebar-toggle", Icon::Sidebar, cx).on_click(cx.listener(|this, _, _, cx| {
            this.prefs.sidebar_collapsed = !this.prefs.sidebar_collapsed;
            this.save_navigation(cx);
        }))
    }

    /// Fila de una página: ícono, nombre y contador opcional.
    fn nav_row(&self, page: Page, cx: &Context<Self>) -> Stateful<Div> {
        let t = cx.theme().tokens;
        let active = page == self.prefs.page;
        nav_item(
            ElementId::Name(format!("nav-{}", page.label_key()).into()),
            active,
            t,
        )
        .gap(u(12.))
        .px(u(12.))
        .on_click(cx.listener(move |this, _, _, cx| this.select_page(page, cx)))
        .child(nav_icon(page.icon(), active, t))
        .child(div().flex_1().child(page.label()))
        .when_some(page.badge(), |d, badge| d.child(badge_pill(badge, t)))
    }

    /// Entrada que se despliega, con sus páginas unidas por una línea en árbol.
    fn group(&self, group: &'static Group, cx: &Context<Self>) -> Div {
        let t = cx.theme().tokens;
        let open = self.prefs.open_groups.contains(group.id);
        let header = nav_item(
            ElementId::Name(format!("group-{}", group.id).into()),
            false,
            t,
        )
        .gap(u(12.))
        .px(u(12.))
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_group(group.id, cx)))
        .child(icon(group.icon, ICON_NAV, t.text))
        .child(div().flex_1().child(crate::i18n::t(group.label)))
        .child(chevron(group.id, open, ICON, t.text_dim));
        let last = group.pages.len().saturating_sub(1);
        let pages = div()
            .flex()
            .flex_col()
            .children(group.pages.iter().enumerate().map(|(i, &page)| {
                let active = page == self.prefs.page;
                div()
                    .flex()
                    .h(u(NAV_ITEM))
                    // La línea cae bajo el centro del ícono del grupo.
                    .pl(u(12. + ICON_NAV / 2. - 0.5))
                    .child(tree_branch(i == last, t))
                    .child(
                        nav_item(
                            ElementId::Name(format!("nav-{}", page.label_key()).into()),
                            active,
                            t,
                        )
                        .flex_1()
                        .h(u(NAV_ITEM - 2.))
                        .my(u(1.))
                        .px(u(12.))
                        .on_click(cx.listener(move |this, _, _, cx| this.select_page(page, cx)))
                        .child(page.label()),
                    )
            }));
        div().flex().flex_col().child(header).child(collapsible(
            format!("nav-{}", group.id),
            open,
            pages,
        ))
    }

    // ----- barra plegada -----

    fn rail(&self, cx: &Context<Self>) -> Div {
        let t = cx.theme().tokens;
        let rail = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(u(6.))
            .child(self.collapse_button(cx))
            .child(
                rail_button("rail-search".into(), false, t)
                    .mt(u(14.))
                    .bg(t.surface_alt)
                    .on_click(cx.listener(|this, _, window, cx| this.focus_search(window, cx)))
                    .child(icon(Icon::Search, ICON_NAV, t.text_dim)),
            );
        let mut menu = div()
            .id("menu-rail")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(u(6.))
            .overflow_y_scroll();
        for section in nav::SECTIONS {
            menu = menu.child(rail_dot(t));
            for entry in section.entries {
                menu = menu.child(self.rail_entry(entry, cx));
            }
        }
        rail.child(menu)
            .children(nav::FOOTER.iter().map(|&page| {
                rail_button(
                    format!("rail-{}", page.label_key()).into(),
                    page == self.prefs.page,
                    t,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.select_page(page, cx)))
                .child(nav_icon(page.icon(), page == self.prefs.page, t))
            }))
            .child(logout_row(true, cx))
    }

    fn rail_entry(&self, entry: &'static Entry, cx: &Context<Self>) -> Stateful<Div> {
        let t = cx.theme().tokens;
        match entry {
            Entry::Page(page) => {
                let page = *page;
                rail_button(
                    format!("rail-{}", page.label_key()).into(),
                    page == self.prefs.page,
                    t,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.select_page(page, cx)))
                .child(nav_icon(page.icon(), page == self.prefs.page, t))
            }
            // Un grupo se marca si contiene la página activa; al tocarlo abre la barra.
            Entry::Group(group) => rail_button(
                format!("rail-{}", group.id).into(),
                group.pages.contains(&self.prefs.page),
                t,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.prefs.sidebar_collapsed = false;
                this.prefs.open_groups.insert(group.id.to_owned());
                this.save_navigation(cx);
            }))
            .child(nav_icon(
                group.icon,
                group.pages.contains(&self.prefs.page),
                t,
            )),
        }
    }

    fn toggle_group(&mut self, id: &'static str, cx: &mut Context<Self>) {
        if !self.prefs.open_groups.remove(id) {
            self.prefs.open_groups.insert(id.to_owned());
        }
        self.save_navigation(cx);
    }
}

fn nav_icon(glyph: Icon, active: bool, t: Tokens) -> Svg {
    icon(glyph, ICON_NAV, if active { t.accent_ink } else { t.text })
}

/// Base de las filas de navegación: alto fijo, esquinas redondeadas y estados.
fn nav_item(id: ElementId, active: bool, t: Tokens) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .h(u(NAV_ITEM))
        .rounded(u(RADIUS_MD))
        .cursor_pointer()
        .when(active, |d| {
            d.bg(t.accent_soft)
                .text_color(t.accent_ink)
                .font_weight(FontWeight::MEDIUM)
        })
        .when(!active, |d| {
            d.text_color(t.text).hover(move |d| d.bg(t.hover))
        })
}

fn rail_button(id: ElementId, active: bool, t: Tokens) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .size(u(NAV_ITEM))
        .flex()
        .items_center()
        .justify_center()
        .rounded(u(RADIUS_MD))
        .cursor_pointer()
        .when(active, |d| d.bg(t.accent_soft).text_color(t.accent_ink))
        .when(!active, |d| {
            d.text_color(t.text).hover(move |d| d.bg(t.hover))
        })
}

/// Punto que separa las secciones en la barra plegada.
fn rail_dot(t: Tokens) -> Div {
    div()
        .flex_none()
        .size(u(4.))
        .my(u(12.))
        .rounded_full()
        .bg(t.text_faint)
}

/// Título de sección en mayúsculas, con letras espaciadas.
fn section_label(label: &'static str, t: Tokens, cx: &App) -> Div {
    div()
        .flex()
        .gap(u(1.2))
        .px(u(12.))
        .mt(u(16.))
        .mb(u(6.))
        .heading(FONT_XS, 18., cx)
        .text_color(t.text_faint)
        .child(crate::i18n::t(label).to_uppercase())
}

/// Contador redondo, en el color de los avisos.
fn badge_pill(label: &'static str, t: Tokens) -> Div {
    div()
        .flex_none()
        .min_w(u(20.))
        .h(u(20.))
        .px(u(5.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(t.error_soft)
        .text_color(t.error)
        .text_size(u(FONT_XS))
        .font_weight(FontWeight::MEDIUM)
        .child(label)
}

/// Rama del árbol de un grupo: línea vertical y codo redondeado hacia la página.
/// En la última página la línea termina en el codo. Se arma con bordes.
fn tree_branch(last: bool, t: Tokens) -> Div {
    let color = t.border_strong;
    let elbow = div()
        .absolute()
        .left_0()
        .top_0()
        .w(u(18.))
        .h(u(NAV_ITEM / 2.))
        .border_l_1()
        .border_b_1()
        .border_color(color)
        .rounded_bl(u(8.));
    div()
        .relative()
        .flex_none()
        .w(u(22.))
        .h_full()
        .child(elbow)
        .when(!last, |d| {
            d.child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .w(u(1.))
                    .h_full()
                    .bg(color),
            )
        })
}

/// «Salir» en rojo; cierra la app.
fn logout_row(rail: bool, cx: &App) -> Stateful<Div> {
    let t = cx.theme().tokens;
    let row = div()
        .id(if rail { "rail-logout" } else { "logout" })
        .flex()
        .items_center()
        .h(u(NAV_ITEM))
        .rounded(u(RADIUS_MD))
        .cursor_pointer()
        .text_color(t.error)
        .hover(move |d| d.bg(t.error_soft))
        // kitt: salir por el servicio.
        .on_click(|_, _, cx| super::quit(cx))
        .child(icon(Icon::Logout, ICON_NAV, t.error));
    if rail {
        row.flex_none().w(u(NAV_ITEM)).justify_center()
    } else {
        row.gap(u(12.)).px(u(12.)).child(crate::i18n::t("nav.quit"))
    }
}
