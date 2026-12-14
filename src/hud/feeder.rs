use super::HudEvent;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Feeder {
    visible: bool,
    empty_since: Option<Instant>,
}
impl Feeder {
    pub fn active(&self) -> bool {
        self.visible
    }
    pub fn update(
        &mut self,
        sounding: bool,
        level: (f32, f32),
        now: Instant,
        mut send: impl FnMut(HudEvent),
    ) {
        if sounding {
            self.empty_since = None;
            if !self.visible {
                self.visible = true;
                send(HudEvent::Started);
            }
            send(HudEvent::Meter {
                average: level.0,
                peak: level.1,
            });
        } else if self.visible {
            let since = self.empty_since.get_or_insert(now);
            // Una sustitución que tarda un primer bloque no debe reiniciar la animación.
            if now.saturating_duration_since(*since) >= Duration::from_millis(250) {
                self.visible = false;
                self.empty_since = None;
                send(HudEvent::Ended);
            } else {
                send(HudEvent::Meter {
                    average: 0.0,
                    peak: 0.0,
                });
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inicio_niveles_fin_y_parada() {
        let now = Instant::now();
        let mut f = Feeder::default();
        let mut events = Vec::new();
        f.update(true, (0.2, 0.4), now, |e| events.push(e));
        f.update(false, (0.0, 0.0), now, |e| events.push(e));
        f.update(false, (0.0, 0.0), now + Duration::from_millis(251), |e| {
            events.push(e)
        });
        assert_eq!(
            events,
            vec![
                HudEvent::Started,
                HudEvent::Meter {
                    average: 0.2,
                    peak: 0.4
                },
                HudEvent::Meter {
                    average: 0.0,
                    peak: 0.0
                },
                HudEvent::Ended
            ]
        );
        assert!(!f.active());
    }
    #[test]
    fn sustitucion_y_pausa_sin_parpadeo() {
        let now = Instant::now();
        let mut f = Feeder::default();
        let mut events = Vec::new();
        for (ms, playing, level) in [
            (0, true, (0.2, 0.4)),
            (25, false, (0.0, 0.0)),
            (200, true, (0.3, 0.5)),
            (500, true, (0.0, 0.0)),
        ] {
            f.update(playing, level, now + Duration::from_millis(ms), |e| {
                events.push(e)
            });
        }
        assert_eq!(
            events.iter().filter(|e| **e == HudEvent::Started).count(),
            1
        );
        assert!(!events.contains(&HudEvent::Ended));
        assert!(f.active());
    }
}
