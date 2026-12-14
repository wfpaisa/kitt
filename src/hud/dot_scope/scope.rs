// Basado en Hex (https://github.com/anomalyco/hex, licencia MIT).

use std::f32::consts::{PI, TAU};

use super::{AutoLevel, Tuning, fixed_level};
use crate::hud::spring::{REDUCED_FADE, Spec, Spring};

const STEP: f32 = 1.0 / 240.0;
const HISTORY: usize = 512;
const SAMPLES_PER_COLUMN: usize = 3;
const SPEEDS: [f32; 4] = [0.8, 1.25, 1.85, 2.6];
const BASE: [f32; 4] = [0.55, 0.42, 0.3, 0.2];
const SPATIAL: [f32; 4] = [1.4, 2.4, 3.8, 5.6];
const START_WIDTH: f32 = 30.0;
const ENTER: f32 = 0.42;
const PHOSPHOR_HEAD: f32 = 0.15;
const BREATH_PERIOD: f32 = 5.5;
const HIDDEN_SCALE: f32 = 0.9;
const HIDDEN_SOFTNESS: f32 = 3.0;
const CARRIER_REST: f32 = 0.14;

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub visible: bool,
    pub loudness: f32,
    pub reduce_motion: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub width: f32,
    pub height: f32,
    pub opacity: f32,
    pub scale: f32,
    pub softness: f32,
    pub glow: f32,
    pub grid: f32,
    pub live: f32,
}

#[derive(Clone, Copy, Default)]
struct Voice {
    level: f32,
    reservoir: f32,
    energy: f32,
    kick: f32,
    kick_velocity: f32,
    band: f32,
}

impl Voice {
    fn step(&mut self, raw: f32, h: f32) {
        let previous = self.level;
        let time = if raw > self.level { 0.035 } else { 0.095 };
        self.level += (raw - self.level) * (1.0 - (-h / time).exp());
        let rise = ((self.level - previous) / h).max(0.0);
        self.reservoir += (1.75 * self.level * self.level - self.reservoir / 1.8) * h;
        self.energy = 1.0 - (-self.reservoir * 1.45).exp();
        let (w, z) = (TAU * 1.3, 0.22);
        self.kick_velocity += (-w * w * self.kick - 2.0 * z * w * self.kick_velocity
            + 15.0 * rise
            + 2.2 * self.level)
            * h;
        self.kick += self.kick_velocity * h;
        let time = if raw > self.band { 0.025 } else { 0.14 };
        self.band += (raw - self.band) * (1.0 - (-h / time).exp());
    }
}

struct Trace {
    envelope: f32,
    amplitude: f32,
    amplitude_velocity: f32,
    glow_fast: f32,
    glow_spring: f32,
    glow_spring_velocity: f32,
    glow_slow: f32,
    glow: f32,
    phases: [f32; 4],
    history: Vec<f32>,
    head: usize,
}

impl Trace {
    fn new(phases: [f32; 4]) -> Self {
        Self {
            envelope: 0.0,
            amplitude: 0.0,
            amplitude_velocity: 0.0,
            glow_fast: 0.0,
            glow_spring: 0.0,
            glow_spring_velocity: 0.0,
            glow_slow: 0.0,
            glow: 0.0,
            phases,
            history: vec![0.0; HISTORY * 5],
            head: 0,
        }
    }

    fn tick(&mut self, voice: &Voice, live: f32, speed: f32, tuning: &Tuning, h: f32) {
        let follow = |value: &mut f32, target: f32, rise: f32, fall: f32| {
            let time = if target > *value { rise } else { fall };
            *value += (target - *value) * (1.0 - (-h / time).exp());
        };
        follow(&mut self.envelope, voice.level, 0.022, tuning.release);
        let (w, z) = (TAU * tuning.response, 0.52);
        self.amplitude_velocity +=
            (-w * w * (self.amplitude - self.envelope) - 2.0 * z * w * self.amplitude_velocity) * h;
        self.amplitude += self.amplitude_velocity * h;
        follow(&mut self.glow_fast, voice.level, 0.045, 0.13);
        let (gw, gz) = (TAU * 3.6, 0.5);
        self.glow_spring_velocity += (-gw * gw * (self.glow_spring - self.glow_fast)
            - 2.0 * gz * gw * self.glow_spring_velocity)
            * h;
        self.glow_spring += self.glow_spring_velocity * h;
        follow(&mut self.glow_slow, voice.level, 0.15, 0.7);
        let swell = 0.8 * (self.glow_spring - 0.25).max(0.0) + 0.04 * voice.kick.max(-0.5);
        self.glow = (swell.max(0.0) + 0.42 * self.glow_slow + 0.2 * voice.energy).min(1.15) * live;
        let go = 0.6 + 1.1 * (self.envelope * 1.6).min(1.0);
        for (phase, speed_hz) in self.phases.iter_mut().zip(SPEEDS) {
            *phase = (*phase + h * TAU * speed_hz * go * speed) % TAU;
        }
        let emphasis = 0.35 + 0.65 * (voice.band / (voice.band + 0.06)).min(2.0);
        let offset = self.head * 5;
        let amplitude = self.amplitude.max(0.0) * live;
        self.history[offset] = amplitude;
        for (c, base) in BASE.into_iter().enumerate() {
            self.history[offset + 1 + c] = amplitude * base * emphasis;
        }
        self.head = (self.head + 1) % HISTORY;
    }

    fn past(&self, delay: f32, channel: usize) -> f32 {
        let d = (delay / STEP).min((HISTORY - 2) as f32);
        let i = d.floor() as usize;
        let k = d - i as f32;
        let a = (self.head + 2 * HISTORY - 1 - i) % HISTORY;
        let b = (a + HISTORY - 1) % HISTORY;
        self.history[a * 5 + channel] * (1.0 - k) + self.history[b * 5 + channel] * k
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn bump(d: f32, w: f32) -> f32 {
    (-(d / w) * (d / w)).exp()
}

fn pass_position(p: f32) -> f32 {
    0.5 - 0.5 * (PI * p.clamp(0.0, 1.0)).cos()
}

struct Scan {
    helix: f32,
    decay: f32,
    tail: f32,
    grid: f32,
    reach: f32,
    head: f32,
    unfold: f32,
}
impl Scan {
    fn at(&self, x: f32) -> (f32, f32, f32) {
        let d = x.abs();
        let drawn = self.unfold
            * (1.0 - smoothstep((self.reach - 14.0).max(0.0), self.reach.max(0.001), d));
        let amplitude = drawn
            * (1.0
                - smoothstep(
                    (self.reach - 22.0).max(0.0),
                    (self.reach - 3.0).max(0.001),
                    d,
                ));
        let beam = self.head * bump(d - self.reach, 6.0);
        let swell =
            1.8 * self.unfold * (self.head / 2.8) * bump(d - (self.reach - 14.0).max(0.0), 14.0);
        (amplitude, amplitude + beam, swell)
    }
}

pub struct Scope {
    tuning: Tuning,
    elapsed: f32,
    auto: AutoLevel,
    level: f32,
    voices: [Voice; 2],
    traces: [Trace; 2],
    live: f32,
    carrier: f32,
    time: f32,
    steps: u64,
    pending: f32,
    reduce_motion: bool,
    columns: usize,
    rows: usize,
    head: [Vec<f32>; 2],
    tail: [Vec<f32>; 2],
    dots: Vec<[f32; 2]>,
    ys: [Vec<f32>; 2],
    brightness: [Vec<f32>; 2],
    grid: f32,
    width: Spring,
    opacity: Spring,
    scale: Spring,
    softness: Spring,
}

impl Scope {
    pub fn new(tuning: Tuning) -> Self {
        let mut scope = Self {
            tuning: tuning.clamped(),
            elapsed: 0.0,
            auto: AutoLevel::default(),
            level: 0.0,
            voices: [Voice::default(); 2],
            traces: [
                Trace::new([0.1, 1.7, 3.3, 4.6]),
                Trace::new([2.4, 0.6, 5.1, 1.9]),
            ],
            live: 0.0,
            carrier: 0.0,
            time: 0.0,
            steps: 0,
            pending: 0.0,
            reduce_motion: false,
            columns: 0,
            rows: 0,
            head: [Vec::new(), Vec::new()],
            tail: [Vec::new(), Vec::new()],
            dots: Vec::new(),
            ys: [Vec::new(), Vec::new()],
            brightness: [Vec::new(), Vec::new()],
            grid: 0.0,
            width: Spring::at(START_WIDTH),
            opacity: Spring::at(0.0),
            scale: Spring::at(HIDDEN_SCALE),
            softness: Spring::at(HIDDEN_SOFTNESS),
        };
        scope.resize();
        scope
    }

    pub fn restart(&mut self, reduce_motion: bool) {
        let auto = self.auto;
        *self = Self::new(self.tuning);
        self.auto = auto;
        if reduce_motion {
            self.scale.jump(1.0);
            self.softness.jump(0.0);
            self.width.jump(self.tuning.width);
        }
    }

    pub fn tuning(&self) -> Tuning {
        self.tuning
    }

    #[cfg(test)]
    pub fn level(&self) -> f32 {
        self.level
    }

    fn resize(&mut self) {
        let columns = self.tuning.columns as usize;
        let rows = self.tuning.rows as usize;
        if columns == self.columns && rows == self.rows {
            return;
        }
        self.columns = columns;
        self.rows = rows;
        let dots = columns * rows;
        let samples = (columns - 1) * SAMPLES_PER_COLUMN + 1;
        self.head = [vec![0.0; dots], vec![0.0; dots]];
        self.tail = [vec![0.0; dots], vec![0.0; dots]];
        self.dots = vec![[0.0; 2]; dots];
        self.ys = [vec![0.0; samples], vec![0.0; samples]];
        self.brightness = [vec![0.0; samples], vec![0.0; samples]];
    }

    pub fn columns(&self) -> usize {
        self.columns
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn dots(&self) -> &[[f32; 2]] {
        &self.dots
    }

    pub fn pose(&self) -> Pose {
        Pose {
            width: self.width.x.max(self.tuning.height),
            height: self.tuning.height,
            opacity: self.opacity.x.clamp(0.0, 1.0),
            scale: self.scale.x.max(0.01),
            softness: self.softness.x.clamp(0.0, HIDDEN_SOFTNESS),
            glow: (self.traces[0].glow + self.traces[1].glow) / 2.0 * self.tuning.glow,
            grid: self.grid,
            live: self.live,
        }
    }

    pub fn settled(&self) -> bool {
        self.opacity.target == 0.0 && self.opacity.x < 0.002
    }

    pub fn advance(&mut self, dt: f32, frame: Frame) {
        self.reduce_motion = frame.reduce_motion;
        self.pending += dt.clamp(0.0, 0.25);
        while self.pending >= STEP {
            self.pending -= STEP;
            self.step(frame);
        }
    }

    fn step(&mut self, frame: Frame) {
        let h = STEP;
        let tuning = self.tuning;
        let recording = frame.visible;
        let level = if recording {
            self.level = if tuning.auto_level {
                self.auto
                    .step(frame.loudness, h, tuning.auto_release, tuning.noise_floor)
            } else {
                fixed_level(frame.loudness)
            };
            (self.level * tuning.gain).clamp(0.0, 1.0)
        } else {
            self.level = 0.0;
            0.0
        };
        self.voices[0].step(level, h);
        self.voices[1].step(level * 0.85, h);
        let live_target = if recording { 1.0 } else { 0.0 };
        self.live += (live_target - self.live) * (1.0 - (-h / 0.55).exp());
        let speed = if frame.reduce_motion {
            0.0
        } else {
            tuning.braid_speed
        };
        for (trace, voice) in self.traces.iter_mut().zip(&self.voices) {
            trace.tick(voice, self.live, speed, &tuning, h);
        }
        let energy = self.voices[0].energy.max(self.voices[1].energy);
        let turn = CARRIER_REST + 0.22 * energy;
        self.carrier = (self.carrier + h * TAU * turn * speed) % TAU;
        let width = tuning.width;
        let shown = if frame.visible { 1.0 } else { 0.0 };
        let fade = Spec::new(tuning.transition, 0.0);
        let bouncy = Spec::new(tuning.transition, tuning.bounce);
        if frame.reduce_motion {
            self.width.jump(width);
            self.scale.jump(1.0);
            self.softness.jump(0.0);
            self.opacity.step_to(shown, REDUCED_FADE, h);
        } else {
            self.width.step_to(width, bouncy, h);
            self.opacity.step_to(shown, fade, h);
            self.scale
                .step_to(if frame.visible { 1.0 } else { HIDDEN_SCALE }, bouncy, h);
            self.softness
                .step_to(if frame.visible { 0.0 } else { HIDDEN_SOFTNESS }, fade, h);
        }

        self.elapsed += h;
        self.time += h;
        self.steps += 1;
        if self.steps.is_multiple_of(2) {
            self.beam(2.0 * h);
        }
    }

    fn scan(&self, width: f32) -> Scan {
        let e = self.elapsed;
        if self.reduce_motion {
            return Scan {
                helix: 1.0,
                decay: 1.0,
                tail: 1.0,
                grid: 1.0,
                reach: 1e4,
                head: 0.0,
                unfold: 1.0,
            };
        }
        Scan {
            helix: 1.0,
            decay: 1.0,
            tail: 1.0,
            grid: (e / 0.3).min(1.0),
            reach: (width / 2.0 + 12.0) * pass_position(e / ENTER),
            head: 2.8 * (1.0 - smoothstep(0.08, ENTER, e)),
            unfold: smoothstep(0.0, 0.1, e),
        }
    }

    fn beam(&mut self, hb: f32) {
        let (columns, rows) = (self.columns, self.rows);
        let sub = SAMPLES_PER_COLUMN;
        let samples = (columns - 1) * sub + 1;
        let pitch = self.tuning.spacing;
        let width = self.width.x.max(self.tuning.height);
        let scan = self.scan(width);
        self.grid = scan.grid;
        let mid = (rows as f32 - 1.0) / 2.0;
        let half = mid - 0.55;
        let breath = if self.reduce_motion {
            0.5
        } else {
            0.5 + 0.5 * (self.time * TAU / BREATH_PERIOD).sin()
        };
        let rest = (0.55 + 0.35 * breath) * (0.4 + 0.6 * self.live) * scan.helix;
        let half_width = width / 2.0;
        for k in 0..2 {
            let trace = &self.traces[k];
            let sign = if k == 0 { 1.0 } else { -1.0 };
            let ys = &mut self.ys[k];
            let brightness = &mut self.brightness[k];
            for s in 0..samples {
                let x = (s as f32 / sub as f32 - (columns as f32 - 1.0) / 2.0) * pitch;
                if x.abs() > half_width {
                    ys[s] = mid;
                    brightness[s] = 0.0;
                    continue;
                }
                let (amplitude, bright, swell) = scan.at(x);
                let own = x.abs();
                let xn = (x + half_width) / width;
                let ends = smoothstep(-half_width + 3.0, -half_width + 17.0, x).min(smoothstep(
                    -half_width + 3.0,
                    -half_width + 17.0,
                    -x,
                ));
                let reach = 1.0 - 0.8 * smoothstep(14.0, half_width, own);
                let delay = own / self.tuning.history_speed;
                let a = trace.past(delay, 0);
                let mut spread = 0.0;
                for (c, (spatial, phase)) in SPATIAL.iter().zip(trace.phases).enumerate() {
                    spread += trace.past(delay, 1 + c) * (TAU * spatial * xn - phase).sin();
                }
                let helix = (rest + swell + half * 0.55 * a * reach)
                    * (TAU * self.tuning.helix_cycles * xn - self.carrier).sin();
                let y =
                    half * ((helix + half * 0.7 * spread * reach) / half).tanh() * ends * amplitude;
                ys[s] = mid - sign * y;
                let spatial = (0.3 + 0.7 * (a * 1.8).min(1.0)) * (0.45 + 0.55 * ends);
                brightness[s] = spatial * amplitude + 0.36 * (bright - amplitude).max(0.0);
            }
            for s in 0..samples {
                let slope =
                    (ys[(s + 1).min(samples - 1)] - ys[s.saturating_sub(1)]) * sub as f32 / 2.0;
                brightness[s] *= 1.0 - 0.55 + 0.55 / (1.0 + 0.22 * slope * slope).sqrt();
            }
        }

        let head_keep = (-hb / (PHOSPHOR_HEAD * scan.decay)).exp();
        let tail_keep = (-hb / (self.tuning.phosphor * scan.decay)).exp();
        let dx = 1.0 / sub as f32;
        for i in 0..columns {
            let s0 = i.saturating_sub(3) * sub;
            let s1 = ((i + 3) * sub).min(samples - 1);
            for j in 0..rows {
                let n = j * columns + i;
                let (mut now, mut total) = (0.0, 0.0);
                let mut lit = [0.0; 2];
                for (k, lit) in lit.iter_mut().enumerate() {
                    let ys = &self.ys[k];
                    let mut best = f32::MAX;
                    let mut nearest = i * sub;
                    for s in s0..s1 {
                        let ay = ys[s];
                        let dy = ys[s + 1] - ay;
                        let px = i as f32 - s as f32 * dx;
                        let py = j as f32 - ay;
                        let t = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                        let ex = px - t * dx;
                        let ey = py - t * dy;
                        let d2 = ex * ex + ey * ey;
                        if d2 < best {
                            best = d2;
                            nearest = s;
                        }
                    }
                    let brightness = self.brightness[k][nearest];
                    let on_beam = (-best / 0.25).exp();
                    let instant =
                        (on_beam + 0.5 * (-best.sqrt() / 0.8).exp()).min(1.2) * brightness;
                    let core = on_beam * brightness;
                    let head = &mut self.head[k][n];
                    *head = (*head * head_keep).max(core);
                    let tail = &mut self.tail[k][n];
                    *tail = (*tail * tail_keep).max(core);
                    let light = instant.max(*head).max(0.55 * scan.tail * *tail);
                    *lit = light;
                    now += instant;
                    total += light;
                }
                let power = 1.0 - (1.0 - lit[0].min(1.0)) * (1.0 - lit[1].min(1.0));
                self.dots[n] = [power.clamp(0.0, 1.0), (now / total.max(1e-4)).min(1.0)];
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub base: [f32; 3],
    pub core: [f32; 3],
    pub plate: [f32; 4],
    pub rim: [f32; 4],
    pub shadow: [f32; 4],
}

fn saturate(color: [f32; 3], amount: f32) -> [f32; 3] {
    let luma = 0.2126 * color[0] + 0.7152 * color[1] + 0.0722 * color[2];
    color.map(|c| (luma + (c - luma) * amount).clamp(0.0, 1.0))
}

pub fn palette(dark: bool, saturation: f32) -> Palette {
    let (you, you_core) = if dark {
        ([0.86, 0.83, 0.77], [0.98, 0.96, 0.92])
    } else {
        ([0.62, 0.53, 0.40], [0.47, 0.38, 0.26])
    };
    let base = you;
    let core = you_core;
    let (plate, rim, shadow) = if dark {
        (
            [17.0 / 255.0, 17.0 / 255.0, 20.0 / 255.0, 0.78],
            [1.0, 1.0, 1.0, 0.11],
            [0.0, 0.0, 0.0, 0.5],
        )
    } else {
        (
            [252.0 / 255.0, 251.0 / 255.0, 249.0 / 255.0, 0.8],
            [0.0, 0.0, 0.0, 0.09],
            [20.0 / 255.0, 24.0 / 255.0, 40.0 / 255.0, 0.2],
        )
    };
    Palette {
        base: saturate(base, saturation),
        core: saturate(core, saturation),
        plate,
        rim,
        shadow,
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn run(scope: &mut Scope, seconds: f32, frame: Frame) {
        let frames = (seconds * 60.0).round() as usize;
        for _ in 0..frames {
            scope.advance(1.0 / 60.0, frame);
        }
    }

    fn recording(level: f32) -> Frame {
        Frame {
            visible: true,
            loudness: -40.0 + 30.0 * level,
            reduce_motion: false,
        }
    }

    fn fixed() -> Tuning {
        Tuning {
            auto_level: false,
            ..Tuning::default()
        }
    }

    fn spread(scope: &Scope) -> f32 {
        let mid = (scope.rows() as f32 - 1.0) / 2.0;
        let (mut sum, mut weight) = (0.0, 0.0);
        for (n, [power, _]) in scope.dots().iter().enumerate() {
            let row = (n / scope.columns()) as f32;
            sum += power * (row - mid).abs();
            weight += power;
        }
        sum / weight.max(1e-6)
    }

    fn lit(scope: &Scope) -> f32 {
        scope.dots().iter().map(|[power, _]| power).sum()
    }

    #[test]
    fn silence_draws_a_resting_braid_and_the_voice_widens_it() {
        let mut quiet = Scope::new(fixed());
        run(&mut quiet, 1.5, recording(0.0));
        assert!(lit(&quiet) > 20.0, "la trenza en reposo es visible");
        let mut loud = Scope::new(fixed());
        run(&mut loud, 1.5, recording(0.8));
        assert!(
            spread(&loud) > spread(&quiet) * 1.3,
            "voz {} frente a silencio {}",
            spread(&loud),
            spread(&quiet)
        );
        let pose = loud.pose();
        assert!((pose.width - 240.0).abs() < 1.0);
        assert!(pose.opacity > 0.99 && pose.glow > 0.2);
    }

    #[test]
    fn frame_rate_does_not_change_the_picture() {
        let mut at_60 = Scope::new(fixed());
        let mut at_120 = Scope::new(fixed());
        for _ in 0..90 {
            at_60.advance(1.0 / 60.0, recording(0.6));
            at_120.advance(1.0 / 120.0, recording(0.6));
            at_120.advance(1.0 / 120.0, recording(0.6));
        }
        assert_eq!(at_60.dots(), at_120.dots());
        assert_eq!(at_60.pose(), at_120.pose());
    }

    #[test]
    fn reduce_motion_holds_a_still_braid() {
        let mut scope = Scope::new(fixed());
        let still = Frame {
            reduce_motion: true,
            ..recording(0.0)
        };
        scope.restart(true);
        run(&mut scope, 3.0, still);
        let before = scope.dots().to_vec();
        run(&mut scope, 0.5, still);
        let drift = before
            .iter()
            .zip(scope.dots())
            .map(|(a, b)| (a[0] - b[0]).abs())
            .fold(0.0, f32::max);
        assert!(drift < 1e-3, "desviación {drift}");
        assert_eq!(scope.pose().scale, 1.0);
        assert!(lit(&scope) > 20.0);
    }
}
