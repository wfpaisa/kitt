//! Ajustes de la ventana, el escritorio y las preferencias.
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

pub struct ResetPreferences;

pub struct SettingsPage {
    scroll: ScrollHandle,
    allow_blur: bool,
    launcher: LauncherStatus,
    confirming: bool,
    focus: FocusHandle,
    previous: Option<FocusHandle>,
}
impl EventEmitter<ResetPreferences> for SettingsPage {}

impl SettingsPage {
    pub fn new(allow_blur: bool, cx: &mut Context<Self>) -> Self {
        Self {
            scroll: ScrollHandle::new(),
            allow_blur,
            launcher: launcher::status(),
            confirming: false,
            focus: cx.focus_handle(),
            previous: None,
        }
    }

    fn preferences(&self, cx: &Context<Self>) -> Div {
        let path = prefs::path()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "Carpeta de configuración no disponible".into());
        let reset = Button::new("reset", "Restablecer")
            .danger()
            .on_click(cx.listener(|this, _, window, cx| {
                this.previous = window.focused(cx);
                this.confirming = true;
                window.focus(&this.focus, cx);
                cx.notify();
            }));
        section(
            "Preferencias",
            vec![
                row("Archivo", path_text("prefs-path", path, cx), div(), cx),
                row(
                    "Restablecer preferencias",
                    description(
                        "reset-help",
                        "Recupera la apariencia y la navegación iniciales.",
                        cx,
                    ),
                    reset,
                    cx,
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
                Button::new("cancel-reset", "Cancelar")
                    .on_click(cx.listener(|this, _, w, cx| this.cancel(w, cx))),
            )
            .child(
                Button::new("confirm-reset", "Restablecer")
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
            "¿Restablecer las preferencias?",
            "Tema, acento, desenfoque y barra lateral",
            "Se restaurarán el tema, el acento, el desenfoque y la barra lateral. Volverás a Componentes. El lanzador se conservará.",
            footer,
            &self.focus,
            move |w, cx| cancel((), w, cx),
            window,
            cx,
        )
    }
}

fn description(id: &'static str, text: &'static str, cx: &App) -> Stateful<Div> {
    selectable(id, text, cx)
        .text_color(cx.theme().tokens.text_dim)
        .text_size(u(FONT_SM))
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
                .child(selectable(title, title, cx).font_weight(FontWeight::SEMIBOLD))
                .child(detail),
        )
        .child(div().flex_none().child(control))
}

fn section(title: &'static str, rows: Vec<Div>, cx: &App) -> Div {
    let t = cx.theme().tokens;
    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(u(12.))
        .child(
            selectable(format!("settings-{title}"), title, cx)
                .text_size(u(FONT_LG))
                .line_height(u(24.))
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .rounded(u(RADIUS_LG))
                .bg(t.surface)
                .border_1()
                .border_color(t.border)
                .children(
                    rows.into_iter()
                        .enumerate()
                        .map(|(i, d)| d.when(i > 0, |d| d.border_t_1().border_color(t.border))),
                ),
        )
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
