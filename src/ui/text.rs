//! Texto seleccionable con el mouse y copiable con Ctrl+C.
//!
//! GPUI no trae selección de texto fuera de los editores. Cada texto
//! seleccionable es un `StyledText` con id; la selección activa (una a la vez)
//! vive en un global y se pinta como resaltado de fondo. Funciona en cualquier
//! vista: basta con envolver la raíz de la ventana en [`selection_root`].

use crate::theme::ActiveTheme;
use gpui::{prelude::*, *};
use std::{cell::RefCell, ops::Range};

actions!(text, [Copy]);

/// Registra el estado global y el atajo Ctrl+C.
pub fn init(cx: &mut App) {
    cx.set_global(TextSelection::default());
    cx.bind_keys([KeyBinding::new("ctrl-c", Copy, None)]);
}

#[derive(Default)]
pub struct TextSelection {
    active: Option<Active>,
    /// Layout del texto seleccionado en el último cuadro, para ubicar el mouse.
    layout: RefCell<Option<TextLayout>>,
}
impl Global for TextSelection {}

struct Active {
    id: ElementId,
    anchor: usize,
    head: usize,
    dragging: bool,
}
impl Active {
    fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }
}

impl TextSelection {
    fn selected_text(&self) -> Option<String> {
        let range = self.active.as_ref()?.range();
        let text = self.layout.borrow().as_ref()?.text();
        text.get(range).filter(|s| !s.is_empty()).map(str::to_owned)
    }
}

fn index(layout: &TextLayout, position: Point<Pixels>) -> usize {
    match layout.index_for_position(position) {
        Ok(ix) | Err(ix) => ix,
    }
}

/// Texto que se selecciona arrastrando, o entero con doble clic.
/// El `id` debe ser único en la ventana.
pub fn selectable(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    let id = id.into();
    let state = cx.global::<TextSelection>();
    let mut styled = StyledText::new(text.into());
    if let Some(active) = state.active.as_ref().filter(|a| a.id == id) {
        let range = active.range();
        if !range.is_empty() {
            styled = styled.with_highlights([(
                range,
                HighlightStyle {
                    background_color: Some(cx.theme().tokens.selection.into()),
                    ..Default::default()
                },
            )]);
        }
        *state.layout.borrow_mut() = Some(styled.layout().clone());
    }
    let layout = styled.layout().clone();
    div()
        .id(id.clone())
        .cursor(CursorStyle::IBeam)
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            let (anchor, head, dragging) = if event.click_count >= 2 {
                (0, layout.len(), false)
            } else {
                let ix = index(&layout, event.position);
                (ix, ix, true)
            };
            let state = cx.global_mut::<TextSelection>();
            state.active = Some(Active {
                id: id.clone(),
                anchor,
                head,
                dragging,
            });
            *state.layout.borrow_mut() = Some(layout.clone());
            window.refresh();
        })
        .child(styled)
}

/// Manejadores que van en la raíz de la ventana: limpiar, arrastrar y copiar.
pub fn selection_root(root: Div, focus: FocusHandle) -> Div {
    // La captura corre antes que el clic del texto, que después crea la selección nueva.
    root.capture_any_mouse_down(|_, window, cx| {
        if cx.global_mut::<TextSelection>().active.take().is_some() {
            window.refresh();
        }
    })
    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
        // Un editor enfocado capturaría Ctrl+C aunque se seleccione otro texto.
        if cx.global::<TextSelection>().active.is_some() {
            window.focus(&focus, cx);
        }
    })
    .on_mouse_move(|event: &MouseMoveEvent, window, cx| {
        let TextSelection { active, layout } = cx.global_mut::<TextSelection>();
        let Some(active) = active.as_mut().filter(|a| a.dragging) else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            active.dragging = false;
        } else if let Some(layout) = layout.borrow().as_ref() {
            active.head = index(layout, event.position);
            window.refresh();
        }
    })
    .capture_any_mouse_up(|_, _, cx| {
        if let Some(active) = cx.global_mut::<TextSelection>().active.as_mut() {
            active.dragging = false;
        }
    })
    .on_action(|_: &Copy, _, cx| {
        if let Some(text) = cx.global::<TextSelection>().selected_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    })
}
