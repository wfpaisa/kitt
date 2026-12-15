// Basado en Hex (https://github.com/anomalyco/hex, licencia MIT).
use super::dot_scope::{self, Pose, Scope, Tuning};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HudEvent {
    /// Llegó una orden de leer: abre la ventana mientras se lee la selección y se
    /// sintetiza la primera frase, para que esté ubicada cuando suene la voz.
    Prepare,
    Started,
    Paused(bool),
    Preview,
    Meter { average: f32, peak: f32 },
    Ended,
    Reset,
}

pub struct DotFrame {
    pub pose: Pose,
    pub tuning: Tuning,
    pub columns: usize,
    pub rows: usize,
    pub dots: Vec<[u16; 2]>,
}

pub struct IndicatorModel {
    scope: Scope,
    visible: bool,
    active: bool,
    loudness: f32,
}
impl Default for IndicatorModel {
    fn default() -> Self {
        Self::new()
    }
}
impl IndicatorModel {
    pub fn new() -> Self {
        Self {
            scope: Scope::new(Tuning::default()),
            visible: false,
            active: false,
            loudness: -120.0,
        }
    }
    pub fn active(&self) -> bool {
        self.active
    }
    pub fn handle(&mut self, event: HudEvent, reduce: bool) {
        match event {
            HudEvent::Paused(_) | HudEvent::Preview | HudEvent::Prepare => {}
            HudEvent::Started => {
                if !self.active {
                    self.scope.restart(reduce);
                }
                self.visible = true;
                self.active = true;
                self.loudness = -120.0;
            }
            HudEvent::Meter { average, peak } => {
                // El pico limita valores incoherentes; la animación sigue el RMS de salida.
                self.loudness = dot_scope::loudness(average.min(peak).max(0.0));
            }
            HudEvent::Ended => {
                self.visible = false;
                self.loudness = -120.0;
            }
            HudEvent::Reset => {
                *self = Self::new();
            }
        }
    }
    pub fn step(&mut self, dt: f32, reduce: bool) -> DotFrame {
        self.scope.advance(
            dt.clamp(1.0 / 240.0, 1.0 / 20.0),
            dot_scope::Frame {
                visible: self.visible,
                loudness: self.loudness,
                reduce_motion: reduce,
            },
        );
        self.active = self.visible || !self.scope.settled();
        DotFrame {
            pose: self.scope.pose(),
            tuning: self.scope.tuning(),
            columns: self.scope.columns(),
            rows: self.scope.rows(),
            dots: self
                .scope
                .dots()
                .iter()
                .map(|v| v.map(|x| (x.clamp(0.0, 1.0) * 65535.0).round() as u16))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn una_salida_fuerte_sigue_moviendo_los_puntos() {
        let mut model = IndicatorModel::new();
        model.handle(HudEvent::Started, false);
        let mut levels = Vec::new();
        for n in 0..360 {
            let t = n as f32 / 60.0;
            let db = -18.0 + 6.0 * (t * 4.0 * std::f32::consts::TAU).sin();
            let rms = 10_f32.powf(db / 20.0);
            model.handle(
                HudEvent::Meter {
                    average: rms,
                    peak: (rms * 3.0).min(1.0),
                },
                false,
            );
            model.step(1.0 / 60.0, false);
            if t > 2.0 {
                levels.push(model.scope.level());
            }
        }
        let low = levels.iter().copied().fold(f32::MAX, f32::min);
        let high = levels.iter().copied().fold(0.0, f32::max);
        assert!(high - low > 0.35, "El nivel varía {low}..{high}");
    }

    #[test]
    fn salida_se_desvanece_y_reset_oculta() {
        let mut m = IndicatorModel::new();
        assert!(!m.active());
        m.handle(HudEvent::Started, false);
        for _ in 0..60 {
            m.step(1.0 / 60.0, false);
        }
        assert!(m.step(1.0 / 60.0, false).pose.opacity > 0.99);
        m.handle(HudEvent::Ended, false);
        assert!(m.active());
        for _ in 0..120 {
            m.step(1.0 / 60.0, false);
        }
        assert!(!m.active());
        m.handle(HudEvent::Started, false);
        m.handle(HudEvent::Reset, false);
        assert!(!m.active());
    }
}
