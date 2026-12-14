//! Galería interactiva. Las entidades conservan sus valores al navegar.

mod buttons;
mod form;
mod messages;
mod misc;

use crate::{
    theme::*,
    ui::{
        Icon,
        input::TextInput,
        select::{Select, Selected},
        shortcut::ShortcutRecorder,
        text::selectable,
    },
};
use gpui::{prelude::*, *};

const STATES: &[(&str, bool)] = &[
    ("Todos", true),
    ("Pagados", true),
    ("Pendientes", true),
    ("Fallidos (sin permiso)", false),
];

#[derive(Clone, Copy)]
enum Dialog {
    Details,
    Delete,
}

pub struct ComponentsPage {
    scroll: ScrollHandle,
    form_anchor: ScrollAnchor,
    email: Entity<TextInput>,
    invalid: Entity<TextInput>,
    account: Entity<TextInput>,
    search: Entity<TextInput>,
    select: Entity<Select>,
    shortcuts: Vec<(&'static str, Entity<ShortcutRecorder>)>,
    state: usize,
    remember: bool,
    annual: bool,
    weekly: bool,
    period: usize,
    filters: [bool; 2],
    tags: [bool; 2],
    dialog: Option<Dialog>,
    dialog_focus: FocusHandle,
    previous_focus: Option<FocusHandle>,
}

impl ComponentsPage {
    /// La combinación de «Buscar pedidos», la que se cambia en la demo de atajos.
    pub fn is_search_shortcut(&self, keystroke: &Keystroke, cx: &App) -> bool {
        self.shortcuts
            .first()
            .is_some_and(|(_, r)| r.read(cx).matches(keystroke))
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_none() {
            self.select.update(cx, |select, cx| select.close(cx));
            self.form_anchor.scroll_to(window, cx);
            window.focus(&self.search.focus_handle(cx), cx);
        }
    }

    pub fn new(cx: &mut Context<Self>) -> Self {
        let state = 1;
        let select = cx.new(|cx| Select::new(STATES, state, cx));
        cx.subscribe(&select, |this, _, event: &Selected, cx| {
            this.state = event.0;
            cx.notify();
        })
        .detach();
        // Cada grabador conoce a los demás para no repetir combinación.
        let shortcuts: Vec<(&'static str, Entity<ShortcutRecorder>)> = [
            ("Buscar pedidos", &["Ctrl", "K"][..]),
            ("Nuevo pedido", &["Ctrl", "Shift", "N"][..]),
            ("Exportar", &[][..]),
        ]
        .into_iter()
        .map(|(name, keys)| (name, cx.new(|cx| ShortcutRecorder::new(name, keys, cx))))
        .collect();
        for (i, (_, recorder)) in shortcuts.iter().enumerate() {
            let others = shortcuts
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(_, (_, r))| r.downgrade())
                .collect();
            recorder.update(cx, |r, _| r.set_others(others));
        }
        let scroll = ScrollHandle::new();
        Self {
            shortcuts,
            form_anchor: ScrollAnchor::for_handle(scroll.clone()),
            scroll,
            email: cx.new(|cx| TextInput::new("", "nombre@empresa.com", cx)),
            invalid: cx.new(|cx| TextInput::new("elena@plane", "", cx).error()),
            account: cx.new(|cx| TextInput::new("ACC-90412", "", cx).disabled()),
            search: cx
                .new(|cx| TextInput::new("#AR-4821", "Número de pedido", cx).icon(Icon::Search)),
            select,
            state,
            remember: true,
            annual: false,
            weekly: true,
            period: 1,
            filters: [true, false],
            tags: [true, true],
            dialog: None,
            dialog_focus: cx.focus_handle(),
            previous_focus: None,
        }
    }
}

fn group(title: &'static str, description: &'static str, cx: &App) -> Div {
    div().flex_none().flex().flex_col().gap(u(16.)).child(
        div()
            .flex()
            .flex_col()
            .gap(u(4.))
            .child(
                selectable(format!("group-title-{title}"), title, cx)
                    .text_size(u(FONT_LG))
                    .line_height(u(24.))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                selectable(format!("group-desc-{title}"), description, cx)
                    .text_color(cx.theme().tokens.text_dim),
            ),
    )
}

fn pair(left: Div, right: Div) -> Div {
    div()
        .flex()
        .gap(u(16.))
        .child(left.flex_1())
        .child(right.flex_1())
}

fn row() -> Div {
    div().flex().flex_wrap().items_center().gap(u(8.))
}
fn column() -> Div {
    div().flex().flex_col().gap(u(12.))
}

impl Render for ComponentsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = div()
            .id("components-scroll")
            .flex()
            .flex_col()
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(u(28.))
                    .p(u(24.))
                    .child(self.buttons(cx))
                    .child(self.form(cx))
                    .child(self.messages(cx))
                    .child(self.misc(cx)),
            );
        div()
            .flex_1()
            .min_h_0()
            .relative()
            .child(content)
            .when_some(self.dialog, |d, kind| d.child(self.modal(kind, window, cx)))
    }
}
