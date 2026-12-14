//! Bloques que se abren y se cierran deslizando su alto, y el acordeón que los
//! usa: una lista de preguntas con su respuesta debajo.
use super::{Icon, icon, motion, text::selectable};
use crate::theme::*;
use gpui::{prelude::*, *};
use std::{cell::RefCell, collections::HashMap, f32::consts::PI};

thread_local! {
    /// Alto natural de cada bloque en el último cuadro. El resorte necesita el
    /// alto completo para saber hasta dónde abrir.
    static HEIGHTS: RefCell<HashMap<SharedString, Pixels>> = RefCell::default();
}

/// Muestra `content` cuando `open` y lo esconde cuando no, deslizando el alto
/// con un resorte. Cerrado y quieto no dibuja el contenido; abierto y quieto no
/// fija el alto, así el contenido puede crecer o achicarse.
///
/// `id` debe ser único en la ventana.
pub fn collapsible(
    id: impl Into<SharedString>,
    open: bool,
    content: impl IntoElement + 'static,
) -> impl IntoElement {
    let id: SharedString = id.into();
    let key = id.clone();
    div().with_spring(
        SharedString::from(format!("collapsible-{id}")),
        motion::firm().to(if open { 1. } else { 0. }),
        move |d, p| {
            let p = p.clamp(0., 1.);
            if !open && p < 0.001 {
                return d;
            }
            let body = div().flex_none().w_full().opacity(p).child(content);
            let d = d.on_children_prepainted({
                let key = key.clone();
                move |bounds, _, _| {
                    if let Some(b) = bounds.first() {
                        HEIGHTS.with(|h| h.borrow_mut().insert(key.clone(), b.size.height));
                    }
                }
            });
            if open && p > 0.999 {
                return d.child(body);
            }
            // Antes de la primera medida el alto es 0: un cuadro después ya
            // está la medida y el resorte sigue desde donde iba.
            let full = HEIGHTS.with(|h| h.borrow().get(&key).copied().unwrap_or_default());
            d.overflow_hidden().h(full * p).child(body)
        },
    )
}

/// Flecha que gira media vuelta: abajo cerrado, arriba abierto.
pub fn chevron(
    id: impl Into<SharedString>,
    open: bool,
    size: f32,
    color: Rgba,
) -> impl IntoElement {
    let id: SharedString = id.into();
    icon(Icon::ChevronDown, size, color).with_spring(
        SharedString::from(format!("chevron-{id}")),
        motion::firm().to(if open { 1. } else { 0. }),
        |svg, p| svg.with_transformation(Transformation::rotate(radians(PI * p))),
    )
}

/// Lista de títulos que se despliegan. `open[i]` dice si la entrada `i` está
/// abierta y `toggle(i)` decide qué pasa al tocarla: el que llama puede dejar
/// una sola abierta o varias.
pub fn accordion(
    id: &'static str,
    items: &[(&'static str, &'static str)],
    open: &[bool],
    toggle: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let t = cx.theme().tokens;
    let toggle = std::rc::Rc::new(toggle);
    // `overflow_hidden` recorta con un rectángulo, no con el radio: el fondo
    // del título en los extremos lleva su propio radio, 1 px menor por el borde.
    let inner = u(RADIUS_MD - 1.);
    let last = items.len().saturating_sub(1);
    div()
        .flex()
        .flex_col()
        .rounded(u(RADIUS_MD))
        .border_1()
        .border_color(t.border)
        .overflow_hidden()
        .children(items.iter().enumerate().map(|(i, &(title, body))| {
            let is_open = open.get(i).copied().unwrap_or(false);
            let toggle = toggle.clone();
            let key = format!("{id}-{i}");
            div()
                .flex()
                .flex_col()
                .when(i > 0, |d| d.border_t_1().border_color(t.border))
                .child(
                    div()
                        .id(SharedString::from(format!("accordion-{key}")))
                        .flex()
                        .items_center()
                        .gap(u(12.))
                        .px(u(16.))
                        .py(u(12.))
                        .cursor_pointer()
                        .font_weight(FontWeight::MEDIUM)
                        .when(i == 0, |d| d.rounded_t(inner))
                        .when(i == last && !is_open, |d| d.rounded_b(inner))
                        .hover(move |s| s.bg(t.hover))
                        .on_click(move |_, w, cx| toggle(i, w, cx))
                        .child(div().flex_1().child(crate::i18n::t(title)))
                        .child(chevron(key.clone(), is_open, ICON, t.text_dim)),
                )
                .child(collapsible(
                    key.clone(),
                    is_open,
                    div()
                        .px(u(16.))
                        .pb(u(14.))
                        .text_color(t.text_dim)
                        .child(selectable(
                            SharedString::from(format!("accordion-body-{key}")),
                            crate::i18n::t(body),
                            cx,
                        )),
                ))
        }))
}
