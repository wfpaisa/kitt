use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudAction {
    TogglePause,
    Stop,
}

pub struct Interaction {
    pub hover: bool,
    pub button_hover: bool,
    pub close_hover: bool,
    pub close_amount: f32,
    pub paused: bool,
    pub hover_amount: f32,
    pub pause_amount: f32,
    pub offset: f32,
    pub direction: f32,
    pub fade: f32,
    held: bool,
    travelled: f32,
    velocity: f32,
    previous: f32,
    at: Instant,
    spring_velocity: f32,
    pub dismissing: bool,
    pub stopped: bool,
}
impl Default for Interaction {
    fn default() -> Self {
        Self {
            hover: false,
            button_hover: false,
            close_hover: false,
            close_amount: 0.0,
            paused: false,
            hover_amount: 0.0,
            pause_amount: 0.0,
            offset: 0.0,
            direction: -1.0,
            fade: 1.0,
            held: false,
            travelled: 0.0,
            velocity: 0.0,
            previous: 0.0,
            at: Instant::now(),
            spring_velocity: 0.0,
            dismissing: false,
            stopped: false,
        }
    }
}
impl Interaction {
    pub fn begin(&mut self, now: Instant) {
        self.held = true;
        self.travelled = 0.0;
        self.previous = 0.0;
        self.velocity = 0.0;
        self.spring_velocity = 0.0;
        self.at = now;
    }
    pub fn drag(&mut self, dx: f32, dy: f32, now: Instant) {
        let dt = now.saturating_duration_since(self.at).as_secs_f32();
        if dt > 0.001 && (dy - self.previous).abs() > 0.01 {
            self.velocity = (dy - self.previous) / dt;
            self.previous = dy;
            self.at = now;
        }
        self.travelled = self.travelled.max(dx.hypot(dy));
        self.offset = if dy * self.direction >= 0.0 {
            dy
        } else {
            dy * 0.15
        };
    }
    pub fn release(
        &mut self,
        height: f32,
        cancelled: bool,
        button: bool,
        now: Instant,
    ) -> Option<HudAction> {
        self.held = false;
        let fast = now.saturating_duration_since(self.at).as_secs_f32() < 0.12
            && self.velocity * self.direction > 700.0
            && self.offset * self.direction > 16.0;
        if !cancelled
            && self.travelled > 4.0
            && (self.offset * self.direction >= height * 0.5 || fast)
        {
            self.dismissing = true;
        } else if !cancelled && self.travelled <= 4.0 && button {
            return Some(HudAction::TogglePause);
        }
        None
    }
    pub fn step(&mut self, dt: f32, height: f32, reduce: bool) -> Option<HudAction> {
        let frames = dt * 60.0;
        let follow = |v: &mut f32, target: f32, amount: f32| {
            *v += (target - *v) * (1.0 - (1.0 - amount).powf(frames))
        };
        follow(
            &mut self.hover_amount,
            f32::from((self.hover || self.close_hover || self.paused) && !self.dismissing),
            if reduce { 0.55 } else { 0.16 },
        );
        follow(
            &mut self.close_amount,
            f32::from(self.close_hover),
            if reduce { 0.55 } else { 0.25 },
        );
        follow(
            &mut self.pause_amount,
            f32::from(self.paused),
            if reduce { 0.55 } else { 0.2 },
        );
        if self.dismissing {
            self.offset += self.direction * height * dt * 5.0;
            self.fade = (self.fade - dt / if reduce { 0.08 } else { 0.18 }).max(0.0);
            if self.fade == 0.0 && !self.stopped {
                self.stopped = true;
                return Some(HudAction::Stop);
            }
        } else if !self.held {
            if reduce {
                follow(&mut self.offset, 0.0, 0.55);
            } else {
                // Subpasos estables conservan el resorte incluso en cuadros lentos.
                for _ in 0..8 {
                    let h = dt / 8.0;
                    self.spring_velocity +=
                        (-260.0 * self.offset - 24.0 * self.spring_velocity) * h;
                    self.offset += self.spring_velocity * h;
                }
            }
            self.fade = (1.0 - self.offset.abs() / (height * 1.5)).clamp(0.0, 1.0);
        } else {
            self.fade = (1.0 - self.offset.abs() / (height * 1.5)).clamp(0.0, 1.0);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn corto_vuelve_largo_y_rapido_paran_una_vez() {
        let now = Instant::now();
        for direction in [-1.0, 1.0] {
            for (dy, ms, stop) in [
                (15.0, 300, false),
                (50.0, 300, true),
                (30.0, 20, true),
                (-90.0, 20, false),
            ] {
                let mut gesture = Interaction {
                    direction,
                    ..Default::default()
                };
                gesture.begin(now);
                gesture.drag(0.0, dy * direction, now + Duration::from_millis(ms));
                assert_eq!(
                    gesture.release(80.0, false, true, now + Duration::from_millis(ms)),
                    None
                );
                let actions: Vec<_> = (0..120)
                    .filter_map(|_| gesture.step(1.0 / 60.0, 80.0, false))
                    .collect();
                if stop {
                    assert_eq!(actions, [HudAction::Stop]);
                } else {
                    assert!(actions.is_empty());
                    assert!(gesture.offset.abs() < 0.01);
                }
            }
        }
    }
    #[test]
    fn clic_cancelacion_y_arrastre_que_regresa() {
        let now = Instant::now();
        let mut gesture = Interaction::default();
        gesture.begin(now);
        assert_eq!(
            gesture.release(80.0, false, true, now),
            Some(HudAction::TogglePause)
        );
        gesture.begin(now);
        gesture.drag(0.0, -50.0, now);
        gesture.drag(0.0, 0.0, now);
        assert_eq!(gesture.release(80.0, false, true, now), None);
        gesture.begin(now);
        gesture.drag(0.0, -160.0, now);
        assert_eq!(gesture.release(80.0, true, true, now), None);
        assert!(!gesture.dismissing);
        gesture.begin(now);
        assert_eq!(gesture.release(80.0, false, false, now), None);
    }
}
