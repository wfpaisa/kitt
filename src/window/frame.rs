//! Marco de la ventana: sombra, esquinas redondeadas y zonas para redimensionar.

use crate::theme::*;
use gpui::{prelude::*, *};

/// Bordes de la ventana pegados a la pantalla (en mosaico o maximizada).
fn panel_edges(window: &Window) -> Tiling {
    let zoom = window.is_maximized() || window.is_fullscreen();
    match window.window_decorations() {
        Decorations::Client { tiling } if !zoom => tiling,
        _ => Tiling::tiled(),
    }
}

/// Zona visible de la ventana: el viewport sin el margen de la sombra.
pub struct PanelArea {
    pub bounds: Bounds<Pixels>,
    pub corners: Corners<Pixels>,
}

/// Lo que ocupa el panel dentro del viewport. Las capas que tapan la ventana
/// (el fondo de un diálogo) usan esto para no pintar sobre la sombra.
pub fn panel_area(window: &Window) -> PanelArea {
    let edges = panel_edges(window);
    let inset = |touch| px(if touch { 0. } else { WINDOW_SHADOW });
    let (l, r, u, b) = (
        inset(edges.left),
        inset(edges.right),
        inset(edges.top),
        inset(edges.bottom),
    );
    let size = window.viewport_size();
    let radius = |touch| px(if touch { 0. } else { WINDOW_RADIUS });
    PanelArea {
        bounds: Bounds::new(
            point(l, u),
            gpui::size(size.width - l - r, size.height - u - b),
        ),
        corners: Corners {
            top_left: radius(edges.left || edges.top),
            top_right: radius(edges.right || edges.top),
            bottom_left: radius(edges.left || edges.bottom),
            bottom_right: radius(edges.right || edges.bottom),
        },
    }
}

/// Envuelve barra lateral y contenido en el marco. En mosaico o maximizada
/// quita sombra y esquinas en los bordes que tocan la pantalla.
pub fn frame(window: &mut Window, sidebar: Div, main: Div, cx: &App) -> Div {
    let t = cx.theme().tokens;
    let zoom = window.is_maximized() || window.is_fullscreen();
    let edges = panel_edges(window);
    let corners = panel_area(window).corners;
    let inset = |touch| if touch { 0. } else { WINDOW_SHADOW };
    let (l, r, u, b) = (
        inset(edges.left),
        inset(edges.right),
        inset(edges.top),
        inset(edges.bottom),
    );
    window.set_client_inset(px(if zoom { 0. } else { WINDOW_SHADOW }));
    window.set_client_corner_radii(corners);
    let panel = div()
        .size_full()
        .flex()
        .border_1()
        .border_color(t.window_border)
        .rounded_tl(corners.top_left)
        .rounded_tr(corners.top_right)
        .rounded_bl(corners.bottom_left)
        .rounded_br(corners.bottom_right)
        .when(!edges.is_tiled(), |d| {
            d.shadow(vec![
                BoxShadow::new(px(0.), px(2.), t.shadow.into()).blur_radius(px(10.)),
            ])
        })
        .child(
            sidebar
                .rounded_tl((corners.top_left - px(1.)).max(px(0.)))
                .rounded_bl((corners.bottom_left - px(1.)).max(px(0.))),
        )
        .child(
            main.rounded_tr((corners.top_right - px(1.)).max(px(0.)))
                .rounded_br((corners.bottom_right - px(1.)).max(px(0.))),
        );
    let mut root = div()
        .relative()
        .size_full()
        .pl(px(l))
        .pr(px(r))
        .pt(px(u))
        .pb(px(b))
        .child(panel);
    // The hit boxes are inside the visible frame, outside the transparent shadow.
    let size = window.viewport_size();
    let x = f32::from(size.width) - r;
    let y = f32::from(size.height) - b;
    let c = RESIZE_CORNER;
    let s = RESIZE;
    use ResizeEdge::*;
    for (edge, enabled, left, top, width, height) in [
        (Top, !edges.top, l, u, x - l, s),
        (Bottom, !edges.bottom, l, y - s, x - l, s),
        (Left, !edges.left, l, u, s, y - u),
        (Right, !edges.right, x - s, u, s, y - u),
        (TopLeft, !edges.top && !edges.left, l, u, c, c),
        (TopRight, !edges.top && !edges.right, x - c, u, c, c),
        (BottomLeft, !edges.bottom && !edges.left, l, y - c, c, c),
        (
            BottomRight,
            !edges.bottom && !edges.right,
            x - c,
            y - c,
            c,
            c,
        ),
    ] {
        if !enabled {
            continue;
        }
        let cursor = match edge {
            Top | Bottom => CursorStyle::ResizeUpDown,
            Left | Right => CursorStyle::ResizeLeftRight,
            TopLeft | BottomRight => CursorStyle::ResizeUpLeftDownRight,
            TopRight | BottomLeft => CursorStyle::ResizeUpRightDownLeft,
        };
        root = root.child(
            div()
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(width))
                .h(px(height))
                .occlude()
                .cursor(cursor)
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    window.start_window_resize(edge);
                }),
        );
    }
    root
}
