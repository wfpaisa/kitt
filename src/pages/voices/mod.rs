use super::form::{confirm, tool};
use super::{
    Anchor, Item, Page,
    form::{Form, bar, row},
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
        menu::{ActionMenu, MenuAction, MenuItem},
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
    "app.catalog" => {
        Favorites => ("app.favorites", None, "app.remove"),
        Search => ("app.voiceSearch", None, "app.upload"),
        Studio => ("app.upload", Some("app.studioHelp"), "app.studio"),
        Accent => ("app.accent", None, "app.own"),
        List => ("app.listen", None, "app.use"),
    }
}

const FILTERS: [&str; 5] = [
    "app.all",
    "app.favorites",
    "app.spain",
    "app.mexico",
    "app.own",
];
const UPLOAD_ITEMS: &[MenuItem] = &[
    MenuItem {
        label: "app.upload",
        icon: Icon::Folder,
        danger: false,
        separator: false,
    },
    MenuItem {
        label: "app.studio",
        icon: Icon::ArrowRight,
        danger: false,
        separator: false,
    },
];
fn accent_label(v: &Voice) -> &'static str {
    match v.accent {
        "España" => "app.spain",
        "México" => "app.mexico",
        _ => "app.own",
    }
}
fn matches_voice(v: &Voice, query: &str, filter: &str, favorite: bool) -> bool {
    let include = match filter {
        "app.all" => true,
        "app.favorites" => favorite,
        "app.own" => v.own,
        _ => accent_label(v) == filter,
    };
    include && v.name.to_lowercase().contains(&query.trim().to_lowercase())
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
    filter: usize,
    upload_menu: Entity<ActionMenu>,
    editor: Entity<TextInput>,
    renaming: Option<String>,
    error: Option<&'static str>,
    deleting: Option<String>,
    focus: FocusHandle,
}
impl VoicesPage {
    pub fn reveal(&mut self, anchor: VoicesAnchor, w: &mut Window, cx: &mut Context<Self>) {
        if matches!(anchor, VoicesAnchor::Favorites) {
            self.filter = 1;
        }
        self.form
            .targets
            .reveal(Anchor::Voices(anchor), w, cx, |p| &mut p.form.targets)
    }
    pub fn new(cx: &mut Context<Self>) -> Self {
        let upload_menu = cx.new(|cx| ActionMenu::new("app.upload", UPLOAD_ITEMS, cx));
        cx.subscribe(&upload_menu, |_, _, action: &MenuAction, cx| {
            match action.0 {
                0 => upload(cx),
                _ => cx.open_url("https://studio.gradium.ai/voices/clone"),
            }
        })
        .detach();
        let search = cx.new(|cx| TextInput::new("", "app.voiceSearch", cx));
        cx.subscribe(&search, |_, _, _: &InputChanged, cx| cx.notify())
            .detach();
        Self {
            form: Form::new(ITEMS),
            search,
            filter: 0,
            upload_menu,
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
        let accent = accent_label(v);
        let gender = match v.gender.as_str() {
            "Masculina" => "app.male",
            "Femenina" => "app.female",
            _ => "app.unspecified",
        };
        let sample = name.clone();
        let star = name.clone();
        bar()
            .px(u(4.))
            .py(u(2.))
            .rounded(u(RADIUS_MD))
            .when(active, |d| d.bg(tokens.accent_soft))
            .child(
                tool(
                    format!("listen-{name}"),
                    if playing { Icon::Stop } else { Icon::Play },
                    if playing { "app.stop" } else { "app.listen" },
                    cx,
                )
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
            .child(
                bar()
                    .id(format!("name-{name}"))
                    .px(u(10.))
                    .flex_1()
                    .min_w_0()
                    .cursor_pointer()
                    .when(!active, |d| d.hover(move |d| d.bg(tokens.hover)))
                    .rounded(u(RADIUS_MD))
                    .on_click(use_voice)
                    .child(div().w(u(156.)).min_w_0().truncate().child(name.clone()))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .body(FONT_SM, 18., cx)
                            .text_color(tokens.text_dim)
                            .child(format!("{} · {}", t(accent), t(gender))),
                    )
                    .child(if active {
                        icon(Icon::HeartFilled, 18., tokens.accent_ink)
                    } else {
                        icon(Icon::Heart, 18., tokens.text_dim)
                    }),
            )
            .child(
                tool(
                    format!("star-{name}"),
                    if fav { Icon::StarFilled } else { Icon::Star },
                    if fav { "app.remove" } else { "app.favorite" },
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
        let controls = super::form::playback_icons(cx);
        let active = bar()
            .child(icon(Icon::HeartFilled, 18., cx.theme().tokens.accent_ink))
            .child(div().max_w(u(220.)).truncate().child(s.voice_name.clone()))
            .child(
                self.form
                    .targets
                    .mark(Anchor::Voices(Controls), controls, cx),
            );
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
        let upload = self.form.targets.mark(
            Anchor::Voices(Studio),
            div().child(self.upload_menu.clone()),
            cx,
        );
        let filters = segmented(
            "voice-filter",
            &FILTERS,
            self.filter,
            cx.processor(|p, i, _, cx| {
                p.filter = i;
                cx.notify();
            }),
            cx,
        );
        let filters = self
            .form
            .targets
            .mark(Anchor::Voices(Favorites), bar().child(filters), cx);
        let search = bar()
            .p(u(12.))
            .gap(u(12.))
            .child(div().flex_1().min_w_0().child(self.search.clone()))
            .child(self.form.targets.mark(Anchor::Voices(Accent), filters, cx));
        let filter = FILTERS[self.filter];
        let filtered: Vec<_> = voices
            .iter()
            .filter(|v| {
                matches_voice(
                    v,
                    self.search.read(cx).value(),
                    filter,
                    favorites.contains(&v.name),
                )
            })
            .collect();
        let list = div()
            .p(u(8.))
            .when(filtered.is_empty(), |d| {
                d.child(div().p(u(16.)).child(t(
                    if filter == "app.favorites" && favorites.is_empty() {
                        "app.noFavorites"
                    } else {
                        "app.noResults"
                    },
                )))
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
                    ],
                    cx,
                ),
                self.form.section_with_action(
                    "app.catalog",
                    vec![
                        (Anchor::Voices(Search), search),
                        (Anchor::Voices(List), list),
                    ],
                    Some(upload),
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
        assert!(matches_voice(&v, " ÁL ", "app.mexico", false));
        assert!(matches_voice(&v, "lex", "app.all", false));
        assert!(!matches_voice(&v, "", "app.spain", false));
        assert!(!matches_voice(&v, "ana", "app.mexico", false));
        assert!(matches_voice(&v, "lex", "app.favorites", true));
        assert!(!matches_voice(&v, "", "app.favorites", false));
        assert!(!matches_voice(&v, "ana", "app.favorites", true));
        for bad in ["", "a/b", ".voz", "álex", &"x".repeat(65)] {
            assert!(voices::validate_name(bad, "Mía", std::slice::from_ref(&v)).is_err());
        }
        assert_eq!(voices::validate_name(" Ana ", "Mía", &[v]), Ok("Ana"));
    }
}
