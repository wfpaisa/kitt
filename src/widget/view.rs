use super::{
    Action, BORDER, Card, FOOTER, GAP, PADDING, PROGRESS, Popup, SCALE, TOP, Translation, View,
    close,
    model::{Rate, change_rate, initials, relative_time, seek_position},
    scaled,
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
const BAR: f32 = super::WIDTH - 2. * (PADDING + BORDER);
const BARS: usize = 62;
const WAVE: f32 = PROGRESS - 16.;
/// Radio de la tarjeta y del desenfoque de la ventana.
pub(super) const RADIUS: f32 = 22.;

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
fn button(glyph: Icon, key: &'static str, action: Action, size: f32, cx: &App) -> Stateful<Div> {
    let main = size == FOOTER;
    let color = if main { rgb(0xffffff) } else { rgb(GRAY) };
    let tokens = cx.theme().tokens;
    row()
        .id(key)
        .group(key)
        .flex_none()
        .size(scaled(size))
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .when(main, |d| {
            d.bg(tokens.accent)
                .hover(move |d| d.bg(tokens.accent_hover))
        })
        .child(
            icon(glyph, 18., color)
                .size(scaled(if main { 29. } else { 19. }))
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

fn top(v: &View, s: &Settings, cx: &App) -> Div {
    let mut line = row().h(scaled(TOP)).gap(scaled(6.)).text_size(scaled(12.));
    let label = div().flex_1().min_w_0();
    let title = |title: &'static str, detail: String| {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .truncate()
                    .text_color(rgb(0xf7f7fa))
                    .text_size(scaled(16.))
                    .line_height(scaled(21.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t(title)),
            )
            .child(
                div()
                    .truncate()
                    .line_height(scaled(17.))
                    .text_color(rgb(GRAY))
                    .child(detail),
            )
    };
    if v.busy {
        let status = if v.paused {
            "app.popup.paused"
        } else {
            "app.popup.reading"
        };
        line = line.child(title(status, v.voice.clone()));
    } else if let Some(last) = &v.latest {
        let (unit, n) = relative_time(last.created, chrono::Utc::now().timestamp());
        let ago = t(unit).replace("{}", &n.to_string());
        line = line
            .child(title(
                "app.popup.latest",
                format!("{ago} · {}", s.voice_name),
            ))
            .child(
                row()
                    .id("repeat")
                    .cursor_pointer()
                    .bg(rgba(SOFT))
                    .hover(|d| d.bg(rgba(0xffffff36)))
                    .rounded_full()
                    .px(scaled(12.))
                    .gap(scaled(6.))
                    .h(scaled(34.))
                    .flex_none()
                    .child(icon(Icon::Refresh, 16., rgba(WHITE)).size(scaled(16.)))
                    .child(t("app.popup.repeat"))
                    .on_click(|_, _, cx| send(Action::Ultima, cx)),
            );
    } else {
        let combo = normalize_trigger(&s.shortcut);
        line = line
            .child(label.text_size(scaled(11.)).child(t("app.popup.hint")))
            .child(
                row()
                    .gap(scaled(3.))
                    .text_size(scaled(10.))
                    .overflow_hidden()
                    .children(shortcut_caps(&combo).map(|cap| {
                        div()
                            .rounded(scaled(4.))
                            .bg(rgba(SOFT))
                            .px(scaled(4.))
                            .line_height(scaled(18.))
                            .whitespace_nowrap()
                            .child(cap)
                    })),
            );
    }
    line.child(button(
        Icon::Power,
        "app.popup.power",
        Action::Salir,
        32.,
        cx,
    ))
}

struct VoiceTip(String);
impl Render for VoiceTip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .rounded(scaled(6.))
            .px(scaled(8.))
            .py(scaled(4.))
            .bg(rgb(0x363940))
            .text_color(rgb(0xffffff))
            .text_size(scaled(12.))
            .child(self.0.clone())
    }
}
fn voices(v: &View, s: &Settings) -> Div {
    let mut circles = row().gap(scaled(6.)).flex_none();
    for (i, (name, path)) in v.voices.iter().enumerate() {
        let active = *name == s.voice_name;
        let tip = name.clone();
        let path = path.clone();
        let name = name.clone();
        circles = circles.child(
            row()
                .id(("voice", i))
                .size(scaled(34.))
                .rounded_full()
                .justify_center()
                .cursor_pointer()
                .hover(|d| d.opacity(0.8))
                .bg(rgb(if active { 0xffffff } else { 0x363940 }))
                .text_color(if active { rgb(DARK) } else { rgba(WHITE) })
                .text_size(scaled(11.))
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
fn footer(v: &View, s: &Settings, cx: &App) -> Div {
    let (glyph, key, action) = if !v.busy {
        (Icon::Play, "app.popup.selection", Action::LeerPrimaria)
    } else if v.paused {
        (Icon::Play, "app.resume", Action::Pausa)
    } else {
        (Icon::Pause, "app.pauseNow", Action::Pausa)
    };
    row()
        .h(scaled(FOOTER))
        .gap(scaled(6.))
        .child(voices(v, s))
        .child(
            row()
                .id("rate")
                .h(scaled(34.))
                .px(scaled(11.))
                .rounded_full()
                .bg(rgba(SOFT))
                .hover(|d| d.bg(rgba(0xffffff36)))
                .cursor_pointer()
                .text_size(scaled(13.))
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
        .child(button(Icon::Folder, "app.folder", Action::Carpeta, 32., cx))
        .child(button(
            Icon::Settings,
            "app.popup.settings",
            Action::AbrirConfiguracion,
            32.,
            cx,
        ))
        .when(v.busy, |d| {
            d.child(button(Icon::Stop, "app.stop", Action::Detener, 32., cx))
        })
        .child(
            div()
                .mx(scaled(4.))
                .w(scaled(1.))
                .h(scaled(20.))
                .bg(rgba(SOFT)),
        )
        .child(button(glyph, key, action, FOOTER, cx))
}
fn position(x: Pixels) -> f32 {
    ((f32::from(x) / SCALE - PADDING - BORDER) / BAR).clamp(0., 1.)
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
        let (progress, elapsed, total) = timeline(v);
        let accent = cx.theme().tokens.accent;
        let enabled = if v.busy {
            !v.reading.ranges.is_empty()
        } else {
            v.latest.is_some()
        };
        let bar = row()
            .id("seek")
            .relative()
            .w(scaled(BAR))
            .flex_none()
            .h(scaled(WAVE))
            .justify_between()
            .when(enabled, |d| {
                d.cursor_pointer()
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
            })
            .children((0..BARS).map(|i| {
                let played = (i as f32 + 0.5) / BARS as f32 <= progress;
                let height = if v.busy || v.latest.is_some() {
                    wave_height(i)
                } else {
                    5.
                };
                div()
                    .w(scaled(4.))
                    .h(scaled(height))
                    .rounded_full()
                    .bg(if played { accent } else { rgba(0xffffff38) })
            }))
            .when_some(self.pointer.filter(|_| enabled), |d, p| {
                d.child(
                    div()
                        .absolute()
                        .left(scaled((BAR - 2.) * p))
                        .top(scaled(1.))
                        .w(scaled(2.))
                        .h(scaled(WAVE - 2.))
                        .rounded_full()
                        .bg(rgb(0xffffff)),
                )
            });
        div()
            .flex()
            .flex_col()
            .h(scaled(PROGRESS))
            .child(bar)
            .child(
                row()
                    .justify_between()
                    .text_size(scaled(12.))
                    .line_height(scaled(16.))
                    .text_color(rgb(GRAY))
                    .child(clock(elapsed))
                    .child(total),
            )
    }
}

fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn timeline(v: &View) -> (f32, u64, String) {
    if !v.busy {
        return (
            0.,
            0,
            v.latest
                .as_ref()
                .map_or_else(|| "–:––".into(), |last| clock(last.duration)),
        );
    }
    let r = &v.reading;
    let progress = (f32::from(r.progress) / 1000.).clamp(0., 1.);
    let total = r.duration_ms.map_or_else(
        || format!("{:.0} %", progress * 100.),
        |ms| clock((ms + 500) / 1000),
    );
    let elapsed = if r.duration_ms.is_some() {
        r.source_ms / 1000
    } else {
        r.elapsed_tenths / 10
    };
    (progress, elapsed, total)
}

// Silueta fija para que las barras no salten al actualizar el progreso.
fn wave_height(index: usize) -> f32 {
    let i = index as f32;
    7. + 37.
        * ((i * 0.38).sin() * (i * 0.14 + 0.8).sin()).abs()
        * (0.55 + 0.45 * (i * 2.8).cos().powi(2))
}

fn option_icon(
    id: &'static str,
    glyph: Icon,
    active: bool,
    tooltip: &'static str,
    change: fn(&mut Settings),
    cx: &Context<Card>,
) -> Stateful<Div> {
    row()
        .id(id)
        .cursor_pointer()
        .size(scaled(34.))
        .rounded_full()
        .justify_center()
        .hover(|d| d.bg(rgba(SOFT)))
        .child(
            icon(
                glyph,
                18.,
                if active { rgb(0xff3344) } else { rgb(0xffffff) },
            )
            .size(scaled(20.)),
        )
        .tooltip(move |_, cx| cx.new(|_| Tooltip(tooltip)).into())
        .on_click(cx.listener(move |_, _, _, cx| {
            app::save(cx, change);
            cx.notify();
        }))
}

fn copy_text(text: String, cx: &mut App) {
    if !crate::kitt::data_control::enabled() || crate::kitt::clipboard::own_text(&text).is_none() {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }
}

fn translate_copy(target: &'static str, window: &mut Window, cx: &mut Context<Card>) {
    let Some(text) = cx.global::<Popup>().last_dictation.clone() else {
        return;
    };
    let shared = cx.global::<Shared>().clone();
    let spoken = shared.get().dictation_language;
    cx.spawn_in(window, async move |card, cx| {
        let result = cx
            .background_executor()
            .spawn(async move { shared.translator.translate_text(&spoken, target, &text) })
            .await;
        let _ = card.update_in(cx, |card, window, cx| match result {
            Ok(text) => {
                copy_text(text, cx);
                close(window, cx);
            }
            Err(error) => {
                card.translation = Translation::Failed(format!("{error:#}"));
                cx.notify();
            }
        });
    })
    .detach();
}

// Lista de idiomas de «Traducir y copiar», en el espacio del dictado expandido.
fn language_picker(cx: &Context<Card>) -> Div {
    div()
        .h(scaled(PROGRESS + GAP + TOP))
        .justify_center()
        .rounded(scaled(12.))
        .bg(rgba(0xffffff0d))
        .px(scaled(12.))
        .py(scaled(4.))
        .flex()
        .flex_col()
        .gap(scaled(4.))
        .child(
            div()
                .text_size(scaled(12.))
                .text_color(rgb(GRAY))
                .line_height(scaled(16.))
                .child(t("app.translateTo")),
        )
        .child(div().flex().flex_wrap().gap(scaled(4.)).children(
            crate::kitt::translate::TARGETS.iter().map(|&(code, name)| {
                row()
                    .id(code)
                    .cursor_pointer()
                    .rounded_full()
                    .bg(rgba(SOFT))
                    .hover(|d| d.bg(rgba(0xffffff36)))
                    .px(scaled(12.))
                    .h(scaled(24.))
                    .text_size(scaled(13.))
                    .child(name)
                    .on_click(cx.listener(move |card, _, w, cx| {
                        card.translation = Translation::Working(name);
                        translate_copy(code, w, cx);
                        cx.notify();
                    }))
            }),
        ))
}

fn dictation_panel(root: Div, settings: &Settings, card: &Card, cx: &Context<Card>) -> Div {
    let translation = &card.translation;
    let popup = cx.global::<Popup>();
    let latest = popup.last_dictation.as_deref();
    let combo = normalize_trigger(&settings.dictation_shortcut);
    let heading = row()
        .h(scaled(TOP))
        .gap(scaled(5.))
        .child(
            div()
                .flex_1()
                .text_size(scaled(17.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t("app.stt")),
        )
        .children(shortcut_caps(&combo).map(|cap| {
            div()
                .bg(rgba(0xffffff14))
                .text_color(rgb(GRAY))
                .rounded(scaled(5.))
                .px(scaled(6.))
                .text_size(scaled(11.))
                .line_height(scaled(22.))
                .child(cap)
        }));
    let expandable = latest.is_some() && matches!(translation, Translation::Idle);
    let expanded = expandable && card.expanded;
    let preview = div()
        .id("dictation-preview")
        .when(expandable, |d| {
            d.cursor_pointer().on_click(cx.listener(|card, _, _, cx| {
                card.expanded = !card.expanded;
                cx.notify();
            }))
        })
        .h(scaled(if expanded {
            PROGRESS + TOP + GAP
        } else {
            PROGRESS
        }))
        .py(scaled(5.))
        .rounded(scaled(12.))
        .bg(rgba(0xffffff0d))
        .px(scaled(12.))
        .flex()
        .flex_col()
        .justify_center()
        .gap(scaled(4.))
        .child(
            row()
                .justify_between()
                .text_color(rgb(GRAY))
                .text_size(scaled(12.))
                .line_height(scaled(16.))
                .child(t("app.lastDictation"))
                .when(expandable, |d| {
                    d.child(
                        icon(
                            if expanded {
                                Icon::ChevronUp
                            } else {
                                Icon::ChevronDown
                            },
                            14.,
                            rgb(GRAY),
                        )
                        .size(scaled(14.)),
                    )
                }),
        )
        .child(match translation {
            Translation::Working(name) => div()
                .truncate()
                .text_size(scaled(14.))
                .text_color(rgb(GRAY))
                .child(t("app.translatingTo").replacen("{}", name, 1)),
            Translation::Failed(error) => div()
                .truncate()
                .text_size(scaled(14.))
                .text_color(rgb(0xff7b72))
                .child(error.clone()),
            _ => div()
                .flex_1()
                .min_h_0()
                .text_size(scaled(14.))
                .line_height(scaled(18.))
                .child(if expanded {
                    div()
                        .id("dictation-scroll")
                        .h_full()
                        .overflow_y_scroll()
                        .child(latest.unwrap_or_default().to_owned())
                        .into_any_element()
                } else {
                    div()
                        .line_clamp(2)
                        .overflow_hidden()
                        .child(latest.unwrap_or(t("app.noDictation")).to_owned())
                        .into_any_element()
                }),
        });
    // Copia el último dictado como texto o, si tiene tiempos, como subtítulos.
    let copies = [false, true]
        .into_iter()
        .filter(|srt| {
            if *srt {
                popup.last_srt.is_some()
            } else {
                latest.is_some()
            }
        })
        .map(|srt| {
            row()
                .id(if srt {
                    "copy-srt"
                } else {
                    "copy-last-dictation"
                })
                .cursor_pointer()
                .rounded_full()
                .bg(rgba(SOFT))
                .hover(|d| d.bg(rgba(0xffffff36)))
                .px(scaled(12.))
                .gap(scaled(6.))
                .h(scaled(36.))
                .text_size(scaled(13.))
                .child(icon(Icon::Copy, 16., rgba(WHITE)).size(scaled(16.)))
                .child(t(if srt { "app.srt" } else { "app.plainText" }))
                .tooltip(|_, cx| cx.new(|_| Tooltip("app.copy")).into())
                .on_click(move |_, w, cx| {
                    let popup = cx.global::<Popup>();
                    let value = if srt {
                        &popup.last_srt
                    } else {
                        &popup.last_dictation
                    };
                    if let Some(text) = value.clone() {
                        copy_text(text, cx);
                        close(w, cx);
                    }
                })
        });
    let active = popup.view.dictating != crate::kitt::dictation::Capture::Idle;
    let tokens = cx.theme().tokens;
    let actions = row()
        .h(scaled(FOOTER))
        .gap(scaled(5.))
        .children(copies)
        .when(latest.is_some(), |d| {
            let open = *translation == Translation::Menu;
            d.child(
                row()
                    .id("dictation-translate")
                    .cursor_pointer()
                    .size(scaled(34.))
                    .rounded_full()
                    .justify_center()
                    .when(open, |d| d.bg(rgba(SOFT)))
                    .hover(|d| d.bg(rgba(SOFT)))
                    .child(icon(Icon::Translate, 18., rgb(GRAY)).size(scaled(20.)))
                    .tooltip(|_, cx| cx.new(|_| Tooltip("app.translateCopy")).into())
                    .on_click(cx.listener(move |card, _, _, cx| {
                        card.expanded = false;
                        card.translation = if open {
                            Translation::Idle
                        } else {
                            Translation::Menu
                        };
                        cx.notify();
                    })),
            )
        })
        .child(div().flex_1())
        .child(option_icon(
            "popup-type-while-speaking",
            if settings.dictation_auto {
                Icon::EyeOff
            } else {
                Icon::Eye
            },
            settings.dictation_auto,
            if settings.dictation_auto {
                "app.showIndicator"
            } else {
                "app.autoDictate"
            },
            |s| s.dictation_auto = !s.dictation_auto,
            cx,
        ))
        .child(option_icon(
            "popup-remove-fillers",
            if settings.dictation_clean {
                Icon::TextClear
            } else {
                Icon::Text
            },
            settings.dictation_clean,
            if settings.dictation_clean {
                "app.keepFillers"
            } else {
                "app.removeFillers"
            },
            |s| s.dictation_clean = !s.dictation_clean,
            cx,
        ))
        .child(
            row()
                .id("dictation-settings")
                .cursor_pointer()
                .size(scaled(34.))
                .rounded_full()
                .justify_center()
                .hover(|d| d.bg(rgba(SOFT)))
                .child(icon(Icon::Settings, 18., rgb(GRAY)).size(scaled(20.)))
                .tooltip(|_, cx| cx.new(|_| Tooltip("app.popup.settings")).into())
                .on_click(|_, w, cx| {
                    close(w, cx);
                    app::show_main(cx, Some(crate::pages::Page::Dictation));
                }),
        )
        .child(
            row()
                .relative()
                .size(scaled(FOOTER))
                .justify_center()
                .when(
                    popup.view.dictating == crate::kitt::dictation::Capture::Recording,
                    |d| {
                        d.child(
                            div()
                                .absolute()
                                .rounded_full()
                                .bg(tokens.accent)
                                .with_animation(
                                    "recording-pulse",
                                    Animation::new(std::time::Duration::from_millis(1400)).repeat(),
                                    |ring, p| {
                                        ring.size(scaled(FOOTER + 14. * p)).opacity(0.45 * (1. - p))
                                    },
                                ),
                        )
                    },
                )
                .child(
                    row()
                        .id("dictation-start")
                        .cursor_pointer()
                        .size(scaled(FOOTER))
                        .rounded_full()
                        .justify_center()
                        .bg(tokens.accent)
                        .hover(move |d| d.bg(tokens.accent_hover))
                        .child(
                            icon(
                                if active { Icon::Stop } else { Icon::Microphone },
                                24.,
                                rgb(0xffffff),
                            )
                            .size(scaled(25.)),
                        )
                        .tooltip(move |_, cx| {
                            cx.new(move |_| {
                                Tooltip(if active { "app.stop" } else { "app.dictate" })
                            })
                            .into()
                        })
                        .on_click(|_, w, cx| {
                            // Cerrar antes de capturar el campo de escritura de la ventana anterior.
                            let tx = cx.global::<Popup>().tray.clone();
                            close(w, cx);
                            cx.spawn(async move |cx| {
                                cx.background_executor()
                                    .timer(std::time::Duration::from_millis(160))
                                    .await;
                                let _ = tx.send(Action::Dictate).await;
                            })
                            .detach();
                        }),
                ),
        );
    if *translation == Translation::Menu {
        return root.child(language_picker(cx)).child(actions);
    }
    root.when(!expanded, |d| d.child(heading))
        .child(preview)
        .child(actions)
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
        let Some(elapsed) = self.opened.map(|opened| opened.elapsed()) else {
            return root;
        };
        let opacity = (elapsed.as_secs_f32() / 0.1).min(1.);
        if opacity < 1. {
            window.request_animation_frame();
        }
        let s = cx.global::<Shared>().get();
        let v = &cx.global::<Popup>().view;
        let root = root
            .opacity(opacity)
            .flex()
            .flex_col()
            .font_family(cx.theme().font.clone())
            .text_color(rgba(WHITE))
            // Con desenfoque, la transparencia deja ver el fondo borroso detrás.
            .bg(if cx.theme().blur {
                rgba(0x17191e80)
            } else {
                rgb(DARK)
            })
            .rounded(scaled(RADIUS))
            .border(scaled(BORDER))
            .border_color(rgba(SOFT))
            .p(scaled(PADDING))
            .gap(scaled(GAP));
        if cx.global::<Popup>().dictation {
            return dictation_panel(root, &s, self, cx);
        }
        root.child(top(v, &s, cx))
            .child(self.progress(v, cx))
            .child(footer(v, &s, cx))
    }
}

#[core::prelude::v1::test]
fn coordenadas_de_la_barra() {
    for (x, expected) in [(0., 0.), (15.2, 0.), (176., 0.5), (336.8, 1.), (352., 1.)] {
        assert!((position(px(x)) - expected).abs() < 0.00001);
    }
}

#[core::prelude::v1::test]
fn onda_y_tiempos() {
    let mut view = View::new(&crate::kitt::tts::Status::Hablando, true, false);
    view.reading.progress = 400;
    view.reading.elapsed_tenths = 32;
    view.reading.source_ms = 4000;
    assert_eq!(timeline(&view), (0.4, 3, "40 %".into()));
    view.reading.duration_ms = Some(10000);
    assert_eq!(timeline(&view), (0.4, 4, "0:10".into()));
    view.busy = false;
    view.latest = Some(super::model::LastReading {
        text: "Hola".into(),
        created: 0,
        duration: 72,
    });
    assert_eq!(timeline(&view), (0., 0, "1:12".into()));
    assert!((0..BARS).all(|i| (1.0..=WAVE).contains(&wave_height(i))));
}
