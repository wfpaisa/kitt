use super::{
    Anchor, Item, Page,
    form::{Form, bar, row, tool},
    index::destinations,
};
use crate::{
    app,
    i18n::t,
    kitt::settings::{IndicatorColor, IndicatorMonitor, IndicatorPosition, IndicatorSize, Shared},
    theme::*,
    ui::{
        Icon,
        button::Button,
        dialog::dialog,
        segmented::segmented,
        select::{Select, Selected},
        toggle::switch,
        tooltip::Tooltip,
    },
};
use gpui::{prelude::*, *};

destinations! {
    Indicator, IndicatorAnchor,
    "app.preview" => {
        Preview => ("app.preview", None, "app.try"),
        Help => ("app.help", None, "app.pause"),
    }
    "app.location" => {
        Visible => ("app.showIndicator", None, "app.hidden"),
        Position => ("app.position", None, "app.positions"),
        Monitor => ("app.monitor", None, "app.activeMonitor"),
        ClickThrough => ("app.clickThrough", None, "app.clickThrough"),
    }
    "app.appearance" => {
        Style => ("app.style", None, "app.styles"),
        Size => ("app.size", None, "app.sizes"),
        Color => ("app.color", None, "app.color"),
    }
}

const POSITIONS: [IndicatorPosition; 3] = [
    IndicatorPosition::Top,
    IndicatorPosition::Bottom,
    IndicatorPosition::Cursor,
];
const STYLES: &[&str] = &[
    "app.nav.section",
    "app.dots",
    "app.ring",
    "app.ribbon",
    "app.mirror",
];
pub struct IndicatorPage {
    animation: crate::hud::window::Animation,
    demo: crate::hud::window::Animation,
    form: Form,
    last_position: IndicatorPosition,
    monitor: Entity<Select>,
    monitors: Vec<crate::kitt::shell_bridge::Monitor>,
    query: Option<Task<()>>,
    help: bool,
    focus: FocusHandle,
    previous: Option<FocusHandle>,
}
impl IndicatorPage {
    pub fn new(visible: bool, cx: &mut Context<Self>) -> Self {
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
            last_position: IndicatorPosition::Top,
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
        let anchor = if anchor == IndicatorAnchor::Monitor && self.monitors.len() < 2 {
            IndicatorAnchor::Visible
        } else {
            anchor
        };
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
            IndicatorPosition::Top | IndicatorPosition::Cursor => ("app.pauseHelp", "app.stopTop"),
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
    fn colors(&self, current: IndicatorColor, hidden: bool, cx: &Context<Self>) -> Div {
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
                    .when(!hidden, |d| d.cursor_pointer())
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
                        if hidden {
                            return;
                        }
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
        let hidden = s.indicator_position == IndicatorPosition::Hidden;
        if !hidden {
            self.last_position = s.indicator_position;
        }
        let visible = switch(
            "show-indicator",
            "",
            !hidden,
            true,
            cx.listener(|page, _, _, cx| {
                app::save(cx, |s| {
                    s.indicator_position = if s.indicator_position == IndicatorPosition::Hidden {
                        page.last_position
                    } else {
                        IndicatorPosition::Hidden
                    }
                });
                cx.notify();
            }),
            cx,
        );
        let position = segmented(
            "position",
            &["app.top", "app.bottom", "app.cursor"],
            self.last_position as usize,
            cx.processor(move |_, i, _, cx| {
                if hidden {
                    return;
                }
                app::save(cx, |s| s.indicator_position = POSITIONS[i]);
                cx.notify();
            }),
            cx,
        );
        let size = segmented(
            "size",
            &["app.small", "app.medium", "app.large"],
            s.indicator_size as usize,
            cx.processor(move |_, i, _, cx| {
                if hidden {
                    return;
                }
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
        let preview = if hidden || app::playing(cx) {
            preview.disabled()
        } else {
            preview
        };
        let help = tool("help", Icon::Info, "app.help", cx).on_click(cx.listener(
            |page, _, window, cx| {
                page.previous = window.focused(cx);
                page.help = true;
                window.focus(&page.focus, cx);
                cx.notify();
            },
        ));

        let actions = bar()
            .child(
                self.form
                    .targets
                    .mark(Anchor::Indicator(Help), div().child(help), cx),
            )
            .child(preview);
        let screen = div()
            .flex()
            .flex_col()
            .h(u(170.))
            .min_h(px(216.))
            .rounded(u(RADIUS_MD))
            .bg(tokens.bg)
            .border_1()
            .border_color(tokens.border)
            .when(s.indicator_position == IndicatorPosition::Bottom, |d| {
                d.justify_end()
            })
            .map(|d| {
                if hidden {
                    d.items_center()
                        .justify_center()
                        .text_color(tokens.text_dim)
                        .child(t("app.hiddenNotice"))
                } else {
                    d.child(self.animation.preview(&s, false, w, cx).flex_none())
                }
            });
        let preview = self.form.section_with_action(
            "app.preview",
            vec![(Anchor::Indicator(Preview), div().p(u(10.)).child(screen))],
            Some(actions),
            cx,
        );
        let reset = tool("reset-indicator", Icon::Reset, "app.reset", cx).on_click(cx.listener(
            |_, _, _, cx| {
                app::save(cx, |s| {
                    let defaults = crate::kitt::settings::Settings::default();
                    s.indicator_color = defaults.indicator_color;
                    s.indicator_size = defaults.indicator_size;
                    s.indicator_style = defaults.indicator_style;
                    s.indicator_position = defaults.indicator_position;
                });
                cx.notify();
            },
        ));
        let styles = div().flex().gap(u(8.)).children(
            crate::hud::window::Animation::thumbnails(s.indicator_color).map(|(style, image)| {
                let key = STYLES[style as usize];
                let selected = style == s.indicator_style;
                div()
                    .id(key)
                    .flex_1()
                    .min_w_0()
                    .rounded(u(RADIUS_MD))
                    .border_1()
                    .border_color(if selected {
                        tokens.accent
                    } else {
                        tokens.border
                    })
                    .bg(tokens.field)
                    .flex()
                    .flex_col()
                    .items_center()
                    .p(u(6.))
                    .gap(u(4.))
                    .text_size(u(12.))
                    .text_color(if selected {
                        tokens.text
                    } else {
                        tokens.text_dim
                    })
                    .child(div().w_full().h(u(40.)).child(image))
                    .child(t(key))
                    .when(!hidden, |d| {
                        d.cursor_pointer()
                            .hover(move |d| d.bg(tokens.hover))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                app::save(cx, |s| s.indicator_style = style);
                                cx.notify();
                            }))
                    })
            }),
        );
        let appearance = self
            .form
            .section_with_action(
                "app.appearance",
                vec![
                    (
                        Anchor::Indicator(Style),
                        div()
                            .px(u(16.))
                            .py(u(12.))
                            .flex()
                            .flex_col()
                            .gap(u(8.))
                            .child(t("app.style"))
                            .child(styles),
                    ),
                    row(&ITEMS[Size as usize], size, cx),
                    row(
                        &ITEMS[Color as usize],
                        self.colors(s.indicator_color, hidden, cx),
                        cx,
                    ),
                ],
                (!hidden).then(|| div().child(reset)),
                cx,
            )
            .when(hidden, |d| d.opacity(0.5));
        let (anchor, position) = row(&ITEMS[Position as usize], position, cx);
        let mut rows = vec![
            row(&ITEMS[Visible as usize], visible, cx),
            (anchor, position.when(hidden, |d| d.opacity(0.5))),
        ];
        if self.monitors.len() > 1 && self.last_position != IndicatorPosition::Cursor {
            rows.push(self.monitor_row(s.indicator_monitor, hidden, cx));
        }
        if crate::hud::window::supports_click_through(w) {
            let passive = switch(
                "indicator-click-through",
                "",
                s.indicator_click_through,
                !hidden,
                cx.listener(|_, _, _, cx| {
                    app::save(cx, |s| {
                        s.indicator_click_through = !s.indicator_click_through
                    });
                    cx.notify();
                }),
                cx,
            );
            rows.push(row(&ITEMS[ClickThrough as usize], passive, cx));
        }
        let location = self.form.section("app.location", rows, cx);
        self.form
            .content([preview, appearance, location])
            .when(self.help, |d| d.child(self.help(&s, w, cx)))
    }
}
