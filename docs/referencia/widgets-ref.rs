// Componentes de la interfaz: botones, tarjetas, campos, medidores, diálogos y avisos.
pub use crate::icons;
use crate::theme::{self, Tokens};
use egui::{
    Align, Align2, CursorIcon, Frame, Layout, Margin, Response, RichText, Sense, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

fn margin(n: f32) -> Margin {
    Margin::same(n as i8)
}

/// Botón pintado a mano: icono opcional, etiqueta accesible y estados de hover y foco.
fn draw_button(
    ui: &mut Ui,
    kind: Kind,
    icon: Option<&str>,
    label: &str,
    show_label: bool,
    min: Vec2,
) -> Response {
    let t = Tokens::get(ui.ctx());
    let enabled = ui.is_enabled();
    let painter = ui.painter().clone();
    let text = show_label.then(|| {
        painter.layout_no_wrap(
            label.to_owned(),
            theme::font_medium(Tokens::FONT_BODY),
            Tokens::INK,
        )
    });
    let glyph = icon
        .map(|i| painter.layout_no_wrap(i.to_owned(), theme::icon_font(Tokens::ICON), Tokens::INK));
    let gap = if text.is_some() && glyph.is_some() {
        Tokens::S2 - Tokens::BORDER * 2.
    } else {
        0.
    };
    let content =
        text.as_ref().map_or(0., |g| g.size().x) + glyph.as_ref().map_or(0., |g| g.size().x) + gap;
    let pad = if show_label { Tokens::S3 + 2. } else { 0. };
    let size = vec2((content + pad * 2.).max(min.x), min.y.max(Tokens::CONTROL));
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered() && enabled;
        let (mut fill, mut stroke, mut ink) = match kind {
            Kind::Primary => (
                if hovered { t.accent_hover } else { t.accent },
                t.transparent,
                t.on_accent,
            ),
            Kind::Secondary => (
                if hovered { t.hover } else { t.surface_alt },
                if hovered { t.border_strong } else { t.border },
                t.text,
            ),
            Kind::Ghost => (
                if hovered { t.hover } else { t.transparent },
                t.transparent,
                if hovered { t.text } else { t.text_dim },
            ),
            Kind::Danger => (
                if hovered { t.error } else { t.error_soft },
                t.transparent,
                if hovered { t.on_accent } else { t.error },
            ),
        };
        if !enabled {
            fill = fill.gamma_multiply(0.45);
            stroke = stroke.gamma_multiply(0.45);
            ink = ink.gamma_multiply(0.45);
        }
        if response.has_focus() {
            stroke = t.accent;
        }
        painter.rect(
            rect,
            Tokens::RADIUS_MD,
            fill,
            Stroke::new(Tokens::BORDER, stroke),
            StrokeKind::Inside,
        );
        let mut x = rect.center().x - content / 2.;
        if let Some(g) = glyph {
            let width = g.size().x;
            painter.galley(pos2(x, rect.center().y - g.size().y / 2.), g, ink);
            x += width + gap;
        }
        if let Some(g) = text {
            painter.galley(pos2(x, rect.center().y - g.size().y / 2.), g, ink);
        }
    }
    if response.hovered() && enabled {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    response
}

pub fn button(ui: &mut Ui, kind: Kind, icon: Option<&str>, label: &str) -> Response {
    draw_button(ui, kind, icon, label, true, Vec2::ZERO)
}
/// Botón a todo el ancho disponible, para la acción principal de una tarjeta.
pub fn button_wide(
    ui: &mut Ui,
    kind: Kind,
    icon: Option<&str>,
    label: &str,
    height: f32,
) -> Response {
    let width = ui.available_width();
    draw_button(ui, kind, icon, label, true, vec2(width, height))
}
/// Botón cuadrado de un tipo dado solo con icono, para filas estrechas.
pub fn icon_action(ui: &mut Ui, kind: Kind, icon: &str, label: &str) -> Response {
    draw_button(
        ui,
        kind,
        Some(icon),
        label,
        false,
        Vec2::splat(Tokens::CONTROL),
    )
    .on_hover_text(label)
}
/// Botón cuadrado solo con icono; la etiqueta queda como tooltip y nombre accesible.
pub fn icon_button(ui: &mut Ui, icon: &str, label: &str) -> Response {
    draw_button(
        ui,
        Kind::Ghost,
        Some(icon),
        label,
