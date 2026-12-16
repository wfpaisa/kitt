use super::draw::{Design, close_center};
use gpui::{Bounds, Window, point, px, size};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

pub fn supported(window: &Window) -> bool {
    // GPUI ya usa el compositor y la cola de esta misma wl_surface.
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return false;
    };
    matches!(handle.as_raw(), RawWindowHandle::Wayland(_))
}

pub fn apply(window: &Window, design: Design, offset: i32, controls: bool) {
    if !supported(window) {
        return;
    }
    let (width, height) = design.dimensions();
    let center = window.viewport_size().map(|n| f32::from(n) * 0.5);
    let x0 = (center.width - width / 2.).round();
    let y0 = (center.height - height / 2.).round() + offset as f32;
    let mut rects = Vec::new();
    let mut add = |left: f32, top: f32, w: i32, h: i32| {
        for (x, y, rw, rh) in rounded_region(w, h, h / 2) {
            rects.push(Bounds::new(
                point(px(left + x as f32), px(top + y as f32)),
                size(px(rw as f32), px(rh as f32)),
            ));
        }
    };
    add(x0, y0, width.round() as i32, height.round() as i32);
    // La X sobresale del borde. Solo recibe clics cuando se ve.
    if controls {
        let scale = design.2.scale();
        let (x, y) = close_center(design.0);
        let diameter = (16. * scale).round() as i32;
        add(
            (center.width + (x - 8.) * scale).round(),
            (center.height + (y - 8.) * scale).round() + offset as f32,
            diameter,
            diameter,
        );
    }
    window.set_input_region(Some(&rects));
}
fn rounded_region(w: i32, h: i32, radius: i32) -> Vec<(i32, i32, i32, i32)> {
    if w <= 0 || h <= 0 {
        return Vec::new();
    }
    let r = radius.clamp(0, w.min(h) / 2);
    let mut rects = Vec::new();
    for y in 0..r {
        let dy = f64::from(r - y) - 0.5;
        let inset = (f64::from(r) - (f64::from(r).powi(2) - dy * dy).sqrt()).ceil() as i32;
        if w > 2 * inset {
            rects.push((inset, y, w - 2 * inset, 1));
            rects.push((inset, h - y - 1, w - 2 * inset, 1));
        }
    }
    if h > 2 * r {
        rects.push((0, r, w, h - 2 * r));
    }
    rects
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn region_redondeada_sin_huecos_ni_solapes() {
        for (w, h, radius) in [
            (240, 48, 24),
            (120, 120, 60),
            (192, 38, 19),
            (340, 338, 18),
            (340, 374, 18),
            (10, 7, 20),
            (8, 6, 0),
        ] {
            let mut pixels = vec![0; (w * h) as usize];
            for (x, y, rw, rh) in rounded_region(w, h, radius) {
                assert!(x >= 0 && y >= 0 && rw > 0 && rh > 0 && x + rw <= w && y + rh <= h);
                if y < radius.min(w.min(h) / 2) {
                    assert_eq!(rh, 1);
                }
                for py in y..y + rh {
                    for px in x..x + rw {
                        pixels[(py * w + px) as usize] += 1;
                    }
                }
            }
            let r = radius.min(w.min(h) / 2);
            for y in 0..h {
                let edge = y.min(h - y - 1);
                for x in 0..w {
                    let edge_x = x.min(w - x - 1);
                    let inside = edge >= r || edge_x >= r || {
                        let dx = f64::from(r - edge_x);
                        let dy = f64::from(r - edge) - 0.5;
                        dx * dx + dy * dy <= f64::from(r * r)
                    };
                    assert_eq!(pixels[(y * w + x) as usize], i32::from(inside));
                }
            }
            assert_eq!(pixels[((h / 2) * w + w / 2) as usize], 1);
            if r > 0 {
                assert_eq!(pixels[0], 0);
            }
        }
        assert!(rounded_region(0, 10, 18).is_empty());
        assert!(rounded_region(10, -1, 18).is_empty());
    }
}
