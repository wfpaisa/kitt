//! Grabador de atajos de teclado, con las teclas de kit: una bandeja hundida
//! en la superficie y teclas de perfil bajo que se hunden al pulsarlas. Las
//! teclas nuevas entran rodando desde el fondo de la bandeja.
//!
//! Solo guarda la combinación: quien lo usa decide qué hace con ella.
use super::{Icon, button::icon_button, icon, motion};
use crate::theme::*;
use gpui::{prelude::*, *};
use std::{f32::consts::TAU, time::Duration};

/// La combinación cambió (o se quitó).
pub struct ShortcutChanged;

#[derive(Clone, Copy)]
enum ShortcutError {
    Invalid,
    Taken(&'static str),
}
impl ShortcutError {
    fn message(self) -> String {
        use crate::i18n::t;
        match self {
            Self::Invalid => t("keys.invalid").into(),
            Self::Taken(name) => t("keys.taken").replacen("{}", t(name), 1),
        }
    }
}

pub struct ShortcutRecorder {
    name: &'static str,
    default: Vec<SharedString>,
    keys: Vec<SharedString>,
    recording: bool,
    /// Teclas que se ven mientras se graba, con si siguen pulsadas.
    held: Vec<(SharedString, bool)>,
    saved: bool,
    error: Option<ShortcutError>,
    /// Sube con cada combinación nueva para que sus teclas vuelvan a entrar.
    round: u32,
    focus: FocusHandle,
    others: Vec<WeakEntity<ShortcutRecorder>>,
}

impl EventEmitter<ShortcutChanged> for ShortcutRecorder {}

impl ShortcutRecorder {
    /// `name` sale en el aviso cuando otro grabador quiere la misma combinación.
    pub fn new(name: &'static str, default: &[&'static str], cx: &mut Context<Self>) -> Self {
        let default: Vec<SharedString> = default.iter().map(|k| (*k).into()).collect();
        Self {
            name,
            keys: default.clone(),
            default,
            recording: false,
            held: Vec::new(),
            saved: false,
            error: None,
            round: 0,
            focus: cx.focus_handle(),
            others: Vec::new(),
        }
    }

    /// Grabadores con los que no puede repetir combinación.
    pub fn set_others(&mut self, others: Vec<WeakEntity<ShortcutRecorder>>) {
        self.others = others;
    }

    /// Si esta pulsación es la combinación guardada. Mientras se graba no
    /// cuenta: esas teclas son para el grabador.
    pub fn matches(&self, keystroke: &Keystroke) -> bool {
        if self.recording || self.keys.is_empty() {
            return false;
        }
        let mut combo = modifier_caps(&keystroke.modifiers);
        combo.push(key_cap(&keystroke.key));
        combo == self.keys
    }

    fn begin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.recording = true;
        self.held.clear();
        self.saved = false;
        self.error = None;
        cx.notify();
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        if self.recording {
            self.recording = false;
            self.held.clear();
            cx.notify();
        }
    }

    fn set(&mut self, keys: Vec<SharedString>, cx: &mut Context<Self>) {
        self.keys = keys;
        self.round += 1;
        self.error = None;
        self.recording = false;
        self.saved = false;
        self.held.clear();
        cx.emit(ShortcutChanged);
        cx.notify();
    }

    fn modifiers_changed(&mut self, m: &Modifiers, cx: &mut Context<Self>) {
        if !self.recording && !self.saved {
            return;
        }
        let down = modifier_caps(m);
        for (key, pressed) in &mut self.held {
            if MODIFIERS.contains(&key.as_ref()) {
                *pressed = down.iter().any(|d| d == key);
            }
        }
        if self.recording {
            for key in down {
                if !self.held.iter().any(|(k, _)| *k == key) {
                    self.held.push((key, true));
                }
            }
        }
        cx.notify();
    }

    fn key_down(&mut self, keystroke: &Keystroke, cx: &mut Context<Self>) {
        let m = &keystroke.modifiers;
        if keystroke.key == "escape" && !m.modified() {
            self.cancel(cx);
            return;
        }
        let function = is_function_key(&keystroke.key);
        if !(m.control || m.alt || m.platform || function) {
            self.error = Some(ShortcutError::Invalid);
            cx.notify();
            return;
        }
        let mut combo = modifier_caps(m);
        combo.push(key_cap(&keystroke.key));
        let taken = self.others.iter().find_map(|other| {
            other
                .upgrade()
                .filter(|o| o.read(cx).keys == combo)
                .map(|o| o.read(cx).name)
        });
        if let Some(name) = taken {
            self.error = Some(ShortcutError::Taken(name));
            cx.notify();
            return;
        }
        self.keys = combo.clone();
        self.round += 1;
        self.error = None;
        self.recording = false;
        // Las teclas se ven pulsadas hasta que se sueltan, con la marca de
        // guardado un segundo.
        self.held = combo.iter().map(|k| (k.clone(), true)).collect();
        self.saved = true;
        cx.emit(ShortcutChanged);
        cx.notify();
        let round = self.round;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            this.update(cx, |this, cx| {
                if this.round == round && this.saved {
                    this.saved = false;
                    this.held.clear();
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn key_up(&mut self, keystroke: &Keystroke, cx: &mut Context<Self>) {
        let cap = key_cap(&keystroke.key);
        if let Some((_, pressed)) = self.held.iter_mut().find(|(k, _)| *k == cap) {
            *pressed = false;
            cx.notify();
        }
    }
}

const MODIFIERS: [&str; 4] = ["Ctrl", "Alt", "Shift", "Super"];

fn modifier_caps(m: &Modifiers) -> Vec<SharedString> {
    [m.control, m.alt, m.shift, m.platform]
        .into_iter()
        .zip(MODIFIERS)
        .filter(|(on, _)| *on)
        .map(|(_, name)| name.into())
        .collect()
}

fn is_function_key(key: &str) -> bool {
    key.len() > 1 && key.starts_with('f') && key[1..].chars().all(|c| c.is_ascii_digit())
}

// La combinación se compara por su clave estable, incluso al cambiar de idioma.
const NAMED_KEYS: &[(&str, &str)] = &[
    ("space", "keys.space"),
    ("enter", "keys.enter"),
    ("delete", "keys.delete"),
    ("tab", "keys.tab"),
    ("pageup", "keys.pageup"),
    ("pagedown", "keys.pagedown"),
    ("home", "keys.home"),
    ("end", "keys.end"),
];

fn display_cap(label: SharedString) -> SharedString {
    if let Some((_, key)) = NAMED_KEYS.iter().find(|(_, key)| *key == label.as_ref()) {
        crate::i18n::t(key).into()
    } else {
        label
    }
}

fn key_cap(key: &str) -> SharedString {
    if let Some((_, id)) = NAMED_KEYS.iter().find(|(name, _)| *name == key) {
        return (*id).into();
    }
    match key {
        "backspace" => "⌫".into(),
        "left" => "←".into(),
        "right" => "→".into(),
        "up" => "↑".into(),
        "down" => "↓".into(),
        "-" => "−".into(),
        _ if is_function_key(key) => key.to_uppercase().into(),
        _ => {
            let mut chars = key.chars();
            match chars.next() {
                Some(first) => (first.to_uppercase().collect::<String>() + chars.as_str()).into(),
                None => SharedString::default(),
            }
        }
    }
}

// --- Teclas -----------------------------------------------------------------

/// Alto de una tecla con su falda; la cara mide lo demás.
const KEY_H: f32 = 22.;
const SKIRT: f32 = 1.5;
const RIM: f32 = 0.5;
/// Lo que baja la cara al pulsar: deja un hilo de falda.
const TRAVEL: f32 = SKIRT - RIM;
const FACE_RADIUS: f32 = 4.;
const KEY_GAP: f32 = 3.;
const TRAY_PAD: f32 = 3.;

/// Material de las teclas: en oscuro una cara casi negra sobre una tapa que cae
/// al fondo; en claro una cara crema sobre una tapa que se oscurece abajo.
struct Material {
    cap_top: Rgba,
    cap_bottom: Rgba,
    face: Rgba,
    ink: Rgba,
    contact: f32,
    cast: f32,
}

impl Material {
    fn new(cx: &App) -> Self {
        let theme = cx.theme();
        let t = theme.tokens;
        if theme.is_light() {
            Self {
                cap_top: rgb(0xffffff),
                cap_bottom: motion::mix(t.sidebar, t.text_faint, 0.28),
                face: motion::mix(t.sunken, t.warning, 0.06),
                ink: t.text,
                contact: 0.2,
                cast: 0.12,
            }
        } else {
            Self {
                cap_top: motion::mix(t.surface, rgb(0xffffff), 0.1),
                cap_bottom: motion::mix(t.bg, rgb(0x000000), 0.3),
                face: motion::mix(t.bg, t.surface, 0.6),
                ink: motion::mix(t.text, t.text_dim, 0.15),
                contact: 0.8,
                cast: 0.5,
            }
        }
    }
}

fn gradient(top: Rgba, bottom: Rgba) -> Background {
    linear_gradient(
        180.,
        linear_color_stop(top, 0.),
        linear_color_stop(bottom, 1.),
    )
}

/// Una tecla: la cara sobre una tapa cuya falda asoma abajo. Pulsada, la cara
/// se hunde en la falda con un resorte, sin cambiar el tamaño de la tecla.
fn keycap(id: SharedString, label: SharedString, down: bool, cx: &App) -> impl IntoElement {
    let m = Material::new(cx);
    let face_h = KEY_H - RIM - SKIRT;
    div().h(u(KEY_H)).with_spring(
        id,
        motion::firm().to(if down { 1. } else { 0. }),
        move |key, p| {
            let p = p.clamp(0., 1.);
            let travel = TRAVEL * p;
            key.pt(u(travel)).child(
                div()
                    .px(u(RIM))
                    .pt(u(RIM))
                    .pb(u(SKIRT - travel))
                    .rounded(u(FACE_RADIUS + RIM))
                    .bg(gradient(m.cap_top, m.cap_bottom))
                    .shadow(vec![
                        BoxShadow::new(px(0.), px(0.5), black().opacity(m.contact))
                            .blur_radius(px(0.25)),
                        // La sombra en reposo y la pulsada se reparten la fuerza.
                        BoxShadow::new(px(0.), px(SKIRT), black().opacity(m.cast * (1. - p)))
                            .blur_radius(px(SKIRT)),
                        BoxShadow::new(px(0.), px(RIM), black().opacity(m.cast * p))
                            .blur_radius(px(1.)),
                    ])
                    .child(
                        div()
                            .min_w(u(KEY_H - 2. * RIM))
                            .h(u(face_h))
                            .px(u(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(u(FACE_RADIUS))
                            .bg(gradient(
                                motion::mix(m.face, rgb(0xffffff), 0.03 - 0.03 * p),
                                motion::mix(m.face, rgb(0x000000), 0.02 + 0.06 * p),
                            ))
                            .text_size(u(11.))
                            .line_height(u(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(m.ink)
                            .child(display_cap(label)),
                    ),
            )
        },
    )
}

/// La tecla entra desde el fondo de la bandeja, que la recorta.
fn rolling(id: SharedString, key: impl IntoElement) -> impl IntoElement {
    div()
        .child(key)
        .with_animation(id, motion::enter(260), |d, p| {
            d.opacity(p).relative().top(u(KEY_H * 0.8 * (1. - p)))
        })
}

/// Bandeja hundida en la superficie, iluminada desde arriba: su borde de
/// arriba cae en sombra. Recorta sus teclas mientras entran.
fn tray(keys: impl IntoIterator<Item = AnyElement>, cx: &App) -> Div {
    let theme = cx.theme();
    let t = theme.tokens;
    let (top, bottom, rim, well) = if theme.is_light() {
        (
            motion::mix(t.sidebar, t.text_faint, 0.15),
            t.sidebar,
            rgba(0x00000012),
            0.14,
        )
    } else {
        (
            motion::mix(t.bg, rgb(0x000000), 0.45),
            motion::mix(t.bg, t.surface, 0.3),
            rgba(0xffffff12),
            0.6,
        )
    };
    div()
        .flex()
        .items_center()
        .gap(u(KEY_GAP))
        .p(u(TRAY_PAD))
        .overflow_hidden()
        .rounded(u(FACE_RADIUS + RIM + TRAY_PAD))
        .bg(gradient(top, bottom))
        .border_1()
        .border_color(rim)
        .shadow(vec![
            BoxShadow::new(px(0.), px(1.), black().opacity(well))
                .blur_radius(px(1.25))
                .inset(),
        ])
        .children(keys)
}

/// Punto que respira mientras se escucha el teclado.
fn pulsing_dot(color: Rgba) -> impl IntoElement {
    div()
        .flex_none()
        .size(u(8.))
        .rounded_full()
        .bg(color)
        .with_animation(
            "listening-dot",
            Animation::new(Duration::from_secs(2)).repeat(),
            |d, p| d.opacity(1. - 0.55 * (0.5 - 0.5 * (p * TAU).cos())),
        )
}

impl Render for ShortcutRecorder {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().tokens;
        let round = self.round;
        let caps = |keys: &mut dyn Iterator<Item = (SharedString, bool)>, cx: &App| {
            keys.enumerate()
                .map(|(i, (label, down))| {
                    rolling(
                        format!("roll-{round}-{i}-{label}").into(),
                        keycap(format!("key-{i}-{label}").into(), label, down, cx),
                    )
                    .into_any_element()
                })
                .collect::<Vec<_>>()
        };
        let (state, face): (&str, AnyElement) = if self.recording {
            let mut face = div()
                .flex()
                .items_center()
                .gap(u(8.))
                .px(u(8.))
                .child(pulsing_dot(t.error));
            face = if self.held.is_empty() {
                face.child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .child(crate::i18n::t("keys.prompt")),
                )
            } else {
                face.child(tray(caps(&mut self.held.iter().cloned(), cx), cx))
            };
            let esc = div()
                .flex()
                .items_center()
                .gap(u(6.))
                .text_size(u(FONT_SM))
                .text_color(t.text_faint)
                .child(keycap(
                    "key-esc".into(),
                    crate::i18n::t("keys.escape").into(),
                    false,
                    cx,
                ))
                .child(crate::i18n::t("keys.cancel"));
            ("rec", face.child(esc).into_any_element())
        } else if self.saved {
            let face = div()
                .flex()
                .items_center()
                .gap(u(6.))
                .child(icon(Icon::Tick, 16., t.ok))
                .child(tray(caps(&mut self.held.iter().cloned(), cx), cx));
            ("saved", face.into_any_element())
        } else if self.keys.is_empty() {
            let face = div()
                .px(u(8.))
                .flex()
                .items_center()
                .text_color(t.text_faint)
                .child(crate::i18n::t("keys.disabled"));
            ("off", face.into_any_element())
        } else {
            let keys = caps(&mut self.keys.iter().map(|k| (k.clone(), false)), cx);
            ("keys", tray(keys, cx).into_any_element())
        };
        // Cada cambio de estado entra desde abajo dentro de un marco que lo recorta.
        let face = div()
            .overflow_hidden()
            .child(div().child(face).with_animation(
                format!("face-{state}"),
                motion::enter(220),
                |d, p| d.opacity(p).relative().top(u(10. * (1. - p))),
            ));
        let recording = self.recording;
        let button = div()
            .id("shortcut-recorder")
            .track_focus(&self.focus)
            .p(u(2.))
            .rounded(u(RADIUS_MD + 2.))
            .cursor_pointer()
            .when(recording, |d| d.bg(t.hover))
            .when(!recording, |d| d.hover(move |s| s.bg(t.hover)))
            .on_click(cx.listener(|this, _, window, cx| {
                if !this.recording {
                    this.begin(window, cx);
                }
            }))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.cancel(cx)))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                if this.recording {
                    this.key_down(&e.keystroke, cx);
                    cx.stop_propagation();
                }
            }))
            .on_key_up(cx.listener(|this, e: &KeyUpEvent, _, cx| {
                this.key_up(&e.keystroke, cx);
            }))
            .on_modifiers_changed(cx.listener(|this, e: &ModifiersChangedEvent, _, cx| {
                this.modifiers_changed(&e.modifiers, cx);
            }))
            .child(face);
        let custom = self.keys != self.default;
        let actions = div()
            .flex()
            .items_center()
            .gap(u(4.))
            .child(button)
            .when(custom && !recording, |d| {
                let default = self.default.clone();
                d.child(
                    icon_button("restore-shortcut", Icon::Reset, cx)
                        .tooltip(|_, cx| cx.new(|_| super::tooltip::Tooltip("keys.restore")).into())
                        .on_click(cx.listener(move |this, _, _, cx| this.set(default.clone(), cx))),
                )
            })
            .when(!self.keys.is_empty() && !recording && !custom, |d| {
                d.child(
                    icon_button("clear-shortcut", Icon::Delete, cx)
                        .tooltip(|_, cx| {
                            cx.new(|_| super::tooltip::Tooltip("common.remove")).into()
                        })
                        .on_click(cx.listener(|this, _, _, cx| this.set(Vec::new(), cx))),
                )
            });
        div()
            .flex()
            .flex_col()
            .items_end()
            .gap(u(4.))
            .child(actions)
            .when_some(self.error, |d, error| {
                d.child(
                    div()
                        .text_size(u(FONT_SM))
                        .text_color(t.error)
                        .child(error.message())
                        .with_animation("shortcut-error", motion::enter(200), |d, p| d.opacity(p)),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{is_function_key, key_cap};

    #[::core::prelude::v1::test]
    fn caps_print_like_a_keyboard() {
        for (key, cap) in [
            ("k", "K"),
            ("space", "keys.space"),
            ("backspace", "⌫"),
            ("left", "←"),
            ("f5", "F5"),
            ("-", "−"),
        ] {
            assert_eq!(key_cap(key).as_ref(), cap);
        }
    }

    #[::core::prelude::v1::test]
    fn function_keys_need_no_modifier() {
        assert!(is_function_key("f1") && is_function_key("f12"));
        assert!(!is_function_key("f") && !is_function_key("fn") && !is_function_key("k"));
    }
}
