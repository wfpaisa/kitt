//! Galería interactiva. Las entidades conservan sus valores al navegar.

mod index;
use super::{Anchor, Targets};
pub use index::{ComponentsAnchor, ITEMS};
mod buttons;
mod form;
mod messages;
mod misc;

use crate::{
    theme::*,
    ui::{
        Icon,
        alert::Tone,
        date::{Date, DateChanged, DatePicker},
        input::TextInput,
        menu::{ActionMenu, MenuAction, MenuItem},
        rating::{Rating, RatingChanged},
        select::{Select, Selected},
        shortcut::ShortcutRecorder,
        slider::Slider,
        text::selectable,
        textarea::TextArea,
        toast,
    },
};
use gpui::{prelude::*, *};

const ACTIONS: &[MenuItem] = &[
    MenuItem {
        label: "actions.edit",
        icon: Icon::Edit,
        danger: false,
        separator: false,
    },
    MenuItem {
        label: "actions.duplicate",
        icon: Icon::Copy,
        danger: false,
        separator: false,
    },
    MenuItem {
        label: "components.orders.export",
        icon: Icon::Download,
        danger: false,
        separator: false,
    },
    MenuItem {
        label: "actions.delete",
        icon: Icon::Delete,
        danger: true,
        separator: true,
    },
];
const PATH: [&str; 4] = [
    "breadcrumbs.home",
    "nav.group.data",
    "nav.reports",
    "breadcrumbs.sales",
];

const STATES: &[(&str, bool)] = &[
    ("components.orders.all", true),
    ("components.orders.paid", true),
    ("components.orders.pending", true),
    ("components.orders.failed", false),
];

#[derive(Clone, Copy)]
enum Dialog {
    Details,
    Delete,
}

#[cfg(debug_assertions)]
pub struct PreviewBridge;
#[cfg(debug_assertions)]
impl EventEmitter<PreviewBridge> for ComponentsPage {}

pub struct ComponentsPage {
    scroll: ScrollHandle,
    targets: Targets,

    date: Entity<DatePicker>,
    delivery: Date,
    notes: Entity<TextArea>,
    slider: Entity<Slider>,
    rating: Entity<Rating>,
    stars: u8,
    actions: Entity<ActionMenu>,
    depth: usize,
    email: Entity<TextInput>,
    invalid: Entity<TextInput>,
    account: Entity<TextInput>,
    search: Entity<TextInput>,
    select: Entity<Select>,
    country: Entity<Select>,
    shortcuts: Vec<(&'static str, Entity<ShortcutRecorder>)>,
    state: usize,
    remember: bool,
    annual: bool,
    weekly: bool,
    period: usize,
    filters: [bool; 2],
    tags: [bool; 2],
    /// Pregunta abierta del acordeón; una sola a la vez.
    faq: Option<usize>,
    dialog: Option<Dialog>,
    dialog_focus: FocusHandle,
    previous_focus: Option<FocusHandle>,
}

impl ComponentsPage {
    pub fn reveal(
        &mut self,
        anchor: ComponentsAnchor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.targets
            .reveal(Anchor::Components(anchor), window, cx, |page| {
                &mut page.targets
            });
    }

    /// La combinación de «Buscar pedidos», la que se cambia en la demo de atajos.
    pub fn is_search_shortcut(&self, keystroke: &Keystroke, cx: &App) -> bool {
        self.shortcuts
            .first()
            .is_some_and(|(_, r)| r.read(cx).matches(keystroke))
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_none() {
            self.date.update(cx, |s, cx| s.close(window, cx));
            self.actions.update(cx, |s, cx| s.close(window, cx));
            for field in [&self.select, &self.country] {
                field.update(cx, |select, cx| select.close(window, cx));
            }
            self.targets
                .scroll_to(Anchor::Components(ComponentsAnchor::Fields), window, cx);
            window.focus(&self.search.focus_handle(cx), cx);
        }
    }

    pub fn new(window: &Window, cx: &mut Context<Self>) -> Self {
        let delivery = Date {
            year: 2026,
            month: 12,
            day: 18,
        };
        let date = cx.new(|cx| DatePicker::new(Some(delivery), cx));
        cx.subscribe(&date, |s, _, event: &DateChanged, cx| {
            s.delivery = event.0;
            cx.notify()
        })
        .detach();
        let rating = cx.new(|cx| Rating::new(4, 5, cx));
        let stars = rating.read(cx).value();
        cx.subscribe(&rating, |s, _, event: &RatingChanged, cx| {
            s.stars = event.0;
            cx.notify()
        })
        .detach();
        let actions = cx.new(|cx| ActionMenu::new("actions.label", ACTIONS, cx));
        cx.subscribe_in(&actions, window, |s, _, event: &MenuAction, w, cx| {
            let item = &ACTIONS[event.0];
            if item.danger {
                s.open(Dialog::Delete, w, cx)
            } else {
                toast::push(cx, Tone::Info, "actions.label", item.label)
            }
        })
        .detach();
        let state = 1;
        let select = cx.new(|cx| Select::new(STATES, state, cx));
        cx.subscribe(&select, |this, _, event: &Selected, cx| {
            this.state = event.0;
            cx.notify();
        })
        .detach();
        // Cada grabador conoce a los demás para no repetir combinación.
        let shortcuts: Vec<(&'static str, Entity<ShortcutRecorder>)> = [
            ("components.orders.search", &["Ctrl", "F"][..]),
            ("components.orders.new", &["Ctrl", "Shift", "N"][..]),
            ("components.orders.export", &[][..]),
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
            date,
            delivery,
            rating,
            stars,
            actions,
            depth: PATH.len(),
            notes: cx.new(|cx| {
                TextArea::new("", "notes.placeholder", cx)
                    .rows(3, 6)
                    .limit(280)
            }),
            slider: cx.new(|cx| {
                Slider::new(0., 2000., 50., 1200., cx)
                    .label("slider.amount")
                    .format(form::amount)
            }),
            shortcuts,
            targets: Targets::new(&scroll, ITEMS),
            scroll,
            email: cx.new(|cx| TextInput::new("", "components.orders.email", cx)),
            invalid: cx.new(|cx| TextInput::new("elena@plane", "", cx).error()),
            account: cx.new(|cx| TextInput::new("ACC-90412", "", cx).disabled()),
            search: cx.new(|cx| {
                TextInput::new("#AR-4821", "components.orders.number", cx).icon(Icon::Search)
            }),
            select,
            country: cx.new(|cx| Select::native(COUNTRIES, 4, cx).filterable(cx)),
            state,
            remember: true,
            annual: false,
            weekly: true,
            period: 1,
            filters: [true, false],
            tags: [true, true],
            faq: Some(0),
            dialog: None,
            dialog_focus: cx.focus_handle(),
            previous_focus: None,
        }
    }
}

impl ComponentsPage {
    fn mark(&self, anchor: ComponentsAnchor, d: Div, cx: &App) -> Div {
        self.targets.mark(Anchor::Components(anchor), d, cx)
    }
    fn card(&self, anchor: ComponentsAnchor, body: impl IntoElement, cx: &App) -> Div {
        let item = &ITEMS[anchor as usize];
        self.mark(
            anchor,
            crate::ui::card::card(
                item.label,
                item.detail.expect("Descripción de tarjeta"),
                body,
                cx,
            ),
            cx,
        )
    }
    fn group(&self, anchor: ComponentsAnchor, cx: &App) -> Div {
        let item = &ITEMS[anchor as usize];
        let title = item.label;
        let description = item.detail.expect("Descripción del grupo");
        div().flex_none().flex().flex_col().gap(u(16.)).child(
            self.mark(
                anchor,
                div()
                    .flex()
                    .flex_col()
                    .gap(u(4.))
                    .child(
                        selectable(format!("group-title-{title}"), crate::i18n::t(title), cx)
                            .heading(FONT_LG, 24., cx),
                    )
                    .child(
                        selectable(
                            format!("group-desc-{title}"),
                            crate::i18n::t(description),
                            cx,
                        )
                        .text_color(cx.theme().tokens.text_dim),
                    ),
                cx,
            ),
        )
    }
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

const COUNTRIES: &[(&str, bool)] = &[
    ("Argentina", true),
    ("Brasil", true),
    ("Canada", true),
    ("Chile", true),
    ("Colombia", true),
    ("Deutschland", true),
    ("España", true),
    ("France", true),
    ("India", true),
    ("Italia", true),
    ("日本", true),
    ("México", true),
    ("Nederland", true),
    ("Perú", true),
    ("Portugal", true),
    ("Schweiz", true),
    ("United Kingdom", true),
    ("United States", true),
    ("Uruguay", true),
    ("中国", true),
];
