//! Selector de color en HSV con entrada hexadecimal.
use super::{
    input::{InputChanged, TextInput},
    motion,
    select::popup,
};
use crate::theme::*;
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc};

pub fn parse_hex(text: &str) -> Option<u32> {
    let s = text.strip_prefix('#').unwrap_or(text);
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(s, 16).ok()
}
pub fn format_hex(color: u32) -> String {
    format!("#{:06X}", color & 0xffffff)
}

fn rgb_to_hsv(color: u32) -> (f32, f32, f32) {
    let [r, g, b] = [16, 8, 0].map(|shift| ((color >> shift) & 255u32) as f32 / 255.);
    let v = r.max(g).max(b);
    let delta = v - r.min(g).min(b);
    if delta == 0. {
        return (0., 0., v);
    }
    let h = if v == r {
        (g - b) / delta
    } else if v == g {
        2. + (b - r) / delta
    } else {
        4. + (r - g) / delta
    };
    (h.rem_euclid(6.) * 60., delta / v, v)
}
fn hsv_to_rgb(h: f32, s: f32, v: f32) -> u32 {
    let channel = |n: f32| {
        let k = (n + h / 60.) % 6.;
        ((v - v * s * k.min(4. - k).clamp(0., 1.)) * 255.).round() as u32
    };
    channel(5.) << 16 | channel(3.) << 8 | channel(1.)
}

pub struct ColorChanged(pub u32);
pub struct Dismiss;
#[derive(Clone, Copy)]
enum Area {
    Square,
    Hue,
}
pub struct ColorPicker {
    hsv: (f32, f32, f32),
    input: Entity<TextInput>,
    focus: FocusHandle,
    anchor: Rc<Cell<Bounds<Pixels>>>,
    drag: Option<(Area, Bounds<Pixels>)>,
}
impl EventEmitter<ColorChanged> for ColorPicker {}
impl EventEmitter<Dismiss> for ColorPicker {}

impl ColorPicker {
    pub fn new(anchor: Rc<Cell<Bounds<Pixels>>>, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new("", "", cx));
        cx.subscribe(&input, |this, input, _: &InputChanged, cx| {
            let color = parse_hex(input.read(cx).value());
            input.update(cx, |field, cx| field.set_error(color.is_none(), cx));
            if let Some(color) = color {
                this.hsv = rgb_to_hsv(color);
                cx.emit(ColorChanged(color));
                cx.notify();
            }
        })
        .detach();
        Self {
            input,
            anchor,
            focus: cx.focus_handle(),
            drag: None,
            hsv: (0., 0., 0.),
        }
    }
    pub fn open(&mut self, color: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.drag = None;
        self.hsv = rgb_to_hsv(color);
        self.sync(color, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }
    fn sync(&self, color: u32, cx: &mut Context<Self>) {
        self.input.update(cx, |field, cx| {
            field.sync_value(&format_hex(color), cx);
            field.set_error(false, cx);
        });
    }
    fn adjust(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let Some((area, b)) = self.drag else { return };
        let x = ((pos.x - b.origin.x) / b.size.width).clamp(0., 1.);
        let (h, s, v) = &mut self.hsv;
        match area {
            Area::Hue => *h = x * 360.,
            Area::Square => {
                *s = x;
                *v = 1. - ((pos.y - b.origin.y) / b.size.height).clamp(0., 1.);
            }
        }
        let color = hsv_to_rgb(*h, *s, *v);
        self.sync(color, cx);
        cx.emit(ColorChanged(color));
        cx.notify();
    }
    fn area(&self, area: Area, cx: &Context<Self>) -> Div {
        let (h, s, v) = self.hsv;
        let bounds = Rc::new(Cell::new(Bounds::default()));
        let target = bounds.clone();
        let gradient = |angle, a: Hsla, b: Hsla| {
            linear_gradient(angle, linear_color_stop(a, 0.), linear_color_stop(b, 1.))
        };
        let layer = || div().absolute().inset_0().rounded(u(RADIUS_MD));
        let (content, x, y) = match area {
            Area::Square => (
                div()
                    .h(u(140.))
                    .rounded(u(RADIUS_MD))
                    .bg(rgb(hsv_to_rgb(h, 1., 1.)))
                    .child(layer().bg(gradient(90., white(), white().opacity(0.))))
                    .child(layer().bg(gradient(180., black().opacity(0.), black()))),
                220. * s,
                140. * (1. - v),
            ),
            Area::Hue => (
                div().h(u(12.)).flex().children((0..6).map(|i| {
                    let tone = |j: i32| rgb(hsv_to_rgb(j as f32 * 60., 1., 1.)).into();
                    div()
                        .flex_1()
                        .h_full()
                        .when(i == 0, |d| d.rounded_l_full())
                        .when(i == 5, |d| d.rounded_r_full())
                        .bg(gradient(90., tone(i), tone(i + 1)))
                })),
                220. * h / 360.,
                6.,
            ),
        };
        div()
            .relative()
            .flex_none()
            .w(u(220.))
            .cursor_pointer()
            .on_children_prepainted(move |children, _, _| target.set(children[0]))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    this.drag = Some((area, bounds.get()));
                    this.adjust(e.position, cx);
                }),
            )
            .child(content.w_full().relative())
            .child(
                div()
                    .absolute()
                    .left(u(x - 7.))
                    .top(u(y - 7.))
                    .size(u(14.))
                    .rounded_full()
                    .border_2()
                    .border_color(white())
                    .shadow_sm(),
            )
    }
}
impl Render for ColorPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (h, s, v) = self.hsv;
        let weak = cx.weak_entity();
        let panel = popup(div().id("picker"), cx)
            .p(u(14.))
            .gap(u(14.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|_, e: &KeyDownEvent, _, cx| {
                if matches!(e.keystroke.key.as_str(), "escape" | "tab") {
                    cx.emit(Dismiss);
                }
                if e.keystroke.key == "escape" {
                    cx.stop_propagation();
                }
            }))
            .on_mouse_down_out(cx.listener(|this, e: &MouseDownEvent, _, cx| {
                if !this.anchor.get().contains(&e.position) {
                    cx.emit(Dismiss);
                }
            }))
            .child(self.area(Area::Square, cx))
            .child(self.area(Area::Hue, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(u(10.))
                    .w(u(220.))
                    .child(
                        div()
                            .flex_none()
                            .size(u(24.))
                            .rounded_full()
                            .bg(rgb(hsv_to_rgb(h, s, v))),
                    )
                    .child(div().flex_1().min_w_0().child(self.input.clone())),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, _| {
                        // El arrastre continúa aunque se salga del panel.
                        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture
                                && e.pressed_button == Some(MouseButton::Left)
                            {
                                let _ = weak.update(cx, |this, cx| this.adjust(e.position, cx));
                            }
                        });
                    },
                )
                .absolute()
                .size_0(),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.drag = None),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.drag = None),
            );
        let circle = self.anchor.get();
        let margin = px(8.);
        let area = crate::window::panel_area(window).bounds.inset(margin);
        let unit = window.rem_size() / REM;
        // Dos bordes de 1 px, relleno, dos separaciones y las tres filas.
        let height = unit * (4. * 14. + 140. + 12. + 38.) + px(2.);
        let width = unit * (2. * 14. + 220.) + px(2.);
        let below = circle.bottom() + px(4.);
        let above = circle.top() - px(4.);
        // GPUI solo aplica el margen al desbordar la ventana. Resérvalo también
        // cuando el panel cabe por pocos píxeles o no hay espacio en ningún lado.
        let right = circle.right().max(area.left() + width).min(area.right());
        let travel = unit * 6.;
        let (corner, y, start) = if below + height <= area.bottom() {
            let y = below.max(area.top());
            (Anchor::TopRight, y, -travel.min(y - area.top()))
        } else {
            let y = above.max(area.top() + height).min(area.bottom());
            (Anchor::BottomRight, y, travel.min(area.bottom() - y))
        };
        deferred(
            anchored()
                .anchor(corner)
                .position(point(right, y))
                .snap_to_window_with_margin(margin)
                .child(div().child(panel.with_animation(
                    "picker-enter",
                    motion::enter(180),
                    move |d, t| d.opacity(t).relative().top(start * (1. - t)),
                ))),
        )
        .with_priority(1)
    }
}
#[cfg(test)]
mod tests {
    use super::{format_hex, hsv_to_rgb, parse_hex, rgb_to_hsv};
    #[test]
    fn hex() {
        assert_eq!(parse_hex("#00abCd"), Some(0xabcd));
        assert_eq!(parse_hex("00ABCD"), Some(0xabcd));
        assert_eq!(format_hex(0xabcd), "#00ABCD");
        for bad in ["#123", "1234567", "+12345", "gggggg", "##123456"] {
            assert_eq!(parse_hex(bad), None);
        }
    }
    #[test]
    fn hsv_round_trip() {
        for color in [
            0, 0xffffff, 0x888888, 0xff0000, 0x00ff00, 0xff, 0x006cff, 0x8b5cf6, 0xf01244,
        ] {
            let (h, s, v) = rgb_to_hsv(color);
            let result = hsv_to_rgb(h, s, v);
            for shift in [0u32, 8, 16] {
                assert!(((result >> shift) & 255).abs_diff((color >> shift) & 255) <= 1);
            }
        }
    }
}
