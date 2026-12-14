//! Muestreo de las curvas de styles.wgsl. Los tramos comparten extremos.
use super::draw::{Drawing, Frame, XY, alpha, smooth};
use crate::ui::motion::mix;
use gpui::rgb;
use std::f32::consts::{PI, TAU};

pub fn ring(d: &mut Drawing, f: &Frame) {
    let s = f.speech;
    for echo in (0..=3).rev() {
        let t = f.time - echo as f32 * 0.07;
        for k in [0., 1., 2.] {
            let mut points = Vec::with_capacity(181);
            for i in 0..180 {
                let th = TAU * i as f32 / 180.;
                let blob = 4. * (2. * th + t * 0.9 + k * 0.5).sin()
                    + 3. * (3. * th - t * 0.7 + 1.).sin()
                    + 1.5 * (4. * th + t * 1.3).sin();
                let wave = f.level.max(0.05)
                    * (9. * (3. * th + t * 4. + k * 0.9).sin()
                        + 5. * (5. * th - t * 6. + k).sin()
                        + 2.5 * (9. * th + t * 11.).sin());
                let r = (34. + k * (2. - 0.5 * s) + blob * (1. - s) + wave * s) * 60. / 74.;
                points.push((r * th.cos(), r * th.sin()));
            }
            points.push(points[0]);
            let a = (0.95 - k * 0.28) * if echo == 0 { 1. } else { 0.22 / echo as f32 };
            if echo == 0 && k == 0. {
                for width in [9., 6., 4.] {
                    d.path(points.clone(), width, alpha(rgb(0), 0.11));
                }
            }
            let width = if k == 0. { 2.2 } else { 1.3 } * 60. / 74.;
            for j in (0..180).step_by(6) {
                let angle = ((j + 3) as f32 / 180. - t * 0.8 / TAU).rem_euclid(1.) * 3.;
                let index = angle as usize % 3;
                let c = mix(d.palette[index], d.palette[(index + 1) % 3], angle.fract());
                let arc = &points[j..=j + 6];
                if echo == 0 {
                    d.path(arc.to_vec(), 7., alpha(c, 0.1 * a))
                }
                d.path(arc.to_vec(), width, alpha(c, a));
            }
        }
    }
}

fn phases(x: f32, t: f32, k: f32) -> [f32; 3] {
    let u = TAU * (2.2 + 0.6 * (t * 0.9).sin()) * k * x;
    [u + t * 6., u * 2.01 + t * 9. + 1., u * 3.7 - t * 4.]
}
fn harmonic([a, b, c]: [f32; 3]) -> f32 {
    0.6 * a + 0.28 * b + 0.14 * c
}
fn sig(x: f32, t: f32, k: f32) -> f32 {
    harmonic(phases(x, t, k).map(f32::sin))
}
fn envl(x: f32, t: f32) -> f32 {
    let p = phases(x, t, 1.6);
    harmonic(p.map(f32::sin)).hypot(harmonic(p.map(f32::cos)))
}
fn band(line: &[XY], top: f32, bottom: f32) -> Vec<XY> {
    line.iter()
        .map(|&(x, y)| (x, y * top))
        .chain(line.iter().rev().map(|&(x, y)| (x, y * bottom)))
        .collect()
}
fn pill_limit(x: f32) -> f32 {
    (23_f32.powi(2) - (x.abs() - 96.).max(0.).powi(2))
        .max(0.)
        .sqrt()
}
pub fn ribbon(d: &mut Drawing, f: &Frame) {
    for (layer, (k, c)) in [
        (1., d.palette[2]),
        (0.8, d.palette[0]),
        (1.25, d.palette[1]),
    ]
    .into_iter()
    .enumerate()
    {
        let t = f.time * 0.8 + layer as f32 * 1.3;
        let line: Vec<_> = (0..=144)
            .map(|i| {
                let x = i as f32 / 144.;
                let env = (PI * x).sin().max(0.).powf(1.6);
                let wave = sig(x, t, k * 0.6) * f.level.max(0.035) * 48. * 0.62 * env;
                ((x - 0.5) * 238., -wave.clamp(-23., 23.))
            })
            .collect();
        for j in (0..144).step_by(6) {
            let arc = &line[j..=j + 6];
            let x = (j + 3) as f32 / 144.;
            let ends = smooth(x.min(1. - x) / 0.12);
            for (a, b) in [
                (1., 0.65),
                (0.65, 0.3),
                (0.3, 0.),
                (0., -0.3),
                (-0.3, -0.55),
            ] {
                let y = arc[3].1 * (a + b) * 0.5;
                d.path(
                    band(arc, a, b),
                    0.,
                    alpha(c, (0.35 - 0.3 * y.abs() / 24.) * ends),
                );
            }
            // El halo se recorta en el contorno interior, incluso en las crestas.
            for (radius, a) in [(7., 0.09), (4.5, 0.14), (2.5, 0.22)] {
                let side = |delta: f32| {
                    arc.iter().map(move |&(x, y)| {
                        let limit = pill_limit(x);
                        (x, (y + delta).clamp(-limit, limit))
                    })
                };
                d.path(
                    side(radius).chain(side(-radius).rev()).collect(),
                    0.,
                    alpha(c, ends * a),
                );
            }
            d.path(arc.to_vec(), 1.25, alpha(c, ends * 0.95));
        }
    }
}
pub fn mirror(d: &mut Drawing, f: &Frame) {
    let line: Vec<_> = (0..=144)
        .map(|i| {
            let x = i as f32 / 144.;
            let u = (x - 0.5) * 280.;
            let edge = (u.abs() - 116.).max(0.);
            let hh = (29. * 29. - edge * edge).sqrt() - 5.;
            let h = hh.min((1.6 + envl(x, f.time) * f.level * 58. * 0.36) * (hh / 24.).powf(0.6));
            (u * 48. / 58., h * 48. / 58.)
        })
        .collect();
    for b in [1., 0.6, 0.3] {
        let glow: Vec<_> = line
            .iter()
            .map(|&(x, h)| {
                let limit = pill_limit(x);
                (x, (h + b * (6. + 5. * f.level)).min(limit))
            })
            .collect();
        d.path(band(&glow, -1., 1.), 0., alpha(d.palette[1], 0.1));
    }
    for j in (0..144).step_by(3) {
        let c = d.gradient(line[j + 1].0 / 240. + 0.5);
        let arc = &line[j..=j + 3];
        d.path(band(arc, -1., 1.), 0., alpha(c, 0.92));
    }
    for (top, bottom, a) in [(-1., -0.6, 0.16), (-0.6, 0., 0.09), (0., 1., 0.04)] {
        d.path(band(&line, top, bottom), 0., alpha(rgb(0xffffff), a));
    }
}
