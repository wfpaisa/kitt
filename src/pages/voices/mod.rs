use super::form::{confirm, tool};
use super::{
    Anchor, Item, Page,
    form::{Form, bar, playback, row},
    index::destinations,
};
use crate::{
    app,
    i18n::t,
    kitt::{settings::Shared, voices::VoiceAction},
    theme::*,
    ui::{button::Button, segmented::segmented},
};
use crate::{
    kitt::voices::{self, Voice},
    ui::{
        Icon,
        alert::Tone,
        icon,
        input::{InputChanged, SelectAll, TextInput},
        toast,
        toggle::switch,
    },
};
use gpui::{prelude::*, *};

destinations! {
    Voices, VoicesAnchor,
    "app.playback" => {
        Active => ("app.active", None, "app.pause"),
        Controls => ("app.playback", None, "app.stop"),
        Random => ("app.random", None, "app.favorites"),
    }
    "app.favorites" => {
        Favorites => ("app.favorites", None, "app.remove"),
    }
    "app.catalog" => {
        Search => ("app.voiceSearch", None, "app.upload"),
        Studio => ("app.upload", Some("app.studioHelp"), "app.studio"),
        Accent => ("app.accent", None, "app.own"),
        List => ("app.listen", None, "app.use"),
    }
}

const ACCENTS: [&str; 4] = ["", "España", "México", "Propia"];
const LABELS: [&str; 4] = ["app.all", "app.spain", "app.mexico", "app.own"];
fn matches_voice(v: &Voice, query: &str, accent: usize) -> bool {
    (accent == 0 || v.accent == ACCENTS[accent])
        && v.name.to_lowercase().contains(&query.trim().to_lowercase())
}
fn rename_error(error: &str) -> &'static str {
    match error {
        "El nombre no puede estar vacío" => "app.emptyName",
        "El nombre no puede contener / ni un carácter nulo" => "app.slashName",
        "El nombre no puede empezar por un punto" => "app.dotName",
        "El nombre no puede superar los 64 caracteres" => "app.longName",
        _ => "app.duplicateName",
    }
}
fn favorite(name: &str, cx: &mut App) {
    app::save(cx, |s| {
        if s.favorite_voices.iter().any(|n| n == name) {
            s.favorite_voices.retain(|n| n != name)
        } else {
            s.favorite_voices.push(name.into())
        }
    });
    cx.refresh_windows();
}
fn upload(cx: &mut App) {
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(format!("{} (.safetensors)", t("app.upload")).into()),
    });
    cx.spawn(async move |cx| {
        let result = paths.await;
        cx.update(|cx| match result {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.into_iter().next() {
                    if path.extension().is_some_and(|e| e == "safetensors") {
                        app::action(cx, VoiceAction::Import(path));
                    } else {
                        toast::push(cx, Tone::Error, "app.uploadError", "app.fileType");
                    }
                }
            }
            Ok(Ok(None)) => {}
            Ok(Err(e)) => toast::push(cx, Tone::Error, "app.uploadError", e.to_string()),
            Err(e) => toast::push(cx, Tone::Error, "app.uploadError", e.to_string()),
        });
    })
    .detach();
}
pub struct VoicesPage {
    form: Form,
    search: Entity<TextInput>,
    accent: usize,
    editor: Entity<TextInput>,
    renaming: Option<String>,
    error: Option<&'static str>,
    deleting: Option<String>,
    focus: FocusHandle,
}
impl VoicesPage {
    pub fn reveal(&mut self, anchor: VoicesAnchor, w: &mut Window, cx: &mut Context<Self>) {
        self.form
            .targets
            .reveal(Anchor::Voices(anchor), w, cx, |p| &mut p.form.targets)
    }
    pub fn new(cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| TextInput::new("", "app.voiceSearch", cx));
        cx.subscribe(&search, |_, _, _: &InputChanged, cx| cx.notify())
            .detach();
        Self {
            form: Form::new(ITEMS),
            search,
            accent: 0,
            editor: cx.new(|cx| TextInput::new("", "app.active", cx)),
            renaming: None,
            error: None,
            deleting: None,
            focus: cx.focus_handle(),
        }
    }
    fn finish(&mut self, save: bool, cx: &mut Context<Self>) {
        self.error = None;
        if save && let Some(old) = &self.renaming {
            let result = voices::validate_name(
                self.editor.read(cx).value(),
                old,
                &cx.global::<Shared>()
                    .voices
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()),
            )
            .map(str::to_owned);
            match result {
                Ok(name) => app::action(cx, VoiceAction::Rename(old.clone(), name)),
                Err(e) => {
                    self.error = Some(rename_error(e));
                    cx.notify();
                    return;
                }
            }
        }
        self.renaming = None;
        cx.notify();
    }
    fn edit(&self, cx: &Context<Self>) -> Div {
        div()
            .p(u(12.))
            .on_key_down(cx.listener(|p, e: &KeyDownEvent, _, cx| {
                match e.keystroke.key.as_str() {
                    "enter" => p.finish(true, cx),
                    "escape" => p.finish(false, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(
                bar()
                    .child(div().flex_1().min_w_0().child(self.editor.clone()))
                    .child(
                        Button::new("save", "app.save")
                            .primary()
                            .on_click(cx.listener(|p, _, _, cx| p.finish(true, cx))),
                    )
                    .child(
                        Button::new("cancel", "app.cancel")
                            .secondary()
                            .on_click(cx.listener(|p, _, _, cx| p.finish(false, cx))),
                    ),
            )
            .when_some(self.error, |d, key| {
                d.child(div().text_color(cx.theme().tokens.error).child(t(key)))
            })
    }
    fn voice(&self, v: &Voice, active: bool, fav: bool, cx: &Context<Self>) -> Div {
        let name = &v.name;
        if self.renaming.as_ref() == Some(name) {
            return self.edit(cx);
        }
        let tokens = cx.theme().tokens;
        let playing = app::sample(cx) == Some(name) && app::playing(cx);
        let choose = name.clone();
        let path = v.path.to_string_lossy().into_owned();
        let use_voice = move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            app::save(cx, |s| {
                s.voice_name = choose.clone();
                s.voice_file = path.clone();
            });
            cx.refresh_windows();
        };
        let accent = LABELS[ACCENTS.iter().position(|a| *a == v.accent).unwrap_or(3)];
        let gender = match v.gender.as_str() {
            "Masculina" => "app.male",
            "Femenina" => "app.female",
            _ => "app.unspecified",
        };
        let sample = name.clone();
        let star = name.clone();
        bar()
            .px(u(12.))
            .py(u(10.))
            .when(active, |d| d.bg(tokens.surface_alt))
            .child(
                bar()
                    .id(format!("name-{name}"))
                    .flex_1()
                    .min_w_0()
                    .cursor_pointer()
                    .on_click(use_voice.clone())
                    .child(
                        div()
                            .w(u(18.))
                            .when(active, |d| d.child(icon(Icon::Tick, 18., tokens.ok))),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .child(div().truncate().child(name.clone()))
                            .child(
                                div()
                                    .truncate()
                                    .body(FONT_SM, 18., cx)
                                    .text_color(tokens.text_dim)
                                    .child(format!("{} · {}", t(accent), t(gender))),
                            ),
                    ),
            )
            .when(playing && app::status(cx) == 1, |d| {
                d.child(div().text_color(tokens.ok).child(t("app.playing")))
            })
            .child(
                Button::new("listen", if playing { "app.stop" } else { "app.listen" })
                    .secondary()
                    .on_click(move |_, _, cx| {
                        app::action(
                            cx,
                            if playing {
                                VoiceAction::Parar
                            } else {
                                VoiceAction::Sample(sample.clone())
                            },
                        )
                    }),
            )
            .when(!active, |d| {
                d.child(Button::new("use", "app.use").primary().on_click(use_voice))
            })
            .child(
                tool(
                    format!("star-{name}"),
                    if fav { Icon::StarFilled } else { Icon::Star },
                    "app.favorite",
                    cx,
                )
                .on_click(move |_, _, cx| favorite(&star, cx)),
            )
            .when(v.own, |d| {
                let rename = name.clone();
                let delete = name.clone();
                d.child(
                    tool(format!("rename-{name}"), Icon::Edit, "app.rename", cx).on_click(
                        cx.listener(move |p, _, w, cx| {
                            p.renaming = Some(rename.clone());
                            p.error = None;
                            p.editor.update(cx, |v, cx| v.set_value(&rename, cx));
                            let focus = p.editor.focus_handle(cx);
                            w.focus(&focus, cx);
                            // Esperar a que el editor esté en el árbol de foco.
                            w.on_next_frame(move |w, _| {
                                w.on_next_frame(move |w, cx| {
                                    if focus.is_focused(w) {
                                        focus.dispatch_action(&SelectAll, w, cx);
                                    }
                                })
                            });
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    tool(format!("delete-{name}"), Icon::Delete, "app.delete", cx).on_click(
                        cx.listener(move |p, _, w, cx| {
                            p.deleting = Some(delete.clone());
                            w.focus(&p.focus, cx);
                            cx.notify();
                        }),
                    ),
                )
            })
    }
}
impl Render for VoicesPage {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use VoicesAnchor::*;
        let shared = cx.global::<Shared>();
        let s = shared.get();
        let voices = shared
            .voices
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let favorites = voices::favorites(&s, &voices);
        let active = bar()
            .child(icon(Icon::Tick, 20., cx.theme().tokens.ok))
            .child(div().max_w(u(260.)).truncate().child(s.voice_name.clone()));
        let random = switch(
            "random",
            "",
            s.random_favorite,
            true,
            cx.listener(|_, _, _, cx| {
                app::save(cx, |s| s.random_favorite = !s.random_favorite);
                cx.notify();
            }),
            cx,
        );
        let fav = div()
            .p(u(12.))
            .when(favorites.is_empty(), |d| d.child(t("app.noFavorites")))
            .children(favorites.iter().map(|name| {
                let remove = name.clone();
                bar()
                    .justify_between()
                    .child(div().min_w_0().truncate().child(name.clone()))
                    .child(
                        tool(format!("remove-{name}"), Icon::StarFilled, "app.remove", cx)
                            .on_click(move |_, _, cx| favorite(&remove, cx)),
                    )
            }));
        let search = bar()
            .p(u(16.))
            .child(div().flex_1().min_w_0().child(self.search.clone()))
            .child(
                Button::new("upload", "app.upload")
                    .secondary()
                    .on_click(|_, _, cx| upload(cx)),
            );
        let studio = Button::new("studio", "app.studio")
            .secondary()
            .on_click(|_, _, cx| cx.open_url("https://studio.gradium.ai/voices/clone"));
        let accent = segmented(
            "voice-accent",
            &LABELS,
            self.accent,
            cx.processor(|p, i, _, cx| {
                p.accent = i;
                cx.notify();
            }),
            cx,
        );
        let filtered: Vec<_> = voices
            .iter()
            .filter(|v| matches_voice(v, self.search.read(cx).value(), self.accent))
            .collect();
        let list = div()
            .when(filtered.is_empty(), |d| {
                d.child(div().p(u(16.)).child(t("app.noResults")))
            })
            .children(filtered.into_iter().map(|v| {
                div().id(format!("voice-{}", v.name)).child(self.voice(
                    v,
                    s.voice_name == v.name,
                    favorites.contains(&v.name),
                    cx,
                ))
            }));
        self.form
            .content([
                self.form.section(
                    "app.playback",
                    vec![
                        row(&ITEMS[Active as usize], active, cx),
                        row(&ITEMS[Random as usize], random, cx),
                        (Anchor::Voices(Controls), playback(cx).p(u(16.))),
                    ],
                    cx,
                ),
                self.form
                    .section("app.favorites", vec![(Anchor::Voices(Favorites), fav)], cx),
                self.form.section(
                    "app.catalog",
                    vec![
                        (Anchor::Voices(Search), search),
                        row(&ITEMS[Studio as usize], studio, cx),
                        row(&ITEMS[Accent as usize], accent, cx),
                        (Anchor::Voices(List), list),
                    ],
                    cx,
                ),
            ])
            .when(self.deleting.is_some(), |d| {
                d.child(confirm(
                    "app.deleteVoice",
                    &self.focus,
                    cx.processor(|p, yes, _, cx| {
                        if let Some(name) = p.deleting.take()
                            && yes
                        {
                            app::action(cx, VoiceAction::Delete(name));
                        }
                        cx.notify();
                    }),
                    w,
                    cx,
                ))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    #[test]
    fn buscar_y_renombrar() {
        let v = Voice {
            name: "Álex".into(),
            path: Default::default(),
            accent: "México",
            gender: String::new(),
            own: false,
        };
        assert!(matches_voice(&v, " ÁL ", 2));
        assert!(matches_voice(&v, "lex", 0));
        assert!(!matches_voice(&v, "", 1));
        assert!(!matches_voice(&v, "ana", 2));
        for bad in ["", "a/b", ".voz", "álex", &"x".repeat(65)] {
            assert!(voices::validate_name(bad, "Mía", std::slice::from_ref(&v)).is_err());
        }
        assert_eq!(voices::validate_name(" Ana ", "Mía", &[v]), Ok("Ana"));
    }
}
