//! Botones de acción, de ícono y de ventana.

use crate::{
    theme::*,
    ui::{Icon, icon},
};
use gpui::{prelude::*, *};

/// Lado del botón de ícono suelto en una página (2.375rem en planer). En barras
/// y avisos se usa el más chico, `CONTROL`.
pub const ICON_BUTTON: f32 = 38.;

/// Círculo de un botón de solo ícono, todavía sin fondo ni hover.
fn icon_disc(id: SharedString, glyph: Icon, size: f32, cx: &App) -> Stateful<Div> {
    let t = cx.theme().tokens;
    div()
        .id(id.clone())
        .group(id.clone())
        .flex_none()
        .size(u(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .child(icon(glyph, ICON, t.text_dim).group_hover(id, move |s| s.text_color(t.text)))
}

/// Botón redondo de solo ícono, sin fondo (`.btn-icon.btn-ghost` de planer):
/// solo el hover lo dibuja.
pub fn icon_button(id: impl Into<SharedString>, glyph: Icon, cx: &App) -> Stateful<Div> {
    let t = cx.theme().tokens;
    icon_disc(id.into(), glyph, CONTROL, cx).hover(move |d| d.bg(t.hover))
}

/// Botón redondo de solo ícono con el relleno de un control (`.btn-icon`).
pub fn icon_button_filled(id: impl Into<SharedString>, glyph: Icon, cx: &App) -> Stateful<Div> {
    let control = Control::new(cx);
    let (fill_hover, edge_hover) = (control.fill_hover, control.edge_hover);
    icon_disc(id.into(), glyph, ICON_BUTTON, cx)
        .border_1()
        .border_color(control.edge)
        .bg(control.fill)
        .shadow(control.shadows)
        .hover(move |d| d.bg(fill_hover).border_color(edge_hover))
}

/// Botón redondo de la barra de título (minimizar, maximizar, cerrar), como los
/// de GNOME: un círculo dentro de un área de clic más grande que lo rodea.
/// Con `danger` se pone rojo al pasar el mouse.
pub fn caption_button(id: &'static str, glyph: Icon, danger: bool, cx: &App) -> Stateful<Div> {
    let t = cx.theme().tokens;
    let hover_ink = if danger { t.error } else { t.text };
    let content =
        icon(glyph, CAPTION_ICON, t.text_dim).group_hover(id, move |s| s.text_color(hover_ink));
    div()
        .id(id)
        .group(id)
        .size(u(CAPTION_HIT))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .child(
            div()
                .size(u(CAPTION_DOT))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(t.surface_alt)
                .text_color(t.text_dim)
                .group_hover(id, move |d| {
                    if danger {
                        d.bg(t.error_soft).text_color(t.error)
                    } else {
                        d.bg(t.hover).text_color(t.text)
                    }
                })
                .child(content),
        )
}

#[derive(Default, Clone, Copy)]
enum Variant {
    Primary,
    #[default]
    Secondary,
    Ghost,
    Danger,
    Warning,
}

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Button {
    id: &'static str,
    label: &'static str,
    variant: Variant,
    small: bool,
    disabled: bool,
    glyph: Option<Icon>,
    listener: Option<Click>,
}

impl Button {
    pub fn new(id: &'static str, label: &'static str) -> Self {
        Self {
            id,
            label,
            variant: Variant::default(),
            small: false,
            disabled: false,
            glyph: None,
            listener: None,
        }
    }
    pub fn primary(mut self) -> Self {
        self.variant = Variant::Primary;
        self
    }
    pub fn secondary(mut self) -> Self {
        self.variant = Variant::Secondary;
        self
    }
    pub fn ghost(mut self) -> Self {
        self.variant = Variant::Ghost;
        self
    }
    pub fn danger(mut self) -> Self {
        self.variant = Variant::Danger;
        self
    }
    pub fn warning(mut self) -> Self {
        self.variant = Variant::Warning;
        self
    }
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }
    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }
    pub fn icon(mut self, glyph: Icon) -> Self {
        self.glyph = Some(glyph);
        self
    }
    pub fn on_click(
        mut self,
        listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.listener = Some(Box::new(listener));
        self
    }
}

/// Pinta `over` (semitransparente) encima de `base` y devuelve el color opaco.
/// GPUI dibuja la sombra también bajo el botón, así que un relleno translúcido la
/// dejaría ver y el botón saldría más oscuro que la tarjeta.
fn over(base: Rgba, over: Rgba) -> Rgba {
    let mix = |b: f32, o: f32| b + (o - b) * over.a;
    Rgba {
        r: mix(base.r, over.r),
        g: mix(base.g, over.g),
        b: mix(base.b, over.b),
        a: base.a,
    }
}

/// En GPUI `blur_radius` es la sigma: la mitad del desenfoque que se escribe en CSS.
fn css_shadow(y: f32, blur: f32, spread: f32, color: Hsla) -> BoxShadow {
    BoxShadow::new(px(0.), px(y), color)
        .blur_radius(px(blur / 2.))
        .spread_radius(px(spread))
}

/// Aspecto de un control neutro de planer (`.btn`, `select.field-control`):
/// relleno, filo, brillo de cristal y la sombra corta de contacto.
pub struct Control {
    pub fill: Rgba,
    pub fill_hover: Rgba,
    pub edge: Rgba,
    pub edge_hover: Rgba,
    pub shadows: Vec<BoxShadow>,
}

impl Control {
    pub fn new(cx: &App) -> Self {
        let theme = cx.theme();
        let t = theme.tokens;
        let white_a = |a: f32| -> Hsla { white().opacity(a) };
        // Rellenos ya puestos sobre la tarjeta para que queden opacos.
        if theme.is_light() {
            Self {
                fill: over(t.surface, rgba(0x00000006)),
                fill_hover: over(t.surface, rgba(0x0000000d)),
                edge: rgba(0x00000017),
                edge_hover: rgba(0x00000029),
                // --sheen en claro: línea blanca arriba y luz fuerte.
                shadows: vec![
                    BoxShadow::new(px(0.), px(1.), white_a(0.7)).inset(),
                    css_shadow(16., 16., -16., white_a(0.5)).inset(),
                    BoxShadow::new(px(0.), px(1.), black().opacity(0.06)),
                    css_shadow(1., 2., 0., black().opacity(0.08)),
                ],
            }
        } else {
            Self {
                fill: over(t.surface, rgba(0xffffff0b)),
                fill_hover: over(t.surface, rgba(0xffffff14)),
                edge: rgba(0xffffff17),
                edge_hover: rgba(0xffffff29),
                // --sheen en oscuro: filo claro por dentro y algo de luz arriba.
                shadows: vec![
                    BoxShadow::new(px(0.), px(0.), white_a(0.2))
                        .blur_radius(px(0.5))
                        .inset(),
                    css_shadow(16., 16., -16., white_a(0.06)).inset(),
                    BoxShadow::new(px(0.), px(1.), black().opacity(0.3)),
                    css_shadow(1., 5., 0., black().opacity(0.15)),
                ],
            }
        }
    }
}

impl RenderOnce for Button {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let t = theme.tokens;
        let clear = Rgba::default();
        let control = Control::new(cx);
        let (fill, fill_hover, edge, edge_hover) = (
            control.fill,
            control.fill_hover,
            control.edge,
            control.edge_hover,
        );
        let white_edge = rgba(0xffffff1f);
        let variant = match self.variant {
            // Apagado, el principal deja de ser azul: pasa a botón neutro.
            Variant::Primary if self.disabled => Variant::Secondary,
            v => v,
        };
        // (fondo, borde, tinta, fondo con hover, borde con hover)
        let (bg, border, ink, hover, border_hover) = match variant {
            Variant::Primary => (
                t.accent,
                white_edge,
                white().into(),
                t.accent_hover,
                white_edge,
            ),
            Variant::Secondary => (fill, edge, t.text, fill_hover, edge_hover),
            Variant::Ghost => (clear, clear, t.text_dim, t.hover, clear),
            Variant::Danger => (
                t.error,
                clear,
                white().into(),
                over(t.error, rgba(0x00000018)),
                clear,
            ),
            Variant::Warning => (clear, t.warning, t.warning, t.warning_soft, t.warning),
        };
        let hover_ink = if matches!(variant, Variant::Ghost) {
            t.text
        } else {
            ink
        };
        let ink = if self.disabled && matches!(self.variant, Variant::Primary) {
            t.text_faint
        } else {
            ink
        };
        let (height, padding, font) = if self.small {
            (32., 10., 12.)
        } else {
            (38., 14., 14.)
        };
        let white_a = |a: f32| -> Hsla { white().opacity(a) };
        let shadows = match variant {
            _ if self.disabled => vec![],
            Variant::Primary | Variant::Danger => {
                let color = if matches!(variant, Variant::Primary) {
                    t.accent
                } else {
                    t.error
                };
                vec![
                    BoxShadow::new(px(0.), px(1.), white_a(0.22)).inset(),
                    css_shadow(8., 20., -10., color.into()),
                ]
            }
            Variant::Secondary => control.shadows,
            _ => vec![],
        };
        div()
            .id(self.id)
            .group(self.id)
            .shadow(shadows)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .h(u(height))
            .px(u(padding))
            .gap(u(8.))
            .rounded_full()
            .border_1()
            .border_color(border)
            .bg(bg)
            .text_color(ink)
            .text_size(u(font))
            .font_weight(FontWeight::SEMIBOLD)
            .whitespace_nowrap()
            .when(
                self.disabled && !matches!(self.variant, Variant::Primary),
                |d| d.opacity(0.5),
            )
            .when(!self.disabled, |d| {
                d.cursor_pointer()
                    .hover(move |s| s.bg(hover).border_color(border_hover).text_color(hover_ink))
                    .when_some(self.listener, |d, click| d.on_click(click))
            })
            .when_some(self.glyph, |d, g| {
                d.child(icon(g, ICON, ink).when(!self.disabled, |i| {
                    i.group_hover(self.id, move |s| s.text_color(hover_ink))
                }))
            })
            .child(crate::i18n::t(self.label))
    }
}
