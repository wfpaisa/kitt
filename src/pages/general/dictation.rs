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
        Processor => ("app.dictationProcessor", Some("app.processorDetail"), "app.processorKeywords"),
        Mic => ("app.mic", None, "app.dictate"),
        Language => ("app.spoken", None, "app.detect"),
        Automatic => ("app.autoDictate", Some("app.autoDictateDetail"), "app.dictate"),
    }
    "app.transcript" => {
        Fillers => ("app.removeFillers", Some("app.removeFillersDetail"), "app.fillerKeywords"),
        Timestamps => ("app.wordTimes", Some("app.wordTimesDetail"), "app.subtitleKeywords"),
    }
    "app.nav.indicator" => {
        Monitor => ("app.monitor", None, "app.activeMonitor"),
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
    processor: Entity<Select>,
    devices: Vec<(String, String)>,
    mic: Entity<Select>,
    monitor: Entity<Select>,
    screens: Vec<(String, String)>,
    sources: Vec<(String, String)>,
}
fn inputs(sources: &[serde_json::Value]) -> Vec<(String, String)> {
    let mut entries = vec![];
    for source in sources {
        let Some(id) = source["name"].as_str() else {
            continue;
        };
        if id.ends_with(".monitor") {
            continue;
        }
        let label = source["description"].as_str().unwrap_or(id);
        let before = entries.len();
        for port in source["ports"].as_array().into_iter().flatten() {
            let Some(name) = port["name"].as_str() else {
                continue;
            };
            if matches!(
                port["availability"].as_str(),
                Some("not available" | "unavailable" | "no")
            ) {
                continue;
            }
            let desc = port["description"].as_str().unwrap_or(name);
            entries.push((
                format!("{id}|{name}"),
                format!("{desc} – {}", label.trim_end_matches(" Analog Stereo")),
            ));
        }
        if entries.len() == before {
            entries.push((id.into(), label.into()));
        }
    }
    entries
}
fn screens() -> Vec<(String, String)> {
    crate::kitt::dictation::helper()
        .ok()
        .and_then(|path| {
            std::process::Command::new(path)
                .arg("--monitors")
                .output()
                .ok()
        })
        .map(|out| {
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(|line| {
                    let (id, label) = line.split_once('\t').unwrap_or((line, line));
                    (id.into(), label.into())
                })
                .collect()
        })
        .unwrap_or_default()
}
impl Controls {
    pub(super) fn new(cx: &mut Context<GeneralPage>) -> Self {
        let processor = cx.new(|cx| Select::native(&[], 0, cx));
        cx.subscribe(&processor, |page, _, e: &Selected, cx| {
            if let Some(c) = &page.dictation {
                let choice = match e.0 {
                    0 => String::new(),
                    1 => "auto".to_owned(),
                    i => match c.devices.get(i - 2) {
                        Some((id, _)) => id.clone(),
                        None => return,
                    },
                };
                app::save(cx, |s| s.dictation_processor = choice);
                cx.notify();
            }
        })
        .detach();
        let language = cx.new(|cx| Select::native(&[], 0, cx));
        let monitor = cx.new(|cx| Select::native(&[], 0, cx));
        cx.subscribe(&monitor, |page, _, e: &Selected, cx| {
            if let Some(c) = &page.dictation {
                let selected = if e.0 == 0 {
                    String::new()
                } else if let Some((name, _)) = c.screens.get(e.0 - 1) {
                    name.clone()
                } else {
                    return;
                };
                app::save(cx, |s| s.dictation_monitor = selected);
                cx.notify();
            }
        })
        .detach();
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
            processor,
            devices: vec![],
            language,
            monitor,
            screens: vec![],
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
        let mut options = vec![SharedString::from("CPU"), t("app.auto").into()];
        options.extend(
            self.devices
                .iter()
                .map(|(_, name)| SharedString::from(name.clone())),
        );
        let selected = match s.dictation_processor.as_str() {
            "" => 0,
            "auto" => 1,
            id => self
                .devices
                .iter()
                .position(|(uuid, _)| uuid == id)
                .map_or(0, |i| i + 2),
        };
        self.processor
            .update(cx, |v, cx| v.set_dynamic(options, selected, true, cx));
        let input = form.section(
            "app.nav.dictation",
            vec![
                row(
                    &ITEMS[Processor as usize],
                    div().w(u(275.)).child(self.processor.clone()),
                    cx,
                ),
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
        let fillers = switch(
            "dictation-fillers",
            "",
            s.dictation_clean,
            true,
            cx.listener(|_, _, _, cx| {
                app::save(cx, |s| s.dictation_clean = !s.dictation_clean);
                cx.notify();
            }),
            cx,
        );
        let timestamps = switch(
            "dictation-timestamps",
            "",
            s.dictation_timestamps,
            true,
            cx.listener(|_, _, _, cx| {
                app::save(cx, |s| s.dictation_timestamps = !s.dictation_timestamps);
                cx.notify();
            }),
            cx,
        );
        let transcript = form.section(
            "app.transcript",
            vec![
                row(&ITEMS[Fillers as usize], fillers, cx),
                row(&ITEMS[Timestamps as usize], timestamps, cx),
            ],
            cx,
        );
        let mut monitors = vec![t("app.activeMonitor").into()];
        monitors.extend(
            self.screens
                .iter()
                .map(|(_, label)| SharedString::from(label.clone())),
        );
        let selected = self
            .screens
            .iter()
            .position(|(id, _)| {
                id == &s.dictation_monitor
                    || s.dictation_monitor
                        .split_once(" · ")
                        .is_some_and(|(_, old)| old == id)
            })
            .map_or(0, |i| i + 1);
        self.monitor.update(cx, |v, cx| {
            v.set_dynamic(monitors, selected, !self.screens.is_empty(), cx)
        });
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
                row(
                    &ITEMS[Monitor as usize],
                    div().w(u(255.)).child(self.monitor.clone()),
                    cx,
                ),
                row(&ITEMS[Position as usize], pos, cx),
                row(&ITEMS[Wave as usize], wave, cx),
                row(&ITEMS[Timer as usize], timer, cx),
            ],
            cx,
        );
        form.content([shortcuts, input, transcript, indicator])
    }
}
impl GeneralPage {
    pub fn refresh_sources(&self, cx: &mut Context<Self>) {
        let task = cx.background_executor().spawn(async {
            (
                inputs(&crate::kitt::dictation::sources().unwrap_or_default()),
                screens(),
                crate::kitt::dictation::accelerators(),
            )
        });
        cx.spawn(async move |page, cx| {
            let (list, screens, devices) = task.await;
            let _ = page.update(cx, |p, cx| {
                if let Some(c) = &mut p.dictation {
                    c.devices = devices;
                    c.sources = list;
                    c.screens = screens;
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

#[core::prelude::v1::test]
fn distinct_ports() {
    let device = serde_json::json!({"name":"pc","description":"PC Analog Stereo","ports":[{"name":"front","description":"Mic frente"},{"name":"rear","description":"Mic atrás"},{"name":"line","availability":"not available"}]});
    assert_eq!(
        inputs(&[device]),
        vec![
            ("pc|front".into(), "Mic frente – PC".into()),
            ("pc|rear".into(), "Mic atrás – PC".into())
        ]
    );
}
