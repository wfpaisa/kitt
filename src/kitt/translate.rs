use anyhow::{Context, Result};
use fxtranslate::{cache::Cache, engine::Engine};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    time::Instant,
};
use whatlang::Lang;

pub const TARGETS: &[(&str, &str)] = &[
    ("es", "Español"),
    ("en", "English"),
    ("fr", "Français"),
    ("de", "Deutsch"),
    ("it", "Italiano"),
    ("pt", "Português"),
];
const SOURCES: &[(Lang, &str)] = &[
    (Lang::Spa, "es"),
    (Lang::Eng, "en"),
    (Lang::Fra, "fr"),
    (Lang::Deu, "de"),
    (Lang::Ita, "it"),
    (Lang::Por, "pt"),
    (Lang::Nld, "nl"),
    (Lang::Pol, "pl"),
    (Lang::Rus, "ru"),
    (Lang::Ukr, "uk"),
    (Lang::Cat, "ca"),
    (Lang::Jpn, "ja"),
    (Lang::Cmn, "zh"),
    (Lang::Kor, "ko"),
];

pub fn valid_target(target: &str) -> bool {
    TARGETS.iter().any(|(code, _)| *code == target)
}

pub fn detect(text: &str, target: &str) -> Option<String> {
    let sample: String = text
        .chars()
        .take(1400)
        .scan(0, |letters, ch| {
            *letters += usize::from(ch.is_alphabetic());
            (*letters <= 1000).then_some(ch)
        })
        .collect();
    let letters = sample.chars().filter(|c| c.is_alphabetic()).count();
    if letters < 10 {
        return None;
    }
    // Solo entre los idiomas con traductor: así el español nunca sale como inglés o francés
    // (medido con 300 frases de noticias), y basta una confianza baja para los demás.
    let langs = SOURCES.iter().map(|(lang, _)| *lang).collect();
    let info = whatlang::Detector::with_allowlist(langs).detect(&sample)?;
    let code = SOURCES.iter().find(|(lang, _)| *lang == info.lang())?.1;
    if code == target {
        return None;
    }
    // Español, portugués, catalán e italiano se confunden entre sí incluso con confianza alta:
    // entre ellos solo se traduce un texto largo y sin dudas.
    let close = |c: &str| matches!(c, "es" | "pt" | "ca" | "it");
    let sure = if close(code) && close(target) {
        letters >= 160 && info.confidence() >= 0.9 && info.is_reliable()
    } else {
        info.confidence() >= 0.3
    };
    sure.then(|| code.into())
}

/// Conserva abreviaturas, iniciales y decimales antes de pasar una frase al traductor.
pub fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, c) in text.char_indices() {
        let end = i + c.len_utf8();
        let boundary = matches!(c, '。' | '！' | '？' | '\n')
            || (matches!(c, '.' | '!' | '?') && text[end..].starts_with(char::is_whitespace));
        if !boundary {
            continue;
        }
        if c == '.' {
            let word = text[..end].split_whitespace().next_back().unwrap_or("");
            let lower = word.to_lowercase();
            if matches!(
                lower.as_str(),
                "dr."
                    | "dra."
                    | "sr."
                    | "sra."
                    | "srta."
                    | "prof."
                    | "mr."
                    | "mrs."
                    | "ms."
                    | "st."
                    | "vs."
                    | "etc."
                    | "p.ej."
                    | "e.g."
                    | "i.e."
                    | "mme."
                    | "m."
            ) || word.trim_end_matches('.').chars().count() == 1
            {
                continue;
            }
        }
        let part = text[start..end].trim();
        if !part.is_empty() {
            out.push(part);
        }
        start = end;
    }
    let rest = text[start..].trim();
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

struct SentenceSegmenter;
impl fxtranslate::segment::Segmenter for SentenceSegmenter {
    fn sentences(&self, text: &str) -> Vec<fxtranslate::segment::Span> {
        sentences(text)
            .into_iter()
            .map(|part| {
                let start = part.as_ptr() as usize - text.as_ptr() as usize;
                fxtranslate::segment::Span {
                    start,
                    end: start + part.len(),
                }
            })
            .collect()
    }
}

fn route<'a>(src: &'a str, trg: &'a str) -> Result<Vec<(&'a str, &'a str)>> {
    anyhow::ensure!(
        SOURCES.iter().any(|(_, c)| *c == src) && valid_target(trg),
        "No hay traductor de {src} a {trg}"
    );
    Ok(if src == trg {
        vec![]
    } else if src == "en" || trg == "en" {
        vec![(src, trg)]
    } else {
        vec![(src, "en"), ("en", trg)]
    })
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Idle,
    Downloading,
    Ready,
    Error(String),
}

struct Job {
    src: String,
    trg: String,
    text: Option<String>,
    reply: Option<mpsc::Sender<Result<String>>>,
}

pub struct Translator {
    root: PathBuf,
    worker: Mutex<Option<mpsc::Sender<Job>>>,
    state: Arc<Mutex<State>>,
    downloading: Mutex<HashSet<String>>,
    download_lock: Mutex<()>,
}
impl Translator {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            worker: Default::default(),
            state: Default::default(),
            downloading: Default::default(),
            download_lock: Mutex::new(()),
        }
    }
    fn cache(&self) -> Cache {
        Cache::with_root(&self.root)
    }
    pub fn state(&self) -> State {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    fn set_state(&self, state: State) {
        *self.state.lock().unwrap_or_else(|e| e.into_inner()) = state;
    }
    pub fn error(&self, error: &anyhow::Error) {
        tracing::warn!(%error, "No se pudo traducir; se lee el texto original");
        self.set_state(State::Error(format!("{error:#}")));
    }
    pub fn cached(&self, src: &str, trg: &str) -> bool {
        route(src, trg).is_ok_and(|pairs| {
            pairs
                .iter()
                .all(|(s, t)| self.cache().cached_model(s, t).is_some())
        })
    }
    pub fn inventory(&self) -> Result<(Vec<String>, u64)> {
        let pairs = self.cache().list_cached().map_err(anyhow::Error::msg)?;
        let complete: Vec<_> = pairs
            .iter()
            .filter(|p| {
                p.name
                    .split_once('-')
                    .is_some_and(|(s, t)| self.cache().cached_model(s, t).is_some())
            })
            .collect();
        Ok((
            complete.iter().map(|p| p.name.to_string()).collect(),
            complete.iter().map(|p| p.bytes).sum(),
        ))
    }
    fn engine<'a>(
        root: &std::path::Path,
        engines: &'a mut HashMap<String, Engine>,
        src: &str,
        trg: &str,
    ) -> Result<&'a Engine> {
        let key = format!("{src}-{trg}");
        if !engines.contains_key(&key) {
            let files = Cache::with_root(root)
                .cached_model(src, trg)
                .with_context(|| format!("Falta descargar el traductor de {src} a {trg}"))?;
            let started = Instant::now();
            let mut engine = Engine::load(&files.model, &files.src_vocab, &files.trg_vocab)
                .map_err(anyhow::Error::msg)
                .context("No se pudo cargar el traductor")?;
            if let Some(lex) = files.lex {
                engine = engine.with_shortlist_bytes(&std::fs::read(lex)?);
            }
            tracing::info!(par = %key, milisegundos = started.elapsed().as_secs_f64() * 1000.0, "Traductor cargado");
            engines.insert(key.clone(), engine);
        }
        Ok(&engines[&key])
    }
    fn submit(&self, job: Job) -> Result<()> {
        let mut worker = self.worker.lock().unwrap_or_else(|e| e.into_inner());
        if worker.is_none() {
            let (tx, rx) = mpsc::channel::<Job>();
            let root = self.root.clone();
            let state = self.state.clone();
            // Engine no implementa Send: se crea, usa y destruye en este único hilo.
            std::thread::Builder::new()
                .name("kitt-traductor".into())
                .spawn(move || {
                    let mut engines = HashMap::new();
                    for job in rx {
                        let started = Instant::now();
                        let result = (|| -> Result<String> {
                            let mut text = job.text.clone().unwrap_or_default();
                            for (s, t) in route(&job.src, &job.trg)? {
                                let engine = Self::engine(&root, &mut engines, s, t)?;
                                if job.text.is_some() {
                                    // Se corrige cada tramo, también antes del segundo motor del pivote.
                                    text =
                                        fix(&engine.translate_segmented(&text, &SentenceSegmenter));
                                    anyhow::ensure!(
                                        !text.trim().is_empty(),
                                        "El traductor devolvió un texto vacío"
                                    );
                                }
                            }
                            Ok(text)
                        })();
                        if job.text.is_some() {
                            tracing::info!(
                                origen = job.src,
                                destino = job.trg,
                                milisegundos = started.elapsed().as_secs_f64() * 1000.0,
                                "Traducción terminada"
                            );
                        }
                        if let Some(reply) = job.reply {
                            let _ = reply.send(result);
                        } else if let Err(error) = result {
                            tracing::warn!(%error, "No se pudo precargar el traductor");
                            *state.lock().unwrap_or_else(|e| e.into_inner()) =
                                State::Error(format!("{error:#}"));
                        }
                    }
                })
                .context("No se pudo iniciar el traductor")?;
            *worker = Some(tx);
        }
        worker
            .as_ref()
            .context("El traductor no está disponible")?
            .send(job)
            .map_err(|_| anyhow::anyhow!("El hilo del traductor terminó"))
    }
    pub fn translate(&self, src: &str, trg: &str, sentence: &str) -> Result<String> {
        route(src, trg)?;
        let (tx, rx) = mpsc::channel();
        self.submit(Job {
            src: src.into(),
            trg: trg.into(),
            text: Some(sentence.into()),
            reply: Some(tx),
        })?;
        rx.recv().context("El hilo del traductor terminó")?
    }
    /// Traduce un texto completo, como el último dictado. Usa el idioma hablado si el
    /// traductor lo admite o lo detecta, y descarga el par que falte antes de traducir.
    pub fn translate_text(
        self: &Arc<Self>,
        spoken: &str,
        target: &str,
        text: &str,
    ) -> Result<String> {
        let src = if SOURCES.iter().any(|(_, code)| *code == spoken) {
            spoken.to_owned()
        } else {
            detect(text, "").context("No se pudo reconocer el idioma del texto")?
        };
        if src == target {
            return Ok(text.into());
        }
        route(&src, target)?;
        if !self.cached(&src, target) {
            if matches!(self.state(), State::Error(_)) {
                self.set_state(State::Idle);
            }
            self.download(&src, target);
            let started = Instant::now();
            while !self.cached(&src, target) {
                if let State::Error(error) = self.state() {
                    anyhow::bail!(error);
                }
                anyhow::ensure!(
                    started.elapsed() < std::time::Duration::from_secs(180),
                    "El traductor tardó demasiado en descargarse"
                );
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        }
        self.translate(&src, target, text)
    }
    pub fn preload(&self, target: &str) {
        if target == "en" || !self.cached("en", target) {
            return;
        }
        if let Err(error) = self.submit(Job {
            src: "en".into(),
            trg: target.into(),
            text: None,
            reply: None,
        }) {
            self.error(&error);
        }
    }
    fn ensure_pairs(
        &self,
        fetch: &dyn fxtranslate::fetch::Fetch,
        pairs: &[(String, String)],
    ) -> Result<()> {
        let missing: Vec<_> = pairs
            .iter()
            .filter(|(s, t)| self.cache().cached_model(s, t).is_none())
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        // Se usa exclusivamente el catálogo de producción de Firefox.
        let url = format!(
            "{}/v1/buckets/main/collections/{}/records",
            fxtranslate::remote::PROD_ENDPOINT,
            fxtranslate::remote::COLLECTION
        );
        let body = fetch
            .get(&url)
            .map_err(anyhow::Error::msg)
            .context("No se pudo descargar el traductor")?;
        let records = fxtranslate::remote::parse_records(&String::from_utf8(body)?)
            .map_err(anyhow::Error::msg)
            .context("No se pudo descargar el traductor")?;
        for (s, t) in missing {
            anyhow::ensure!(
                fxtranslate::remote::pick(&records, "model", s, t).is_some(),
                "No hay traductor de {s} a {t}"
            );
            fxtranslate::cache::ensure_model(fetch, &self.cache(), &records, s, t)
                .map_err(anyhow::Error::msg)
                .context("No se pudo descargar el traductor")?;
        }
        Ok(())
    }
    pub fn download(self: &Arc<Self>, src: &str, trg: &str) {
        let pairs = match route(src, trg) {
            Ok(pairs) => pairs,
            Err(error) => {
                self.error(&error);
                return;
            }
        };
        let mut active = self.downloading.lock().unwrap_or_else(|e| e.into_inner());
        let missing: Vec<_> = pairs
            .into_iter()
            .filter(|(s, t)| self.cache().cached_model(s, t).is_none())
            .filter(|(s, t)| active.insert(format!("{s}-{t}")))
            .map(|(s, t)| (s.to_owned(), t.to_owned()))
            .collect();
        if missing.is_empty() {
            return;
        }
        self.set_state(State::Downloading);
        let this = self.clone();
        std::thread::spawn(move || {
            let _serial = this.download_lock.lock().unwrap_or_else(|e| e.into_inner());
            // Solo se envían los nombres de los pares a los servidores de Firefox.
            let result = this.ensure_pairs(&fxtranslate::fetch::NetworkFetch::new(), &missing);
            let mut active = this.downloading.lock().unwrap_or_else(|e| e.into_inner());
            for (s, t) in &missing {
                active.remove(&format!("{s}-{t}"));
            }
            match result {
                Ok(()) if active.is_empty() => {
                    if !matches!(this.state(), State::Error(_)) {
                        this.set_state(State::Ready);
                    }
                }
                Ok(()) => {}
                Err(error) => this.error(&error),
            }
        });
    }
}

// fxtranslate 0.5.0 deja los bytes sueltos como <0xC3><0x89>: se juntan y se decodifican.
#[allow(clippy::collapsible_if)] // Se conserva la corrección probada de fxtranslate 0.5.0.
fn fix(s: &str) -> String {
    let mut out = String::new();
    let mut bytes = Vec::new();
    let mut rest = s;
    while let Some(ch) = rest.chars().next() {
        if rest.len() >= 6 && rest.starts_with("<0x") && rest.as_bytes()[5] == b'>' {
            if let Ok(b) = u8::from_str_radix(&rest[3..5], 16) {
                bytes.push(b);
                rest = &rest[6..];
                continue;
            }
        }
        if !bytes.is_empty() {
            out.push_str(&String::from_utf8_lossy(&bytes));
            bytes.clear();
        }
        out.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    out.push_str(&String::from_utf8_lossy(&bytes));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    struct EmptyCatalog;
    impl fxtranslate::fetch::Fetch for EmptyCatalog {
        fn get(&self, url: &str) -> std::result::Result<Vec<u8>, String> {
            assert!(url.starts_with("https://firefox.settings.services.mozilla.com/"));
            Ok(br#"{"data":[]}"#.to_vec())
        }
        fn get_to(
            &self,
            _: &str,
            _: u64,
            _: &mut dyn fxtranslate::fetch::Sink,
            _: &mut dyn FnMut(u64, Option<u64>),
        ) -> std::result::Result<fxtranslate::fetch::DownloadOutcome, fxtranslate::fetch::FetchError>
        {
            panic!("Un catálogo vacío no debe descargar archivos");
        }
    }
    #[test]
    fn par_ausente_y_rutas_sin_red() -> Result<()> {
        assert_eq!(route("fr", "es")?, [("fr", "en"), ("en", "es")]);
        assert_eq!(route("en", "es")?, [("en", "es")]);
        assert!(route("xx", "es").is_err());
        let directory = tempfile::tempdir()?;
        let translator = Translator::new(directory.path().into());
        assert!(!translator.cached("en", "es"));
        let error = translator
            .ensure_pairs(&EmptyCatalog, &[("en".into(), "es".into())])
            .unwrap_err();
        assert_eq!(error.to_string(), "No hay traductor de en a es");
        translator.error(&error);
        assert_eq!(translator.state(), State::Error(error.to_string()));
        assert!(translator.translate("en", "es", "Hello world").is_err());
        Ok(())
    }

    #[test]
    fn corrige_bytes() {
        assert_eq!(fix("<0xC3><0x89>l"), "Él");
        assert_eq!(fix("<0xC2><0xA3>5"), "£5");
        assert_eq!(
            fix("Texto normal con tildes: árbol."),
            "Texto normal con tildes: árbol."
        );
    }
    #[test]
    fn detecta_sin_confundir_espanol() {
        for text in [
            "Hola",
            "Hola, ¿cómo estás?",
            "Gracias por todo.",
            "La casa es muy bonita.",
            "El gato duerme en la cama.",
            "No sé qué decir.",
            "Vamos a la playa mañana.",
            "Abre la configuración.",
            "Me encanta esta canción.",
            "Está lloviendo otra vez.",
            "Tengo que ir al médico.",
            "Selecciona un texto y pulsa el atajo.",
            "Buenos días a todos.",
            "El tiempo es agradable hoy y vamos a dar un paseo.",
            "Este es el texto que quiero escuchar en español.",
            "Puedes compartir la pantalla para ver el problema.",
            "La casa de mi amigo está cerca de la estación.",
            "Gracias por tu ayuda, nos vemos la próxima semana.",
            "Todos los días salgo temprano para llegar al trabajo.",
            "Selecciona una voz y pulsa el botón para escucharla.",
            "Esta mañana preparé café y tostadas para desayunar.",
            "No olvides guardar los cambios antes de cerrar.",
            "Para continuar debes abrir el menú de configuración.",
            "Esta es una prueba para leer un texto en español.",
            "Quiero escuchar el texto seleccionado con la voz que elegí.",
            "El sistema permite seleccionar cualquier texto y escucharlo en voz alta sin necesidad de abrir otra ventana.",
        ] {
            assert_eq!(detect(text, "es"), None, "{text}");
        }
        assert_eq!(
            detect(
                "The weather is beautiful today and we are going to the park.",
                "es"
            )
            .as_deref(),
            Some("en")
        );
        for text in [
            "The quick brown fox jumps over the lazy dog near the river bank.",
            "Please read this carefully before you start.",
            "Press the shortcut to read the selected text.",
        ] {
            assert_eq!(detect(text, "es").as_deref(), Some("en"), "{text}");
        }
        assert_eq!(
            detect(
                "Bonjour, je voudrais lire ce texte avec une voix naturelle.",
                "es"
            )
            .as_deref(),
            Some("fr")
        );
    }
    #[test]
    fn traduccion_real_sin_red() -> Result<()> {
        let translator = Translator::new(
            crate::kitt::paths::Paths::discover()?
                .data
                .join("traductor"),
        );
        if !translator.cached("en", "es") || !translator.cached("fr", "es") {
            eprintln!("Se omite la prueba real: faltan los modelos locales en-es o fr-en");
            return Ok(());
        }
        let directory = tempfile::tempdir()?;
        for pair in ["en-es", "fr-en"] {
            std::os::unix::fs::symlink(translator.root.join(pair), directory.path().join(pair))?;
        }
        let translator = Translator::new(directory.path().into());
        translator.preload("es");
        for (src, text) in [
            ("en", "The weather is beautiful today."),
            ("fr", "Il fait beau aujourd'hui."),
        ] {
            let out = translator.translate(src, "es", text)?;
            assert!(!out.contains("<0x"), "{out}");
            assert!(!out.is_empty() && out != text, "{out}");
        }

        // Tras retirar las rutas de esta caché temporal, los motores siguen en memoria.
        for pair in ["en-es", "fr-en"] {
            std::fs::remove_file(directory.path().join(pair))?;
        }
        assert!(
            !translator
                .translate("fr", "es", "Il fait beau aujourd'hui.")?
                .is_empty()
        );
        Ok(())
    }
}
