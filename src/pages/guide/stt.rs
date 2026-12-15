//! Cómo funciona Voz a texto.
use super::*;

destinations! {
    HowStt, HowSttAnchor,
    "app.howSteps" => {
        Steps => ("app.howSteps", None, "app.howSttKeywords"),
    }
    "app.howModels" => {
        Models => ("app.howModels", None, "app.howSttKeywords"),
    }
}

const STEPS: &[Step] = &[
    Step(Icon::Microphone, "app.howStt1", "app.howStt1Detail"),
    Step(Icon::AudioLines, "app.howStt2", "app.howStt2Detail"),
    Step(Icon::Tick, "app.howStt3", "app.howStt3Detail"),
    Step(Icon::Edit, "app.howStt4", "app.howStt4Detail"),
];
const MODELS: &[Model] = &[
    Model(
        "Cohere Transcribe 2 Nano",
        "app.howCohere",
        "app.howCpuOrGpu",
    ),
    Model(
        "Firefox Translations",
        "app.howTranslatorStt",
        "app.howDownloadOnce",
    ),
];

pub struct HowSttPage {
    form: Form,
}
impl HowSttPage {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            form: Form::new(ITEMS),
        }
    }
    pub fn reveal(&mut self, anchor: HowSttAnchor, w: &mut Window, cx: &mut Context<Self>) {
        self.form
            .targets
            .reveal(Anchor::HowStt(anchor), w, cx, |p| &mut p.form.targets)
    }
}
impl Render for HowSttPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use HowSttAnchor::*;
        self.form.content([
            self.form.section(
                "app.howSteps",
                vec![(Anchor::HowStt(Steps), steps(STEPS, cx))],
                cx,
            ),
            self.form.section(
                "app.howModels",
                vec![
                    (Anchor::HowStt(Models), models(MODELS, cx)),
                    (Anchor::HowStt(Models), note("app.howPrivacy", cx)),
                ],
                cx,
            ),
        ])
    }
}
