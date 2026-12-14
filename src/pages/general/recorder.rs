//! El grabador del base no expone ni el modo de escucha ni la combinación.
use super::GeneralPage;
use crate::{
    app,
    i18n::t,
    kitt::{
        settings::{Settings, Shared},
        shortcuts::normalize_trigger,
    },
    theme::*,
    ui::{Icon, alert::Tone, button::icon_button, toast, tooltip::Tooltip},
};
use gpui::{prelude::*, *};
use std::time::Duration;

pub(super) struct Recorder {
    pub focus: FocusHandle,
    active: Option<bool>,
    held: String,
    saved: Option<(bool, Task<()>)>,
    shared: Shared,
}
impl Recorder {
    pub fn new(window: &mut Window, cx: &mut Context<GeneralPage>) -> Self {
        let focus = cx.focus_handle();
        cx.on_blur(&focus, window, |page, _, cx| page.cancel(cx))
            .detach();
        Self {
            focus,
            active: None,
            held: String::new(),
            saved: None,
            shared: cx.global::<Shared>().clone(),
        }
    }
    pub fn modifiers(&mut self, m: &Modifiers, cx: &mut Context<GeneralPage>) {
        if self.active.is_some() {
            self.held = prefix(m);
            cx.notify();
        }
    }
    fn stop(&mut self) {
        if self.active.take().is_some() {
            self.shared.recording.send_replace(false);
        }
    }
}
impl Drop for Recorder {
    fn drop(&mut self) {
        self.stop();
    }
}

impl GeneralPage {
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.recorder.stop();
        cx.notify();
    }
    fn assign(&mut self, next: bool, combo: String, cx: &mut Context<Self>) {
        let current = self.recorder.shared.get();
        let other = if next {
            current.shortcut
        } else {
            current.next_voice_shortcut
        };
        if !combo.is_empty() && normalize_trigger(&other) == combo {
            toast::push(
                cx,
                Tone::Error,
                "app.shortcutError",
                if next { "app.usedRead" } else { "app.usedNext" },
            );
            return;
        }
        let ok = app::save(cx, |s| {
            if next {
                s.next_voice_shortcut = combo
            } else {
                s.shortcut = combo
            }
        });
        self.cancel(cx);
        if ok {
            let timer = cx.background_executor().timer(Duration::from_secs(1));
            self.recorder.saved = Some((
                next,
                cx.spawn(async move |weak, cx| {
                    timer.await;
                    let _ = weak.update(cx, |page, cx| {
                        page.recorder.saved = None;
                        cx.notify();
                    });
                }),
            ));
        }
    }
    pub(super) fn key(&mut self, key: &Keystroke, cx: &mut Context<Self>) {
        let Some(next) = self.recorder.active else {
            return;
        };
        cx.stop_propagation();
        if key.key == "escape" {
            self.cancel(cx);
        } else if let Some(combo) = portal_shortcut(key) {
            self.assign(next, combo, cx);
        } else {
            toast::push(cx, Tone::Error, "app.shortcutError", "keys.invalid");
        }
    }
    pub(super) fn record(&self, next: bool, combo: &str, cx: &Context<Self>) -> Div {
        let tokens = cx.theme().tokens;
        let active = self.recorder.active == Some(next);
        let saved = self
            .recorder
            .saved
            .as_ref()
            .is_some_and(|(n, _)| *n == next);
        let normalized = normalize_trigger(combo);
        let face = div()
            .id(if next { "next-key" } else { "read-key" })
            .flex()
            .items_center()
            .gap(u(3.))
            .h(u(FIELD))
            .px(u(7.))
            .rounded(u(RADIUS_MD))
            .bg(tokens.bg)
            .border_1()
            .border_color(if active { tokens.accent } else { tokens.border })
            .cursor_pointer()
            .hover(move |d| d.border_color(tokens.accent))
            .on_click(cx.listener(move |page, _, window, cx| {
                window.focus(&page.recorder.focus, cx);
                page.recorder.saved = None;
                page.recorder.held.clear();
                page.recorder.active = Some(next);
                page.recorder.shared.recording.send_replace(true);
                cx.notify();
            }))
            .on_mouse_down_out(cx.listener(move |page, _, _, cx| {
                if page.recorder.active == Some(next) {
                    page.cancel(cx)
                }
            }));
        let displayed = if active {
            &self.recorder.held
        } else {
            &normalized
        };
        let face = if active && displayed.is_empty() {
            face.child(t("keys.prompt"))
        } else if saved {
            face.text_color(tokens.ok).child(t("app.saved"))
        } else if displayed.is_empty() {
            face.child(t("keys.disabled"))
        } else {
            face.children(
                displayed
                    .split(['<', '>'])
                    .filter(|s| !s.is_empty())
                    .map(|part| {
                        div()
                            .flex()
                            .justify_center()
                            .items_center()
                            .min_w(u(22.))
                            .h(u(23.))
                            .px(u(5.))
                            .rounded(u(4.))
                            .border_1()
                            .border_color(tokens.border_strong)
                            .bg(tokens.surface)
                            .shadow_sm()
                            .heading(FONT_SM, 16., cx)
                            .child(legend(part))
                    }),
            )
        };
        div()
            .flex()
            .items_center()
            .gap(u(4.))
            .child(face)
            .when(!next && normalized != Settings::default().shortcut, |d| {
                d.child(
                    icon_button("restore-key", Icon::Reset, cx)
                        .tooltip(|_, cx| cx.new(|_| Tooltip("keys.restore")).into())
                        .on_click(cx.listener(|page, _, _, cx| {
                            page.assign(false, Settings::default().shortcut, cx)
                        })),
                )
            })
            .when(next && !combo.is_empty(), |d| {
                d.child(
                    icon_button("clear-key", Icon::Delete, cx)
                        .tooltip(|_, cx| cx.new(|_| Tooltip("app.remove")).into())
                        .on_click(
                            cx.listener(|page, _, _, cx| page.assign(true, String::new(), cx)),
                        ),
                )
            })
    }
}

const KEYS: &[(&str, &str)] = &[
    ("space", "space"),
    (" ", "space"),
    ("enter", "Return"),
    ("tab", "Tab"),
    ("backspace", "BackSpace"),
    ("delete", "Delete"),
    ("left", "Left"),
    ("right", "Right"),
    ("up", "Up"),
    ("down", "Down"),
    ("home", "Home"),
    ("end", "End"),
    ("pageup", "Page_Up"),
    ("pagedown", "Page_Down"),
    ("insert", "Insert"),
    ("+", "plus"),
    ("-", "minus"),
    (",", "comma"),
    (".", "period"),
    ("/", "slash"),
    (";", "semicolon"),
    ("=", "equal"),
    ("[", "bracketleft"),
    ("]", "bracketright"),
    ("\\", "backslash"),
    ("'", "apostrophe"),
    ("`", "grave"),
];
fn prefix(m: &Modifiers) -> String {
    let mut out = String::new();
    for (on, prefix) in [
        (m.control, "<Control>"),
        (m.alt, "<Alt>"),
        (m.shift, "<Shift>"),
        (m.platform, "<Super>"),
    ] {
        if on {
            out.push_str(prefix)
        }
    }
    out
}
fn portal_shortcut(key: &Keystroke) -> Option<String> {
    let m = &key.modifiers;
    let raw = key.key.to_ascii_lowercase();
    let function = raw
        .strip_prefix('f')
        .and_then(|n| n.parse::<u8>().ok())
        .filter(|n| (1..=24).contains(n));
    if !(m.control || m.alt || m.platform || function.is_some()) {
        return None;
    }
    let mut out = prefix(m);
    if let Some(n) = function {
        out.push_str(&format!("F{n}"))
    } else if raw.len() == 1 && raw.as_bytes()[0].is_ascii_alphanumeric() {
        out.push_str(&raw)
    } else {
        out.push_str(KEYS.iter().find(|(k, _)| *k == raw)?.1)
    }
    Some(out)
}
fn legend(part: &str) -> String {
    match part {
        "Control" => "Ctrl",
        "Tab" => t("keys.tab"),
        "Home" => t("keys.home"),
        "End" => t("keys.end"),
        "Return" => t("keys.enter"),
        "space" => t("keys.space"),
        "BackSpace" => "⌫",
        "Delete" => t("keys.delete"),
        "Page_Up" => t("keys.pageup"),
        "Page_Down" => t("keys.pagedown"),
        "Left" => "←",
        "Right" => "→",
        "Up" => "↑",
        "Down" => "↓",
        _ if part.len() == 1 => return part.to_uppercase(),
        _ => KEYS
            .iter()
            .find(|(k, v)| *v == part && k.len() == 1)
            .map_or(part, |(k, _)| k),
    }
    .to_owned()
}
#[cfg(test)]
mod tests {
    use super::portal_shortcut;
    use gpui::{Keystroke, Modifiers};
    #[test]
    fn portal_format() {
        for (key, modified, expected) in [
            ("L", true, Some("<Control><Alt>l")),
            ("space", true, Some("<Control><Alt>space")),
            ("f8", false, Some("F8")),
            (" ", true, Some("<Control><Alt>space")),
            ("f25", false, None),
            ("x", false, None),
            ("escape", true, None),
            ("pageup", true, Some("<Control><Alt>Page_Up")),
            (".", true, Some("<Control><Alt>period")),
        ] {
            let stroke = Keystroke {
                key: key.into(),
                modifiers: Modifiers {
                    control: modified,
                    alt: modified,
                    ..Default::default()
                },
                key_char: None,
            };
            assert_eq!(portal_shortcut(&stroke).as_deref(), expected);
        }
    }
}
