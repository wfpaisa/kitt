//! Ajustes de la ventana, el escritorio y las preferencias.
mod index;
use super::{Anchor, Targets};
use crate::ui::color::{ColorChanged, ColorPicker, Dismiss};
pub use index::{ITEMS, SettingsAnchor};
use std::{cell::Cell, rc::Rc};
mod appearance;
mod integration;

use crate::{
    app::{
        launcher::{self, LauncherStatus},
        prefs,
    },
    theme::*,
    ui::{button::Button, dialog::dialog, text::selectable},
};
use gpui::{prelude::*, *};

use crate::{
    i18n::{self, Lang},
    ui::select::{Select, Selected},
};
pub fn bridge_link(cx: &App) -> Stateful<Div> {
    div()
        .id("bridge-link")
        .cursor_pointer()
        .text_size(u(FONT_SM))
        .text_color(cx.theme().tokens.accent_ink)
        .hover(|d| d.underline())
        .child(i18n::t("bridge.link"))
        .on_click(|_, _, cx| cx.open_url(crate::app::extension::REPO))
}
pub struct LanguageChanged(pub Lang);
impl EventEmitter<LanguageChanged> for SettingsPage {}
pub struct ResetPreferences;

pub struct SettingsPage {
    picker: Entity<ColorPicker>,
    picker_open: bool,
    picker_anchor: Rc<Cell<Bounds<Pixels>>>,
    font: Entity<Select>,
    text_weight: Entity<Select>,
    title_weight: Entity<Select>,
    language: Entity<Select>,
    scroll: ScrollHandle,
    targets: Targets,
    allow_blur: bool,
    launcher: LauncherStatus,
    pub(crate) bridge: Option<crate::app::extension::State>,
    bridge_busy: bool,
    confirming: bool,
    focus: FocusHandle,
    previous: Option<FocusHandle>,
}
impl EventEmitter<ResetPreferences> for SettingsPage {}

impl SettingsPage {
    pub fn reveal(&mut self, anchor: SettingsAnchor, window: &mut Window, cx: &mut Context<Self>) {
        self.targets
            .reveal(Anchor::Settings(anchor), window, cx, |page| {
                &mut page.targets
            });
    }

    pub fn new(allow_blur: bool, cx: &mut Context<Self>) -> Self {
        let scroll = ScrollHandle::new();
        let names = available_fonts(cx);
        let selected = names
            .iter()
            .position(|name| name == &cx.theme().font)
            .unwrap_or(0);
        let font = cx.new(|cx| Select::fonts(names.clone(), selected, cx));
        cx.subscribe(&font, {
            let names = names.clone();
            move |_, _, choice: &Selected, cx| Theme::set_font(cx, names[choice.0].clone())
        })
        .detach();
        cx.observe_global::<Theme>(move |this, cx| {
            let selected = names
                .iter()
                .position(|name| name == &cx.theme().font)
                .unwrap_or(0);
            this.font
                .update(cx, |select, cx| select.set_selected(selected, cx));
            // Restablecer también cambia los grosores desde fuera de los selectores.
            let typography = cx.theme().typography;
            for (select, role) in [
                (this.text_weight.clone(), TypeRole::Text),
                (this.title_weight.clone(), TypeRole::Title),
            ] {
                let i = weight_index(typography.weight_value(role));
                select.update(cx, |select, cx| select.set_selected(i, cx));
            }
        })
        .detach();
        let text_weight = weight_select(TypeRole::Text, cx);
        let title_weight = weight_select(TypeRole::Title, cx);
        let picker_anchor = Rc::new(Cell::new(Bounds::default()));
        let picker = cx.new(|cx| ColorPicker::new(picker_anchor.clone(), cx));
        cx.subscribe(&picker, |_, _, e: &ColorChanged, cx| {
            Theme::set_custom_accent(cx, e.0)
        })
        .detach();
        cx.subscribe(&picker, |this, _, _: &Dismiss, cx| {
            this.picker_open = false;
            cx.notify();
        })
        .detach();
        Self {
            picker,
            picker_open: false,
            picker_anchor,
            font,
            text_weight,
            title_weight,
            language: {
                let language = cx.new(Select::languages);
                cx.subscribe(&language, |_, _, choice: &Selected, cx| {
                    cx.emit(LanguageChanged(Lang::ALL[choice.0]))
                })
                .detach();
                language
            },
            targets: Targets::new(&scroll, ITEMS),
            scroll,
            allow_blur,
            launcher: launcher::status(),
            bridge: None,
            bridge_busy: false,
            confirming: false,
            focus: cx.focus_handle(),
            previous: None,
        }
    }

    fn preferences(&self, cx: &Context<Self>) -> Div {
        let path = prefs::path()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| i18n::t("settings.preferences.unavailable").into());
        let reset = Button::new("reset", "common.reset")
            .danger()
            .on_click(cx.listener(|this, _, window, cx| {
                this.previous = window.focused(cx);
                this.confirming = true;
                window.focus(&this.focus, cx);
                cx.notify();
            }));
        self.section(
            "settings.preferences.title",
            vec![
                (
                    SettingsAnchor::File,
                    row(
                        "settings.preferences.file",
                        path_text("prefs-path", path, cx),
                        div(),
                        cx,
                    ),
                ),
                (
                    SettingsAnchor::Reset,
                    row(
                        "settings.preferences.reset.title",
                        description("reset-help", "settings.preferences.reset.help", cx),
                        reset,
                        cx,
                    ),
                ),
            ],
            cx,
        )
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.confirming = false;
        if let Some(previous) = self.previous.take() {
            window.focus(&previous, cx);
        }
        cx.notify();
    }

    fn confirmation(&self, window: &Window, cx: &Context<Self>) -> Deferred {
        let footer = div()
            .flex()
            .gap(u(10.))
            .child(
                Button::new("cancel-reset", "common.cancel")
                    .on_click(cx.listener(|this, _, w, cx| this.cancel(w, cx))),
            )
            .child(
                Button::new("confirm-reset", "common.reset")
                    .danger()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.confirming = false;
                        this.previous = None;
                        cx.emit(ResetPreferences);
                        cx.notify();
                    })),
            );
        let cancel = cx.processor(|this, (), w, cx| this.cancel(w, cx));
        dialog(
            "settings.preferences.reset.confirm",
            "settings.preferences.reset.summary",
            "settings.preferences.reset.body",
            footer,
            &self.focus,
            move |w, cx| cancel((), w, cx),
            window,
            cx,
        )
    }
}

/// Grosores del selector, en el orden de `WEIGHTS`.
const WEIGHT_OPTIONS: &[(&str, bool)] = &[
    ("settings.appearance.weight.light", true),
    ("settings.appearance.weight.regular", true),
    ("settings.appearance.weight.medium", true),
    ("settings.appearance.weight.semibold", true),
    ("settings.appearance.weight.bold", true),
];

fn weight_index(weight: u16) -> usize {
    WEIGHTS.iter().position(|&w| w == weight).unwrap_or(1)
}

fn weight_select(role: TypeRole, cx: &mut Context<SettingsPage>) -> Entity<Select> {
    let selected = weight_index(cx.theme().typography.weight_value(role));
    let select = cx.new(|cx| Select::new(WEIGHT_OPTIONS, selected, cx));
    cx.subscribe(&select, move |_, _, choice: &Selected, cx| {
        if let Some(&weight) = WEIGHTS.get(choice.0) {
            Theme::set_type_weight(cx, role, weight);
        }
    })
    .detach();
    select
}

fn description(id: &'static str, text: &'static str, cx: &App) -> Stateful<Div> {
    selectable(id, crate::i18n::t(text), cx)
        .text_color(cx.theme().tokens.text_dim)
        .body(FONT_SM, 18., cx)
}

fn path_text(id: &'static str, path: String, cx: &App) -> Stateful<Div> {
    selectable(id, path, cx)
        .font_family(FONT_MONO)
        .text_size(u(FONT_XS))
        .text_color(cx.theme().tokens.text_dim)
        .truncate()
}

fn row(title: &'static str, detail: impl IntoElement, control: impl IntoElement, cx: &App) -> Div {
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
                .child(selectable(title, crate::i18n::t(title), cx).heading(FONT_BODY, 18., cx))
                .child(detail),
        )
        .child(div().flex_none().child(control))
}

impl SettingsPage {
    fn section(&self, title: &'static str, rows: Vec<(SettingsAnchor, Div)>, cx: &App) -> Div {
        let t = cx.theme().tokens;
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(u(12.))
            .child(
                selectable(format!("settings-{title}"), crate::i18n::t(title), cx)
                    .heading(FONT_LG, 24., cx),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .rounded(u(RADIUS_LG))
                    .bg(t.surface)
                    .border_1()
                    .border_color(t.border)
                    .children(rows.into_iter().enumerate().map(|(i, (anchor, d))| {
                        self.targets.mark(
                            Anchor::Settings(anchor),
                            d.when(i > 0, |d| d.border_t_1().border_color(t.border)),
                            cx,
                        )
                    })),
            )
    }
}
impl Render for SettingsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = div()
            .id("settings-scroll")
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
                    .child(self.appearance(cx))
                    .child(self.integration(cx))
                    .child(self.preferences(cx)),
            );
        div()
            .flex_1()
            .min_h_0()
            .relative()
            .child(content)
            .when(self.confirming, |d| d.child(self.confirmation(window, cx)))
    }
}
