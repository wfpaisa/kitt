use super::form::{confirm, tool};
use super::{
    Anchor, Item, Page,
    form::{Form, bar, playback},
    index::destinations,
};
use crate::{
    app,
    i18n::t,
    kitt::settings::Shared,
    theme::*,
    ui::{button::Button, segmented::segmented},
};
use crate::{
    kitt::history::{Action, Entry, HistoryRetention},
    ui::{
        Icon,
        input::{InputChanged, TextInput},
        text::selectable,
        tooltip::Tooltip,
    },
};
use gpui::{prelude::*, *};
use std::{sync::Arc, time::Duration};

destinations! {
    History, HistoryAnchor,
    "app.keep" => {
        Retention => ("app.keep", None, "app.off"),
    }
    "app.readings" => {
        Search => ("app.historySearch", None, "app.folder"),
        Clear => ("app.deleteAll", None, "app.delete"),
        Controls => ("app.playback", None, "app.stop"),
        List => ("app.readings", None, "app.reread"),
    }
}

fn filter(entries: &[Entry], query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| (q.is_empty() || e.text.to_lowercase().contains(&q)).then_some(i))
        .collect()
}
fn heading(e: &Entry) -> String {
    let secs = e.duration_s as u64;
    // El grabador conserva los cambios de voz en el propio campo.
    format!(
        "{} · {} · {}:{:02}",
        e.created.format("%Y-%m-%d %H:%M"),
        e.voice,
        secs / 60,
        secs % 60
    )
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
    scroll: UniformListScrollHandle,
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
            p.filtered = filter(&p.entries, input.read(cx).value());
            p.scroll.scroll_to_item(0, ScrollStrategy::Top);
            p.expanded = None;
            cx.notify();
        })
        .detach();
        Self {
            form: Form::new(ITEMS),
            search,
            scroll: UniformListScrollHandle::new(),
            entries: Default::default(),
            filtered: vec![],
            expanded: None,
            copied: None,
            timer: None,
            deleting: None,
            focus: cx.focus_handle(),
        }
    }
    fn ask(&mut self, action: Action, w: &mut Window, cx: &mut Context<Self>) {
        self.deleting = Some(action);
        w.focus(&self.focus, cx);
        cx.notify();
    }
    fn entry(&self, e: &Entry, cx: &Context<Self>) -> Div {
        let tokens = cx.theme().tokens;
        let active = app::playing(cx)
            && cx
                .global::<Shared>()
                .history_active
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .active
                .as_ref()
                == Some(&e.wav);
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
            .child(
                div()
                    .id("play")
                    .size(u(FIELD))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .hover(move |d| d.bg(tokens.hover))
                    .tooltip(move |_, cx| {
                        cx.new(|_| Tooltip(if playing { "app.pauseNow" } else { "app.play" }))
                            .into()
                    })
                    .child(if playing { "Ⅱ" } else { "▶" })
                    .on_click(move |_, _, cx| send(Action::Play(play.clone()), cx)),
            )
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
                tool(
                    "expand",
                    if expanded {
                        Icon::ChevronUp
                    } else {
                        Icon::ChevronDown
                    },
                    "app.full",
                    cx,
                )
                .on_click(cx.listener(move |p, _, _, cx| {
                    p.expanded = (!expanded).then(|| expand.clone());
                    cx.notify();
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
        div().h(u(88.)).child(
            bar()
                .id(format!("entry-{}", e.id))
                .h_full()
                .px(u(14.))
                .border_t_1()
                .border_color(tokens.border)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .body(FONT_SM, 20., cx)
                                .text_color(tokens.text_dim)
                                .child(heading(e)),
                        )
                        .child(div().truncate().child(excerpt)),
                )
                .child(controls),
        )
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
        if !Arc::ptr_eq(&self.entries, &entries) {
            self.filtered = filter(&entries, self.search.read(cx).value());
            self.entries = entries;
        }
        let retention = shared.get().history_retention;
        let keep = segmented(
            "retention",
            &["app.day", "app.week", "app.month", "app.forever", "app.off"],
            HistoryRetention::ALL
                .iter()
                .position(|v| *v == retention)
                .unwrap_or(0),
            cx.processor(|_, i, _, cx| {
                app::save(cx, |s| s.history_retention = HistoryRetention::ALL[i]);
                cx.notify();
            }),
            cx,
        );
        let path = shared.own_dir().with_file_name("audios");
        let storage = div()
            .p(u(14.))
            .flex()
            .flex_col()
            .gap(u(10.))
            .child(keep)
            .child(
                div()
                    .text_color(cx.theme().tokens.text_dim)
                    .body(FONT_SM, 18., cx)
                    .child(format!("{} · {:.1} MB", path.display(), bytes as f64 / 1e6)),
            );
        let tools = bar()
            .p(u(12.))
            .child(div().flex_1().min_w_0().child(self.search.clone()))
            .child(
                Button::new("folder", "app.folder")
                    .secondary()
                    .on_click(|_, _, cx| send(Action::Folder, cx)),
            )
            .when(!self.entries.is_empty(), |d| {
                d.child(
                    Button::new("clear", "app.deleteAll")
                        .secondary()
                        .on_click(cx.listener(|p, _, w, cx| p.ask(Action::DeleteAll, w, cx))),
                )
            });
        let count = self.filtered.len();
        // La expansión ocupa otra fila de la misma altura, con desplazamiento propio.
        let extra = self
            .expanded
            .as_ref()
            .and_then(|id| {
                self.filtered
                    .iter()
                    .position(|&i| self.entries[i].id == *id)
            })
            .map(|i| i + 1);
        let list = if count == 0 {
            div().p(u(16.)).child(t(if !self.entries.is_empty() {
                "app.noResults"
            } else if retention == HistoryRetention::Off {
                "app.historyOff"
            } else {
                "app.noHistory"
            }))
        } else {
            div().child(
                uniform_list(
                    "history",
                    count + usize::from(extra.is_some()),
                    cx.processor(move |p, range: std::ops::Range<usize>, _, cx| {
                        range
                            .map(|i| {
                                let pos = i - usize::from(extra.is_some_and(|x| i >= x));
                                let e = &p.entries[p.filtered[pos]];
                                if extra == Some(i) {
                                    div().h(u(88.)).px(u(16.)).child(
                                        div()
                                            .id(format!("fold-{}", e.id))
                                            .h_full()
                                            .overflow_y_scroll()
                                            .child(selectable(
                                                format!("text-{}", e.id),
                                                e.text.clone(),
                                                cx,
                                            )),
                                    )
                                } else {
                                    p.entry(e, cx)
                                }
                            })
                            .collect()
                    }),
                )
                .track_scroll(&self.scroll)
                .h(u(88. * (count + usize::from(extra.is_some())).min(5) as f32)),
            )
        };
        self.form
            .content([
                self.form
                    .section("app.keep", vec![(Anchor::History(Retention), storage)], cx),
                self.form.section(
                    "app.readings",
                    vec![
                        (
                            Anchor::History(Search),
                            self.form.targets.mark(Anchor::History(Clear), tools, cx),
                        ),
                        (Anchor::History(Controls), playback(cx).px(u(12.)).py(u(8.))),
                        (Anchor::History(List), list),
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
        assert!(heading(&e).ends_with("A → B · 2:05"));
        let entries = [e];
        assert_eq!(filter(&entries, "árb"), [0]);
        assert!(filter(&entries, "voz").is_empty());
        assert_eq!(filter(&entries, ""), [0]);
    }
}
