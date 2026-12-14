//! Movimiento compartido: entradas con duración fija y resortes para los cambios
//! de estado. GPUI apaga los dos solo si el sistema pide reducir el movimiento.

use gpui::{Animation, Rgba, SpringAnimation, SpringConfig, ease_out_quint};
use std::time::Duration;

/// Entrada de algo que aparece (lista, diálogo): rápida y frenando al final.
pub fn enter(ms: u64) -> Animation {
    Animation::new(Duration::from_millis(ms)).with_easing(ease_out_quint())
}

/// Resorte firme, casi sin rebote: para mover el interruptor.
pub fn firm() -> SpringAnimation {
    SpringAnimation::new(SpringConfig::new(700., 46., 1.))
}

/// Resorte con un poco de rebote: para la marca de una casilla o un radio.
pub fn pop() -> SpringAnimation {
    SpringAnimation::new(SpringConfig::new(600., 22., 1.))
}

/// Color entre `a` y `b`; `t` se limita a 0..1 aunque el resorte se pase.
pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0., 1.);
    let lerp = |x: f32, y: f32| x + (y - x) * t;
    Rgba {
        r: lerp(a.r, b.r),
        g: lerp(a.g, b.g),
        b: lerp(a.b, b.b),
        a: lerp(a.a, b.a),
    }
}
