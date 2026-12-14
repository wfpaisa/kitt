//! Intervalos entre cuadros y su resumen en JSON (fps, percentiles).

use serde_json::json;
#[cfg(test)]
use std::time::Duration;
use std::{
    io::{self, Write},
    time::Instant,
};

#[derive(Default)]
pub struct FrameStats(Vec<Instant>);
impl FrameStats {
    pub fn record(&mut self, now: Instant) {
        self.0.push(now)
    }
    #[cfg(test)]
    pub fn from_intervals(ms: Vec<f64>) -> Self {
        let mut now = Instant::now();
        let mut stats = Self(vec![now]);
        for dt in ms {
            now += Duration::from_secs_f64(dt / 1000.);
            stats.record(now)
        }
        stats
    }
    fn summary(&self) -> serde_json::Value {
        let mut intervals: Vec<_> = self
            .0
            .windows(2)
            .map(|w| (w[1] - w[0]).as_secs_f64() * 1000.)
            .collect();
        let duration: f64 = intervals.iter().sum();
        intervals.sort_by(f64::total_cmp);
        let p = |pct: usize| {
            intervals
                .get((intervals.len() * pct).div_ceil(100).saturating_sub(1))
                .copied()
        };
        let over = |limit: f64| intervals.iter().filter(|&&v| v > limit).count();
        let fps = if duration > 0. {
            intervals.len() as f64 * 1000. / duration
        } else {
            0.
        };
        json!({
            "frames": self.0.len(),
            "duration_ms": duration,
            "fps": fps,
            "p50_ms": p(50),
            "p95_ms": p(95),
            "p99_ms": p(99),
            "max_ms": p(100),
            "over_25_ms": over(25.),
            "over_50_ms": over(50.)
        })
    }
    pub fn write_report(&self, app: &str) {
        write_json(app, self.summary())
    }
}
fn write_json(app: &str, data: serde_json::Value) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("results");
    std::fs::create_dir_all(&dir).unwrap();
    let report = serde_json::to_string_pretty(&data).unwrap();
    std::fs::write(dir.join(format!("scroll-{app}.json")), &report).unwrap();
    println!("{report}");
    io::stdout().flush().unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn intervals() {
        let v = FrameStats::from_intervals(vec![16.7, 25., 50., 51.]).summary();
        assert_eq!(v["frames"], 5);
        assert_eq!(v["over_25_ms"], 2);
        assert_eq!(v["over_50_ms"], 1);
        assert_eq!(v["p50_ms"], 25.0);
    }
}
