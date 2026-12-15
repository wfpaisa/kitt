//! Historial de Voz a texto: dictados guardados con su texto y sus subtítulos SRT.
use super::{
    Anchor, Item, Page,
    form::{Form, bar, confirm, row, text_preview, tool},
    index::destinations,
};
use crate::{
    app,
    i18n::t,
    kitt::{
        dictations::{self, Entry},
        history::HistoryRetention,
        settings::Shared,
    },
    theme::*,
    ui::{
        Icon,
        button::icon_button,
        icon,
        input::{InputChanged, TextInput},
        select::{Select, Selected, normalize},
    },
};
use gpui::{prelude::*, *};
use std::{path::PathBuf, sync::Arc, time::Duration};

destinations! {
    DictationHistory, DictationHistoryAnchor,
    "app.storage" => {
        Retention => ("app.keep", None, "app.off"),
        Clear => ("app.deleteAll", None, "app.folder"),
    }
    "app.dictations" => {
        Search => ("app.dictationSearch", None, "app.srt"),
        List => ("app.dictations", None, "app.copyText"),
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

/// Dictados en memoria para la interfaz; se recargan del disco tras cada cambio.
pub struct Dictations {
    directory: PathBuf,
    entries: Arc<Vec<Entry>>,
}
impl Global for Dictations {}

fn catalog(cx: &mut App) -> PathBuf {
    if let Some(d) = cx.try_global::<Dictations>() {
        return d.directory.clone();
    }
    let directory = dictations::directory(
        cx.global::<Shared>()
            .own_dir()
            .parent()
            .unwrap_or(std::path::Path::new(".")),
    );
    cx.set_global(Dictations {
        directory: directory.clone(),
        entries: Default::default(),
    });
    reload(cx);
    directory
}

// Lee y poda en segundo plano; luego publica la lista nueva.
fn update(
    cx: &mut App,
    change: impl FnOnce(&std::path::Path) -> anyhow::Result<()> + Send + 'static,
) {
    let directory = catalog(cx);
    let retention = cx.global::<Shared>().get().dictation_retention;
    let task = cx.background_executor().spawn(async move {
        let outcome = change(&directory).and_then(|()| {
            dictations::prune(&directory, retention, chrono::Local::now().timestamp())
        });
        if let Err(error) = &outcome {
            tracing::warn!(%error, "No se pudo actualizar el historial de dictados");
        }
        dictations::list(&directory)
    });
    cx.spawn(async move |cx| {
        let entries = Arc::new(task.await);
        cx.update(|cx| cx.global_mut::<Dictations>().entries = entries);
    })
    .detach();
}
fn reload(cx: &mut App) {
    update(cx, |_| Ok(()));
}

/// Guarda un dictado terminado, salvo que el historial esté desactivado.
pub fn record(text: String, srt: Option<String>, cx: &mut App) {
    if cx.global::<Shared>().get().dictation_retention == HistoryRetention::Off {
        return;
    }
    let entry = Entry::new(text, srt, chrono::Local::now());
    update(cx, move |dir| dictations::save(dir, &entry));
}

fn filter(entries: &[Entry], query: &str) -> Vec<usize> {
    let q = normalize(query.trim());
    entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| (q.is_empty() || normalize(&e.text).contains(&q)).then_some(i))
        .collect()
}
fn heading(e: &Entry) -> String {
    let time = e.created().format("%H:%M").to_string();
    match e.duration_s() {
        Some(s) => format!("{time} · {}:{:02}", s as u64 / 60, s as u64 % 60),
        None => time,
    }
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
        "{n} {}",
        t(if n == 1 {
            "app.dictationOne"
        } else {
            "app.dictationMany"
        })
    )
}

#[derive(Clone, PartialEq)]
enum Pending {
    Delete(String),
    DeleteAll,
}

pub struct DictationHistoryPage {
    form: Form,
    search: Entity<TextInput>,
    retention: Entity<Select>,
    scroll: ListState,
    entries: Arc<Vec<Entry>>,
    filtered: Vec<usize>,
    days: usize,
    expanded: Option<String>,
    /// Último botón de copia usado: (id, es SRT).
    copied: Option<(String, bool)>,
    timer: Option<Task<()>>,
    deleting: Option<Pending>,
    focus: FocusHandle,
}
impl DictationHistoryPage {
    pub fn reveal(
        &mut self,
        anchor: DictationHistoryAnchor,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.form
            .targets
            .reveal(Anchor::DictationHistory(anchor), w, cx, |p| {
                &mut p.form.targets
            })
    }
    pub fn new(cx: &mut Context<Self>) -> Self {
        catalog(cx);
        let search = cx.new(|cx| TextInput::new("", "app.dictationSearch", cx));
        cx.subscribe(&search, |p, input, _: &InputChanged, cx| {
            p.refilter(input.read(cx).value());
            cx.notify();
        })
        .detach();
        let retention = cx.new(|cx| {
            Select::new(
                RETENTION,
                retention_index(cx.global::<Shared>().get().dictation_retention),
                cx,
            )
        });
        cx.subscribe(&retention, |_, select, event: &Selected, cx| {
            if app::save(cx, |s| {
                s.dictation_retention = HistoryRetention::ALL[event.0]
            }) {
                reload(cx);
            } else {
                select.update(cx, |v, cx| {
                    v.set_selected(
                        retention_index(cx.global::<Shared>().get().dictation_retention),
                        cx,
                    )
                });
            }
            cx.notify();
        })
        .detach();
        cx.observe_global::<Dictations>(|_, cx| cx.notify())
            .detach();
        Self {
            form: Form::new(ITEMS),
            search,
            retention,
            scroll: ListState::new(0, ListAlignment::Top, px(120.)),
            entries: Default::default(),
            filtered: vec![],
            days: 0,
            expanded: None,
            copied: None,
            timer: None,
            deleting: None,
            focus: cx.focus_handle(),
        }
    }
    fn refilter(&mut self, query: &str) {
        self.filtered = filter(&self.entries, query);
        self.days = self
            .filtered
            .windows(2)
            .filter(|w| {
                self.entries[w[0]].created().date_naive()
                    != self.entries[w[1]].created().date_naive()
            })
            .count()
            + usize::from(!self.filtered.is_empty());
        self.expanded = None;
        self.scroll.reset(self.filtered.len());
    }
    fn ask(&mut self, pending: Pending, w: &mut Window, cx: &mut Context<Self>) {
        self.deleting = Some(pending);
        w.focus(&self.focus, cx);
        cx.notify();
    }
    fn copy(&mut self, id: &str, srt: bool, cx: &mut Context<Self>) {
        let Some(entry) = self.entries.iter().find(|e| e.id == id) else {
            return;
        };
        let value = if srt {
            entry.srt.clone()
        } else {
            Some(entry.text.clone())
        };
        let Some(value) = value else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(value));
        self.copied = Some((id.to_owned(), srt));
        let delay = cx.background_executor().timer(Duration::from_secs(2));
        self.timer = Some(cx.spawn(async move |weak, cx| {
            delay.await;
            let _ = weak.update(cx, |p, cx| {
                p.copied = None;
                cx.notify();
            });
        }));
        cx.notify();
    }
    fn entry(&self, e: &Entry, cx: &Context<Self>) -> Div {
        let tokens = cx.theme().tokens;
        let expanded = self.expanded.as_ref() == Some(&e.id);
        let [text_id, srt_id, expand, delete] = std::array::from_fn(|_| e.id.clone());
        let copied = |srt: bool| self.copied.as_ref() == Some(&(e.id.clone(), srt));
        let excerpt = e
            .text
            .split_whitespace()
            .flat_map(|w| w.chars().chain([' ']))
            .take(150)
            .collect::<String>();
        let controls = bar()
            .gap(u(2.))
            .invisible()
            .group_hover("dictation-entry", |d| d.visible())
            .child(
                tool(
                    "copy",
                    if copied(false) {
                        Icon::Tick
                    } else {
                        Icon::Copy
                    },
                    "app.copyText",
                    cx,
                )
                .on_click(cx.listener(move |p, _, _, cx| p.copy(&text_id, false, cx))),
            )
            .when(e.srt.is_some(), |d| {
                d.child(
                    tool(
                        "copy-srt",
                        if copied(true) { Icon::Tick } else { Icon::Srt },
                        "app.copySrt",
                        cx,
                    )
                    .on_click(cx.listener(move |p, _, _, cx| p.copy(&srt_id, true, cx))),
                )
            })
            .child(tool("delete", Icon::Delete, "app.delete", cx).on_click(
                cx.listener(move |p, _, w, cx| p.ask(Pending::Delete(delete.clone()), w, cx)),
            ));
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
            );
        div()
            .px(u(8.))
            .child(
                bar()
                    .id(SharedString::from(format!("dictation-{}", e.id)))
                    .group("dictation-entry")
                    .px(u(8.))
                    .py(u(8.))
                    .gap(u(4.))
                    .rounded(u(RADIUS_MD))
                    .hover(move |d| d.bg(tokens.hover))
                    .child(
                        div()
                            .size(u(32.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(Icon::Microphone, 18., tokens.text_dim)),
                    )
                    .child(info)
                    .child(controls)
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
    fn list_item(&self, i: usize, cx: &Context<Self>) -> AnyElement {
        let e = &self.entries[self.filtered[i]];
        let day = e.created().date_naive();
        let first = i == 0 || self.entries[self.filtered[i - 1]].created().date_naive() != day;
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
impl Render for DictationHistoryPage {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use DictationHistoryAnchor::*;
        let (directory, entries) = {
            let d = cx.global::<Dictations>();
            (d.directory.clone(), d.entries.clone())
        };
        if !Arc::ptr_eq(&self.entries, &entries) {
            self.entries = entries;
            self.refilter(self.search.read(cx).value());
        }
        let retention = cx.global::<Shared>().get().dictation_retention;
        let tokens = cx.theme().tokens;
        let storage = bar()
            .px(u(16.))
            .py(u(8.))
            .child(
                div()
                    .flex_1()
                    .body(FONT_SM, 18., cx)
                    .text_color(tokens.text_dim)
                    .child(count_label(self.entries.len())),
            )
            .child(
                icon_button("dictations-folder", Icon::Folder, cx)
                    .tooltip(|_, cx| cx.new(|_| crate::ui::tooltip::Tooltip("app.folder")).into())
                    .on_click(move |_, _, cx| {
                        let directory = directory.clone();
                        cx.background_executor()
                            .spawn(async move {
                                let _ = std::fs::create_dir_all(&directory);
                                if let Err(error) =
                                    std::process::Command::new("xdg-open").arg(&directory).status()
                                {
                                    tracing::warn!(%error, "No se pudo abrir la carpeta de dictados");
                                }
                            })
                            .detach();
                    }),
            )
            .when(!self.entries.is_empty(), |d| {
                d.child(
                    tool("clear", Icon::Delete, "app.deleteAll", cx)
                        .on_click(cx.listener(|p, _, w, cx| p.ask(Pending::DeleteAll, w, cx))),
                )
            });
        let count = self.filtered.len();
        let filtering = !self.search.read(cx).value().trim().is_empty();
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
            });
        let list_view = if count == 0 {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(u(8.))
                .p(u(28.))
                .child(icon(Icon::Microphone, 28., tokens.text_dim))
                .child(t(if !self.entries.is_empty() {
                    "app.noResults"
                } else if retention == HistoryRetention::Off {
                    "app.historyOff"
                } else {
                    "app.noDictations"
                }))
                .when(
                    self.entries.is_empty() && retention != HistoryRetention::Off,
                    |d| {
                        d.child(
                            div()
                                .body(FONT_SM, 18., cx)
                                .text_color(tokens.text_dim)
                                .child(t("app.dictationHint")),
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
                        (Anchor::DictationHistory(Clear), storage),
                    ],
                    cx,
                ),
                self.form.section(
                    "app.dictations",
                    vec![
                        (Anchor::DictationHistory(Search), tools),
                        (Anchor::DictationHistory(List), list_view),
                    ],
                    cx,
                ),
            ])
            .when_some(self.deleting.as_ref(), |d, pending| {
                d.child(confirm(
                    if *pending == Pending::DeleteAll {
                        "app.clearDictations"
                    } else {
                        "app.deleteDictation"
                    },
                    &self.focus,
                    cx.processor(|p, yes, _, cx| {
                        if let Some(pending) = p.deleting.take()
                            && yes
                        {
                            update(cx, move |dir| match pending {
                                Pending::Delete(id) => dictations::delete(dir, &id),
                                Pending::DeleteAll => dictations::delete_all(dir),
                            });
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
    fn filtro_y_encabezado() {
        let e = Entry {
            id: "1".into(),
            created: chrono::Local::now().timestamp(),
            text: "Un ÁRBOL".into(),
            srt: Some("1\n00:00:00,000 --> 00:01:05,200\nUn árbol\n".into()),
        };
        assert!(heading(&e).ends_with("1:05"));
        let entries = [e];
        assert_eq!(filter(&entries, "arbol"), [0]);
        assert!(filter(&entries, "otro").is_empty());
    }
}
