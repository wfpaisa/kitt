//! Campo de una línea adaptado del ejemplo input de GPUI 0.3.

mod edit_ops;
mod editing;
mod line;

use edit_ops::*;

use super::{Icon, icon};
use crate::theme::*;
use gpui::{prelude::*, *};
use line::TextElement;
use std::ops::Range;

actions!(
    text_input,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        Paste,
        Cut,
        Copy,
    ]
);

pub fn init(cx: &mut App) {
    for context in ["TextInput", "TextArea"] {
        cx.bind_keys([
            KeyBinding::new("backspace", Backspace, Some(context)),
            KeyBinding::new("delete", Delete, Some(context)),
            KeyBinding::new("left", Left, Some(context)),
            KeyBinding::new("right", Right, Some(context)),
            KeyBinding::new("shift-left", SelectLeft, Some(context)),
            KeyBinding::new("shift-right", SelectRight, Some(context)),
            KeyBinding::new("ctrl-a", SelectAll, Some(context)),
            KeyBinding::new("ctrl-v", Paste, Some(context)),
            KeyBinding::new("ctrl-c", Copy, Some(context)),
            KeyBinding::new("ctrl-x", Cut, Some(context)),
            KeyBinding::new("home", Home, Some(context)),
            KeyBinding::new("end", End, Some(context)),
        ]);
    }
    super::textarea::init(cx);
}

/// El texto cambió al escribir, borrar, pegar o cortar.
pub struct InputChanged;

pub type TextInput = Editor<false>;
pub struct Editor<const MULTI: bool> {
    pub(super) area: Option<Box<super::textarea::Layout>>,
    pub(super) rows: (usize, usize),
    pub(super) limit: Option<usize>,
    pub(super) reveal: bool,
    /// En un salto visual, el mismo índice puede cerrar una fila o abrir la siguiente.
    pub(super) downstream: bool,
    pub(super) focus_handle: FocusHandle,
    pub(super) content: SharedString,
    placeholder: &'static str,
    pub(super) selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    is_selecting: bool,
    pub(super) disabled: bool,
    pub(super) error: bool,
    glyph: Option<Icon>,
    /// Tecla de atajo que se muestra a la derecha mientras está vacío.
    hint: Option<SharedString>,
    /// Estilo del buscador de la barra lateral: más alto y sobre la barra.
    nav: bool,
    pub(super) scroll: Pixels,
}

impl<const MULTI: bool> EventEmitter<InputChanged> for Editor<MULTI> {}

impl<const MULTI: bool> Editor<MULTI> {
    pub fn new(value: &'static str, placeholder: &'static str, cx: &mut Context<Self>) -> Self {
        Self {
            area: None,
            rows: (3, 8),
            limit: None,
            reveal: true,
            downstream: false,
            focus_handle: cx.focus_handle().tab_stop(MULTI),
            content: value.into(),
            placeholder,
            selected_range: value.len()..value.len(),
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            is_selecting: false,
            disabled: false,
            error: false,
            glyph: None,
            hint: None,
            nav: false,
            scroll: px(0.),
        }
    }

    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }
    pub fn set_error(&mut self, error: bool, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }
    pub fn error(mut self) -> Self {
        self.error = true;
        self
    }

    /// Reemplaza el texto y deja el cursor al final.
    pub fn set_value(&mut self, value: &str, cx: &mut Context<Self>) {
        self.sync_value(value, cx);
        cx.emit(InputChanged);
    }
    /// Sincroniza desde el control sin volver a emitir el cambio.
    pub(super) fn sync_value(&mut self, value: &str, cx: &mut Context<Self>) {
        let value = self.limit.map_or(value, |n| prefix(value, n));
        self.reveal = true;
        self.area = None;
        self.downstream = false;
        self.content = value.to_owned().into();
        self.selected_range = value.len()..value.len();
        self.marked_range = None;
        self.scroll = px(0.);
        cx.notify();
    }
    pub fn value(&self) -> &str {
        &self.content
    }
    pub(super) fn bind(&self, field: Div, cx: &Context<Self>) -> Div {
        field
            .key_context(if MULTI { "TextArea" } else { "TextInput" })
            .track_focus(&self.focus_handle(cx))
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
    }
    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(
                previous_boundary(&self.content, self.cursor_offset()),
                window,
                cx,
            );
        } else {
            self.move_to(self.selected_range.start, window, cx)
        }
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(
                next_boundary(&self.content, self.selected_range.end),
                window,
                cx,
            );
        } else {
            self.move_to(self.selected_range.end, window, cx)
        }
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(
            previous_boundary(&self.content, self.cursor_offset()),
            window,
            cx,
        );
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(
            next_boundary(&self.content, self.cursor_offset()),
            window,
            cx,
        );
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx)
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.edge(false), window, cx);
        self.downstream = true;
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.edge(true), window, cx);
    }

    fn edge(&self, end: bool) -> usize {
        if let Some(area) = &self.area {
            return area
                .edge(self.cursor_offset(), self.downstream, end)
                .min(self.content.len());
        }
        if end { self.content.len() } else { 0 }
    }
    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let prev = previous_boundary(&self.content, self.cursor_offset());
            if self.cursor_offset() == prev {
                window.play_system_bell();
                return;
            }
            self.select_to(prev, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let next = next_boundary(&self.content, self.cursor_offset());
            if self.cursor_offset() == next {
                window.play_system_bell();
                return;
            }
            self.select_to(next, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        self.is_selecting = true;
        window.request_virtual_keyboard();

        if event.modifiers.shift {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        } else {
            self.move_to(self.index_for_mouse_position(event.position), window, cx)
        }
        if let Some(area) = &self.area {
            self.downstream = area.is_downstream(self.cursor_offset(), event.position)
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting && event.pressed_button == Some(MouseButton::Left) {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
            if let Some(area) = &self.area {
                self.downstream = area.is_downstream(self.cursor_offset(), event.position)
            }
        }
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            if MULTI {
                self.replace_text_in_range(
                    None,
                    &text.replace("\r\n", "\n").replace('\r', "\n"),
                    window,
                    cx,
                );
                return;
            }
            self.replace_text_in_range(None, &text.replace(['\r', '\n'], " "), window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }
    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx)
        }
    }

    pub(super) fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.downstream = offset < self.cursor_offset();
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        self.reveal = true;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify()
    }

    pub(super) fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.content.is_empty() {
            return 0;
        }

        if let Some(area) = &self.area {
            return area.index(position).min(self.content.len());
        }
        let (Some(bounds), Some(line)) = (self.last_bounds.as_ref(), self.last_layout.as_ref())
        else {
            return 0;
        };
        if position.y < bounds.top() {
            return 0;
        }
        if position.y > bounds.bottom() {
            return self.content.len();
        }
        line.closest_index_for_x(position.x - bounds.left())
    }

    pub(super) fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.downstream = offset < self.cursor_offset();
        (self.selected_range, self.selection_reversed) =
            extend_selection(&self.selected_range, self.selection_reversed, offset);
        self.reveal = true;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify()
    }
}

impl TextInput {
    pub fn icon(mut self, icon: Icon) -> Self {
        self.glyph = Some(icon);
        self
    }
    pub fn hint(mut self, keys: &'static str) -> Self {
        self.hint = Some(keys.into());
        self
    }
    pub fn nav(mut self) -> Self {
        self.nav = true;
        self
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().tokens;
        let focused = self.focus_handle.is_focused(window);
        let border = if self.error {
            t.error
        } else if focused {
            t.accent
        } else {
            t.border_strong
        };
        let ring = if self.error {
            t.error_soft
        } else {
            t.accent_soft
        };
        let field = div()
            .flex()
            .items_center()
            .min_w_0()
            .flex_1()
            .h(u(if self.nav { SEARCH_FIELD } else { FIELD }))
            .px(u(12.))
            .gap(u(if self.nav { 10. } else { 8. }))
            .rounded(u(RADIUS_MD))
            .border_1()
            .border_color(if self.nav && !focused {
                t.border
            } else {
                border
            })
            .bg(if self.error {
                t.error_soft
            } else if self.nav {
                t.surface_alt
            } else {
                t.field
            })
            .text_size(u(if self.nav { FONT_BODY } else { 12.5 }))
            .line_height(u(18.))
            .when(focused, |d| {
                d.shadow(vec![
                    BoxShadow::new(px(0.), px(0.), ring.into()).spread_radius(px(3.)),
                ])
            })
            .when_some(self.glyph, |d, g| {
                d.child(icon(g, if self.nav { ICON_NAV } else { 16. }, t.text_dim))
            });
        if self.disabled {
            return field.opacity(0.6).child(super::text::selectable(
                ("disabled-input", cx.entity_id()),
                self.content.clone(),
                cx,
            ));
        }
        self.bind(field, cx)
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .overflow_hidden()
                    .child(TextElement { input: cx.entity() }),
            )
            .when_some(
                self.hint.clone().filter(|_| self.content.is_empty()),
                |d, keys| {
                    d.child(
                        div()
                            .flex_none()
                            .px(u(6.))
                            .py(u(2.))
                            .rounded(u(RADIUS_SM))
                            .bg(t.hover)
                            .font_family(FONT_MONO)
                            .text_size(u(FONT_XS))
                            .text_color(t.text_dim)
                            .child(keys),
                    )
                },
            )
    }
}

impl<const MULTI: bool> Focusable for Editor<MULTI> {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl<const MULTI: bool> Editor<MULTI> {
    pub(super) fn runs(&self, style: &TextStyle, cx: &App) -> (SharedString, Vec<TextRun>) {
        let content = self.content.clone();
        let (display_text, text_color) = if content.is_empty() {
            (
                if self.placeholder.is_empty() {
                    SharedString::default()
                } else {
                    crate::i18n::t(self.placeholder).into()
                },
                cx.theme().tokens.text_faint.into(),
            )
        } else {
            (content, style.color)
        };

        let run = TextRun {
            len: display_text.len(),
            font: style.font(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = if let Some(marked_range) = self.marked_range.as_ref() {
            vec![
                TextRun {
                    len: marked_range.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked_range.end - marked_range.start,
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: display_text.len() - marked_range.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect()
        } else {
            vec![run]
        };

        (display_text, runs)
    }
}

#[cfg(test)]
mod tests {
    use super::{extend_selection, next_boundary, previous_boundary};

    #[test]
    fn grapheme_boundaries() {
        let text = "a\u{301}👩‍💻ñ";
        let accent = "a\u{301}".len();
        let emoji = accent + "👩‍💻".len();
        assert_eq!(next_boundary(text, 0), accent);
        assert_eq!(next_boundary(text, accent), emoji);
        assert_eq!(previous_boundary(text, emoji), accent);
        assert_eq!(previous_boundary(text, accent), 0);
        assert_eq!(previous_boundary(text, 0), 0);
        assert_eq!(next_boundary(text, text.len()), text.len());
    }

    #[test]
    fn selection_crosses_anchor() {
        let (left, reversed) = extend_selection(&(4..6), false, 1);
        assert_eq!(left, 1..4);
        assert!(reversed);
        assert_eq!(extend_selection(&left, reversed, 5), (4..5, false));
        assert_eq!(extend_selection(&left, reversed, 4), (4..4, false));
    }
}
