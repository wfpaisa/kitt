use super::{
    Anchor, Item, Page,
    form::{Form, bar, playback, row},
    index::destinations,
};
use crate::{
    app,
    i18n::t,
    kitt::{settings::Shared, voices::VoiceAction},
    theme::*,
    ui::{button::Button, segmented::segmented},
};
use crate::{
    kitt::settings::{PLAYBACK_RATES, Settings},
    ui::{
        select::{Select, Selected},
        slider::{Slider, SliderChanged},
    },
};
use gpui::{prelude::*, *};

destinations! {
    Phonon, PhononAnchor,
    "app.playback" => {
        Rate => ("app.rate", None, "app.auto"),
    }
    "app.synthesis" => {
        Speed => ("app.speed", None, "app.speed"),
        Variation => ("app.variation", None, "app.variation"),
        Quant => ("app.quant", None, "app.quality"),
        Threads => ("app.threads", Some("app.restart"), "app.auto"),
        Test => ("app.try", None, "app.reset"),
    }
}

const RATES: &[(&str, bool)] = &[
    ("app.auto", true),
    ("app.rate08", true),
    ("app.rate1", true),
    ("app.rate125", true),
    ("app.rate15", true),
    ("app.rate2", true),
];
fn index(s: &Settings) -> usize {
    if s.playback_auto {
        return 0;
    }
    1 + PLAYBACK_RATES
        .iter()
        .position(|v| *v == s.playback_rate)
        .unwrap_or(1)
}
fn set_rate(s: &mut Settings, i: usize) {
    s.playback_auto = i == 0;
    s.playback_rate = if i == 0 {
        Settings::default().playback_rate
    } else {
        PLAYBACK_RATES[i - 1]
    };
}
fn threads(n: usize, delta: isize, max: usize) -> usize {
    n.saturating_add_signed(delta).min(max)
}
fn rounded(value: f32) -> f32 {
    (value * 100.).round() / 100.
}
fn slider(speed: bool, cx: &mut Context<Slider>) -> Slider {
    let s = cx.global::<Shared>().get();
    let (min, max, value) = if speed {
        (-5., 5., s.speed)
    } else {
        (0., 1.4, s.variation)
    };
    Slider::new(min, max, 0.01, value, cx).format(|v| format!("{v:.2}"))
}
pub struct PhononPage {
    form: Form,
    rate: Entity<Select>,
    sliders: [Entity<Slider>; 2],
}
impl PhononPage {
    pub fn reveal(&mut self, anchor: PhononAnchor, w: &mut Window, cx: &mut Context<Self>) {
        self.form
            .targets
            .reveal(Anchor::Phonon(anchor), w, cx, |p| &mut p.form.targets)
    }
    pub fn new(cx: &mut Context<Self>) -> Self {
        let rate = cx.new(|cx| Select::new(RATES, index(&cx.global::<Shared>().get()), cx));
        cx.subscribe(&rate, |_, select, e: &Selected, cx| {
            if !app::save(cx, |s| set_rate(s, e.0)) {
                select.update(cx, |v, cx| {
                    v.set_selected(index(&cx.global::<Shared>().get()), cx)
                });
            }
            cx.notify();
        })
        .detach();
        let sliders = [true, false].map(|speed| {
            let entity = cx.new(|cx| slider(speed, cx));
            cx.subscribe(&entity, move |_, entity, e: &SliderChanged, cx| {
                if !app::save(cx, |s| {
                    if speed {
                        s.speed = rounded(e.0)
                    } else {
                        s.variation = rounded(e.0)
                    }
                }) {
                    entity.update(cx, |v, cx| {
                        *v = slider(speed, cx);
                        cx.notify();
                    });
                }
                cx.notify();
            })
            .detach();
            entity
        });
        Self {
            form: Form::new(ITEMS),
            rate,
            sliders,
        }
    }
}
impl Render for PhononPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use PhononAnchor::*;
        let s = cx.global::<Shared>().get();
        let quant = segmented(
            "quant",
            &["app.quality", "app.light"],
            usize::from(s.quant == "q4k"),
            cx.processor(|_, i, _, cx| {
                app::save(cx, |s| s.quant = if i == 0 { "q8_0" } else { "q4k" }.into());
                cx.notify();
            }),
            cx,
        );
        let step = |id, key, delta| {
            Button::new(id, key)
                .secondary()
                .on_click(cx.listener(move |_, _, _, cx| {
                    app::save(cx, |s| {
                        s.threads = threads(s.threads, delta, xn::get_num_cpus())
                    });
                    cx.notify();
                }))
        };
        let count = bar()
            .child(step("minus", "app.minus", -1))
            .child(if s.threads == 0 {
                t("app.auto").to_owned()
            } else {
                s.threads.to_string()
            })
            .child(step("plus", "app.plus", 1))
            .when(s.threads != 0, |d| {
                d.child(
                    Button::new("auto", "app.auto")
                        .secondary()
                        .on_click(cx.listener(|_, _, _, cx| {
                            app::save(cx, |s| s.threads = 0);
                            cx.notify();
                        })),
                )
            });
        let test = bar()
            .p(u(16.))
            .flex_wrap()
            .child(
                Button::new("try", "app.try")
                    .primary()
                    .on_click(|_, _, cx| {
                        app::action(
                            cx,
                            VoiceAction::Sample(cx.global::<Shared>().get().voice_name),
                        )
                    }),
            )
            .child(playback(cx))
            .when(s.phonon_modified(), |d| {
                d.child(
                    Button::new("reset", "app.reset")
                        .secondary()
                        .on_click(cx.listener(|page, _, _, cx| {
                            if app::save(cx, Settings::reset_phonon) {
                                page.rate.update(cx, |v, cx| {
                                    v.set_selected(index(&cx.global::<Shared>().get()), cx)
                                });
                                for (i, entity) in page.sliders.iter().enumerate() {
                                    entity.update(cx, |v, cx| {
                                        *v = slider(i == 0, cx);
                                        cx.notify();
                                    });
                                }
                            }
                            cx.notify();
                        })),
                )
            });
        let field = |i: usize| div().w(u(240.)).child(self.sliders[i].clone());
        self.form.content([
            self.form.section(
                "app.playback",
                vec![row(
                    &ITEMS[Rate as usize],
                    div().w(u(200.)).child(self.rate.clone()),
                    cx,
                )],
                cx,
            ),
            self.form.section(
                "app.synthesis",
                vec![
                    row(&ITEMS[Speed as usize], field(0), cx),
                    row(&ITEMS[Variation as usize], field(1), cx),
                    row(&ITEMS[Quant as usize], quant, cx),
                    row(&ITEMS[Threads as usize], count, cx),
                    (Anchor::Phonon(Test), test),
                ],
                cx,
            ),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    #[test]
    fn automatico_persiste() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.json");
        let shared = Shared::new(Settings::default(), path.clone());
        shared.update(|s| set_rate(s, 0))?;
        assert_eq!(index(&Settings::load(&path)), 0);
        shared.update(|s| set_rate(s, 2))?;
        assert_eq!(index(&Settings::load(&path)), 2);
        shared.update(Settings::reset_phonon)?;
        assert!(!Settings::load(&path).phonon_modified());
        Ok(())
    }
    #[test]
    fn pasos() {
        assert_eq!(threads(0, -1, 4), 0);
        assert_eq!(threads(3, 1, 4), 4);
        assert_eq!(threads(4, 1, 4), 4);
        let mut s = Settings::default();
        set_rate(&mut s, 0);
        assert_eq!(index(&s), 0);
        assert_eq!(s.playback_rate, 1.);
        set_rate(&mut s, 3);
        assert_eq!(s.playback_rate, 1.25);
        assert_eq!(rounded(-4.989999), -4.99);
        for (i, &rate) in PLAYBACK_RATES.iter().enumerate() {
            assert_eq!(
                index(&Settings {
                    playback_rate: rate,
                    ..Default::default()
                }),
                i + 1
            );
        }
    }
}
