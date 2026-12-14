//! El tema se aplica en la ventana y se guarda desde Shell.
use super::SettingsAnchor;
use super::{SettingsPage, description, row};
use crate::{
    theme::*,
    ui::{
        Icon, button::icon_button_filled, icon, select::Select, text::selectable, toggle::switch,
        tooltip::Tooltip,
    },
};
use gpui::{prelude::*, *};

impl SettingsPage {
    pub(super) fn appearance(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let mode = theme_choices(cx);
        let reason = if self.allow_blur {
            "settings.appearance.blur.help"
        } else {
            "settings.appearance.blur.disabled"
        };
        let blur = switch(
            "blur",
            "",
            theme.blur,
            self.allow_blur,
            |_, _, cx| Theme::set_blur(cx, !cx.theme().blur),
            cx,
        );
        self.section(
            "settings.appearance.title",
            vec![
                (
                    SettingsAnchor::Language,
                    row(
                        "settings.appearance.language.title",
                        description("language-help", "settings.appearance.language.help", cx),
                        div().w(u(180.)).child(self.language.clone()),
                        cx,
                    ),
                ),
                (
                    SettingsAnchor::Theme,
                    row(
                        "settings.appearance.theme.title",
                        description("mode-help", "settings.appearance.theme.help", cx),
                        mode,
                        cx,
                    ),
                ),
                (
                    SettingsAnchor::Font,
                    row(
                        "settings.appearance.font.title",
                        description("font-help", "settings.appearance.font.help", cx),
                        div().w(u(220.)).child(self.font.clone()),
                        cx,
                    ),
                ),
                (
                    SettingsAnchor::Text,
                    row(
                        "settings.appearance.text.title",
                        description("text-help", "settings.appearance.text.help", cx),
                        type_controls(TypeRole::Text, &self.text_weight, cx),
                        cx,
                    ),
                ),
                (
                    SettingsAnchor::Titles,
                    row(
                        "settings.appearance.titles.title",
                        description("titles-help", "settings.appearance.titles.help", cx),
                        type_controls(TypeRole::Title, &self.title_weight, cx),
                        cx,
                    ),
                ),
                (
                    SettingsAnchor::Scale,
                    row(
                        "settings.appearance.scale.title",
                        description("scale-help", "settings.appearance.scale.help", cx),
                        scale_stepper(cx),
                        cx,
                    ),
                ),
                (
                    SettingsAnchor::Accent,
                    row(
                        "settings.appearance.accent.title",
                        description("accent-help", "settings.appearance.accent.help", cx),
                        swatches(self, cx),
                        cx,
                    ),
                ),
                (
                    SettingsAnchor::Blur,
                    row(
                        "settings.appearance.blur.title",
                        description("blur-help", reason, cx),
                        blur,
                        cx,
                    ),
                ),
            ],
            cx,
        )
    }
}

fn swatches(page: &SettingsPage, cx: &Context<SettingsPage>) -> Div {
    let theme = cx.theme();
    let t = theme.tokens;
    let anchor = page.picker_anchor.clone();
    let open = page.picker_open;
    div()
        .flex()
        .on_children_prepainted(move |children, window, _| {
            let bounds = children[AccentId::OPTIONS.len()];
            if anchor.replace(bounds) != bounds && open {
                window.request_animation_frame();
            }
        })
        .gap(u(4.))
        .children(
            AccentId::OPTIONS
                .into_iter()
                .chain([(AccentId::Custom, "accent.custom")])
                .map(|(accent, name)| {
                    let selected = accent == theme.accent;
                    div()
                        .id(name)
                        .size(u(32.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .cursor_pointer()
                        .border_2()
                        .border_color(Rgba::default())
                        .when(selected, |d| d.border_color(t.text))
                        .when(!selected, |d| {
                            d.hover(move |s| s.border_color(t.border_strong))
                        })
                        .tooltip(move |_, cx| cx.new(|_| Tooltip(name)).into())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if accent == AccentId::Custom {
                                this.picker_open = !this.picker_open;
                                if this.picker_open {
                                    let color = cx.theme().custom_accent;
                                    this.picker
                                        .update(cx, |picker, cx| picker.open(color, window, cx));
                                }
                                cx.notify();
                            }
                            Theme::set_accent(cx, accent);
                        }))
                        .child(
                            div()
                                .size(u(24.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .bg(accent.color_with(theme.custom_accent))
                                .when(accent == AccentId::Custom, |d| {
                                    d.child(icon(Icon::ColorPicker, 16., white().into()))
                                })
                                .when(selected && accent != AccentId::Custom, |d| {
                                    d.child(icon(Icon::Tick, 16., white().into()))
                                }),
                        )
                }),
        )
        .when(open, |d| d.child(page.picker.clone()))
}

/// Miniaturas de la ventana en cada tema, como el selector de estilo de GNOME.
fn theme_choices(cx: &App) -> Div {
    let theme = cx.theme();
    div().flex().gap(u(12.)).children(
        [
            (Appearance::Light, "settings.appearance.theme.light"),
            (Appearance::Dark, "settings.appearance.theme.dark"),
        ]
        .into_iter()
        .map(|(appearance, name)| {
            let selected = theme.appearance == appearance;
            theme_tile(
                appearance,
                name,
                selected,
                theme.tokens,
                theme.accent,
                theme.custom_accent,
            )
        }),
    )
}

fn theme_tile(
    appearance: Appearance,
    name: &'static str,
    selected: bool,
    t: Tokens,
    accent: AccentId,
    custom: u32,
) -> Stateful<Div> {
    // La miniatura se pinta con los colores del tema que representa.
    let p = Tokens::new(appearance, accent, custom);
    let line = |w: f32, color: Rgba| div().h(u(4.)).w(u(w)).rounded_full().bg(color);
    // GPUI recorta los hijos con un rectángulo, sin seguir las esquinas: cada
    // fondo redondea las suyas por dentro del borde de 1 px.
    let inner = u(RADIUS_MD - 1.);
    let preview = div()
        .w(u(112.))
        .h(u(70.))
        .flex()
        .overflow_hidden()
        .rounded(u(RADIUS_MD))
        .border_1()
        .border_color(p.border_strong)
        .child(
            div()
                .w(u(30.))
                .h_full()
                .bg(p.sidebar)
                .rounded_l(inner)
                .flex()
                .flex_col()
                .gap(u(5.))
                .p(u(6.))
                .child(div().size(u(8.)).rounded_full().bg(p.accent))
                .child(line(16., p.text_faint))
                .child(line(12., p.text_faint)),
        )
        .child(
            div()
                .flex_1()
                .h_full()
                .bg(p.bg)
                .rounded_r(inner)
                .flex()
                .flex_col()
                .gap(u(6.))
                .p(u(8.))
                .child(line(40., p.text_dim))
                .child(
                    div()
                        .flex_1()
                        .rounded(u(4.))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .items_end()
                        .justify_end()
                        .p(u(4.))
                        .child(div().w(u(18.)).h(u(7.)).rounded_full().bg(p.accent)),
                ),
        );
    div()
        .id(name)
        .flex()
        .flex_col()
        .items_center()
        .gap(u(8.))
        .cursor_pointer()
        .on_click(move |_, _, cx| Theme::set_appearance(cx, appearance))
        .child(
            div()
                .p(u(3.))
                .rounded(u(RADIUS_MD + 4.))
                .border_2()
                .border_color(if selected { t.accent } else { Rgba::default() })
                .when(!selected, |d| {
                    d.hover(move |s| s.border_color(t.border_strong))
                })
                .child(preview),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(u(6.))
                .text_size(u(FONT_SM))
                .text_color(if selected { t.text } else { t.text_dim })
                .when(selected, |d| d.font_weight(FontWeight::SEMIBOLD))
                .when(selected, |d| d.child(icon(Icon::Tick, 14., t.accent_ink)))
                .child(crate::i18n::t(name)),
        )
}

/// − 100 % +: recorre los pasos de `SCALES`. Al llegar a un extremo, ese botón
/// se apaga.
fn scale_stepper(cx: &App) -> Div {
    let theme = cx.theme();
    let scale = theme.scale;
    let step = |id: &'static str, glyph: Icon, up: bool, enabled: bool| {
        let b = icon_button_filled(id, glyph, cx);
        if enabled {
            b.on_click(move |_, _, cx| Theme::step_scale(cx, up))
        } else {
            b.opacity(0.35).cursor_default()
        }
    };
    div()
        .flex()
        .items_center()
        .gap(u(10.))
        .child(step("scale-down", Icon::Minus, false, scale > SCALES[0]))
        .child(
            div()
                .w(u(52.))
                .flex()
                .justify_center()
                .font_weight(FontWeight::SEMIBOLD)
                .child(selectable(
                    "scale-value",
                    crate::i18n::t("common.percent").replacen("{}", &scale.to_string(), 1),
                    cx,
                )),
        )
        .child(step(
            "scale-up",
            Icon::Add,
            true,
            scale < SCALES[SCALES.len() - 1],
        ))
}

/// − 100 % + y el selector de grosor de una fila de tipografía.
fn type_controls(role: TypeRole, weight: &Entity<Select>, cx: &App) -> Div {
    let scale = cx.theme().typography.scale(role);
    let (down_id, up_id, value_id) = match role {
        TypeRole::Text => ("text-scale-down", "text-scale-up", "text-scale-value"),
        TypeRole::Title => ("title-scale-down", "title-scale-up", "title-scale-value"),
    };
    let step = |id: &'static str, glyph: Icon, up: bool, enabled: bool| {
        let b = icon_button_filled(id, glyph, cx);
        if enabled {
            b.on_click(move |_, _, cx| Theme::step_type_scale(cx, role, up))
        } else {
            b.opacity(0.35).cursor_default()
        }
    };
    div()
        .flex()
        .items_center()
        .gap(u(10.))
        .child(step(down_id, Icon::Minus, false, scale > TYPE_SCALES[0]))
        .child(
            div()
                .w(u(52.))
                .flex()
                .justify_center()
                .font_weight(FontWeight::SEMIBOLD)
                .child(selectable(
                    value_id,
                    crate::i18n::t("common.percent").replacen("{}", &scale.to_string(), 1),
                    cx,
                )),
        )
        .child(step(
            up_id,
            Icon::Add,
            true,
            scale < TYPE_SCALES[TYPE_SCALES.len() - 1],
        ))
        .child(div().w(u(150.)).ml(u(6.)).child(weight.clone()))
}
