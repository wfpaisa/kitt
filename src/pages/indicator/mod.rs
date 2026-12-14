use super::{
    Anchor, Item, Page,
    form::{Form, row},
    index::destinations,
};
use crate::{
    app,
    i18n::t,
    kitt::settings::{IndicatorColor, IndicatorPosition, IndicatorSize, IndicatorStyle, Shared},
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
    form: Form,
    style: Entity<Select>,
    help: bool,
    focus: FocusHandle,
    previous: Option<FocusHandle>,
}
impl IndicatorPage {
    pub fn new(cx: &mut Context<Self>) -> Self {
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
        Self {
            form: Form::new(ITEMS),
            style,
            help: false,
            focus: cx.focus_handle(),
            previous: None,
        }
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
    fn help(&self, position: IndicatorPosition, w: &Window, cx: &Context<Self>) -> Deferred {
        let footer = div().child(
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
        div().flex().gap(u(6.)).children(
            IndicatorColor::ALL
                .into_iter()
                // Las seis paletas cromáticas y, si ya estaba guardada, Mono.
                .filter(|&color| color != IndicatorColor::Mono || color == current)
                .map(|color| {
                    let key = names[color as usize];
                    let [a, b, c] = color.palette().map(rgb);
                    let half = |top, bottom| {
                        div().w_full().h(u(10.)).bg(linear_gradient(
                            180.,
                            linear_color_stop(top, 0.),
                            linear_color_stop(bottom, 1.),
                        ))
                    };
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
                            div()
                                .size(u(20.))
                                .rounded_full()
                                .overflow_hidden()
                                .child(half(a, b).rounded_t(u(10.)))
                                .child(half(b, c).rounded_b(u(10.))),
                        )
                }),
        )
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
                    .h(u(s.indicator_style.dimensions().1
                        * s.indicator_size.scale()
                        + 32.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(tokens.text_dim)
                    .child(t("app.preview")),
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
        let section = self.form.section(
            "app.nav.indicator",
            vec![
                row(&ITEMS[Position as usize], position, cx),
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
        self.form.content([section]).when(self.help, |d| {
            d.child(self.help(s.indicator_position, w, cx))
        })
    }
}
