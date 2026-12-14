//! Medición del scroll (`BENCH_AUTOSCROLL=1`): recorre la lista 10 s, guarda
//! los intervalos entre cuadros en `results/` y cierra la app.

mod stats;

use crate::pages::list::data::{ROW_HEIGHT, ROWS};
use gpui::*;
use stats::FrameStats;
use std::{
    io::{self, Write},
    sync::Once,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const WAIT: Duration = Duration::from_millis(1500);
const RUN: Duration = Duration::from_secs(10);

/// Imprime `FIRST_FRAME <ms>` una sola vez, para medir el arranque desde fuera.
pub fn mark_first_frame() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();
        println!("FIRST_FRAME {ms}");
        io::stdout().flush().unwrap();
    });
}

#[derive(Default)]
pub struct Autoscroll {
    start: Option<Instant>,
    stats: FrameStats,
}

impl Autoscroll {
    pub fn from_env() -> Option<Self> {
        (std::env::var("BENCH_AUTOSCROLL").as_deref() == Ok("1")).then(Self::default)
    }
    /// Se llama en cada cuadro: mueve la lista y pide el cuadro siguiente.
    pub fn tick(
        &mut self,
        now: Instant,
        handle: &UniformListScrollHandle,
        window: &mut Window,
        cx: &mut App,
    ) {
        let start = *self.start.get_or_insert_with(|| {
            window
                .spawn(cx, async move |cx| {
                    cx.background_executor().timer(WAIT).await;
                    let _ = cx.update(|window, _| window.refresh());
                })
                .detach();
            now + WAIT
        });
        if now >= start + RUN {
            self.stats.write_report(env!("CARGO_PKG_NAME"));
            cx.defer(|cx| cx.quit());
        } else if now >= start {
            self.stats.record(now);
            let state = handle.0.borrow();
            let y = offset(now - start, state.base_handle.bounds().size.height.into());
            state.base_handle.set_offset(point(px(0.), px(-y)));
            window.request_animation_frame();
        }
    }
}

/// Posición de ida y vuelta a 4000 px/s.
fn offset(elapsed: Duration, viewport: f32) -> f32 {
    let end = (ROWS as f32 * ROW_HEIGHT - viewport).max(0.);
    if end == 0. {
        return 0.;
    }
    end - ((elapsed.as_secs_f32() * 4000.) % (2. * end) - end).abs()
}

#[cfg(test)]
mod tests {
    // Solo lo necesario: `gpui::*` trae su propio atributo `test`.
    use super::{Duration, offset};
    #[test]
    fn bounce() {
        assert_eq!(offset(Duration::from_secs(1), 318000.), 0.);
    }
}
