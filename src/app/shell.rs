//! Vista raíz: marco de la ventana, barra lateral, barra de título y la página activa.

use super::{background, prefs::Prefs};
use crate::{
    input::tablet,
    pages::{self, ComponentsPage, Page, ResetPreferences, SettingsPage},
    theme::{ActiveTheme, FONT_BODY, FONT_UI, Theme, u},
    ui::{text, toast},
    window::{self, DragState},
};
use gpui::{prelude::*, *};

pub struct Shell {
    focus: FocusHandle,
    components: Entity<ComponentsPage>,
    settings: Entity<SettingsPage>,
    pub(super) prefs: Prefs,
    drag: DragState,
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
        cx.subscribe_in(
            &settings,
            window,
            move |this, _, _: &ResetPreferences, window, cx| {
                this.prefs = Prefs::initial();
                let blur = allow_blur && this.prefs.blur;
                window.set_background_appearance(background(blur));
                // El observador del tema guarda también la navegación restablecida.
                Theme::init(
                    cx,
                    this.prefs.appearance,
                    this.prefs.accent,
                    blur,
                    this.prefs.scale,
                );
                window.focus(&this.focus, cx);
                cx.notify();
            },
        )
        .detach();
        cx.observe_global_in::<Theme>(window, move |this, window, cx| {
            let theme = cx.theme();
            this.prefs.appearance = theme.appearance;
            this.prefs.accent = theme.accent;
            this.prefs.scale = theme.scale;
            // PLANE_BLUR=0 solo afecta a esta sesión.
            if allow_blur && this.prefs.blur != theme.blur {
                this.prefs.blur = theme.blur;
                window.set_background_appearance(background(theme.blur));
            }
            this.prefs.save();
            window.refresh();
        })
        .detach();
        Self {
            focus,
            settings,
            components: cx.new(ComponentsPage::new),
            prefs,
            drag: DragState::default(),
        }
    }

    pub(super) fn save_navigation(&self, cx: &mut Context<Self>) {
        self.prefs.save();
        cx.notify();
    }

    pub(super) fn select_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.prefs.page != page {
            if page == Page::Settings {
                self.settings
                    .update(cx, |settings, cx| settings.refresh_launcher(cx));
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
                _ => pages::placeholder(cx).into_any_element(),
            });
        let root = window::frame(window, self.sidebar(cx), main, cx);
        text::selection_root(root.child(toast::stack(cx)))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let key = &event.keystroke;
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
                }
            }))
            .font_family(FONT_UI)
            .text_size(u(FONT_BODY))
            .text_color(t.text)
            .line_height(u(18.))
    }
}
