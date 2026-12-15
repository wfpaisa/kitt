use super::form::{confirm, tool};
use super::{
    Anchor, Item, Page,
    form::{Form, bar, row, text_preview},
    index::destinations,
};
use crate::{
    app,
    i18n::t,
    kitt::settings::Shared,
    theme::*,
    ui::{
        button::icon_button,
        icon,
        select::{Select, Selected, normalize},
    },
};
use crate::{
    kitt::history::{Action, Entry, HistoryRetention},
    ui::{
        Icon,
        input::{InputChanged, TextInput},
    },
};
use gpui::{prelude::*, *};
use std::{sync::Arc, time::Duration};

destinations! {
    History, HistoryAnchor,
    "app.storage" => {
        Retention => ("app.keep", None, "app.off"),
        Clear => ("app.deleteAll", None, "app.folder"),
    }
    "app.readings" => {
        Search => ("app.historySearch", None, "app.folder"),
        Controls => ("app.playback", None, "app.stop"),
        List => ("app.readings", None, "app.reread"),
    }
}

const RETENTION: &[(&str, bool)] = &[
    ("app.day", true),
    ("app.week", true),
    ("app.month", true),
    ("app.forever", true),
    ("app.off", true),
];
fn retention_index(value: HistoryRetention) -> usize {
    HistoryRetention::ALL
        .iter()
        .position(|v| *v == value)
        .unwrap_or(0)
}
fn voices(e: &Entry) -> impl Iterator<Item = &str> {
    e.voice
        .split(" → ")
        .map(str::trim)
        .filter(|v| !v.is_empty())
}
fn filter(entries: &[Entry], query: &str, voice: Option<&str>) -> Vec<usize> {
    let q = normalize(query.trim());
    entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            (voice.is_none_or(|name| voices(e).any(|v| v == name))
                && (q.is_empty() || normalize(&e.text).contains(&q)))
            .then_some(i)
        })
        .collect()
}
fn clock(seconds: f64) -> String {
    let secs = seconds as u64;
    format!("{:02}:{:02}", secs / 60, secs % 60)
}
fn heading(e: &Entry) -> String {
    format!(
        "{} · {} · {}",
        e.voice,
        e.created.format("%H:%M"),
        clock(e.duration_s)
    )
}
fn day_label(day: chrono::NaiveDate, today: chrono::NaiveDate) -> String {
    match (today - day).num_days() {
        0 => t("app.today").into(),
        1 => t("app.yesterday").into(),
        _ => day.format("%d/%m/%Y").to_string(),
    }
}
fn count_label(n: usize) -> String {
    format!(
        "{} {}",
        n,
        t(if n == 1 {
            "app.readingOne"
        } else {
            "app.readingMany"
        })
    )
}
struct FolderTip(String);
impl Render for FolderTip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = cx.theme().tokens;
        div()
            .rounded(u(RADIUS_MD))
            .bg(tokens.surface)
            .text_color(tokens.text)
            .p(u(8.))
            .body(FONT_SM, 18., cx)
            .child(t("app.folder"))
            .child(div().text_color(tokens.text_dim).child(self.0.clone()))
    }
}
fn send(action: Action, cx: &mut App) {
    if matches!(action, Action::Play(_) | Action::Read(_)) {
        app::clear_sample(cx);
    }
    cx.global::<Shared>()
        .history_actions
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(action);
}
pub struct HistoryPage {
    form: Form,
    search: Entity<TextInput>,
    scroll: ListState,
    retention: Entity<Select>,
    voice: Entity<Select>,
    names: Vec<String>,
    selected: usize,
    days: usize,
    entries: Arc<Vec<Entry>>,
    filtered: Vec<usize>,
    expanded: Option<String>,
    copied: Option<String>,
    timer: Option<Task<()>>,
    deleting: Option<Action>,
    focus: FocusHandle,
}
impl HistoryPage {
    pub fn reveal(&mut self, anchor: HistoryAnchor, w: &mut Window, cx: &mut Context<Self>) {
        self.form
            .targets
            .reveal(Anchor::History(anchor), w, cx, |p| &mut p.form.targets)
    }
    pub fn new(cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| TextInput::new("", "app.historySearch", cx));
        cx.subscribe(&search, |p, input, _: &InputChanged, cx| {
            p.refilter(input.read(cx).value());
            cx.notify();
        })
        .detach();
        let retention = cx.new(|cx| {
            Select::new(
                RETENTION,
                retention_index(cx.global::<Shared>().get().history_retention),
                cx,
            )
        });
        cx.subscribe(&retention, |_, select, event: &Selected, cx| {
            if !app::save(cx, |s| s.history_retention = HistoryRetention::ALL[event.0]) {
                select.update(cx, |v, cx| {
                    v.set_selected(
                        retention_index(cx.global::<Shared>().get().history_retention),
                        cx,
                    )
                });
            }
            cx.notify();
        })
        .detach();
        let voice = cx.new(|cx| Select::new(&[("app.allVoices", true)], 0, cx));
        cx.subscribe(&voice, |p, _, event: &Selected, cx| {
            p.selected = event.0;
            p.refilter(p.search.read(cx).value());
            cx.notify();
        })
        .detach();
        cx.observe_global::<crate::widget::Popup>(|_, cx| {
            if app::playing(cx)
                && cx
                    .global::<Shared>()
                    .history_active
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .active
                    .is_some()
            {
                cx.notify();
            }
        })
        .detach();
        Self {
            form: Form::new(ITEMS),
            search,
            retention,
            voice,
            names: vec![],
            selected: 0,
            days: 0,
            scroll: ListState::new(0, ListAlignment::Top, px(120.)),
            entries: Default::default(),
            filtered: vec![],
            expanded: None,
            copied: None,
            timer: None,
            deleting: None,
            focus: cx.focus_handle(),
        }
    }
    fn refilter(&mut self, query: &str) {
        self.filtered = filter(
            &self.entries,
            query,
            self.selected
                .checked_sub(1)
                .and_then(|i| self.names.get(i))
                .map(String::as_str),
        );
        self.days = self
            .filtered
            .windows(2)
            .filter(|w| {
                self.entries[w[0]].created.date_naive() != self.entries[w[1]].created.date_naive()
            })
            .count()
            + usize::from(!self.filtered.is_empty());
        self.expanded = None;
        self.scroll.reset(self.filtered.len());
    }
    fn ask(&mut self, action: Action, w: &mut Window, cx: &mut Context<Self>) {
        self.deleting = Some(action);
        w.focus(&self.focus, cx);
        cx.notify();
    }
    fn entry(&self, e: &Entry, cx: &Context<Self>) -> Div {
        let tokens = cx.theme().tokens;
        let position = {
            let access = cx
                .global::<Shared>()
                .history_active
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            (app::playing(cx) && access.active.as_ref() == Some(&e.wav))
                .then(|| crate::widget::source_ms(access.generation, cx) as f64 / 1000.)
        };
        let active = position.is_some();
        let playing = active && app::status(cx) == 1;
        let expanded = self.expanded.as_ref() == Some(&e.id);
        let [play, read, copy, expand, delete] = std::array::from_fn(|_| e.id.clone());
        let excerpt = e
            .text
            .split_whitespace()
            .flat_map(|w| w.chars().chain([' ']))
            .take(150)
            .collect::<String>();
        let controls = bar()
            .gap(u(2.))
            .invisible()
            .group_hover("history-entry", |d| d.visible())
            .child(
                tool("read", Icon::Refresh, "app.reread", cx)
                    .on_click(move |_, _, cx| send(Action::Read(read.clone()), cx)),
            )
            .child(
                tool(
                    "copy",
                    if self.copied.as_ref() == Some(&e.id) {
                        Icon::Tick
                    } else {
                        Icon::Copy
                    },
                    "app.copyText",
                    cx,
                )
                .on_click(cx.listener(move |p, _, _, cx| {
                    if let Some(entry) = p.entries.iter().find(|e| e.id == copy) {
                        cx.write_to_clipboard(ClipboardItem::new_string(entry.text.clone()));
                        p.copied = Some(copy.clone());
                        let delay = cx.background_executor().timer(Duration::from_secs(2));
                        p.timer = Some(cx.spawn(async move |weak, cx| {
                            delay.await;
                            let _ = weak.update(cx, |p, cx| {
                                p.copied = None;
                                cx.notify();
                            });
                        }));
                        cx.notify();
                    }
                })),
            )
            .child(
                tool("delete", Icon::Delete, "app.delete", cx)
                    .when(active, |d| d.opacity(0.4))
                    .when(!active, |d| {
                        d.on_click(cx.listener(move |p, _, w, cx| {
                            p.ask(Action::Delete(delete.clone()), w, cx)
                        }))
                    }),
            );
        let info = div()
            .flex_1()
            .min_w_0()
            .child(div().truncate().child(excerpt))
            .child(
                div()
                    .truncate()
                    .body(FONT_SM, 20., cx)
                    .text_color(tokens.text_dim)
                    .child(heading(e)),
            )
            .when_some(position, |d, seconds| {
                let elapsed = seconds.min(e.duration_s);
                let ratio = (elapsed / e.duration_s.max(0.001)) as f32;
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(u(8.))
                        .child(
                            div()
                                .flex_1()
                                .h(u(4.))
                                .rounded_full()
                                .bg(tokens.border_strong)
                                .child(
                                    div()
                                        .h_full()
                                        .rounded_full()
                                        .bg(tokens.accent)
                                        .w(relative(ratio)),
                                ),
                        )
                        .child(div().body(FONT_SM, 16., cx).child(format!(
                            "{} / {}",
                            clock(elapsed),
                            clock(e.duration_s)
                        ))),
                )
            });
        div()
            .px(u(8.))
            .child(
                bar()
                    .id(format!("entry-{}", e.id))
                    .group("history-entry")
                    .px(u(8.))
                    .py(u(8.))
                    .gap(u(4.))
                    .rounded(u(RADIUS_MD))
                    .when(active, |d| d.bg(tokens.accent_soft))
                    .when(!active, |d| d.hover(move |d| d.bg(tokens.hover)))
                    .child(
                        tool(
                            "play",
                            if playing { Icon::Pause } else { Icon::Play },
                            if playing {
                                "app.pauseNow"
                            } else if active {
                                "app.resume"
                            } else {
                                "app.play"
                            },
                            cx,
                        )
                        .on_click(move |_, _, cx| send(Action::Play(play.clone()), cx)),
                    )
                    .child(info)
                    .child(controls)
                    .when(active, |d| {
                        d.child(
                            tool("stop", Icon::Stop, "app.stop", cx).on_click(|_, _, cx| {
                                app::action(cx, crate::kitt::voices::VoiceAction::Parar)
                            }),
                        )
                    })
                    .child(
                        tool(
                            "expand",
                            if expanded {
                                Icon::ChevronUp
                            } else {
                                Icon::ChevronDown
                            },
                            if expanded {
                                "app.collapseText"
                            } else {
                                "app.full"
                            },
                            cx,
                        )
                        .on_click(cx.listener(move |p, _, _, cx| {
                            p.expanded = (!expanded).then(|| expand.clone());
                            p.scroll.remeasure();
                            cx.notify();
                        })),
                    ),
            )
            .when(expanded, |d| {
                d.child(text_preview(&e.id, e.text.clone(), cx).mx(u(16.)).my(u(8.)))
            })
    }
}
impl HistoryPage {
    fn list_item(&self, i: usize, cx: &Context<Self>) -> AnyElement {
        let e = &self.entries[self.filtered[i]];
        let day = e.created.date_naive();
        let first = i == 0 || self.entries[self.filtered[i - 1]].created.date_naive() != day;
        div()
            .w_full()
            .when(first, |d| {
                d.child(
                    div()
                        .px(u(16.))
                        .h(u(32.))
                        .flex()
                        .items_center()
                        .heading(FONT_SM, 18., cx)
                        .text_color(cx.theme().tokens.text_dim)
                        .child(day_label(day, chrono::Local::now().date_naive())),
                )
            })
            .child(self.entry(e, cx))
            .into_any_element()
    }
}
impl Render for HistoryPage {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use HistoryAnchor::*;
        let shared = cx.global::<Shared>();
        let (entries, bytes) = {
            let c = shared.history.lock().unwrap_or_else(|e| e.into_inner());
            (c.entries.clone(), c.bytes)
        };
        let retention = shared.get().history_retention;
        let path = shared
            .own_dir()
            .with_file_name("audios")
            .display()
            .to_string();
        if !Arc::ptr_eq(&self.entries, &entries) {
            let previous = self
                .selected
                .checked_sub(1)
                .and_then(|i| self.names.get(i))
                .cloned();
            self.names = entries
                .iter()
                .flat_map(voices)
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .map(str::to_owned)
                .collect();
            self.selected = previous
                .and_then(|v| self.names.iter().position(|x| *x == v))
                .map_or(0, |i| i + 1);
            self.entries = entries;
            self.refilter(self.search.read(cx).value());
        }
        let labels = std::iter::once(SharedString::from(t("app.allVoices")))
            .chain(self.names.iter().cloned().map(SharedString::from))
            .collect();
        self.voice.update(cx, |v, cx| {
            v.set_dynamic(labels, self.selected, !self.names.is_empty(), cx)
        });
        let tokens = cx.theme().tokens;
        let storage = bar()
            .px(u(16.))
            .py(u(8.))
            .child(
                div()
                    .flex_1()
                    .body(FONT_SM, 18., cx)
                    .text_color(tokens.text_dim)
                    .child(format!(
                        "{} · {:.1} MB",
                        count_label(self.entries.len()),
                        bytes as f64 / 1e6
                    )),
            )
            .child(
                icon_button("folder", Icon::Folder, cx)
                    .tooltip(move |_, cx| cx.new(|_| FolderTip(path.clone())).into())
                    .on_click(|_, _, cx| send(Action::Folder, cx)),
            )
            .when(!self.entries.is_empty(), |d| {
                d.child(
                    tool("clear", Icon::Delete, "app.deleteAll", cx)
                        .on_click(cx.listener(|p, _, w, cx| p.ask(Action::DeleteAll, w, cx))),
                )
            });
        let count = self.filtered.len();
        let filtering = self.selected != 0 || !self.search.read(cx).value().trim().is_empty();
        let tools = bar()
            .p(u(12.))
            .child(div().flex_1().min_w_0().child(self.search.clone()))
            .when(filtering, |d| {
                d.child(
                    div()
                        .body(FONT_SM, 18., cx)
                        .text_color(tokens.text_dim)
                        .child(count_label(count)),
                )
            })
            .child(div().w(u(170.)).child(self.voice.clone()));
        let readings = if count == 0 {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(u(8.))
                .p(u(28.))
                .child(icon(Icon::Reports, 28., tokens.text_dim))
                .child(t(if !self.entries.is_empty() {
                    "app.noResults"
                } else if retention == HistoryRetention::Off {
                    "app.historyOff"
                } else {
                    "app.noHistory"
                }))
                .when(
                    self.entries.is_empty() && retention != HistoryRetention::Off,
                    |d| {
                        d.child(
                            div()
                                .body(FONT_SM, 18., cx)
                                .text_color(tokens.text_dim)
                                .child(t("app.historyHint")),
                        )
                    },
                )
        } else {
            let h = (count * 68 + self.days * 32 + if self.expanded.is_some() { 164 } else { 0 })
                .min(440);
            div().py(u(6.)).child(
                list(
                    self.scroll.clone(),
                    cx.processor(|p, i, _, cx| p.list_item(i, cx)),
                )
                .h(u(h as f32)),
            )
        };
        self.form
            .content([
                self.form.section(
                    "app.storage",
                    vec![
                        row(
                            &ITEMS[Retention as usize],
                            div().w(u(180.)).child(self.retention.clone()),
                            cx,
                        ),
                        (Anchor::History(Clear), storage),
                    ],
                    cx,
                ),
                self.form.section(
                    "app.readings",
                    vec![
                        (Anchor::History(Search), tools),
                        (
                            Anchor::History(List),
                            self.form
                                .targets
                                .mark(Anchor::History(Controls), readings, cx),
                        ),
                    ],
                    cx,
                ),
            ])
            .when_some(self.deleting.as_ref(), |d, action| {
                d.child(confirm(
                    if matches!(action, Action::DeleteAll) {
                        "app.clearQuestion"
                    } else {
                        "app.deleteReading"
                    },
                    &self.focus,
                    cx.processor(|p, yes, _, cx| {
                        if let Some(action) = p.deleting.take()
                            && yes
                        {
                            send(action, cx);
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
    fn filtro_y_fila() {
        let e = Entry {
            id: "1".into(),
            wav: Default::default(),
            text: "Un ÁRBOL".into(),
            voice: "A → B".into(),
            duration_s: 125.9,
            created: chrono::Local::now(),
        };
        assert!(heading(&e).ends_with("02:05"));
        let entries = [e];
        assert_eq!(filter(&entries, "arb", Some("B")), [0]);
        assert!(filter(&entries, "voz", None).is_empty());
        assert_eq!(filter(&entries, "", Some("A")), [0]);
        assert!(filter(&entries, "árbol", Some("C")).is_empty());
        assert!(filter(&entries, "otro", Some("B")).is_empty());
        assert_eq!(filter(&entries, " ", None), [0]);
    }

    #[test]
    fn fechas_al_cambiar_de_ano() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        assert_eq!(day_label(today, today), t("app.today"));
        assert_eq!(
            day_label(today.pred_opt().unwrap(), today),
            t("app.yesterday")
        );
        assert_eq!(day_label(today - chrono::Days::new(2), today), "30/12/2025");
    }
}
