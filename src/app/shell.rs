//! Vista raíz: marco de la ventana, barra lateral, barra de título y la página activa.

use super::{background, prefs::Prefs, search};
use crate::{
    input::tablet,
    pages::{self, ComponentsPage, LanguageChanged, Page, ResetPreferences, SettingsPage},
    theme::{ActiveTheme, FONT_BODY, Theme, TypeRole, TypeStyle, resolve_font},
    ui::{
        Icon,
        input::{InputChanged, TextInput},
        text, toast,
    },
    window::{self, DragState},
};
use gpui::{prelude::*, *};

struct BridgePromptSeen;
impl Global for BridgePromptSeen {}

#[derive(Clone, Copy)]
enum BridgePrompt {
    Install,
    #[cfg(debug_assertions)]
    Preview(bool),
}

pub struct Shell {
    focus: FocusHandle,
    bridge_focus: FocusHandle,
    bridge_prompt: Option<BridgePrompt>,
    // kitt: páginas del servicio.
    dictation: Entity<pages::GeneralPage>,
    general: Entity<pages::GeneralPage>,
    indicator: Entity<pages::IndicatorPage>,
    voices: Entity<pages::VoicesPage>,
    phonon: Entity<pages::PhononPage>,
    reading: Entity<pages::ReadingPage>,
    history: Entity<pages::HistoryPage>,
    dictation_history: Entity<pages::DictationHistoryPage>,
    how_tts: Entity<pages::HowTtsPage>,
    how_stt: Entity<pages::HowSttPage>,
    components: Entity<ComponentsPage>,
    settings: Entity<SettingsPage>,
    pub(super) prefs: Prefs,
    drag: DragState,
    /// Buscador de páginas y contenido de la barra lateral.
    pub(super) search: Entity<TextInput>,
    /// Resultado marcado con las flechas; Enter lo abre.
    pub(super) search_pick: usize,
    pub(super) results_scroll: ScrollHandle,
}

impl Shell {
    pub fn new(
        prefs: Prefs,
        allow_blur: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        tablet::attach(window, cx);
        let settings = cx.new(|cx| SettingsPage::new(allow_blur, cx));
        let detection = cx.background_spawn(async { super::extension::detect() });
        cx.spawn_in(window, async move |weak, cx| {
            let state = detection.await;
            let _ = weak.update_in(cx, |this, window, cx| {
                this.settings.update(cx, |page, cx| {
                    page.bridge = state;
                    cx.notify();
                });
                if super::extension::State::needs_prompt(
                    state,
                    this.prefs.skip_bridge_notice,
                    cx.has_global::<BridgePromptSeen>(),
                ) {
                    cx.set_global(BridgePromptSeen);
                    this.bridge_prompt = Some(BridgePrompt::Install);
                    window.focus(&this.bridge_focus, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.subscribe(&settings, |this, _, change: &LanguageChanged, cx| {
            crate::i18n::set(change.0);
            this.prefs.lang = change.0;
            // kitt: el núcleo solo distingue español e inglés.
            super::sync_language(cx);
            this.prefs.save(cx);
            this.search_pick = 0;
            this.results_scroll.set_offset(Default::default());
            // La selección previa puede exceder la longitud del texto traducido.
            cx.set_global(text::TextSelection::default());
            cx.refresh_windows();
        })
        .detach();
        cx.subscribe_in(
            &settings,
            window,
            move |this, _, _: &ResetPreferences, window, cx| {
                this.prefs = Prefs {
                    lang: this.prefs.lang,
                    ..Prefs::initial()
                };
                let blur = allow_blur && this.prefs.blur;
                window.set_background_appearance(background(blur));
                // El observador del tema guarda también la navegación restablecida.
                let font = resolve_font(cx, &this.prefs.font);
                Theme::init(
                    cx,
                    this.prefs.appearance,
                    this.prefs.accent,
                    this.prefs.custom_rgb(),
                    blur,
                    this.prefs.scale,
                    font,
                );
                Theme::set_typography(cx, this.prefs.typography);
                window.focus(&this.focus, cx);
                cx.notify();
            },
        )
        .detach();
        cx.observe_global_in::<Theme>(window, move |this, window, cx| {
            let theme = cx.theme();
            this.prefs.appearance = theme.appearance;
            this.prefs.accent = theme.accent;
            this.prefs.custom_accent = crate::ui::color::format_hex(theme.custom_accent);
            this.prefs.font = theme.font.to_string();
            this.prefs.scale = theme.scale;
            this.prefs.typography = theme.typography;
            // PLANE_BLUR=0 solo afecta a esta sesión.
            if allow_blur && this.prefs.blur != theme.blur {
                this.prefs.blur = theme.blur;
                window.set_background_appearance(background(theme.blur));
            }
            this.prefs.save(cx);
            window.refresh();
        })
        .detach();
        let search = cx.new(|cx| {
            TextInput::new("", "common.search", cx)
                .icon(Icon::Search)
                .hint("Ctrl K")
                .nav()
        });
        cx.subscribe(&search, |this, _, _: &InputChanged, cx| {
            this.search_pick = 0;
            this.results_scroll.set_offset(Default::default());
            cx.notify();
        })
        .detach();
        let components = cx.new(|cx| ComponentsPage::new(window, cx));
        #[cfg(debug_assertions)]
        cx.subscribe_in(
            &components,
            window,
            |this, _, _: &pages::PreviewBridge, w, cx| {
                this.bridge_prompt = Some(BridgePrompt::Preview(false));
                w.focus(&this.bridge_focus, cx);
                cx.notify();
            },
        )
        .detach();
        Self {
            search,
            bridge_focus: cx.focus_handle(),
            bridge_prompt: None,
            search_pick: 0,
            results_scroll: ScrollHandle::new(),
            focus,
            settings,
            // kitt: conservar el estado al cambiar de página.
            general: cx.new(|cx| pages::GeneralPage::new(window, false, cx)),
            dictation: cx.new(|cx| {
                let page = pages::GeneralPage::new(window, true, cx);
                if prefs.page == Page::Dictation {
                    page.refresh_sources(cx);
                }
                page
            }),
            indicator: cx.new(|cx| pages::IndicatorPage::new(prefs.page == Page::Indicator, cx)),
            voices: cx.new(pages::VoicesPage::new),
            phonon: cx.new(pages::PhononPage::new),
            reading: cx.new(pages::ReadingPage::new),
            history: cx.new(pages::HistoryPage::new),
            dictation_history: cx.new(pages::DictationHistoryPage::new),
            how_tts: cx.new(pages::HowTtsPage::new),
            how_stt: cx.new(pages::HowSttPage::new),
            components,
            prefs,
            drag: DragState::default(),
        }
    }

    fn close_bridge(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.bridge_prompt = None;
        w.focus(&self.focus, cx);
        cx.notify();
    }

    fn bridge_dialog(&self, prompt: BridgePrompt, w: &Window, cx: &Context<Self>) -> Deferred {
        use crate::{
            theme::u,
            ui::{button::Button, dialog::dialog, toggle::checkbox},
        };
        let footer = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(u(14.))
            .child(pages::bridge_link(cx))
            .child(checkbox(
                "bridge.never",
                match prompt {
                    BridgePrompt::Install => self.prefs.skip_bridge_notice,
                    #[cfg(debug_assertions)]
                    BridgePrompt::Preview(checked) => checked,
                },
                cx.listener(|this, _, _, cx| {
                    match &mut this.bridge_prompt {
                        Some(BridgePrompt::Install) => {
                            this.prefs.skip_bridge_notice = !this.prefs.skip_bridge_notice;
                            this.prefs.save(cx);
                        }
                        #[cfg(debug_assertions)]
                        Some(BridgePrompt::Preview(checked)) => *checked = !*checked,
                        None => return,
                    }
                    cx.notify();
                }),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(u(8.))
                    .child(
                        Button::new("bridge-close", "bridge.close")
                            .on_click(cx.listener(|this, _, w, cx| this.close_bridge(w, cx))),
                    )
                    .child(
                        Button::new("bridge-install", "settings.launcher.install")
                            .primary()
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.close_bridge(w, cx);
                                if !matches!(prompt, BridgePrompt::Install) {
                                    return;
                                }
                                this.select_page(Page::Settings, cx);
                                this.settings.update(cx, |page, cx| {
                                    page.reveal(pages::SettingsAnchor::Bridge, w, cx);
                                    page.change_bridge(cx);
                                });
                            })),
                    ),
            );
        let close = cx.processor(|this, (), w, cx| this.close_bridge(w, cx));
        dialog(
            "bridge.title",
            "bridge.summary",
            "bridge.body",
            footer,
            &self.bridge_focus,
            move |w, cx| close((), w, cx),
            w,
            cx,
        )
    }

    pub(super) fn save_navigation(&self, cx: &mut Context<Self>) {
        self.prefs.save(cx);
        cx.notify();
    }

    /// Abre la barra si está plegada y pone el cursor en el buscador.
    pub(super) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.prefs.sidebar_collapsed {
            self.prefs.sidebar_collapsed = false;
            self.save_navigation(cx);
        }
        window.focus(&self.search.focus_handle(cx), cx);
    }

    pub(super) fn search_results(&self, cx: &App) -> Vec<search::Hit> {
        let mut results = search::find(self.search.read(cx).value());
        if self.settings.read(cx).bridge.is_none() {
            results.retain(
                |hit| !matches!(hit, search::Hit::Item(item) if item.anchor == pages::Anchor::Settings(pages::SettingsAnchor::Bridge)),
            );
        }
        results
    }

    /// Vacía el buscador y devuelve el foco a la ventana.
    pub(super) fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |s, cx| s.set_value("", cx));
        window.focus(&self.focus, cx);
    }

    /// Teclas del buscador: flechas para moverse, Enter abre, Escape cierra.
    pub(super) fn search_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let results = self.search_results(cx);
        match event.keystroke.key.as_str() {
            "down" if !results.is_empty() => {
                self.search_pick = (self.search_pick + 1) % results.len();
                self.results_scroll.scroll_to_item(self.search_pick);
            }
            "up" if !results.is_empty() => {
                self.search_pick = (self.search_pick + results.len() - 1) % results.len();
                self.results_scroll.scroll_to_item(self.search_pick);
            }
            "enter" => {
                if let Some(&hit) = results.get(self.search_pick) {
                    self.open_result(hit, window, cx);
                }
            }
            "escape" => self.close_search(window, cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn open_result(
        &mut self,
        hit: search::Hit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_search(window, cx);
        self.select_page(hit.page(), cx);
        if let search::Hit::Item(item) = hit {
            match item.anchor {
                // kitt: revelar filas desde el buscador.
                pages::Anchor::Dictation(_) => self
                    .dictation
                    .update(cx, |page, cx| page.reveal(item.anchor, window, cx)),
                pages::Anchor::General(_) => self
                    .general
                    .update(cx, |page, cx| page.reveal(item.anchor, window, cx)),
                pages::Anchor::Voices(anchor) => self
                    .voices
                    .update(cx, |page, cx| page.reveal(anchor, window, cx)),
                pages::Anchor::Reading(anchor) => self
                    .reading
                    .update(cx, |page, cx| page.reveal(anchor, window, cx)),
                pages::Anchor::History(anchor) => self
                    .history
                    .update(cx, |page, cx| page.reveal(anchor, window, cx)),
                pages::Anchor::DictationHistory(anchor) => self
                    .dictation_history
                    .update(cx, |page, cx| page.reveal(anchor, window, cx)),
                pages::Anchor::HowTts(anchor) => self
                    .how_tts
                    .update(cx, |page, cx| page.reveal(anchor, window, cx)),
                pages::Anchor::HowStt(anchor) => self
                    .how_stt
                    .update(cx, |page, cx| page.reveal(anchor, window, cx)),
                pages::Anchor::Phonon(anchor) => self
                    .phonon
                    .update(cx, |page, cx| page.reveal(anchor, window, cx)),
                pages::Anchor::Indicator(anchor) => self
                    .indicator
                    .update(cx, |page, cx| page.reveal(anchor, window, cx)),
                pages::Anchor::Settings(anchor) => self
                    .settings
                    .update(cx, |page, cx| page.reveal(anchor, window, cx)),
                pages::Anchor::Components(anchor) => self
                    .components
                    .update(cx, |page, cx| page.reveal(anchor, window, cx)),
            }
        }
        cx.notify();
    }

    pub(super) fn select_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.prefs.page != page {
            // kitt: liberar la grabación al navegar.
            self.dictation.update(cx, |page, cx| page.cancel(cx));
            if page == Page::Dictation {
                self.dictation.update(cx, |p, cx| p.refresh_sources(cx));
            }
            self.general.update(cx, |page, cx| page.cancel(cx));
            if page == Page::Settings {
                self.settings
                    .update(cx, |settings, cx| settings.refresh_integration(cx));
            }
            // kitt: escuchar los cambios de pantalla solo mientras se ve el indicador.
            if page == Page::Indicator || self.prefs.page == Page::Indicator {
                self.indicator
                    .update(cx, |p, cx| p.set_visible(page == Page::Indicator, cx));
            }
            self.prefs.page = page;
            self.save_navigation(cx);
        }
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let t = theme.tokens;
        window.set_rem_size(theme.rem_size());
        let main = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme.glass(t.bg))
            .child(window::titlebar(
                self.prefs.page.label(),
                self.prefs.page.subtitle(),
                &self.drag,
                window,
                cx,
            ))
            .child(match self.prefs.page {
                Page::Components => self.components.clone().into_any_element(),
                Page::Settings => self.settings.clone().into_any_element(),
                // kitt: vistas de Kitt.
                Page::Dictation => self.dictation.clone().into_any_element(),
                Page::General => self.general.clone().into_any_element(),
                Page::Voices => self.voices.clone().into_any_element(),
                Page::Phonon => self.phonon.clone().into_any_element(),
                Page::Reading => self.reading.clone().into_any_element(),
                Page::History => self.history.clone().into_any_element(),
                Page::DictationHistory => self.dictation_history.clone().into_any_element(),
                Page::HowTts => self.how_tts.clone().into_any_element(),
                Page::HowStt => self.how_stt.clone().into_any_element(),
                Page::Indicator => self.indicator.clone().into_any_element(),
            });
        let root = window::frame(window, self.sidebar(cx), main, cx);
        let root = root.when_some(self.bridge_prompt, |d, prompt| {
            d.child(self.bridge_dialog(prompt, window, cx))
        });
        text::selection_root(root.child(toast::stack(cx)), self.focus.clone())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.bridge_prompt.is_some() {
                    cx.stop_propagation();
                    return;
                }
                let key = &event.keystroke;
                if key.key == "tab" && !key.modifiers.control && !key.modifiers.alt {
                    if key.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                // Zoom como en un navegador: Ctrl + / Ctrl - / Ctrl 0.
                if key.modifiers.control && !key.modifiers.alt {
                    let zoom = match key.key.as_str() {
                        "+" | "=" | "kp_add" => Some(Some(true)),
                        "-" | "kp_subtract" => Some(Some(false)),
                        "0" | "kp_0" => Some(None),
                        _ => None,
                    };
                    if let Some(step) = zoom {
                        match step {
                            Some(up) => Theme::step_scale(cx, up),
                            None => Theme::set_scale(cx, 100),
                        }
                        cx.stop_propagation();
                        return;
                    }
                }
                if this.prefs.page == Page::Components
                    && this.components.read(cx).is_search_shortcut(key, cx)
                {
                    this.components
                        .update(cx, |page, cx| page.focus_search(window, cx));
                    cx.stop_propagation();
                } else if key.key == "k"
                    && key.modifiers.control
                    && !key.modifiers.alt
                    && !key.modifiers.shift
                {
                    this.focus_search(window, cx);
                    cx.stop_propagation();
                }
            }))
            .font_family(theme.font.clone())
            .body(FONT_BODY, 18., cx)
            .font_weight(theme.typography.weight(TypeRole::Text))
            .text_color(t.text)
    }
}
