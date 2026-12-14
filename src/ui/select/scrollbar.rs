//! Barra superpuesta a las filas, después de que GPUI aplique el desplazamiento.
use crate::theme::{ActiveTheme, REM, u};
use gpui::{prelude::*, *};
use std::{cell::Cell, ops::Range, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Thumb {
    height: f32,
    top: f32,
}

// Medidas en unidades de diseño, con desplazamiento positivo hacia abajo.
fn thumb(visible: f32, total: f32, offset: f32) -> Option<Thumb> {
    if total <= visible || visible <= 0. {
        return None;
    }
    let height = (visible * visible / total).max(24.).min(visible);
    let top = (visible - height) * (offset / (total - visible)).clamp(0., 1.);
    Some(Thumb { height, top })
}

#[derive(Default, Clone)]
pub(super) struct Scrollbar {
    // Distancia del puntero al borde superior del pulgar al iniciar el arrastre.
    grab: Rc<Cell<Option<Pixels>>>,
}

impl Scrollbar {
    pub(super) fn dragging(&self) -> bool {
        self.grab.get().is_some()
    }
    pub(super) fn release(&self) {
        self.grab.set(None);
    }
    pub(super) fn bind(
        &self,
        scroll: &UniformListScrollHandle,
    ) -> impl UniformListDecoration + use<> {
        Rail {
            bar: self.clone(),
            handle: scroll.0.borrow().base_handle.clone(),
        }
    }
}

struct Rail {
    bar: Scrollbar,
    handle: ScrollHandle,
}

impl UniformListDecoration for Rail {
    fn compute(
        &self,
        _: Range<usize>,
        bounds: Bounds<Pixels>,
        offset: Point<Pixels>,
        item_height: Pixels,
        count: usize,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let unit = window.rem_size() / REM;
        let visible = bounds.size.height;
        let total = item_height * count;
        let Some(thumb) = thumb(visible / unit, total / unit, -self.handle.offset().y / unit)
        else {
            return div().into_any_element();
        };
        let t = cx.theme().tokens;
        // El origen de la decoración se mueve con las filas. El riel permanece fijo.
        let origin = bounds.origin.y - offset.y;
        let height = unit * thumb.height;
        let top = unit * thumb.top;
        let handle = self.handle.clone();
        let move_to = move |y: Pixels, grab: Pixels, window: &mut Window| {
            let fraction = ((y - origin - grab) / (visible - height)).clamp(0., 1.);
            handle.set_offset(point(px(0.), -(total - visible) * fraction));
            window.refresh();
        };
        let jump = move_to.clone();
        let down = self.bar.clone();
        let drag = self.bar.clone();
        let up = self.bar.clone();
        div()
            .w(bounds.size.width)
            .h(visible)
            .child(
                div()
                    .absolute()
                    .top(-offset.y)
                    .right(u(3.))
                    .w(u(4.))
                    .h(visible)
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, move |e, window, cx| {
                        let distance = e.position.y - origin - top;
                        let grab = if distance >= px(0.) && distance <= height {
                            distance
                        } else {
                            jump(e.position.y, height / 2., window);
                            height / 2.
                        };
                        down.grab.set(Some(grab));
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .absolute()
                            .top(top)
                            .w_full()
                            .h(height)
                            .rounded_full()
                            .bg(t.text_faint)
                            .group_hover("select-items", move |s| s.bg(t.text_dim)),
                    )
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |_, _, window, _| {
                                // Seguir el puntero aunque salga del riel de cuatro unidades.
                                window.on_mouse_event(
                                    move |e: &MouseMoveEvent, phase, window, _| {
                                        if phase == DispatchPhase::Capture
                                            && let Some(grab) = drag.grab.get()
                                        {
                                            if e.pressed_button == Some(MouseButton::Left) {
                                                move_to(e.position.y, grab, window);
                                            } else {
                                                drag.release();
                                            }
                                        }
                                    },
                                );
                                window.on_mouse_event(move |e: &MouseUpEvent, phase, _, _| {
                                    if phase == DispatchPhase::Capture
                                        && e.button == MouseButton::Left
                                    {
                                        up.release();
                                    }
                                });
                            },
                        )
                        .absolute()
                        .size_full(),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{Thumb, thumb};
    #[test]
    fn fits() {
        assert_eq!(thumb(100., 80., 0.), None);
        assert_eq!(thumb(100., 100., 0.), None);
    }
    #[test]
    fn top_middle_bottom() {
        for (offset, top) in [(0., 0.), (150., 37.5), (300., 75.)] {
            assert_eq!(thumb(100., 400., offset), Some(Thumb { height: 25., top }));
        }
    }
    #[test]
    fn minimum_height() {
        assert_eq!(
            thumb(100., 1000., 900.),
            Some(Thumb {
                height: 24.,
                top: 76.
            })
        );
    }
}
