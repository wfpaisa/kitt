//! Una opción activa en una fila de pestañas. La pastilla de la opción activa
//! se desliza hasta la nueva con un resorte.
use super::motion;
use crate::theme::*;
use gpui::{prelude::*, *};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

type Slots = Rc<RefCell<Vec<Bounds<Pixels>>>>;

thread_local! {
    /// Dónde quedó cada opción en el último cuadro, por control. La pastilla
    /// necesita esas medidas porque las opciones miden lo que su texto.
    static MEASURED: RefCell<HashMap<&'static str, Slots>> = RefCell::default();
}

fn slots(id: &'static str) -> Slots {
    MEASURED.with(|m| m.borrow_mut().entry(id).or_default().clone())
}

/// `id` distingue un control de otro en la misma ventana.
pub fn segmented(
    id: &'static str,
    labels: &[&'static str],
    selected: usize,
    choose: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    segmented_with_tips(id, labels, &[], selected, choose, cx)
}
pub fn segmented_with_tips(
    id: &'static str,
    labels: &[&'static str],
    tips: &[&'static str],
    selected: usize,
    choose: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let t = theme.tokens;
    // Riel hundido y opción activa en relieve, como `.tab-list` de la referencia.
    let (active_bg, active_rim) = if theme.is_light() {
        (t.surface, t.border)
    } else {
        (t.hover, t.border_strong)
    };
    let pill_shadow =
        move || vec![BoxShadow::new(px(0.), px(1.), t.shadow.into()).blur_radius(px(4.))];
    let measured = slots(id);
    // Hasta medir las opciones (el primer cuadro) la activa se pinta sola.
    let ready = measured.borrow().len() == labels.len() + 1;
    let choose = Rc::new(choose);
    let items = labels.iter().enumerate().map(|(i, &label)| {
        let choose = choose.clone();
        div()
            .id(label)
            .when_some(tips.get(i).copied(), |d, key| {
                d.tooltip(move |_, cx| cx.new(|_| super::tooltip::Tooltip(key)).into())
            })
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .h(u(30.))
            .px(u(14.))
            .rounded_full()
            .border_1()
            .border_color(Rgba::default())
            .text_size(u(11.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(t.text_dim)
            .hover(move |s| s.text_color(t.text))
            .when(i == selected, |d| d.text_color(t.text))
            .when(i == selected && !ready, |d| {
                d.bg(active_bg)
                    .border_color(active_rim)
                    .shadow(pill_shadow())
            })
            .child(crate::i18n::t(label))
            .on_click(move |_, w, cx| choose(i, w, cx))
            .into_any_element()
    });
    // La pastilla va primero (debajo del texto). Su posición sale de las medidas
    // del cuadro anterior, interpoladas entre las dos opciones que el resorte
    // tenga a cada lado.
    let read = measured.clone();
    let pill = div()
        .absolute()
        .top_0()
        .rounded_full()
        .border_1()
        .border_color(active_rim)
        .bg(active_bg)
        .shadow(pill_shadow())
        .with_spring(
            SharedString::from(format!("segmented-{id}")),
            motion::firm().to(selected as f32),
            move |pill, p| {
                let slots = read.borrow();
                // El primer hijo es la pastilla: las opciones empiezan en 1.
                let Some(first) = slots.get(1) else {
                    return pill;
                };
                let last = slots.len().saturating_sub(2) as f32;
                let p = p.clamp(0., last);
                let (a, b) = (p.floor() as usize, p.ceil() as usize);
                let (a, b) = (&slots[a + 1], &slots[b + 1]);
                let f = p.fract();
                let left =
                    (a.origin.x - first.origin.x) * (1. - f) + (b.origin.x - first.origin.x) * f;
                let width = a.size.width * (1. - f) + b.size.width * f;
                pill.left(left).w(width).h(a.size.height)
            },
        )
        .into_any_element();
    div()
        .flex()
        .flex_none()
        .rounded_full()
        .border_1()
        .border_color(t.border)
        .bg(t.field)
        .p(u(4.))
        .child(
            div()
                .relative()
                .flex()
                .when(ready, |d| d.child(pill))
                .children(items)
                .on_children_prepainted(move |bounds, _, _| {
                    // Sin pastilla todavía, se guarda un hueco en su lugar para
                    // que las opciones queden siempre desde el índice 1.
                    let mut slots = measured.borrow_mut();
                    slots.clear();
                    if !ready {
                        slots.push(Bounds::default());
                    }
                    slots.extend(bounds);
                }),
        )
}
