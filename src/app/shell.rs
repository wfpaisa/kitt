//! Vista raíz: marco de la ventana, barra lateral, barra de título y la página activa.

use crate::{
    bench::{self, Autoscroll},
    input::tablet,
    pages::{self, ListPage, Page},
    theme::{ActiveTheme, FONT_BODY, FONT_UI},
    ui::text,
    window::{self, DragState},
};
use gpui::{prelude::*, *};
use std::time::Instant;

pub struct Shell {
    focus: FocusHandle,
    pub(super) page: Page,
    pub(super) list: Entity<ListPage>,
    drag: DragState,
    last_frame: Option<Instant>,
    autoscroll: Option<Autoscroll>,
}

impl Shell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        tablet::attach(window, cx);
        Self {
            focus,
            page: Page::List,
            list: cx.new(|_| ListPage::default()),
            drag: DragState::default(),
            last_frame: None,
            autoscroll: Autoscroll::from_env(),
        }
    }
    /// Tiempo desde el cuadro anterior, para el panel de la barra lateral.
    fn frame_time(&mut self, now: Instant) -> String {
        self.last_frame
            .replace(now)
            .map(|prev| format!("{:.1} ms", (now - prev).as_secs_f64() * 1000.))
            .unwrap_or_else(|| "—".into())
    }
    pub(super) fn select_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        cx.notify();
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        bench::mark_first_frame();
        let now = Instant::now();
        if let Some(autoscroll) = &mut self.autoscroll {
            let handle = self.list.read(cx).scroll_handle();
            autoscroll.tick(now, &handle, window, cx);
        }
        let frame_ms = self.frame_time(now);
        let theme = cx.theme();
        let t = theme.tokens;

        let body = match self.page {
            Page::List => self.list.clone().into_any_element(),
            _ => pages::placeholder(cx).into_any_element(),
        };
        let main = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme.glass(t.bg))
            .child(window::titlebar(
                self.page.label(),
                self.page.subtitle(),
                &self.drag,
                window,
                cx,
            ))
            .child(body);
        let root = window::frame(window, self.sidebar(frame_ms, cx), main, cx);
        text::selection_root(root)
            .track_focus(&self.focus)
            .font_family(FONT_UI)
            .text_size(px(FONT_BODY))
            .text_color(t.text)
            .line_height(px(18.))
    }
}
