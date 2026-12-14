// Basado en Hex (https://github.com/anomalyco/hex, licencia MIT).
use crate::hud::spring::MORPH;

mod scope;
pub use scope::*;

pub const MAX_COLUMNS: usize = 96;
pub const MAX_ROWS: usize = 15;
pub const MAX_DOTS: usize = 1024;
pub const PLATE_HEIGHT: f32 = 48.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    pub columns: f32,
    pub rows: f32,
    pub spacing: f32,
    pub width: f32,
    pub height: f32,
    pub braid_speed: f32,
    pub helix_cycles: f32,
    pub gain: f32,
    pub response: f32,
    pub release: f32,
    pub history_speed: f32,
    pub phosphor: f32,
    pub glow: f32,
    pub saturation: f32,
    pub transition: f32,
    pub bounce: f32,
    pub auto_level: bool,
    pub auto_release: f32,
    pub noise_floor: f32,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            columns: 55.0,
            rows: 10.0,
            spacing: 4.4,
            width: 240.0,
            height: PLATE_HEIGHT,
            braid_speed: 1.0,
            helix_cycles: 1.6,
            gain: 1.0,
            response: 6.5,
            release: 0.15,
            history_speed: 150.0,
            phosphor: 0.6,
            glow: 1.0,
            saturation: 1.0,
            transition: MORPH.duration,
            bounce: MORPH.bounce,
            auto_level: true,
            auto_release: 3.0,
            noise_floor: -60.0,
        }
    }
}

impl Tuning {
    pub fn clamped(mut self) -> Self {
        self.columns = self.columns.clamp(11.0, MAX_COLUMNS as f32).round();
        self.rows = self
            .rows
            .clamp(3.0, MAX_ROWS.min(MAX_DOTS / self.columns as usize) as f32)
            .round();
        self
    }
}

pub fn loudness(rms: f32) -> f32 {
    20.0 * (rms.max(0.0) + 1e-6).log10()
}

pub fn fixed_level(loudness: f32) -> f32 {
    ((loudness + 40.0) / 30.0).clamp(0.0, 1.0)
}

const AUTO_MIN_SPAN: f32 = 16.0;
const AUTO_RANGE: f32 = 24.0;
const AUTO_ROOM_MARGIN: f32 = 5.0;
const AUTO_ATTACK: f32 = 0.04;
const ROOM_FALL: f32 = 0.3;
const ROOM_RISE: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoLevel {
    peak: f32,
    room: f32,
}

impl Default for AutoLevel {
    fn default() -> Self {
        Self {
            peak: -30.0,
            room: -55.0,
        }
    }
}

impl AutoLevel {
    pub fn step(&mut self, loudness: f32, h: f32, release: f32, noise_floor: f32) -> f32 {
        let db = loudness.max(-120.0);
        let follow = |value: &mut f32, target: f32, time: f32| {
            *value += (target - *value) * (1.0 - (-h / time.max(1e-3)).exp());
        };
        let room_time = if db < self.room { ROOM_FALL } else { ROOM_RISE };
        follow(&mut self.room, db, room_time);
        let lowest = self.room.max(noise_floor) + AUTO_MIN_SPAN;
        if db > self.peak {
            follow(&mut self.peak, db, AUTO_ATTACK);
        } else {
            follow(&mut self.peak, lowest, release);
        }
        self.peak = self.peak.max(lowest);
        self.level(db, noise_floor)
    }

    pub fn level(&self, loudness: f32, noise_floor: f32) -> f32 {
        let low = (self.room.max(noise_floor) + AUTO_ROOM_MARGIN).max(self.peak - AUTO_RANGE);
        ((loudness - low) / (self.peak - low).max(1.0)).clamp(0.0, 1.0)
    }

    #[cfg(test)]
    pub fn levels(&self) -> (f32, f32) {
        (self.peak, self.room)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_wide_field_gives_up_rows_to_stay_in_the_dot_buffer() {
        let wide = Tuning {
            columns: 96.0,
            rows: 15.0,
            ..Tuning::default()
        }
        .clamped();
        assert_eq!(wide.rows, 10.0);
        assert!((wide.columns * wide.rows) as usize <= MAX_DOTS);
        let narrow = Tuning {
            rows: 15.0,
            ..Tuning::default()
        }
        .clamped();
        assert_eq!(narrow.rows, 15.0);
    }

    #[test]
    fn fixed_level_maps_minus_40_to_minus_10_db() {
        let level = |rms| fixed_level(loudness(rms));
        assert_eq!(level(0.0), 0.0);
        assert!((level(0.01) - 0.0).abs() < 1e-3);
        assert!((level(0.1) - 2.0 / 3.0).abs() < 1e-3);
        assert_eq!(level(0.5), 1.0);
    }

    fn speak(auto: &mut AutoLevel, peak: f32, room: f32, seconds: f32) -> Vec<f32> {
        let h = 1.0 / 240.0;
        (0..(seconds / h) as usize)
            .map(|i| {
                let t = i as f32 * h;
                let syllable = (std::f32::consts::TAU * 4.0 * t).sin().max(0.0);
                let db = room + (peak - room) * syllable.powf(0.5);
                auto.step(db, h, 3.0, -60.0)
            })
            .collect()
    }

    fn high(levels: &[f32]) -> f32 {
        let mut sorted = levels.to_vec();
        sorted.sort_by(f32::total_cmp);
        sorted[sorted.len() * 9 / 10]
    }

    #[test]
    fn auto_level_moves_a_quiet_microphone_as_far_as_a_loud_one() {
        let mut quiet = AutoLevel::default();
        speak(&mut quiet, -36.0, -58.0, 4.0);
        let quiet = high(&speak(&mut quiet, -36.0, -58.0, 2.0));
        let mut loud = AutoLevel::default();
        speak(&mut loud, -14.0, -50.0, 4.0);
        let loud = high(&speak(&mut loud, -14.0, -50.0, 2.0));
        assert!(quiet > 0.8 && loud > 0.8, "suave {quiet} fuerte {loud}");
        assert!(fixed_level(-36.0) < 0.2, "el nivel fijo apenas se movió");
    }

    #[test]
    fn auto_level_never_boosts_the_room() {
        let mut auto = AutoLevel::default();
        speak(&mut auto, -30.0, -55.0, 2.0);
        let h = 1.0 / 240.0;
        let mut last = 1.0;
        for _ in 0..(20.0 / h) as usize {
            last = auto.step(-48.0, h, 3.0, -60.0);
        }
        assert!(last < 0.05, "el ruido a −48 dB encendió {last}");
        let (peak, room) = auto.levels();
        assert!(peak >= room + AUTO_MIN_SPAN - 0.01);
        let mut silent = AutoLevel::default();
        for _ in 0..(20.0 / h) as usize {
            last = silent.step(-90.0, h, 3.0, -60.0);
        }
        assert_eq!(last, 0.0);
        assert!(silent.levels().0 >= -60.0 + AUTO_MIN_SPAN - 0.01);
    }
}
