use super::{
    Anchor, Item, Page,
    form::{Form, row},
    index::destinations,
};
use crate::{
    app,
    i18n::t,
    kitt::settings::{
        IndicatorColor, IndicatorMonitor, IndicatorPosition, IndicatorSize, IndicatorStyle, Shared,
    },
    theme::*,
    ui::{
        button::Button,
        dialog::dialog,
        segmented::segmented,
        select::{Select, Selected},
        tooltip::Tooltip,
    },
};
use gpui::{prelude::*, *};

destinations! {
    Indicator, IndicatorAnchor,
    "app.nav.indicator" => {
        Position => ("app.position", None, "app.positions"),
        Monitor => ("app.monitor", None, "app.activeMonitor"),
        Style => ("app.style", None, "app.styles"),
        Size => ("app.size", None, "app.sizes"),
        Color => ("app.color", None, "app.color"),
        Preview => ("app.preview", None, "app.try"),
        Help => ("app.help", None, "app.pause"),
    }
}

const POSITIONS: [IndicatorPosition; 3] = [
    IndicatorPosition::Top,
    IndicatorPosition::Bottom,
    IndicatorPosition::Hidden,
];
const STYLES: &[(&str, bool)] = &[
    ("app.nav.section", true),
    ("app.dots", true),
    ("app.ring", true),
    ("app.ribbon", true),
    ("app.mirror", true),
];
pub struct IndicatorPage {
    animation: crate::hud::window::Animation,
    demo: crate::hud::window::Animation,
    form: Form,
    style: Entity<Select>,
    monitor: Entity<Select>,
    monitors: Vec<crate::kitt::shell_bridge::Monitor>,
    query: Option<Task<()>>,
    help: bool,
    focus: FocusHandle,
    previous: Option<FocusHandle>,
}
impl IndicatorPage {
    pub fn new(visible: bool, cx: &mut Context<Self>) -> Self {
        let index = cx.global::<Shared>().get().indicator_style as usize;
        let style = cx.new(|cx| Select::new(STYLES, index, cx));
        cx.subscribe(&style, |_, select, event: &Selected, cx| {
            if !app::save(cx, |s| s.indicator_style = IndicatorStyle::ALL[event.0]) {
                let index = cx.global::<Shared>().get().indicator_style as usize;
                select.update(cx, |s, cx| s.set_selected(index, cx));
            }
            cx.notify();
        })
        .detach();
        let monitor = cx.new(|cx| Select::new(&[("app.activeMonitor", true)], 0, cx));
        cx.subscribe(&monitor, |page, _, event: &Selected, cx| {
            let choice = match event.0 {
                0 => IndicatorMonitor::Active,
                i => {
                    let Some(monitor) = page.monitors.get(i - 1) else {
                        return;
                    };
                    IndicatorMonitor::Index(monitor.index)
                }
            };
            app::save(cx, |s| s.indicator_monitor = choice);
            cx.notify();
        })
        .detach();
        let mut page = Self {
            monitor,
            monitors: Vec::new(),
            query: None,
            animation: Default::default(),
            demo: Default::default(),
            form: Form::new(ITEMS),
            style,
            help: false,
            focus: cx.focus_handle(),
            previous: None,
        };
        if visible {
            page.set_visible(true, cx);
        }
        page
    }

    pub fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.monitors.clear();
        self.query = visible.then(|| {
            let updates = crate::hud::window::monitors(cx);
            cx.spawn(async move |page, cx| {
                while let Ok(monitors) = updates.recv().await {
                    if page
                        .update(cx, |page, cx| {
                            page.monitors = monitors;
                            cx.notify();
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
        });
        cx.notify();
    }

    fn monitor_row(
        &self,
        choice: IndicatorMonitor,
        hidden: bool,
        cx: &mut Context<Self>,
    ) -> (Anchor, Div) {
        let enabled = !hidden && !self.monitors.is_empty();
        let mut labels = vec![t("app.activeMonitor").into()];
        let mut selected = 0;
        for m in &self.monitors {
            if choice == IndicatorMonitor::Index(m.index) {
                selected = labels.len();
            }
            let mut label = format!(
                "{} {} · {} × {}",
                t("app.monitor"),
                m.index + 1,
                m.width,
                m.height
            );
            if m.primary {
                label.push_str(&format!(" ({})", t("app.primaryMonitor")));
            }
            labels.push(label.into());
        }
        self.monitor.update(cx, |select, cx| {
            select.set_dynamic(labels, selected, enabled, cx)
        });
        let (anchor, control) = row(
            &ITEMS[IndicatorAnchor::Monitor as usize],
            div().w(u(330.)).child(self.monitor.clone()),
            cx,
        );
        (anchor, control.when(!enabled, |d| d.opacity(0.5)))
    }
    pub fn reveal(&mut self, anchor: IndicatorAnchor, w: &mut Window, cx: &mut Context<Self>) {
        self.form
            .targets
            .reveal(Anchor::Indicator(anchor), w, cx, |p| &mut p.form.targets)
    }
    fn close(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.help = false;
        if let Some(previous) = self.previous.take() {
            w.focus(&previous, cx);
        }
        cx.notify();
    }
    fn help(
        &mut self,
        settings: &crate::kitt::settings::Settings,
        w: &Window,
        cx: &Context<Self>,
    ) -> Deferred {
        let position = settings.indicator_position;
        let footer = div()
            .w_full()
            .flex()
            .flex_col()
            .items_end()
            .child(self.demo.preview(settings, true, w, cx))
            .child(
                Button::new("ok", "app.ok")
                    .primary()
                    .on_click(cx.listener(|page, _, w, cx| page.close(w, cx))),
            );
        let close = cx.processor(|page, (), w, cx| page.close(w, cx));
        let (summary, body) = match position {
            IndicatorPosition::Hidden => ("app.hiddenNotice", "app.unhide"),
            IndicatorPosition::Top => ("app.pauseHelp", "app.stopTop"),
            IndicatorPosition::Bottom => ("app.pauseHelp", "app.stopBottom"),
        };
        dialog(
            "app.help",
            summary,
            body,
            footer,
            &self.focus,
            move |w, cx| close((), w, cx),
            w,
            cx,
        )
    }
    fn colors(&self, current: IndicatorColor, cx: &Context<Self>) -> Div {
        let tokens = cx.theme().tokens;
        let names = [
            "app.aurora",
            "app.ocean",
            "app.red",
            "app.fire",
            "app.forest",
            "app.rose",
            "app.mono",
        ];
        div()
            .flex()
            .gap(u(6.))
            .children(IndicatorColor::ALL.into_iter().map(|color| {
                let key = names[color as usize];
                let [a, _, c] = color.palette().map(rgb);
                div()
                    .id(key)
                    .cursor_pointer()
                    .size(u(30.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_2()
                    .border_color(if color == current {
                        tokens.accent
                    } else {
                        Rgba::default()
                    })
                    .hover(move |d| d.bg(tokens.hover))
                    .tooltip(move |_, cx| cx.new(|_| Tooltip(key)).into())
                    .on_click(cx.listener(move |_, _, _, cx| {
                        app::save(cx, |s| s.indicator_color = color);
                        cx.notify();
                    }))
                    .child(
                        // Un solo círculo: GPUI limita el radio de cada mitad a la mitad de su alto
                        // y las dos mitades se veían como un cuadrado redondeado.
                        div().size(u(20.)).rounded_full().bg(linear_gradient(
                            180.,
                            linear_color_stop(a, 0.),
                            linear_color_stop(c, 1.),
                        )),
                    )
            }))
    }
}
impl Render for IndicatorPage {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use IndicatorAnchor::*;
        let s = cx.global::<Shared>().get();
        let tokens = cx.theme().tokens;
        let position = segmented(
            "position",
            &["app.top", "app.bottom", "app.hidden"],
            s.indicator_position as usize,
            cx.processor(|_, i, _, cx| {
                app::save(cx, |s| s.indicator_position = POSITIONS[i]);
                cx.notify();
            }),
            cx,
        );
        let size = segmented(
            "size",
            &["app.small", "app.medium", "app.large"],
            s.indicator_size as usize,
            cx.processor(|_, i, _, cx| {
                app::save(cx, |s| s.indicator_size = IndicatorSize::ALL[i]);
                cx.notify();
            }),
            cx,
        );
        let preview = Button::new("preview", "app.try")
            .primary()
            .on_click(|_, _, cx| {
                cx.global::<Shared>()
                    .indicator_preview
                    .store(true, std::sync::atomic::Ordering::Release)
            });
        let hidden = s.indicator_position == IndicatorPosition::Hidden;
        let preview = if hidden || app::playing(cx) {
            preview.disabled()
        } else {
            preview
        };
        let area = div()
            .px(u(20.))
            .py(u(18.))
            .flex()
            .flex_col()
            .gap(u(10.))
            .child(
                div()
                    .rounded(u(RADIUS_MD))
                    .bg(tokens.bg)
                    .child(self.animation.preview(&s, false, w, cx)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(u(12.))
                    .when(hidden, |d| d.child(t("app.hiddenNotice")))
                    .child(preview),
            );
        let help = Button::new("help", "app.help")
            .secondary()
            .on_click(cx.listener(|page, _, window, cx| {
                page.previous = window.focused(cx);
                page.help = true;
                window.focus(&page.focus, cx);
                cx.notify();
            }));
        let monitor = self.monitor_row(s.indicator_monitor, hidden, cx);
        let section = self.form.section(
            "app.nav.indicator",
            vec![
                row(&ITEMS[Position as usize], position, cx),
                monitor,
                row(
                    &ITEMS[Style as usize],
                    div().w(u(200.)).child(self.style.clone()),
                    cx,
                ),
                row(&ITEMS[Size as usize], size, cx),
                row(
                    &ITEMS[Color as usize],
                    self.colors(s.indicator_color, cx),
                    cx,
                ),
                (Anchor::Indicator(Preview), area),
                (
                    Anchor::Indicator(Help),
                    div().p(u(18.)).flex().justify_end().child(help),
                ),
            ],
            cx,
        );
        self.form
            .content([section])
            .when(self.help, |d| d.child(self.help(&s, w, cx)))
    }
}
