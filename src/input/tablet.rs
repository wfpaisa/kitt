//! Lápiz de tableta (Wacom y otras) en Wayland, con el protocolo tablet-v2.
//!
//! GPUI no implementa tablet-v2 y GNOME no convierte el lápiz en puntero para
//! las apps que no lo implementan, así que sin esto el lápiz no hace nada en la
//! ventana. Aquí se abre una cola propia sobre la conexión Wayland de GPUI, se
//! leen los eventos del lápiz en un hilo y se reinyectan en la ventana como
//! eventos del mouse:
//!
//! - punta: clic izquierdo (con doble clic), y la presión como `MousePressureEvent`;
//! - botón inferior del lápiz: clic derecho; botón superior: clic central.
//!
//! El scroll con el lápiz lo da tabletd con su puntero virtual, que llega como
//! rueda normal. En X11 no hace falta: Xwayland y X ya mueven el puntero con el lápiz.
//!
//! Límite conocido: mover o redimensionar la ventana arrastrando con el lápiz no
//! funciona, porque GPUI no expone su `xdg_toplevel` y Mutter pide el serial del
//! lápiz, no el del mouse. El doble toque en la barra de título sí maximiza.

use gpui::{
    App, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent, MousePressureEvent,
    MouseUpEvent, Pixels, PlatformInput, Point, PressureStage, Window, point, px,
};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use std::time::{Duration, Instant};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
    backend::{Backend, ObjectId},
    event_created_child,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry, wl_seat::WlSeat, wl_surface::WlSurface},
};
use wayland_protocols::wp::{
    cursor_shape::v1::client::{
        wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
        wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
    },
    tablet::zv2::client::{
        zwp_tablet_manager_v2::ZwpTabletManagerV2,
        zwp_tablet_pad_group_v2::{self, ZwpTabletPadGroupV2},
        zwp_tablet_pad_ring_v2::ZwpTabletPadRingV2,
        zwp_tablet_pad_strip_v2::ZwpTabletPadStripV2,
        zwp_tablet_pad_v2::{self, ZwpTabletPadV2},
        zwp_tablet_seat_v2::{self, ZwpTabletSeatV2},
        zwp_tablet_tool_v2::{self, ButtonState, ZwpTabletToolV2},
        zwp_tablet_v2::ZwpTabletV2,
    },
};

/// Códigos de evdev de los botones del lápiz.
const BTN_STYLUS: u32 = 0x14b;
const BTN_STYLUS2: u32 = 0x14c;
/// Igual que GNOME: dos toques dentro de este tiempo y distancia son doble clic.
const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(400);
const DOUBLE_CLICK_DISTANCE: f32 = 6.;

/// Eventos del lápiz, en píxeles lógicos de la superficie (los mismos de GPUI).
enum PenEvent {
    Move(Point<Pixels>),
    Button(MouseButton, bool),
    /// Presión de la punta, de 0 a 1.
    Pressure(f32),
    Gone,
}

/// Conecta el lápiz a la ventana. Devuelve `false` si no aplica: X11, o un
/// compositor sin tablet-v2. Se llama una vez, al crear la ventana.
pub fn attach(window: &Window, cx: &App) -> bool {
    let Some(events) = start_reader(window) else {
        return false;
    };
    window
        .spawn(cx, async move |cx| {
            let mut pen = Pen::default();
            while let Ok(event) = events.recv().await {
                if cx
                    .update(|window, cx| pen.apply(event, window, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    true
}

/// Abre la cola tablet-v2 y un hilo que la lee. Los eventos salen por el canal.
fn start_reader(window: &Window) -> Option<async_channel::Receiver<PenEvent>> {
    let RawDisplayHandle::Wayland(display) = window.display_handle().ok()?.as_raw() else {
        return None;
    };
    let RawWindowHandle::Wayland(surface) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    // SAFETY: GPUI es dueño de la conexión y de la superficie, que viven lo
    // mismo que la ventana; la app termina al cerrarla.
    let conn = Connection::from_backend(unsafe {
        Backend::from_foreign_display(display.display.as_ptr().cast())
    });
    let surface =
        unsafe { ObjectId::from_ptr(WlSurface::interface(), surface.surface.as_ptr().cast()) }
            .ok()?;
    let (globals, mut queue) = registry_queue_init::<Reader>(&conn).ok()?;
    let qh = queue.handle();
    let seat: WlSeat = globals.bind(&qh, 1..=1, ()).ok()?;
    let manager: ZwpTabletManagerV2 = globals.bind(&qh, 1..=1, ()).ok()?;
    manager.get_tablet_seat(&seat, &qh, ());
    let (tx, rx) = async_channel::unbounded();
    let mut reader = Reader {
        surface,
        shapes: globals.bind(&qh, 1..=1, ()).ok(),
        tx,
        inside: Vec::new(),
    };
    std::thread::Builder::new()
        .name("tablet-input".into())
        .spawn(move || while queue.blocking_dispatch(&mut reader).is_ok() {})
        .ok()?;
    Some(rx)
}

/// Estado del lápiz en el hilo principal, para armar los eventos de GPUI.
#[derive(Default)]
struct Pen {
    position: Point<Pixels>,
    pressed: Option<MouseButton>,
    last_click: Option<(Instant, Point<Pixels>, MouseButton)>,
    click_count: usize,
}

impl Pen {
    fn apply(&mut self, event: PenEvent, window: &mut Window, cx: &mut App) {
        let modifiers = window.modifiers();
        let input = match event {
            PenEvent::Move(position) => {
                self.position = position;
                PlatformInput::MouseMove(MouseMoveEvent {
                    position,
                    pressed_button: self.pressed,
                    modifiers,
                })
            }
            PenEvent::Button(button, true) => {
                self.pressed = Some(button);
                self.click_count = self.next_click_count(button);
                PlatformInput::MouseDown(MouseDownEvent {
                    button,
                    position: self.position,
                    modifiers,
                    click_count: self.click_count,
                    first_mouse: false,
                })
            }
            PenEvent::Button(button, false) => {
                self.pressed = None;
                PlatformInput::MouseUp(MouseUpEvent {
                    button,
                    position: self.position,
                    modifiers,
                    click_count: self.click_count,
                })
            }
            PenEvent::Pressure(pressure) => PlatformInput::MousePressure(MousePressureEvent {
                pressure,
                stage: if pressure > 0. {
                    PressureStage::Normal
                } else {
                    PressureStage::Zero
                },
                position: self.position,
                modifiers,
            }),
            PenEvent::Gone => {
                self.pressed = None;
                PlatformInput::MouseExited(MouseExitEvent {
                    position: self.position,
                    pressed_button: None,
                    modifiers,
                })
            }
        };
        window.dispatch_event(input, cx);
    }

    fn next_click_count(&mut self, button: MouseButton) -> usize {
        let now = Instant::now();
        let repeat = self.last_click.is_some_and(|(at, pos, last)| {
            let d = self.position - pos;
            last == button
                && now - at <= DOUBLE_CLICK_TIME
                && d.x.abs().max(d.y.abs()) <= px(DOUBLE_CLICK_DISTANCE)
        });
        self.last_click = Some((now, self.position, button));
        if repeat { self.click_count + 1 } else { 1 }
    }
}

/// Estado del hilo lector de Wayland.
struct Reader {
    surface: ObjectId,
    shapes: Option<WpCursorShapeManagerV1>,
    tx: async_channel::Sender<PenEvent>,
    /// Herramientas que están sobre la ventana, con su cursor.
    inside: Vec<(ObjectId, Option<WpCursorShapeDeviceV1>)>,
}

impl Reader {
    fn send(&self, event: PenEvent) {
        let _ = self.tx.send_blocking(event);
    }
    fn is_inside(&self, tool: &ZwpTabletToolV2) -> bool {
        self.inside.iter().any(|(id, _)| *id == tool.id())
    }
}

impl Dispatch<ZwpTabletToolV2, ()> for Reader {
    fn event(
        state: &mut Self,
        tool: &ZwpTabletToolV2,
        event: zwp_tablet_tool_v2::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        use zwp_tablet_tool_v2::Event;
        match event {
            Event::ProximityIn {
                serial, surface, ..
            } => {
                if surface.id() != state.surface {
                    return;
                }
                // Sin cursor propio, el compositor no muestra ninguno sobre la ventana.
                let device = state.shapes.as_ref().map(|m| {
                    let device = m.get_tablet_tool_v2(tool, qh, ());
                    device.set_shape(serial, Shape::Default);
                    device
                });
                state.inside.push((tool.id(), device));
            }
            Event::ProximityOut => {
                if let Some(at) = state.inside.iter().position(|(id, _)| *id == tool.id()) {
                    if let (_, Some(device)) = state.inside.remove(at) {
                        device.destroy();
                    }
                    state.send(PenEvent::Gone);
                }
            }
            _ if !state.is_inside(tool) => {}
            Event::Motion { x, y } => {
                state.send(PenEvent::Move(point(px(x as f32), px(y as f32))));
            }
            Event::Pressure { pressure } => {
                state.send(PenEvent::Pressure(pressure as f32 / 65535.));
            }
            Event::Down { .. } => state.send(PenEvent::Button(MouseButton::Left, true)),
            Event::Up => state.send(PenEvent::Button(MouseButton::Left, false)),
            Event::Button {
                button,
                state: pressed,
                ..
            } => {
                let button = match button {
                    BTN_STYLUS => MouseButton::Right,
                    BTN_STYLUS2 => MouseButton::Middle,
                    _ => return,
                };
                let pressed = matches!(pressed, WEnum::Value(ButtonState::Pressed));
                state.send(PenEvent::Button(button, pressed));
            }
            Event::Removed => {
                state.inside.retain(|(id, _)| *id != tool.id());
                tool.destroy();
            }
            _ => {}
        }
    }
}

impl Dispatch<ZwpTabletSeatV2, ()> for Reader {
    fn event(
        _: &mut Self,
        _: &ZwpTabletSeatV2,
        _: zwp_tablet_seat_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
    event_created_child!(Reader, ZwpTabletSeatV2, [
        zwp_tablet_seat_v2::EVT_TABLET_ADDED_OPCODE => (ZwpTabletV2, ()),
        zwp_tablet_seat_v2::EVT_TOOL_ADDED_OPCODE => (ZwpTabletToolV2, ()),
        zwp_tablet_seat_v2::EVT_PAD_ADDED_OPCODE => (ZwpTabletPadV2, ()),
    ]);
}

impl Dispatch<ZwpTabletPadV2, ()> for Reader {
    fn event(
        _: &mut Self,
        _: &ZwpTabletPadV2,
        _: zwp_tablet_pad_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
    event_created_child!(Reader, ZwpTabletPadV2, [
        zwp_tablet_pad_v2::EVT_GROUP_OPCODE => (ZwpTabletPadGroupV2, ()),
    ]);
}

impl Dispatch<ZwpTabletPadGroupV2, ()> for Reader {
    fn event(
        _: &mut Self,
        _: &ZwpTabletPadGroupV2,
        _: zwp_tablet_pad_group_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
    event_created_child!(Reader, ZwpTabletPadGroupV2, [
        zwp_tablet_pad_group_v2::EVT_RING_OPCODE => (ZwpTabletPadRingV2, ()),
        zwp_tablet_pad_group_v2::EVT_STRIP_OPCODE => (ZwpTabletPadStripV2, ()),
    ]);
}

/// Objetos cuyos eventos no se usan (las ExpressKeys las maneja tabletd).
macro_rules! ignore {
    ($($proxy:ty, $event:ty, $data:ty;)*) => {$(
        impl Dispatch<$proxy, $data> for Reader {
            fn event(_: &mut Self, _: &$proxy, _: $event, _: &$data, _: &Connection, _: &QueueHandle<Self>) {}
        }
    )*};
}
ignore! {
    wl_registry::WlRegistry, wl_registry::Event, GlobalListContents;
    WlSeat, wayland_client::protocol::wl_seat::Event, ();
    ZwpTabletManagerV2, wayland_protocols::wp::tablet::zv2::client::zwp_tablet_manager_v2::Event, ();
    ZwpTabletV2, wayland_protocols::wp::tablet::zv2::client::zwp_tablet_v2::Event, ();
    ZwpTabletPadRingV2, wayland_protocols::wp::tablet::zv2::client::zwp_tablet_pad_ring_v2::Event, ();
    ZwpTabletPadStripV2, wayland_protocols::wp::tablet::zv2::client::zwp_tablet_pad_strip_v2::Event, ();
    WpCursorShapeManagerV1, wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_manager_v1::Event, ();
    WpCursorShapeDeviceV1, wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Event, ();
}
