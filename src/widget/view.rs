use super::{
    Action, BORDER, Card, FOOTER, GAP, PADDING, PROGRESS, Popup, REVEAL, TOP, View, close,
    model::{Rate, change_rate, initials, relative_time, seek_position},
};
use crate::{
    app,
    i18n::t,
    kitt::{
        settings::{Settings, Shared, rate_label},
        shortcuts::normalize_trigger,
    },
    pages::shortcut_caps,
    theme::ActiveTheme,
    ui::{Icon, icon, tooltip::Tooltip},
};
use gpui::{prelude::*, *};

const DARK: u32 = 0x17191e;
const GRAY: u32 = 0xc3c7cf;
const WHITE: u32 = 0xffffffd1;
const SOFT: u32 = 0xffffff21;
const BAR: f32 = 258.;
/// Radio de la tarjeta y del desenfoque de la ventana.
pub(super) const RADIUS: f32 = 18.;

fn row() -> Div {
    div().flex().items_center()
}
fn send(action: Action, cx: &mut App) {
    let tx = cx.global::<Popup>().tray.clone();
    cx.spawn(async move |_| {
        let _ = tx.send(action).await;
    })
    .detach();
}
fn button(glyph: Icon, key: &'static str, action: Action, size: f32) -> Stateful<Div> {
    let main = size == FOOTER;
    let color = if main { rgb(DARK) } else { rgb(GRAY) };
    row()
        .id(key)
        .group(key)
        .flex_none()
        .size(px(size))
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .when(main, |d| d.bg(rgba(WHITE)).hover(|d| d.bg(rgb(0xffffff))))
        .child(
            icon(glyph, 18., color)
                .size(px(if main { 24. } else { 17. }))
                .when(!main, |i| {
                    i.group_hover(key, |s| s.text_color(rgb(0xffffff)))
                }),
        )
        .tooltip(move |_, cx| cx.new(|_| Tooltip(key)).into())
        .on_click(move |_, window, cx| {
            if matches!(action, Action::Carpeta | Action::AbrirConfiguracion) {
                close(window, cx);
            }
            send(action, cx);
        })
}

fn top(v: &View, s: &Settings) -> Div {
    let mut line = row().h(px(TOP)).gap(px(6.)).text_size(px(12.));
    let label = div().flex_1().min_w_0().truncate();
    if v.busy {
        let status = t(if v.paused {
            "app.popup.paused"
        } else {
            "app.popup.reading"
        });
        line = line.child(
            label
                .text_size(px(14.))
                .child(format!("{status} · {}", v.voice)),
        );
    } else if let Some(last) = &v.latest {
        let (unit, n) = relative_time(last.created, chrono::Utc::now().timestamp());
        let ago = t(unit).replace("{}", &n.to_string());
        line = line
            .child(
                row()
                    .id("repeat")
                    .cursor_pointer()
                    .bg(rgba(SOFT))
                    .rounded(px(8.))
                    .px(px(8.))
                    .h_full()
                    .flex_none()
                    .child(format!("⟲ {}", t("app.popup.repeat")))
                    .on_click(|_, _, cx| send(Action::Ultima, cx)),
            )
            .child(
                label
                    .text_color(rgb(GRAY))
                    .child(t("app.popup.latest").replace("{}", &ago)),
            );
    } else {
        let combo = normalize_trigger(&s.shortcut);
        line = line
            .child(label.text_size(px(11.)).child(t("app.popup.hint")))
            .child(
                row()
                    .gap(px(3.))
                    .text_size(px(10.))
                    .overflow_hidden()
                    .children(shortcut_caps(&combo).map(|cap| {
                        div()
                            .rounded(px(4.))
                            .bg(rgba(SOFT))
                            .px(px(4.))
                            .line_height(px(18.))
                            .whitespace_nowrap()
                            .child(cap)
                    })),
            );
    }
    line.child(button(Icon::Power, "app.popup.power", Action::Salir, 24.))
}

struct VoiceTip(String);
impl Render for VoiceTip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .rounded(px(6.))
            .px(px(8.))
            .py(px(4.))
            .bg(rgb(0x363940))
            .text_color(rgb(0xffffff))
            .text_size(px(12.))
            .child(self.0.clone())
    }
}
fn voices(v: &View, s: &Settings) -> Div {
    let mut circles = row().h(px(28.)).flex_none();
    for (i, (name, path)) in v.voices.iter().enumerate() {
        let active = *name == s.voice_name;
        let tip = name.clone();
        let path = path.clone();
        let name = name.clone();
        circles = circles.child(
            row()
                .id(("voice", i))
                .size(px(28.))
                .rounded_full()
                .justify_center()
                .cursor_pointer()
                .when(i > 0, |d| d.ml(px(-6.)))
                .bg(rgb(if active { 0xffffff } else { 0x363940 }))
                .text_color(if active { rgb(DARK) } else { rgba(WHITE) })
                .text_size(px(11.))
                .child(initials(&name))
                .tooltip(move |_, cx| cx.new(|_| VoiceTip(tip.clone())).into())
                .on_click(move |_, _, cx| {
                    app::save(cx, |s| {
                        s.voice_name = name.clone();
                        s.voice_file = path.clone();
                    });
                    cx.refresh_windows();
                }),
        );
    }
    circles
}
fn rate(change: Rate, cx: &mut App) {
    app::save(cx, |s| change_rate(s, change));
    cx.refresh_windows();
}
fn footer(v: &View, s: &Settings) -> Div {
    let (glyph, key, action) = if !v.busy {
        (Icon::Play, "app.popup.selection", Action::LeerPrimaria)
    } else if v.paused {
        (Icon::Play, "app.resume", Action::Pausa)
    } else {
        (Icon::Pause, "app.pauseNow", Action::Pausa)
    };
    row()
        .h(px(FOOTER))
        .gap(px(4.))
        .child(voices(v, s))
        .child(
            row()
                .id("rate")
                .h(px(28.))
                .px(px(5.))
                .cursor_pointer()
                .text_size(px(13.))
                .child(rate_label(s.playback_rate, s.language))
                .on_click(|_, _, cx| rate(Rate::Cycle, cx))
                .on_scroll(|e, _, cx| {
                    let y = e.delta.pixel_delta(px(16.)).y;
                    if y != px(0.) {
                        rate(if y > px(0.) { Rate::Up } else { Rate::Down }, cx);
                    }
                }),
        )
        .child(div().flex_1())
        .child(button(Icon::Folder, "app.folder", Action::Carpeta, 28.))
        .child(button(
            Icon::Settings,
            "app.popup.settings",
            Action::AbrirConfiguracion,
            28.,
        ))
        .when(v.busy, |d| {
            d.child(button(Icon::Stop, "app.stop", Action::Detener, 28.))
        })
        .child(button(glyph, key, action, FOOTER))
}
fn position(x: Pixels) -> f32 {
    ((f32::from(x) - PADDING - BORDER) / BAR).clamp(0., 1.)
}
impl Card {
    fn release(&mut self, e: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.dragging {
            self.dragging = false;
            if let Some(i) = seek_position(&cx.global::<Popup>().view, position(e.position.x)) {
                send(Action::Saltar(i), cx);
            }
            cx.notify();
        }
    }
    fn progress(&self, v: &View, cx: &Context<Self>) -> Div {
        let (progress, seconds) = if v.busy {
            (
                f32::from(v.reading.progress) / 1000.,
                v.reading.elapsed_tenths / 10,
            )
        } else {
            v.latest
                .as_ref()
                .map_or((0., 0), |last| (1., last.duration))
        };
        let thickness = if self.pointer.is_some() { 5. } else { 3. };
        let bar = row()
            .id("seek")
            .relative()
            .w(px(BAR))
            .flex_none()
            .h_full()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|card, e: &MouseDownEvent, _, cx| {
                    card.dragging = true;
                    card.pointer = Some(position(e.position.x));
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|card, e: &MouseMoveEvent, _, cx| {
                card.pointer = Some(position(e.position.x));
                cx.notify();
            }))
            .on_hover(cx.listener(|card, over: &bool, _, cx| {
                if !over {
                    card.pointer = None;
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::release))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::release))
            .child(
                div()
                    .rounded_full()
                    .bg(rgba(SOFT))
                    .w_full()
                    .h(px(thickness))
                    .child(
                        div()
                            .rounded_full()
                            .bg(rgba(WHITE))
                            .w(px(BAR * progress))
                            .h_full(),
                    ),
            )
            .when_some(self.pointer, |d, p| {
                d.child(
                    div()
                        .absolute()
                        .left(px((BAR - 1.) * p))
                        .top(px(4.))
                        .w(px(1.))
                        .h(px(10.))
                        .bg(rgb(GRAY)),
                )
            });
        row().h(px(PROGRESS)).justify_between().child(bar).child(
            div()
                .text_size(px(12.))
                .text_color(rgb(GRAY))
                .child(format!("{}:{:02}", seconds / 60, seconds % 60)),
        )
    }
}
impl Render for Card {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root =
            div()
                .track_focus(&self.focus)
                .size_full()
                .on_key_down(|e: &KeyDownEvent, w, cx| {
                    if e.keystroke.key == "escape" {
                        close(w, cx);
                    }
                });
        let Some(elapsed) = self.opened.elapsed().checked_sub(REVEAL) else {
            return root;
        };
        let opacity = (elapsed.as_secs_f32() / 0.1).min(1.);
        if opacity < 1. {
            window.request_animation_frame();
        }
        let s = cx.global::<Shared>().get();
        let v = &cx.global::<Popup>().view;
        root.opacity(opacity)
            .flex()
            .flex_col()
            .font_family(cx.theme().font.clone())
            .text_color(rgba(WHITE))
            // Con desenfoque, la mitad de opacidad deja ver el fondo borroso detrás.
            .bg(if cx.theme().blur {
                rgba(0x17191e80)
            } else {
                rgb(DARK)
            })
            .rounded(px(RADIUS))
            .border(px(BORDER))
            .border_color(rgba(SOFT))
            .p(px(PADDING))
            .gap(px(GAP))
            .child(top(v, &s))
            .child(self.progress(v, cx))
            .child(footer(v, &s))
    }
}

#[core::prelude::v1::test]
fn coordenadas_de_la_barra() {
    for (x, expected) in [(0., 0.), (17., 0.), (146., 0.5), (275., 1.), (340., 1.)] {
        assert_eq!(position(px(x)), expected);
    }
}
