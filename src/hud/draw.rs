// Dibujo de Puntos basado en Hex (https://github.com/anomalyco/hex, licencia MIT).
//! Geometría en coordenadas lógicas con origen en el centro del indicador.
use super::{interaction::Interaction, model::DotFrame, waves};
use crate::{
    kitt::settings::{IndicatorColor, IndicatorSize, IndicatorStyle as Style},
    ui::motion::mix,
};
use gpui::{prelude::*, *};

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Design(pub Style, pub IndicatorColor, pub IndicatorSize);
impl Design {
    pub fn dimensions(self) -> (f32, f32) {
        let (w, h) = self.0.dimensions();
        (w * self.2.scale(), h * self.2.scale())
    }
}
pub struct Frame<'a> {
    pub time: f32,
    pub level: f32,
    pub speech: f32,
    pub dots: &'a DotFrame,
    pub controls: &'a Interaction,
    pub reduce: bool,
}
pub type XY = (f32, f32);
enum Shape {
    Rect {
        center: XY,
        size: XY,
        radius: f32,
        border: f32,
        shadow: bool,
    },
    Path(Vec<XY>, f32),
}
struct Primitive(Shape, Rgba);
pub struct Drawing {
    items: Vec<Primitive>,
    pub palette: [Rgba; 3],
    scale: f32,
    opacity: f32,
    offset: f32,
}
pub fn alpha(mut c: Rgba, a: f32) -> Rgba {
    c.a = a.clamp(0., 1.);
    c
}
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
impl Drawing {
    pub fn gradient(&self, x: f32) -> Rgba {
        let [a, b, c] = self.palette;
        mix(mix(a, b, x * 2.), c, x * 2. - 1.)
    }
    pub fn path(&mut self, p: Vec<XY>, width: f32, c: Rgba) {
        self.items.push(Primitive(Shape::Path(p, width), c))
    }
    fn rect(&mut self, center: XY, size: XY, radius: f32, c: Rgba, border: f32, shadow: bool) {
        self.items.push(Primitive(
            Shape::Rect {
                center,
                size,
                radius,
                border,
                shadow,
            },
            c,
        ))
    }
    fn pill(&mut self, size: XY, c: Rgba) {
        self.rect((0., 0.), size, size.1 / 2., c, 0., false)
    }
    fn circle(&mut self, p: XY, r: f32, c: Rgba, border: f32) {
        self.rect(p, (2. * r, 2. * r), r, c, border, false)
    }
    fn glow(&mut self, reach: f32, strength: f32) {
        for i in 1..=10 {
            let r = reach * i as f32 / 10.;
            self.pill(
                (2. * r, 2. * r.min(24.)),
                alpha(self.palette[1], strength / 10.),
            );
        }
    }
    fn paint(self, bounds: Bounds<Pixels>, w: &mut Window) {
        let origin = bounds.center() + point(px(0.), px(self.offset));
        let s = self.scale;
        let pos = |(x, y): XY| origin + point(px(x * s), px(y * s));
        for Primitive(shape, mut c) in self.items {
            c.a *= self.opacity;
            if c.a <= 0.0001 {
                continue;
            }
            match shape {
                Shape::Rect {
                    center: (x, y),
                    size: (a, b),
                    radius,
                    border,
                    shadow,
                } => {
                    let bounds =
                        Bounds::new(pos((x - a / 2., y - b / 2.)), size(px(a * s), px(b * s)));
                    let r = px(radius * s);
                    if shadow {
                        w.paint_drop_shadows(
                            bounds,
                            r.into(),
                            &[BoxShadow::new(
                                px(0.),
                                px(6. * s),
                                black().opacity(0.45 * self.opacity),
                            )
                            .blur_radius(px(14. * s))],
                        );
                    }
                    let bg = if border > 0. { Rgba::default() } else { c };
                    w.paint_quad(quad(bounds, r, bg, px(border * s), c, BorderStyle::Solid));
                }
                Shape::Path(points, width) => {
                    if let Some(path) = build_path(&points, width, s, pos) {
                        w.paint_path(path, c)
                    }
                }
            }
        }
    }
}
pub fn canvas_for(design: Design, f: &Frame) -> impl IntoElement + use<> {
    let d = draw(design, f);
    canvas(|_, _, _| (), move |bounds, _, w, _| d.paint(bounds, w)).size_full()
}
pub fn thumbnail(design: Design, frame: &Frame) -> impl IntoElement + use<> {
    let mut drawing = draw(design, frame);
    let (width, height) = design.dimensions();
    canvas(
        |_, _, _| (),
        move |bounds, _, w, _| {
            drawing.scale *= (bounds.size.width / px(width)).min(bounds.size.height / px(height));
            drawing.paint(bounds, w)
        },
    )
    .size_full()
}
fn draw(design: Design, f: &Frame) -> Drawing {
    let mut d = Drawing {
        items: Vec::new(),
        palette: design.1.palette().map(rgb),
        scale: design.2.scale(),
        opacity: f.dots.pose.opacity * f.controls.fade,
        offset: f.controls.offset,
    };
    if design.0 != Style::Ring {
        d.rect(
            (0., 0.),
            (240., 48.),
            24.,
            // Fondo casi negro y borde iguales a la barra de dictado (`dictation/bar.c`).
            rgb(0x141414),
            0.,
            true,
        );
        d.rect(
            (0., 0.),
            (240., 48.),
            24.,
            alpha(rgb(0xffffff), 0.13),
            1.,
            false,
        );
    }
    match design.0 {
        Style::Kitt => kitt(&mut d, f),
        Style::Dots => dots(&mut d, f.dots),
        Style::Ring => waves::ring(&mut d, f),
        Style::Ribbon => waves::ribbon(&mut d, f),
        Style::Mirror => waves::mirror(&mut d, f),
    }
    controls(&mut d, design, f);
    d
}
fn kitt(d: &mut Drawing, f: &Frame) {
    let energy = (f.level * 1.95).powf(0.72).min(1.) * f.speech;
    if energy > 0.005 {
        d.glow(96., 0.08 * energy)
    }
    let t = f.time;
    // Líneas verticales finas, una cada `PITCH`, con la misma onda de antes.
    const PITCH: f32 = 5.;
    const WIDTH: f32 = 3.;
    const SPAN: i32 = 18;
    for i in -SPAN..=SPAN {
        let px = i as f32 * PITCH;
        let x = px / 92.;
        let a = x.abs();
        let env = (-1.5 * a * a).exp();
        let core_boost = 1. + 0.28 * (-7.5 * a * a).exp();
        let w1 = 0.5 + 0.5 * (a * 7. - t * 7.4).sin();
        let w2 = 0.5 + 0.5 * (a * 12.5 - t * 11.2 + 0.9).sin();
        let band = 0.18 + 0.82 * (0.62 * w1 + 0.38 * w2).powf(1.45);
        let rest = (3.6 + 1.6 * (a * 3.8 - t * 2.1).sin()) * env;
        let h = ((rest + energy * 32. * band * env) * core_boost).clamp(3.2, 36.);
        let c = mix(
            d.gradient(px / 240. + 0.5),
            rgb(0xffffff),
            0.14 * (h / 32.).min(1.),
        );
        d.rect(
            (px, 0.),
            (WIDTH, h),
            1.,
            alpha(c, 0.25 + 0.71 * (h / 22.).min(1.)),
            0.,
            false,
        );
    }
}
fn dots(d: &mut Drawing, f: &DotFrame) {
    let pitch = f.tuning.spacing;
    let glow = f.pose.glow.min(1.);
    if glow > 0.01 {
        d.glow(68. + 40. * glow, 0.165 * glow)
    }
    for (i, [power, fresh]) in f.dots.iter().take(f.columns * f.rows).enumerate() {
        let x = ((i % f.columns) as f32 - (f.columns - 1) as f32 / 2.) * pitch;
        let y = ((i / f.columns) as f32 - (f.rows - 1) as f32 / 2.) * pitch;
        let cap = 24. - (x.abs() - 96.).max(0.).hypot(y);
        let mask = smooth((cap - 1.4) / 3.2);
        let p = (*power as f32 / 65535.).max(1e-5);
        let fresh = *fresh as f32 / 65535.;
        let floor = 0.07
            * (1. - 0.7 * smooth((y.abs() / 24. - 0.35) / 0.6))
            * (0.5 + 0.5 * f.pose.live)
            * f.pose.grid;
        let a = floor + (0.96 - floor) * p.powf(0.9 * (1.4 - 0.4 * fresh));
        let r = (0.25 + 0.17 * p.powf(0.6))
            * (1. - 0.18 * (1. - fresh) * smooth((p - 0.03) / 0.17))
            * pitch;
        let core = (p * p * 1.1).min(0.9) * (0.3 + 0.7 * fresh);
        let c = d.gradient(x / 240. + 0.5);
        if p > 0.05 && cap > 0. {
            d.circle(
                (x, y),
                (r * 2.2).min(cap),
                alpha(c, 0.18 * p * p * mask),
                0.,
            )
        }
        d.circle(
            (x, y),
            r.min(cap.max(0.)),
            alpha(mix(c, rgb(0xffffff), 0.22 * core), a * mask),
            0.,
        );
    }
}
/// Radio de la X en píxeles: el botón de 18 px de la barra de dictado, igual
/// en todos los tamaños del indicador.
pub const CLOSE_RADIUS: f32 = 9.;
/// Centro y radio de la X en coordenadas lógicas. Como el dibujo se escala con
/// el tamaño del indicador, se dividen por la escala para que la X mida siempre
/// 18 px y, en la píldora, quede 5 px a la derecha y 5 px arriba de la esquina.
pub fn close_button(design: Design) -> (XY, f32) {
    let scale = design.2.scale();
    let center = if design.0 == Style::Ring {
        (42.4, -42.4)
    } else {
        (120. + 5. / scale, -24. - 5. / scale)
    };
    (center, CLOSE_RADIUS / scale)
}
fn controls(d: &mut Drawing, design: Design, f: &Frame) {
    let style = design.0;
    let i = f.controls;
    let phase = (i.hover_amount / 0.8).min(1.);
    if phase < 0.005 {
        return;
    }
    let q = phase - 1.;
    let s = if f.reduce {
        phase
    } else {
        1. + 2.70158 * q * q * q + 1.70158 * q * q
    };
    let white = |a| alpha(rgb(0xffffff), a * phase);
    if style != Style::Ring {
        d.pill((240., 48.), alpha(rgb(0x06060a), 0.3 * i.hover_amount))
    }
    let b = f32::from(i.button_hover);
    let r = 22. * (0.55 + 0.45 * s) * (1. + 0.06 * b);
    d.circle((0., 0.), r, alpha(rgb(0), 0.16 * phase), 0.);
    d.circle((0., 0.), r, white(0.16 + 0.12 * b), 0.);
    d.circle((0., 0.), r, white(0.3), 1.);
    let m = i.pause_amount;
    let z = (0.6 + 0.4 * s) * (1. - 0.35 * m);
    for x in [-3.8, 3.8] {
        d.rect(
            (x * z, 0.),
            (4.4 * z, 16. * z),
            1.5 * z,
            white(1. - m),
            0.,
            false,
        )
    }
    let z = (0.6 + 0.4 * s) * (0.65 + 0.35 * m);
    d.path(
        vec![(-4.5 * z, -8. * z), (9. * z, 0.), (-4.5 * z, 8. * z)],
        0.,
        white(m),
    );
    let ((x, y), radius) = close_button(design);
    let r = radius * (0.6 + 0.4 * s);
    // Borde y trazos también en píxeles fijos.
    let unit = 1. / design.2.scale();
    // Misma apariencia que la X de la barra de dictado.
    d.circle(
        (x, y),
        r,
        alpha(mix(rgb(0x35383f), rgb(0x50545e), i.close_amount), phase),
        0.,
    );
    d.circle((x, y), r, white(0.18), unit);
    let a = r / 3.;
    for b in [-a, a] {
        d.path(vec![(x - a, y - b), (x + a, y + b)], 1.5 * unit, white(1.))
    }
}
fn build_path(
    points: &[XY],
    width: f32,
    s: f32,
    pos: impl Fn(XY) -> Point<Pixels>,
) -> Option<gpui::Path> {
    let mut path = if width > 0. {
        PathBuilder::stroke(px(width * s))
    } else {
        PathBuilder::fill()
    };
    path.move_to(pos(points[0]));
    for p in &points[1..] {
        path.line_to(pos(*p))
    }
    if width == 0. || points.first() == points.last() {
        path.close()
    }
    path.build().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::{HudEvent, model::IndicatorModel};
    use core::prelude::v1::test;
    use std::time::{Duration, Instant};

    fn sample(level: f32) -> DotFrame {
        let mut model = IndicatorModel::new();
        model.handle(HudEvent::Started, false);
        model.handle(
            HudEvent::Meter {
                average: level,
                peak: level,
            },
            false,
        );
        for _ in 0..30 {
            model.step(0.05, false);
        }
        model.step(0.016, false)
    }
    #[test]
    fn estilos_dentro_de_su_caja() {
        for level in [0., 1.] {
            let dots = sample(level);
            assert_eq!((dots.columns, dots.rows), (55, 10));
            let frame = Frame {
                time: 1.2,
                level,
                speech: level,
                dots: &dots,
                controls: &Interaction::default(),
                reduce: false,
            };
            for style in Style::ALL {
                for size in IndicatorSize::ALL {
                    let design = Design(style, IndicatorColor::Aurora, size);
                    let (w, h) = design.dimensions();
                    let d = draw(design, &frame);
                    assert!(!d.items.is_empty());
                    let check = |x: f32, y: f32| {
                        assert!(
                            x.abs() * d.scale <= w / 2. + 0.001
                                && y.abs() * d.scale <= h / 2. + 0.001,
                            "{style:?} {x} {y}"
                        );
                    };
                    let mut arcs = Vec::new();
                    for Primitive(shape, c) in &d.items {
                        assert!((0.0..=1.).contains(&c.a));
                        match shape {
                            Shape::Rect {
                                center: (x, y),
                                size: (a, b),
                                ..
                            } => check(x.abs() + a / 2., y.abs() + b / 2.),
                            Shape::Path(p, width) => {
                                for &(x, y) in p {
                                    check(x, y)
                                }
                                if style == Style::Ring && *width < 2. {
                                    arcs.push(p)
                                }
                            }
                        }
                    }
                    match style {
                        // Fondo, borde y 37 líneas.
                        Style::Kitt if level == 0. => assert_eq!(d.items.len(), 39),
                        Style::Dots => {
                            let circles = d.items.iter().filter(|Primitive(shape, _)| {
                                matches!(shape, Shape::Rect { size: (a,b), .. } if a == b && *a < 4.)
                            });
                            assert!(circles.count() >= 550);
                        }
                        Style::Ring => {
                            assert_eq!(arcs.len(), 12 * 30);
                            for contour in arcs.as_chunks::<30>().0 {
                                for j in 0..30 {
                                    assert_eq!(contour[j].last(), contour[(j + 1) % 30].first())
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    #[test]
    fn coste_por_cuadro() {
        let dots = sample(1.);
        let mut frame = Frame {
            time: 0.,
            level: 1.,
            speech: 1.,
            dots: &dots,
            controls: &Interaction::default(),
            reduce: false,
        };
        for style in Style::ALL {
            let design = Design(style, IndicatorColor::Fire, IndicatorSize::Large);
            let start = Instant::now();
            for n in 0..60 {
                frame.time = n as f32 / 60.;
                let d = draw(design, &frame);
                for Primitive(shape, _) in &d.items {
                    if let Shape::Path(points, width) = shape {
                        std::hint::black_box(
                            build_path(points, *width, d.scale, |(x, y)| {
                                point(px(x * d.scale), px(y * d.scale))
                            })
                            .unwrap(),
                        );
                    }
                }
                std::hint::black_box(d);
            }
            let avg = start.elapsed() / 60;
            eprintln!("{style:?} {avg:?}");
            if !cfg!(debug_assertions) {
                assert!(avg < Duration::from_millis(2), "{style:?} {avg:?}")
            }
        }
    }
}
