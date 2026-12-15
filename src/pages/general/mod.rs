pub(crate) mod dictation;
mod recorder;
use super::{
    Anchor, Item, Page,
    form::{Form, row},
    index::destinations,
};
use crate::{
    app,
    i18n::t,
    kitt::{autostart, paths, settings::Shared},
    theme::*,
    ui::{
        Icon,
        alert::Tone,
        button::icon_button,
        slider::{Slider, SliderChanged},
        toast,
        toggle::switch,
        tooltip::Tooltip,
    },
};
use gpui::{prelude::*, *};
use recorder::Shortcut;
pub(crate) use recorder::shortcut_caps;
use std::time::Duration;

destinations! {
    General, GeneralAnchor,
    "app.shortcuts" => {
        Read => ("app.read", Some("app.readDetail"), "app.shortcutWords"),
        Next => ("app.next", None, "app.shortcutWords"),
    }
    "app.system" => {
        Login => ("app.login", None, "app.system"),
        Media => ("app.media", None, "app.media"),
        Release => ("app.releaseModel", Some("app.releaseModelDetail"), "app.releaseModel"),
        Volume => ("app.volume", None, "app.volume"),
    }
}

pub struct GeneralPage {
    form: Form,
    dictation: Option<dictation::Controls>,
    volume: Entity<Slider>,
    copied: [Option<Task<()>>; 3],
    recorder: recorder::Recorder,
}
fn volume_slider(cx: &mut Context<Slider>) -> Slider {
    let gain = cx.global::<Shared>().get().gain;
    Slider::new(0., 200., 5., gain * 100., cx).format(|v| format!("{v:.0} %"))
}

impl GeneralPage {
    pub fn new(window: &mut Window, dictation: bool, cx: &mut Context<Self>) -> Self {
        let volume = cx.new(volume_slider);
        cx.subscribe(&volume, |_, slider, event: &SliderChanged, cx| {
            if !app::save(cx, |s| s.gain = event.0 / 100.) {
                slider.update(cx, |s, cx| {
                    *s = volume_slider(cx);
                    cx.notify();
                });
            }
        })
        .detach();
        Self {
            volume,
            form: Form::new(if dictation { dictation::ITEMS } else { ITEMS }),
            dictation: dictation.then(|| dictation::Controls::new(cx)),
            copied: Default::default(),
            recorder: recorder::Recorder::new(window, cx),
        }
    }
    pub fn reveal(&mut self, anchor: Anchor, w: &mut Window, cx: &mut Context<Self>) {
        self.form
            .targets
            .reveal(anchor, w, cx, |p| &mut p.form.targets)
    }
    fn command(&self, i: usize, cx: &Context<Self>) -> Div {
        let (id, key) = [
            ("copy-read", "app.cmdRead"),
            ("copy-next", "app.cmdNext"),
            ("copy-dictate", "app.cmdDictate"),
        ][i];
        let copied = self.copied[i].is_some();
        div()
            .flex()
            .items_center()
            .gap(u(8.))
            .ml(u(4.))
            .child(
                div()
                    .w(px(1.))
                    .h(u(20.))
                    .bg(cx.theme().tokens.border_strong),
            )
            .child(
                icon_button(id, if copied { Icon::Tick } else { Icon::Copy }, cx)
                    .tooltip(move |_, cx| {
                        cx.new(|_| {
                            Tooltip(if copied {
                                "app.copied"
                            } else {
                                "app.copyShortcut"
                            })
                        })
                        .into()
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(t(key).to_owned()));
                        let timer = cx.background_executor().timer(Duration::from_secs(2));
                        this.copied[i] = Some(cx.spawn(async move |weak, cx| {
                            timer.await;
                            let _ = weak.update(cx, |page, cx| {
                                page.copied[i] = None;
                                cx.notify();
                            });
                        }));
                        cx.notify();
                    })),
            )
    }
}
fn toggle_login(cx: &mut App) {
    let change = || -> anyhow::Result<bool> {
        let path = autostart::path()?;
        let on = !autostart::enabled(&path);
        autostart::set(&path, &paths::executable()?, on)?;
        Ok(on)
    };
    match change() {
        Ok(on) => {
            app::save(cx, |s| s.launch_at_login = on);
        }
        Err(e) => toast::push(cx, Tone::Error, "app.loginError", e.to_string()),
    }
}
impl GeneralPage {
    fn reading(&self, cx: &mut Context<Self>) -> Div {
        use GeneralAnchor::*;
        let s = cx.global::<Shared>().get();
        let login = autostart::path().is_ok_and(|p| autostart::enabled(&p));
        let start = switch(
            "login",
            "",
            login,
            true,
            cx.listener(|_, _, _, cx| {
                toggle_login(cx);
                cx.notify();
            }),
            cx,
        );
        let media = switch(
            "media",
            "",
            s.pause_media,
            true,
            cx.listener(|_, _, _, cx| {
                app::save(cx, |s| s.pause_media = !s.pause_media);
                cx.notify();
            }),
            cx,
        );
        let release = switch(
            "release-phonon",
            "",
            s.release_phonon,
            true,
            cx.listener(|_, _, _, cx| {
                app::save(cx, |s| s.release_phonon = !s.release_phonon);
                cx.notify();
            }),
            cx,
        );
        let shortcuts = self.form.section(
            "app.shortcuts",
            vec![
                row(
                    &ITEMS[Read as usize],
                    self.record(Shortcut::Read, &s.shortcut, cx),
                    cx,
                ),
                row(
                    &ITEMS[Next as usize],
                    self.record(Shortcut::Next, &s.next_voice_shortcut, cx),
                    cx,
                ),
            ],
            cx,
        );
        let system = self.form.section(
            "app.system",
            vec![
                row(&ITEMS[Login as usize], start, cx),
                row(&ITEMS[Media as usize], media, cx),
                row(&ITEMS[Release as usize], release, cx),
                row(
                    &ITEMS[Volume as usize],
                    div().w(u(301.)).child(self.volume.clone()),
                    cx,
                ),
            ],
            cx,
        );
        self.form.content([shortcuts, system])
    }
}
impl Render for GeneralPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.dictation {
            Some(controls) => controls.render(self, cx),
            None => self.reading(cx),
        };
        content
            .track_focus(&self.recorder.focus)
            .on_modifiers_changed(cx.listener(|this, e: &ModifiersChangedEvent, _, cx| {
                this.recorder.modifiers(&e.modifiers, cx);
            }))
            .on_key_down(
                cx.listener(|this, event: &KeyDownEvent, _, cx| this.key(&event.keystroke, cx)),
            )
    }
}
