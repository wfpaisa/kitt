//! Selector de una opción. La lista se ancla al botón incluso dentro del scroll.
mod scrollbar;
use super::{
    Icon,
    button::Control,
    icon,
    input::{self, InputChanged, TextInput},
    motion,
    text::selectable,
};
use crate::theme::*;
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc};

use crate::i18n::{self, Lang};
/// Minúsculas y sin tildes, para que «medicion» encuentre «Medición».
pub(crate) fn normalize(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter(|c| !('\u{0300}'..='\u{036f}').contains(c))
        .map(|c| match c {
            'ç' => 'c',
            'ñ' => 'n',
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            c => c,
        })
        .collect::<String>()
        .replace('œ', "oe")
}

pub struct Selected(pub usize);

enum Options {
    /// Claves de i18n, se traducen al dibujar.
    Keys(&'static [(&'static str, bool)]),
    /// Texto tal cual, como los nombres de idioma.
    Native(&'static [(&'static str, bool)]),
    /// Familias tipográficas: cada opción se dibuja con su fuente.
    Fonts(Vec<SharedString>),
    // kitt: etiquetas que cambian al conectar pantallas.
    Dynamic(Vec<SharedString>, bool),
}

impl Options {
    fn len(&self) -> usize {
        match self {
            Self::Keys(items) | Self::Native(items) => items.len(),
            Self::Fonts(names) | Self::Dynamic(names, _) => names.len(),
        }
    }

    fn label(&self, i: usize) -> SharedString {
        match self {
            Self::Keys(items) => i18n::t(items[i].0).into(),
            Self::Native(items) => items[i].0.into(),
            Self::Dynamic(names, _) => names[i].clone(),
            Self::Fonts(names) => {
                let name = &names[i];
                if name.as_ref() == FONT_UI {
                    font_label(FONT_UI).into()
                } else {
                    name.clone()
                }
            }
        }
    }

    fn enabled(&self, i: usize) -> bool {
        match self {
            Self::Keys(items) | Self::Native(items) => items[i].1,
            Self::Fonts(_) => true,
            Self::Dynamic(_, enabled) => *enabled,
        }
    }

    /// Conserva los índices originales y devuelve la posición a resaltar en la lista.
    fn filtered(&self, query: &str, selected: usize) -> (Vec<usize>, Option<usize>) {
        let visible: Vec<usize> = (0..self.len())
            .filter(|&i| query.is_empty() || normalize(&self.label(i)).contains(query))
            .collect();
        let pos = visible
            .iter()
            .position(|&i| i == selected && self.enabled(i))
            .or_else(|| visible.iter().position(|&i| self.enabled(i)));
        (visible, pos)
    }

    fn font(&self, i: usize) -> Option<SharedString> {
        match self {
            Self::Fonts(names) => names.get(i).cloned(),
            _ => None,
        }
    }
}

pub struct Select {
    options: Options,
    selected: usize,
    filter: Option<Entity<TextInput>>,
    visible: Vec<usize>,
    highlighted: Option<usize>,
    scroll: UniformListScrollHandle,
    scrollbar: scrollbar::Scrollbar,
    open: bool,
    focus: FocusHandle,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}
impl EventEmitter<Selected> for Select {}

impl Select {
    pub fn new(
        options: &'static [(&'static str, bool)],
        selected: usize,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::with_options(Options::Keys(options), selected, cx)
    }

    fn with_options(options: Options, selected: usize, cx: &mut Context<Self>) -> Self {
        Self {
            filter: None,
            visible: Vec::new(),
            highlighted: None,
            options,
            selected,
            scroll: UniformListScrollHandle::new(),
            scrollbar: Default::default(),
            open: false,
            focus: cx.focus_handle().tab_stop(true),
            bounds: Default::default(),
        }
    }

    pub fn languages(cx: &mut Context<Self>) -> Self {
        static NAMES: std::sync::LazyLock<[(&str, bool); 5]> =
            std::sync::LazyLock::new(|| Lang::ALL.map(|lang| (lang.native_name(), true)));
        Self::with_options(Options::Native(&*NAMES), i18n::current() as usize, cx)
    }

    pub fn fonts(names: Vec<SharedString>, selected: usize, cx: &mut Context<Self>) -> Self {
        Self::with_options(Options::Fonts(names), selected, cx).filterable(cx)
    }

    // kitt: actualizar etiquetas y disponibilidad sin perder la suscripción.
    pub fn set_dynamic(
        &mut self,
        labels: Vec<SharedString>,
        selected: usize,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        if matches!(&self.options, Options::Dynamic(old, state) if *old == labels && *state == enabled)
        {
            self.set_selected(selected, cx);
            return;
        }
        self.open = false;
        self.options = Options::Dynamic(labels, enabled);
        self.selected = selected;
        self.focus = self.focus.clone().tab_stop(enabled);
        cx.notify();
    }

    pub fn set_selected(&mut self, i: usize, cx: &mut Context<Self>) {
        if self.selected != i && i < self.options.len() {
            self.selected = i;
            cx.notify();
        }
    }

    fn label(&self, i: usize) -> Div {
        let label = if i < self.options.len() {
            self.options.label(i)
        } else {
            i18n::t("common.choose").into()
        };
        div()
            .min_w_0()
            .truncate()
            .when_some(self.options.font(i), |d, font| d.font_family(font))
            .child(label)
    }

    pub fn native(
        options: &'static [(&'static str, bool)],
        selected: usize,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::with_options(Options::Native(options), selected, cx)
    }
    pub fn filterable(mut self, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| TextInput::new("", "common.filter", cx).icon(Icon::Search));
        cx.subscribe(&filter, |this, field, _: &InputChanged, cx| {
            let query = normalize(field.read(cx).value());
            this.refresh_options(&query);
            cx.notify();
        })
        .detach();
        self.filter = Some(filter);
        self
    }
    fn refresh_options(&mut self, query: &str) {
        let (visible, pos) = self.options.filtered(query, self.selected);
        self.visible = visible;
        self.highlighted = pos.map(|p| self.visible[p]);
        if !self.visible.is_empty() {
            self.scroll
                .scroll_to_item_strict(pos.unwrap_or(0), ScrollStrategy::Center);
        }
    }
    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // kitt: no abrir el desplegable deshabilitado desde el teclado ni el ratón.
        if matches!(self.options, Options::Dynamic(_, false)) {
            return;
        }
        self.open = true;
        self.refresh_options("");
        if let Some(filter) = &self.filter {
            filter.update(cx, |field, cx| field.sync_value("", cx));
            window.focus(&filter.focus_handle(cx), cx);
        } else {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            self.scrollbar.release();
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }
    fn choose(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = i;
        self.close(window, cx);
        cx.emit(Selected(i));
    }
    fn navigate(&mut self, key: &str, cx: &mut Context<Self>) {
        let current = self
            .visible
            .iter()
            .position(|i| Some(*i) == self.highlighted);
        let mut enabled = self
            .visible
            .iter()
            .enumerate()
            .filter(|(_, i)| self.options.enabled(**i));
        let next = match key {
            "home" => enabled.next(),
            "end" => enabled.next_back(),
            "up" => enabled.rfind(|(pos, _)| current.is_none_or(|cur| *pos < cur)),
            _ => enabled.find(|(pos, _)| current.is_none_or(|cur| *pos > cur)),
        };
        if let Some((pos, &i)) = next {
            self.highlighted = Some(i);
            self.scroll.scroll_to_item(pos, ScrollStrategy::Nearest);
            cx.notify();
        }
    }
    fn key_down(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = e.keystroke.key.as_str();
        match (self.open, key) {
            (false, "enter" | "space" | "down" | "up") => self.open(window, cx),
            (true, "escape") => self.close(window, cx),
            (true, "enter") => {
                if let Some(i) = self.highlighted {
                    self.choose(i, window, cx)
                }
            }
            (true, "up" | "down" | "home" | "end") => self.navigate(key, cx),
            (true, "tab") => {
                self.close(window, cx);
                return;
            }
            _ => return,
        }
        cx.stop_propagation();
    }
    fn row(&self, i: usize, cx: &Context<Self>) -> Div {
        let t = cx.theme().tokens;
        let active = i == self.selected;
        let enabled = self.options.enabled(i);
        div().h(u(34.)).pr(u(8.)).child(
            div()
                .id(i)
                .flex()
                .items_center()
                .justify_between()
                .h(u(32.))
                .px(u(8.))
                .rounded(u(RADIUS_SM))
                .when(active, |d| d.text_color(t.accent_ink))
                .when(self.highlighted == Some(i), |d| d.bg(t.hover))
                .when(!enabled, |d| d.opacity(0.45))
                .when(enabled, |d| {
                    d.cursor_pointer()
                        .on_mouse_move(cx.listener(move |this, _, _, cx| {
                            if !this.scrollbar.dragging() && this.highlighted != Some(i) {
                                this.highlighted = Some(i);
                                cx.notify();
                            }
                        }))
                        .on_click(
                            cx.listener(move |this, _, window, cx| this.choose(i, window, cx)),
                        )
                })
                .child(self.label(i))
                .when(active, |d| d.child(icon(Icon::Tick, 16., t.accent_ink))),
        )
    }

    fn menu(&self, cx: &Context<Self>) -> Deferred {
        let bounds = self.bounds.get();
        let list = div()
            .id("options")
            .flex_none()
            .w(bounds.size.width)
            .p(u(5.))
            .map(|d| popup(d, cx))
            .on_mouse_down_out(cx.listener(|this, e: &MouseDownEvent, window, cx| {
                if !this.bounds.get().contains(&e.position) {
                    this.close(window, cx);
                }
            }))
            .when_some(self.filter.clone(), |d, field| {
                d.child(div().flex_none().h(u(44.)).child(field))
            })
            .when(self.visible.is_empty(), |d| {
                d.child(
                    selectable("no-results", i18n::t("common.no_results"), cx)
                        .px(u(8.))
                        .h(u(34.))
                        .line_height(u(34.))
                        .text_color(cx.theme().tokens.text_dim),
                )
            })
            .when(!self.visible.is_empty(), |d| {
                d.child(
                    uniform_list(
                        "items",
                        self.visible.len(),
                        cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                            range.map(|pos| this.row(this.visible[pos], cx)).collect()
                        }),
                    )
                    .h(u((self.visible.len() as f32 * 34.)
                        .min(if self.filter.is_some() { 264. } else { 308. })))
                    .group("select-items")
                    .track_scroll(&self.scroll)
                    .with_decoration(self.scrollbar.bind(&self.scroll)),
                )
            });
        deferred(
            anchored()
                .attach(bounds, Anchor::BottomLeft)
                .offset(point(px(0.), px(4.)))
                // Entra con fundido bajando 6 px hasta su sitio.
                .child(
                    list.with_animation("select-enter", motion::enter(180), |list, d| {
                        list.opacity(d).relative().top(u(-6. * (1. - d)))
                    }),
                ),
        )
        .with_priority(1)
    }
}

impl Render for Select {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().tokens;
        let bounds = self.bounds.clone();
        let open = self.open;
        let control = Control::new(cx);
        let (fill_hover, edge_hover) = (control.fill_hover, control.edge_hover);
        let button = div()
            .id("select")
            .flex()
            .items_center()
            .justify_between()
            .h(u(38.))
            .pl(u(12.))
            .pr(u(10.))
            .rounded(u(11.))
            .border_1()
            .border_color(if open { edge_hover } else { control.edge })
            .bg(control.fill)
            .shadow(control.shadows)
            .when(self.focus.is_focused(window), |s| {
                s.border_color(t.accent).shadow(vec![
                    BoxShadow::new(px(0.), px(0.), t.accent.into()).spread_radius(px(1.)),
                ])
            })
            .font_weight(FontWeight::MEDIUM)
            // kitt: reflejar el estado deshabilitado.
            .when(!matches!(self.options, Options::Dynamic(_, false)), |d| {
                d.cursor_pointer()
                    .hover(move |d| d.bg(fill_hover).border_color(edge_hover))
            })
            .child(self.label(self.selected))
            .child(icon(Icon::ChevronDown, 14., t.text_faint))
            .on_click(cx.listener(|this, _, window, cx| {
                if this.open {
                    this.close(window, cx)
                } else {
                    this.open(window, cx)
                }
            }));
        div()
            .flex_1()
            .min_w_0()
            .text_size(u(14.))
            .track_focus(&self.focus)
            // El campo enlaza Inicio y Fin a acciones antes de procesar las teclas.
            .capture_action(cx.listener(|this, _: &input::Home, _, cx| {
                if this.open {
                    this.navigate("home", cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &input::End, _, cx| {
                if this.open {
                    this.navigate("end", cx);
                    cx.stop_propagation();
                }
            }))
            .on_key_down(cx.listener(Self::key_down))
            .on_children_prepainted(move |children, window, _| {
                // Si se desplaza el botón, vuelve a anclar la lista.
                if bounds.replace(children[0]) != children[0] && open {
                    window.request_animation_frame();
                }
            })
            .child(button)
            .when(self.open, |d| d.child(self.menu(cx)))
    }
}

pub(super) fn popup(d: Stateful<Div>, cx: &App) -> Stateful<Div> {
    let t = cx.theme().tokens;
    d.occlude()
        .flex()
        .flex_col()
        .overflow_hidden()
        .bg(t.surface)
        .border_1()
        .border_color(t.border_strong)
        .rounded(u(11.))
        // Flota sobre la tarjeta, que es del mismo color: la sombra la despega.
        .shadow(if cx.theme().is_light() {
            vec![
                BoxShadow::new(px(0.), px(2.), black().opacity(0.06)).blur_radius(px(3.)),
                BoxShadow::new(px(0.), px(12.), black().opacity(0.14)).blur_radius(px(16.)),
            ]
        } else {
            vec![
                BoxShadow::new(px(0.), px(2.), black().opacity(0.3)).blur_radius(px(3.)),
                BoxShadow::new(px(0.), px(12.), black().opacity(0.5)).blur_radius(px(16.)),
            ]
        })
}

#[cfg(test)]
mod tests {
    use super::{Options, normalize};

    #[test]
    fn filtered_indices() {
        let options = Options::Native(&[
            ("Chile", true),
            ("México", false),
            ("Perú", true),
            ("日本", true),
            ("España", true),
        ]);
        assert_eq!(options.filtered("e", 4), (vec![0, 1, 2, 4], Some(3)));
        assert_eq!(options.filtered("ex", 0), (vec![1], None));
        assert_eq!(options.filtered("peru", 0), (vec![2], Some(0)));
        assert_eq!(options.filtered("xyz", 0), (vec![], None));
    }

    #[test]
    fn normalize_labels() {
        assert_eq!(
            normalize("ÁÉÍÓÚ ÜÑ àèìòù âêîôû Ç México España 日本"),
            "aeiou un aeiou aeiou c mexico espana 日本"
        );
    }
}
