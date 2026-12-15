use super::*;
use crate::ui::{
    segmented::segmented,
    select::{Select, Selected},
};

destinations! {
    Dictation, DictationAnchor,
    "app.shortcuts" => {
        Dictate => ("app.dictate", Some("app.dictateDetail"), "app.shortcutWords"),
    }
    "app.nav.dictation" => {
        Mic => ("app.mic", None, "app.dictate"),
        Language => ("app.spoken", None, "app.detect"),
        Automatic => ("app.autoDictate", Some("app.autoDictateDetail"), "app.dictate"),
    }
    "app.nav.indicator" => {
        Position => ("app.position", None, "app.dictate"),
        Wave => ("app.wave", None, "app.dictate"),
        Timer => ("app.elapsed", None, "app.dictate"),
    }
}
const LANGS: &[(&str, &str)] = &[
    ("auto", ""),
    ("es", "Español"),
    ("en", "English"),
    ("fr", "Français"),
    ("pt", "Português"),
    ("it", "Italiano"),
    ("de", "Deutsch"),
    ("nl", "Nederlands"),
    ("pl", "Polski"),
    ("el", "Ελληνικά"),
    ("ar", "العربية"),
    ("vi", "Tiếng Việt"),
    ("zh", "中文"),
    ("ja", "日本語"),
    ("ko", "한국어"),
];

pub(super) struct Controls {
    language: Entity<Select>,
    mic: Entity<Select>,
    sources: Vec<(String, String)>,
}
fn sources() -> Vec<(String, String)> {
    let Ok(out) = std::process::Command::new("pactl")
        .args(["-f", "json", "list", "sources"])
        .output()
    else {
        return vec![];
    };
    serde_json::from_slice::<Vec<serde_json::Value>>(&out.stdout)
        .unwrap_or_default()
        .iter()
        .filter_map(|v| {
            let id = v["name"].as_str()?;
            if id.ends_with(".monitor") {
                return None;
            }
            Some((id.into(), v["description"].as_str().unwrap_or(id).into()))
        })
        .collect()
}
impl Controls {
    pub(super) fn new(cx: &mut Context<GeneralPage>) -> Self {
        let language = cx.new(|cx| Select::native(&[], 0, cx));
        let mic = cx.new(|cx| Select::native(&[], 0, cx));
        cx.subscribe(&language, |_, _, e: &Selected, cx| {
            app::save(cx, |s| s.dictation_language = LANGS[e.0].0.into());
            cx.notify();
        })
        .detach();
        cx.subscribe(&mic, |page, _, e: &Selected, cx| {
            if let Some(c) = &page.dictation {
                let device =
                    e.0.checked_sub(1)
                        .and_then(|index| c.sources.get(index))
                        .map(|s| s.0.clone())
                        .unwrap_or_default();
                app::save(cx, |s| s.dictation_device = device);
                cx.notify();
            }
        })
        .detach();
        Self {
            language,
            mic,
            sources: vec![],
        }
    }
    pub(super) fn render(&self, page: &GeneralPage, cx: &mut Context<GeneralPage>) -> Div {
        use DictationAnchor::*;
        let s = cx.global::<Shared>().get();
        let form = &page.form;
        let language = LANGS
            .iter()
            .position(|l| l.0 == s.dictation_language)
            .unwrap_or(0);
        self.language.update(cx, |v, cx| {
            v.set_dynamic(
                LANGS
                    .iter()
                    .map(|(code, name)| {
                        if *code == "auto" {
                            t("app.detect").into()
                        } else {
                            (*name).into()
                        }
                    })
                    .collect(),
                language,
                true,
                cx,
            )
        });
        let mut names = vec![t("app.defaultMic").into()];
        names.extend(
            self.sources
                .iter()
                .map(|source| SharedString::from(source.1.clone())),
        );
        let device = if s.dictation_device.is_empty() {
            0
        } else if let Some(i) = self.sources.iter().position(|v| v.0 == s.dictation_device) {
            i + 1
        } else {
            names.push(s.dictation_device.clone().into());
            names.len() - 1
        };
        self.mic
            .update(cx, |v, cx| v.set_dynamic(names, device, true, cx));
        let shortcuts = form.section(
            "app.shortcuts",
            vec![row(
                &ITEMS[Dictate as usize],
                page.record(Shortcut::Dictate, &s.dictation_shortcut, cx),
                cx,
            )],
            cx,
        );
        let auto = switch(
            "dictation-auto",
            "",
            s.dictation_auto,
            true,
            cx.listener(|_, _, _, cx| {
                app::save(cx, |s| s.dictation_auto = !s.dictation_auto);
                cx.notify();
            }),
            cx,
        );
        let input = form.section(
            "app.nav.dictation",
            vec![
                row(
                    &ITEMS[Mic as usize],
                    div().w(u(255.)).child(self.mic.clone()),
                    cx,
                ),
                row(
                    &ITEMS[Language as usize],
                    div().w(u(255.)).child(self.language.clone()),
                    cx,
                ),
                row(&ITEMS[Automatic as usize], auto, cx),
            ],
            cx,
        );
        let pos = segmented(
            "dictation-position",
            &["app.top", "app.bottom"],
            usize::from(!s.dictation_top),
            cx.processor(|_, i, _, cx| {
                app::save(cx, |s| s.dictation_top = i == 0);
                cx.notify();
            }),
            cx,
        );
        let wave = switch(
            "dictation-wave",
            "",
            s.dictation_wave,
            true,
            cx.listener(|_, _, _, cx| {
                app::save(cx, |s| s.dictation_wave = !s.dictation_wave);
                cx.notify();
            }),
            cx,
        );
        let timer = switch(
            "dictation-timer",
            "",
            s.dictation_timer,
            true,
            cx.listener(|_, _, _, cx| {
                app::save(cx, |s| s.dictation_timer = !s.dictation_timer);
                cx.notify();
            }),
            cx,
        );
        let indicator = form.section(
            "app.nav.indicator",
            vec![
                row(&ITEMS[Position as usize], pos, cx),
                row(&ITEMS[Wave as usize], wave, cx),
                row(&ITEMS[Timer as usize], timer, cx),
            ],
            cx,
        );
        form.content([shortcuts, input, indicator])
    }
}
impl GeneralPage {
    pub fn refresh_sources(&self, cx: &mut Context<Self>) {
        let task = cx.background_executor().spawn(async { sources() });
        cx.spawn(async move |page, cx| {
            let list = task.await;
            let _ = page.update(cx, |p, cx| {
                if let Some(c) = &mut p.dictation {
                    c.sources = list;
                    cx.notify();
                }
            });
        })
        .detach();
    }
}
