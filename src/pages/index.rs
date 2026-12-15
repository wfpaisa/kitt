//! Destinos de búsqueda y resaltado compartido por las páginas.
use super::{
    Page, components, dictations, general, guide, history, indicator, phonon, reading, settings,
    voices,
};
use crate::theme::ActiveTheme;
use gpui::{prelude::*, *};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Anchor {
    Dictation(general::dictation::DictationAnchor),
    General(general::GeneralAnchor),
    Voices(voices::VoicesAnchor),
    Reading(reading::ReadingAnchor),
    History(history::HistoryAnchor),
    DictationHistory(dictations::DictationHistoryAnchor),
    HowTts(guide::tts::HowTtsAnchor),
    HowStt(guide::stt::HowSttAnchor),
    Phonon(phonon::PhononAnchor),
    Indicator(indicator::IndicatorAnchor),
    Settings(settings::SettingsAnchor),
    Components(components::ComponentsAnchor),
}

#[derive(Debug)]
pub struct Item {
    pub page: Page,
    pub section: &'static str,
    pub label: &'static str,
    pub detail: Option<&'static str>,
    pub keywords: &'static str,
    pub anchor: Anchor,
}

pub fn items() -> impl Iterator<Item = &'static Item> {
    general::ITEMS
        .iter()
        .chain(general::dictation::ITEMS)
        .chain(indicator::ITEMS)
        .chain(voices::ITEMS)
        .chain(reading::ITEMS)
        .chain(history::ITEMS)
        .chain(dictations::ITEMS)
        .chain(guide::tts::ITEMS)
        .chain(guide::stt::ITEMS)
        .chain(phonon::ITEMS)
        .chain(settings::ITEMS)
        .chain(components::ITEMS.iter().filter(|_| cfg!(debug_assertions)))
}

// El enum y la tabla comparten orden para consultar la ficha por su variante.
macro_rules! destinations {
    // Las claves de la aplicación ya llevan el prefijo app.
    (@key Voices, $key:literal) => {$key};
    (@key Reading, $key:literal) => {$key};
    (@key History, $key:literal) => {$key};
    (@key DictationHistory, $key:literal) => {$key};
    (@key HowTts, $key:literal) => {$key};
    (@key HowStt, $key:literal) => {$key};
    (@key Phonon, $key:literal) => {$key};
    (@key Dictation, $key:literal) => {$key};
    (@key General, $key:literal) => {$key};
    (@key Indicator, $key:literal) => {$key};
    (@key $page:ident, $key:literal) => {concat!("search.keywords.", $key)};
    ($page:ident, $anchor:ident, $(
        $section:literal => { $(
            $name:ident => ($label:literal, $detail:expr, $key:literal)
        ),+ $(,)? }
    )+) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $anchor { $($($name,)+)+ }

        pub const ITEMS: &[Item] = &[$($(Item {
            page: Page::$page,
            section: $section,
            label: $label,
            detail: $detail,
            keywords: destinations!(@key $page, $key),
            anchor: Anchor::$page($anchor::$name),
        },)+)+];
    };
}
pub(super) use destinations;

const FADE: Duration = Duration::from_millis(1200);

pub(super) struct Targets {
    anchors: HashMap<Anchor, ScrollAnchor>,
    highlight: Option<(Anchor, Instant)>,
}

impl Targets {
    pub fn new(scroll: &ScrollHandle, items: &[Item]) -> Self {
        Self {
            anchors: items
                .iter()
                .map(|i| (i.anchor, ScrollAnchor::for_handle(scroll.clone())))
                .collect(),
            highlight: None,
        }
    }

    pub fn scroll_to(&self, anchor: Anchor, window: &mut Window, cx: &mut App) {
        self.anchors[&anchor].scroll_to(window, cx);
        window.on_next_frame(|window, _| window.refresh());
    }

    pub fn reveal<T: 'static>(
        &mut self,
        anchor: Anchor,
        window: &mut Window,
        cx: &mut Context<T>,
        targets: fn(&mut T) -> &mut Self,
    ) {
        // GPUI ejecuta los callbacks antes del dibujo. La página recién abierta
        // necesita un primer cuadro para medir las anclas antes de scroll_to.
        let target = self.anchors[&anchor].clone();
        window.on_next_frame(move |window, cx| {
            target.scroll_to(window, cx);
            window.on_next_frame(|window, _| window.refresh());
        });
        let mark = Some((anchor, Instant::now()));
        self.highlight = mark;
        cx.notify();
        let timer = cx.background_executor().timer(FADE);
        cx.spawn(async move |weak, cx| {
            timer.await;
            let _ = weak.update(cx, |page, cx| {
                let state = targets(page);
                if state.highlight == mark {
                    state.highlight = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    // Una capa absoluta mantiene intacta la distribución de filas y tarjetas.
    pub fn mark(&self, anchor: Anchor, element: Div, cx: &App) -> Div {
        let layer = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .id(format!("anchor-{anchor:?}"))
            .anchor_scroll(Some(self.anchors[&anchor].clone()));
        element.relative().map(|d| {
            if let Some((active, start)) = self.highlight
                && active == anchor
            {
                let color = cx.theme().tokens.accent_soft;
                d.child(layer.with_animation(
                    format!("highlight-{start:?}"),
                    Animation::new(FADE),
                    move |d, p| d.bg(color).opacity(1. - p),
                ))
            } else {
                d.child(layer)
            }
        })
    }
}
