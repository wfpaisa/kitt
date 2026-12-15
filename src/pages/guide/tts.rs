//! Cómo funciona Texto a voz.
use super::*;

destinations! {
    HowTts, HowTtsAnchor,
    "app.howSteps" => {
        Steps => ("app.howSteps", None, "app.howTtsKeywords"),
    }
    "app.howModels" => {
        Models => ("app.howModels", None, "app.howTtsKeywords"),
    }
}

const STEPS: &[Step] = &[
    Step(Icon::Edit, "app.howTts1", "app.howTts1Detail"),
    Step(Icon::Filter, "app.howTts2", "app.howTts2Detail"),
    Step(Icon::Translate, "app.howTts3", "app.howTts3Detail"),
    Step(Icon::AudioLines, "app.howTts4", "app.howTts4Detail"),
];
const MODELS: &[Model] = &[
    Model("Phonon 40m", "app.howPhonon", "app.howOnCpu"),
    Model("Gradium", "app.howVoices", "app.howOnDevice"),
    Model(
        "Firefox Translations",
        "app.howTranslator",
        "app.howDownloadOnce",
    ),
];

pub struct HowTtsPage {
    form: Form,
}
impl HowTtsPage {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            form: Form::new(ITEMS),
        }
    }
    pub fn reveal(&mut self, anchor: HowTtsAnchor, w: &mut Window, cx: &mut Context<Self>) {
        self.form
            .targets
            .reveal(Anchor::HowTts(anchor), w, cx, |p| &mut p.form.targets)
    }
}
impl Render for HowTtsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use HowTtsAnchor::*;
        self.form.content([
            self.form.section(
                "app.howSteps",
                vec![(Anchor::HowTts(Steps), steps(STEPS, cx))],
                cx,
            ),
            self.form.section(
                "app.howModels",
                vec![
                    (Anchor::HowTts(Models), models(MODELS, cx)),
                    (Anchor::HowTts(Models), note("app.howPrivacy", cx)),
                ],
                cx,
            ),
        ])
    }
}
