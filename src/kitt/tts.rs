use crate::kitt::{
    history::History,
    player::{Player, Resampler},
    settings::{Settings, Shared},
};
use anyhow::{Context, Result};
use ptts::{
    checkpoint::{Checkpoint, ResolveOptions},
    preprocess::Normalize,
    synth::{DeviceKind, Quant, Session, SpeechOptions, Synth},
};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub use crate::kitt::voices::VoiceAction;
pub enum Command {
    Hablar(String, Instant, u64, Option<String>, bool, bool),
    Voice(VoiceAction),
    Reproducir(PathBuf, u64),
}
#[derive(Clone, Debug)]
pub enum Status {
    Cargando,
    Listo,
    Hablando,
    Pausa,
    Error(String),
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    pub text: String,
    pub ranges: Vec<std::ops::Range<usize>>,
    pub current: usize,
    pub progress: u16,
    pub elapsed_tenths: u64,
    pub source_ms: u64,
    pub duration_ms: Option<u64>,
    pub generation: u64,
}
#[derive(Default)]
struct Reader {
    view: Reading,
    generation: u64,
    pushed: usize,
    spans: Vec<(usize, usize, Option<usize>)>,
    seek: Option<usize>,
}
/// Cambia en el texto mostrado la parte `index` por su traducción y corre los rangos que siguen.
fn replace_part(view: &mut Reading, index: usize, new: &str) {
    let Some(range) = view.ranges.get(index).cloned() else {
        return;
    };
    if view.text.get(range.clone()).is_none() {
        return;
    }
    view.text.replace_range(range.clone(), new);
    let end = range.start + new.len();
    view.ranges[index] = range.start..end;
    for later in &mut view.ranges[index + 1..] {
        *later = later.start + end - range.end..later.end + end - range.end;
    }
}
/// La ventanita y el historial muestran la traducción de cada parte apenas llega.
fn show_translation(
    reader: &Mutex<Reader>,
    generation: u64,
    index: usize,
    translated: &str,
    recording: Option<&crate::kitt::history::Recording>,
) {
    let mut r = reader.lock().unwrap_or_else(|e| e.into_inner());
    if r.generation != generation {
        return;
    }
    replace_part(&mut r.view, index, translated.trim());
    if let Some(recording) = recording {
        recording.reader_text(r.view.text.clone(), r.view.ranges.clone());
    }
}
impl Reader {
    fn snapshot(&mut self, player: &Player) -> Reading {
        if let Some(queued) = player.queued(self.generation) {
            let heard = self.pushed.saturating_sub(queued);
            self.view.generation = self.generation;
            // La duración solo se conoce al cerrar el último tramo de audio.
            self.view.duration_ms = self.spans.last().and_then(|&(index, _, end)| {
                let samples = end?;
                (index + 1 == self.view.ranges.len() && self.spans.first()?.0 == 0)
                    .then(|| samples as u64 * 1000 / u64::from(player.rate()))
            });
            self.view.source_ms = heard as u64 * 1000 / u64::from(player.rate());
            if let Some(&(index, start, end)) = self
                .spans
                .iter()
                .rev()
                .find(|(_, start, _)| *start <= heard)
            {
                self.view.current = index;
                let range = &self.view.ranges[index];
                let before: usize = self.view.ranges[..index]
                    .iter()
                    .map(|r| self.view.text[r.clone()].chars().count())
                    .sum();
                let total: usize = self
                    .view
                    .ranges
                    .iter()
                    .map(|r| self.view.text[r.clone()].chars().count())
                    .sum();
                let count = self.view.text[range.clone()].chars().count();
                let end = end.unwrap_or(self.pushed);
                let fraction = (heard.saturating_sub(start) as f64
                    / end.saturating_sub(start).max(1) as f64)
                    .clamp(0.0, 1.0);
                let value = ((before as f64 + count as f64 * fraction) / total.max(1) as f64
                    * 1000.0) as u16;
                self.view.progress = self.view.progress.max(value);
            }
            self.view.elapsed_tenths = player.elapsed_tenths(self.generation);
        }
        self.view.clone()
    }
}
pub(crate) fn phrase_ranges(text: &str) -> Vec<std::ops::Range<usize>> {
    speech_parts(text)
        .into_iter()
        .flat_map(sentences)
        .filter(|s| !s.is_empty())
        .map(|part| {
            let start = part.as_ptr() as usize - text.as_ptr() as usize;
            start..start + part.len()
        })
        .collect()
}
pub fn phrase_at(text: &str, ranges: &[std::ops::Range<usize>], position: f32) -> usize {
    let counts: Vec<usize> = ranges
        .iter()
        .map(|r| text[r.clone()].chars().count())
        .collect();
    let total: usize = counts.iter().sum();
    let target = (total as f64 * f64::from(position.clamp(0.0, 1.0))) as usize;
    let mut end = 0;
    counts
        .iter()
        .position(|count| {
            end += count;
            target < end
        })
        .unwrap_or(ranges.len().saturating_sub(1))
}
pub struct Engine {
    dictation: Mutex<super::dictation::Session>,
    reader: Arc<Mutex<Reader>>,
    tx: Sender<Command>,
    shared: Shared,
    status: Arc<Mutex<Status>>,
    player: Player,
    worker: JoinHandle<()>,
    loader: JoinHandle<()>,
    reload: Sender<Settings>,
    requested_quant: Mutex<String>,
    force_next: AtomicBool,
    stop: Arc<AtomicBool>,
}
pub fn load(settings: &Settings) -> Result<Synth> {
    crate::kitt::normalize::warm_up();
    let quant = if settings.quant == "q4k" {
        Quant::Q4k
    } else {
        Quant::Q80
    };
    let voices = crate::kitt::voices::list(
        std::path::Path::new(&settings.voices_dir),
        &crate::kitt::paths::Paths::discover()?.voices,
    )?;
    let voice_file = voices
        .iter()
        .find(|v| v.name == settings.voice_name)
        .map(|v| v.path.clone())
        .unwrap_or_else(|| settings.voice_file.clone().into());
    let checkpoint = Checkpoint::resolve(
        &settings.model_dir,
        ResolveOptions {
            quant,
            weights: None,
        },
    )
    .with_context(|| format!("No se pudo abrir el modelo en {}", settings.model_dir))?;
    checkpoint
        .builder(Normalize::OFF)
        .device(DeviceKind::Cpu)
        .condition(
            "duration_delta",
            speed_condition(settings.speed).to_string(),
        )
        .temperature(settings.variation)
        .add_voice(&settings.voice_name, voice_file)
        .build()
        .with_context(|| {
            format!(
                "No se pudo cargar el modelo {} con la voz {}",
                settings.model_dir, settings.voice_file
            )
        })
}
/// Velocidad de la app (-5…5, como en Gradium Studio) → condición `duration_delta`
/// del modelo. ±5 equivale a ±0,3, el extremo que aún suena natural.
fn speed_condition(speed: f32) -> f32 {
    -speed * 0.06
}

impl Engine {
    pub fn start(shared: Shared, player: Player, audios: PathBuf) -> Result<Self> {
        let settings = shared.get();
        player.set_playback_rate(settings.playback_rate);
        if settings.translate {
            shared.translator.preload(&settings.translate_to);
        }
        let worker_shared = shared.clone();
        let (tx, rx) = mpsc::channel();
        let status = Arc::new(Mutex::new(Status::Cargando));
        let stop = Arc::new(AtomicBool::new(false));
        let (reload, reload_settings) = mpsc::channel::<Settings>();
        let (reload_tx, reload_rx) = mpsc::channel();
        let loader_stop = stop.clone();
        let loader = thread::Builder::new()
            .name("kitt-recarga".into())
            .spawn(move || {
                while !loader_stop.load(Ordering::Acquire) {
                    let mut settings = match reload_settings.recv_timeout(Duration::from_millis(50))
                    {
                        Ok(settings) => settings,
                        Err(mpsc::RecvTimeoutError::Timeout) => continue,
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    };
                    {
                        while let Ok(newer) = reload_settings.try_recv() {
                            settings = newer;
                        }
                        let quant = settings.quant.clone();
                        let result = Prepared::load(&settings);
                        if reload_tx.send((quant, result)).is_err() {
                            break;
                        }
                    }
                }
            })
            .context("No se pudo iniciar el hilo de recarga")?;
        let requested_quant = Mutex::new(settings.quant.clone());
        let (s, p, shutdown) = (status.clone(), player.clone(), stop.clone());
        let reader = Arc::new(Mutex::new(Reader::default()));
        let worker_reader = reader.clone();
        let worker = thread::Builder::new()
            .name("kitt-motor".into())
            .spawn(move || {
                // Con `release_phonon`, Phonon se carga con la primera lectura
                // y se libera tras PHONON_IDLE sin uso; si no, carga ya y queda.
                let history = History::start_protected(
                    audios,
                    worker_shared.history_active.clone(),
                )
                .inspect_err(
                    |error| tracing::warn!(%error, "No se pudo iniciar el guardado de audios"),
                )
                .ok();
                let mut prepared = None;
                if worker_shared.get().release_phonon {
                    set_status(&s, Status::Listo);
                } else {
                    ensure_loaded(&mut prepared, &worker_shared, &s);
                }
                run(
                    prepared,
                    rx,
                    &p,
                    &s,
                    &shutdown,
                    history.as_ref(),
                    &worker_shared,
                    reload_rx,
                    &worker_reader,
                );
                if let Some(history) = history {
                    history.shutdown();
                }
            })
            .context("No se pudo iniciar el hilo del motor")?;
        Ok(Self {
            dictation: Mutex::default(),
            reader,
            shared,
            tx,
            status,
            player,
            worker,
            loader,
            reload,
            requested_quant,
            force_next: AtomicBool::new(false),
            stop,
        })
    }
    pub fn reading(&self) -> Reading {
        self.reader
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .snapshot(&self.player)
    }
    pub fn seek(&self, index: usize) {
        self.reader.lock().unwrap_or_else(|e| e.into_inner()).seek = Some(index);
    }
    pub fn configure(&self, settings: &Settings) {
        self.player.set_playback_rate(settings.playback_rate);
        let mut quant = self
            .requested_quant
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if *quant != settings.quant && self.reload.send(settings.clone()).is_ok() {
            *quant = settings.quant.clone();
        }
    }
    pub fn status(&self) -> Status {
        let status = self
            .status
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|_| Status::Error("Falló el estado del motor".into()));
        if self.busy() && self.player.is_paused() {
            Status::Pausa
        } else if self.busy() {
            Status::Hablando
        } else {
            status
        }
    }
    pub fn busy(&self) -> bool {
        self.player.is_playing()
    }
    pub fn speak(&self, text: String, started: Instant) -> Result<()> {
        let voice = self
            .force_next
            .swap(false, Ordering::Relaxed)
            .then(|| self.shared.get().voice_name);
        self.speak_using(text, started, voice)
    }
    pub fn reread(&self, text: String, started: Instant) -> Result<()> {
        self.speak_using(text, started, Some(self.shared.get().voice_name))
    }
    pub fn finish_dictation(&self) {
        // Leer termina el dictado en curso antes de empezar a hablar.
        match self
            .dictation
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .finish()
        {
            Ok(true) => tracing::info!("Dictado terminado para empezar a leer"),
            Ok(false) => {}
            Err(error) => tracing::warn!(%error, "No se pudo terminar el dictado"),
        }
    }
    fn speak_using(&self, text: String, started: Instant, voice: Option<String>) -> Result<()> {
        self.finish_dictation();
        let generation = {
            let mut access = self
                .shared
                .history_active
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let generation = self.player.begin(started);
            access.active = None;
            access.generation = generation;
            generation
        };
        *self.reader.lock().unwrap_or_else(|e| e.into_inner()) = Reader {
            generation,
            view: Reading {
                text: text.clone(),
                ranges: phrase_ranges(&text),
                ..Default::default()
            },
            ..Default::default()
        };
        if let Err(error) = self.tx.send(Command::Hablar(
            text, started, generation, voice, true, true,
        )) {
            self.player.finish(generation);
            return Err(error).context("El hilo del motor terminó");
        }
        Ok(())
    }
    pub fn action(&self, action: VoiceAction) -> Result<()> {
        if matches!(action, VoiceAction::Parar) {
            self.stop();
        } else if matches!(action, VoiceAction::Pausa) {
            self.toggle_pause();
        } else if matches!(action, VoiceAction::Sample(_) | VoiceAction::Preview(_)) {
            let translate = matches!(&action, VoiceAction::Preview(_));
            let (text, name) = match action {
                VoiceAction::Sample(name) => (
                    format!("Hola, soy {name}. Así sueno leyendo tus textos."),
                    name,
                ),
                VoiceAction::Preview(text) => (text, self.shared.get().voice_name),
                _ => return Ok(()),
            };
            let started = Instant::now();
            let generation = self.player.begin(started);
            {
                let mut access = self
                    .shared
                    .history_active
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                access.active = None;
                access.generation = generation;
            }
            if self
                .tx
                .send(Command::Hablar(
                    text,
                    started,
                    generation,
                    Some(name),
                    false,
                    translate,
                ))
                .is_err()
            {
                self.player.finish(generation);
                anyhow::bail!("El hilo del motor terminó");
            }
        } else {
            self.tx
                .send(Command::Voice(action))
                .context("El hilo del motor terminó")?;
        }
        Ok(())
    }
    pub fn copy_selection(&self) -> bool {
        self.shared.get().copy_selection
    }
    pub fn connect_dictation(&self, ui: super::bridge::UiHandle) {
        self.dictation.lock().unwrap_or_else(|e| e.into_inner()).ui = Some(ui);
    }
    pub fn dictating(&self) -> super::dictation::Capture {
        self.dictation
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .state()
    }
    pub async fn dictate(&self) -> Result<&'static str> {
        // Dictar corta la lectura: la voz se colaría en el micrófono.
        if self.busy() {
            self.stop();
        }
        let editor = if self.dictating() == super::dictation::Capture::Idle {
            match self.shared.focus.capture().await {
                Some(check) => super::shell_bridge::EditorTarget::focused()
                    .await
                    .map(|editor| (editor, check)),
                None => None,
            }
        } else {
            None
        };
        let paste = if editor.is_none()
            && self.dictating() == super::dictation::Capture::Idle
            && super::data_control::enabled()
        {
            Some(super::kwin::active().await)
        } else {
            None
        };
        self.dictation
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .toggle(&self.shared, editor, paste)
    }
    pub fn language(&self) -> crate::kitt::i18n::Language {
        self.shared.get().language
    }
    pub fn next_voice(&self) -> Result<Option<String>> {
        let settings = self.shared.get();
        let voices = self.shared.voices.lock().unwrap_or_else(|e| e.into_inner());
        let name = crate::kitt::voices::next(
            &crate::kitt::voices::favorites(&settings, &voices),
            &settings.voice_name,
        );
        if let Some(name) = &name {
            let path = voices
                .iter()
                .find(|v| &v.name == name)
                .map(|v| v.path.to_string_lossy().into_owned());
            self.shared.update(|s| {
                s.voice_name = name.clone();
                if let Some(path) = path {
                    s.voice_file = path;
                }
            })?;
            self.force_next.store(true, Ordering::Relaxed);
        } else {
            tracing::info!("No hay voces favoritas");
        }
        Ok(name)
    }
    pub fn replay(&self, path: PathBuf, started: Instant) -> Result<()> {
        let mut active = self
            .shared
            .history_active
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        anyhow::ensure!(path.is_file(), "La lectura ya no existe");
        active.replay(&path)?;
        self.finish_dictation();
        let generation = self.player.begin(started);
        active.generation = generation;
        if let Err(error) = self.tx.send(Command::Reproducir(path, generation)) {
            self.player.finish(generation);
            return Err(error).context("El hilo del motor terminó");
        }
        Ok(())
    }
    pub fn toggle_pause(&self) {
        if self.player.is_paused() {
            self.player.resume();
        } else if self.busy() {
            self.player.pause();
        }
    }
    pub fn stop(&self) {
        self.player.clear();
    }
    pub fn shutdown(self) {
        self.stop.store(true, Ordering::Release);
        self.stop();
        if self.loader.join().is_err() {
            tracing::error!("El hilo de recarga terminó de forma inesperada");
        }
        if self.worker.join().is_err() {
            tracing::error!("El hilo del motor terminó de forma inesperada");
        }
    }
}
fn set_status(status: &Mutex<Status>, value: Status) {
    if let Ok(mut status) = status.lock() {
        *status = value;
    }
}
// stream_with vuelve a acondicionar la voz y reservar la caché en cada llamada.
// Una sesión conserva ese trabajo, incluido el calentamiento, entre lecturas.
#[cfg(test)]
fn prepare_session(synth: &Synth, voice: &str) -> Result<Session> {
    Ok(synth.session(
        &SpeechOptions::default()
            .voice(voice)
            .max_tokens_per_chunk(50),
        1024,
    )?)
}

fn speech_parts(text: &str) -> Vec<&str> {
    let mut words = text.split_whitespace();
    let Some(seventh) = words.nth(6) else {
        return vec![text];
    };
    // max_tokens_per_chunk solo agrupa frases completas; no acorta una frase larga.
    // Se conserva todo el texto y se limita únicamente el primer tramo a seis palabras.
    let end = seventh.as_ptr() as usize - text.as_ptr() as usize;
    let first = &text[..end];
    let boundary = first
        .char_indices()
        .find(|(i, c)| {
            matches!(c, '.' | '!' | '?' | ',' | ';' | ':')
                && first[i + c.len_utf8()..].starts_with(char::is_whitespace)
        })
        .map_or(end, |(i, c)| i + c.len_utf8());
    vec![text[..boundary].trim_end(), text[boundary..].trim_start()]
}

/// Corta en frases (tras `.`, `!`, `?`, `;`, `:` o salto de línea); junta las muy cortas
/// con la siguiente para no trocear la entonación.
fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, c) in text.char_indices() {
        let end = i + c.len_utf8();
        let boundary = c == '\n'
            || (matches!(c, '.' | '!' | '?' | ';' | ':')
                && text[end..].starts_with(char::is_whitespace));
        if boundary && text[start..end].trim().chars().count() >= 30 {
            out.push(text[start..end].trim());
            start = end;
        }
    }
    let rest = text[start..].trim();
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

fn log_first_sound(player: &Player) {
    if let Some(elapsed) = player.first_sound() {
        tracing::info!(
            "primer sonido (estimado por cpal): {:.3} s",
            elapsed.as_secs_f64()
        );
    }
}

#[allow(clippy::too_many_arguments)]
/// Tiempo sin leer tras el que se libera Phonon (unos 600 MB de RAM).
const PHONON_IDLE: Duration = Duration::from_secs(15 * 60);

/// Carga Phonon si no está en memoria. El estado muestra la carga o el error.
fn ensure_loaded<'a>(
    prepared: &'a mut Option<Prepared>,
    shared: &Shared,
    status: &Mutex<Status>,
) -> Option<&'a mut Prepared> {
    if prepared.is_none() {
        let settings = shared.get();
        tracing::info!(ruta = %settings.model_dir, "Cargando Phonon en CPU");
        set_status(status, Status::Cargando);
        match Prepared::load(&settings) {
            Ok(model) => {
                tracing::info!("Phonon está listo");
                set_status(status, Status::Listo);
                *prepared = Some(model);
            }
            Err(error) => {
                tracing::error!(%error, "No se pudo preparar Phonon");
                set_status(status, Status::Error(format!("{error:#}")));
            }
        }
    }
    prepared.as_mut()
}

#[allow(clippy::too_many_arguments)]
fn run(
    mut prepared: Option<Prepared>,
    rx: Receiver<Command>,
    player: &Player,
    status: &Mutex<Status>,
    shutdown: &AtomicBool,
    history: Option<&History>,
    shared: &Shared,
    reload_rx: Receiver<(String, Result<Prepared>)>,
    reader: &Mutex<Reader>,
) {
    let mut pending = None;
    let mut previous = String::new();
    let mut last_use = Instant::now();
    while !shutdown.load(Ordering::Acquire) {
        log_first_sound(player);
        if let Ok((quant, result)) = reload_rx.try_recv() {
            if quant != shared.get().quant {
                continue;
            }
            match result {
                Ok(model) => {
                    prepared = Some(model);
                    last_use = Instant::now();
                    set_status(status, Status::Listo);
                    tracing::info!(%quant, "Motor de Phonon actualizado");
                }
                Err(error) => {
                    tracing::warn!(%error, "No se pudo cambiar la cuantización");
                    *shared
                        .voice_message
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) = Some(format!("{error:#}"));
                }
            }
        }
        // recv_timeout despierta inmediatamente al llegar una orden o un trozo de PCM.
        let command = pending
            .take()
            .or_else(|| rx.recv_timeout(Duration::from_millis(5)).ok());
        let (text, started, generation, sample_voice, save, translate) = match command {
            Some(Command::Hablar(text, started, generation, voice, save, translate)) => {
                (text, started, generation, voice, save, translate)
            }
            Some(Command::Voice(action)) => {
                last_use = Instant::now();
                if let Some(model) = ensure_loaded(&mut prepared, shared, status) {
                    let result = model.manage_voice(action, shared);
                    if let Err(error) = result {
                        tracing::warn!(%error, "No se pudo modificar la voz");
                        *shared
                            .voice_message
                            .lock()
                            .unwrap_or_else(|e| e.into_inner()) = Some(format!("{error:#}"));
                    }
                } else {
                    *shared
                        .voice_message
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) =
                        Some("Phonon no está disponible para validar la voz".into());
                }
                continue;
            }
            Some(Command::Reproducir(path, generation)) => {
                let archive = crate::kitt::history::reader_archive(&path);
                let text = archive.as_ref().map_or_else(
                    || std::fs::read_to_string(path.with_extension("txt")).unwrap_or_default(),
                    |a| a.text.clone(),
                );
                let ranges = archive
                    .as_ref()
                    .map_or_else(|| phrase_ranges(&text), |a| a.ranges.clone());
                let current = if archive.is_some() { 0 } else { usize::MAX };
                *reader.lock().unwrap_or_else(|e| e.into_inner()) = Reader {
                    generation,
                    view: Reading {
                        text: text.clone(),
                        ranges,
                        current,
                        ..Default::default()
                    },
                    spans: archive.map_or_else(Vec::new, |a| {
                        a.spans
                            .into_iter()
                            .map(|(i, start, end)| {
                                (
                                    i,
                                    start * player.rate() as usize / 24000,
                                    Some(end * player.rate() as usize / 24000),
                                )
                            })
                            .collect()
                    }),
                    ..Default::default()
                };
                if let Err(error) =
                    replay_wav_controlled(&path, player, generation, shutdown, Some(reader))
                {
                    tracing::warn!(%error, "No se pudo reproducir la última lectura");
                }
                player.finish(generation);
                while player.current(generation)
                    && (player.is_playing()
                        || reader
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .seek
                            .is_some())
                    && !shutdown.load(Ordering::Acquire)
                {
                    if reader
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .seek
                        .is_some()
                    {
                        player.truncate(generation, player.queued(generation).unwrap_or(0));
                        player.continue_generation(generation);
                        pending = Some(Command::Hablar(
                            text.clone(),
                            Instant::now(),
                            generation,
                            Some(shared.get().voice_name),
                            false,
                            false,
                        ));
                        break;
                    }
                    if let Ok(command) = rx.try_recv() {
                        pending = Some(command);
                        break;
                    }
                    thread::sleep(Duration::from_millis(5));
                }
                continue;
            }
            None => {
                if player.is_playing() {
                    last_use = Instant::now();
                } else if prepared.is_some() && last_use.elapsed() >= PHONON_IDLE {
                    // Leer los ajustes solo aquí: este bucle gira cada 5 ms.
                    last_use = Instant::now();
                    if !shared.get().release_phonon {
                        continue;
                    }
                    prepared = None;
                    // Devolver al sistema la memoria que el modelo dejó libre.
                    unsafe { libc::malloc_trim(0) };
                    tracing::info!("Phonon liberado tras 15 minutos sin leer");
                }
                continue;
            }
        };
        last_use = Instant::now();
        let Some(model) = ensure_loaded(&mut prepared, shared, status) else {
            player.finish(generation);
            continue;
        };
        if !player.current(generation) {
            continue;
        }
        let settings = shared.get();
        let mut source = (translate && settings.translate)
            .then(|| crate::kitt::translate::detect(&text, &settings.translate_to))
            .flatten();
        if let Some(src) = &source
            && !shared.translator.cached(src, &settings.translate_to)
        {
            shared.translator.download(src, &settings.translate_to);
            source = None;
        }
        // Solo la prueba de Lectura publica su salida, nunca una selección externa.
        let preview = translate && sample_voice.is_some() && !save && source.is_some();
        if preview {
            *shared.preview.lock().unwrap_or_else(|e| e.into_inner()) =
                crate::kitt::settings::Preview {
                    input: text.clone(),
                    target: settings.translate_to.clone(),
                    ..Default::default()
                };
        }
        let voice = sample_voice.unwrap_or_else(|| {
            if settings.random_favorite {
                let voices = shared.voices.lock().unwrap_or_else(|e| e.into_inner());
                crate::kitt::voices::random(
                    &crate::kitt::voices::favorites(&settings, &voices),
                    &previous,
                    crate::kitt::voices::entropy(),
                )
                .unwrap_or_else(|| settings.voice_name.clone())
            } else {
                settings.voice_name.clone()
            }
        });
        if save {
            previous = voice.clone();
        }
        if let Err(error) = model.session(&voice, &settings, shared) {
            {
                tracing::warn!(%error, voz = voice, "No se pudo preparar la voz");
                *shared
                    .voice_message
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = Some(format!("{error:#}"));
                player.finish(generation);
                continue;
            }
        }
        let recording = recording(
            history,
            &text,
            save,
            settings.history_retention,
            &voice,
            generation,
        );
        let mut first = true;
        let mut failed = false;
        // Cambiar de voz en plena lectura (atajo «Siguiente favorita» o «Usar»): la frase que
        // suena termina con su voz y las siguientes se generan de nuevo con la nueva.
        let mut voice_changes = shared.subscribe();
        voice_changes.mark_unchanged();
        let mut chosen = settings.voice_name.clone();
        let mut voice = voice;
        // Se fijan los rangos antes de sintetizar; la traducción conserva los rangos del original.
        let translating = source.is_some();
        let display = if source.is_some() {
            text.clone()
        } else {
            crate::kitt::normalize::configured(&text, &settings)
        };
        let ranges = if source.is_some() {
            crate::kitt::translate::sentences(&display)
                .iter()
                .map(|part| {
                    let start = part.as_ptr() as usize - display.as_ptr() as usize;
                    start..start + part.len()
                })
                .collect()
        } else {
            phrase_ranges(&display)
        };
        let plan: Vec<String> = ranges
            .iter()
            .map(|r| display[r.clone()].to_owned())
            .collect();
        if !player.current(generation) {
            continue;
        }
        let mut reader_state = reader.lock().unwrap_or_else(|e| e.into_inner());
        let seek = if reader_state.generation == generation {
            reader_state.seek.take()
        } else {
            None
        };
        *reader_state = Reader {
            seek,
            view: Reading {
                text: display,
                ranges,
                ..Default::default()
            },
            generation,
            ..Default::default()
        };
        if let Some(recording) = recording.as_ref() {
            recording.reader(
                reader_state.view.text.clone(),
                reader_state.view.ranges.clone(),
            );
        }
        let follow_voice = save || reader_state.seek.is_some();
        drop(reader_state);
        let mut queue: std::collections::VecDeque<(usize, String, bool)> = plan
            .iter()
            .cloned()
            .enumerate()
            .map(|(i, s)| (i, s, false))
            .collect();
        // Tramos ya generados que aún no empezaron a sonar: se pueden rehacer con otra voz.
        let mut unheard = std::collections::VecDeque::<Spoken>::new();
        let mut pushed = 0usize;
        'parts: loop {
            if !player.current(generation) || shutdown.load(Ordering::Acquire) {
                break;
            }
            let seek = reader.lock().unwrap_or_else(|e| e.into_inner()).seek.take();
            if let Some(index) = seek.filter(|i| *i < plan.len()) {
                if let Some(recording) = recording.as_ref() {
                    for spoken in unheard.drain(..) {
                        recording.phrase(spoken.index);
                        for chunk in spoken.pcm {
                            recording.push(chunk);
                        }
                    }
                } else {
                    unheard.clear();
                }
                player.truncate(generation, player.queued(generation).unwrap_or(0));
                let name = shared.get().voice_name;
                if name != chosen && model.session(&name, &settings, shared).is_ok() {
                    chosen = name.clone();
                    voice = name;
                    if let Some(recording) = recording.as_ref() {
                        recording.voice(&voice);
                    }
                }
                queue = plan
                    .iter()
                    .cloned()
                    .enumerate()
                    .skip(index)
                    .map(|(i, s)| (i, s, false))
                    .collect();
                let mut r = reader.lock().unwrap_or_else(|e| e.into_inner());
                r.spans.clear();
                r.view.current = index;
                let before: usize = r.view.ranges[..index]
                    .iter()
                    .map(|range| r.view.text[range.clone()].chars().count())
                    .sum();
                let total: usize = r
                    .view
                    .ranges
                    .iter()
                    .map(|range| r.view.text[range.clone()].chars().count())
                    .sum();
                r.view.progress = (before * 1000 / total.max(1)) as u16;
            }
            if queue.is_empty() && follow_voice && voice_changes.has_changed().unwrap_or(false) {
                let name = voice_changes.borrow_and_update().voice_name.clone();
                if name != chosen && model.session(&name, &settings, shared).is_ok() {
                    let heard = pushed.saturating_sub(player.queued(generation).unwrap_or(0));
                    let keep = unheard
                        .iter()
                        .position(|s| s.start > heard)
                        .unwrap_or(unheard.len());
                    let redo: Vec<_> = unheard.drain(keep..).collect();
                    if let Some(cut) = redo.first().map(|s| s.start) {
                        player.truncate(generation, pushed - cut);
                        pushed = cut;
                        let mut r = reader.lock().unwrap_or_else(|e| e.into_inner());
                        r.pushed = cut;
                        r.spans.retain(|(_, start, _)| *start < cut);
                    }
                    queue.extend(redo.into_iter().map(|s| (s.index, s.text, s.translated)));
                    chosen = name.clone();
                    voice = name;
                    if let Some(recording) = recording.as_ref() {
                        recording.voice(&voice);
                    }
                }
            }
            let Some((index, mut part, translated)) = queue.pop_front() else {
                // Sin más partes: que el estirador suelte su margen para que la cola llegue a cero.
                player.drain(generation);
                if player.queued(generation).unwrap_or(0) == 0 {
                    break;
                }
                if let Ok(command) = rx.try_recv() {
                    pending = Some(command);
                    break;
                }
                thread::sleep(Duration::from_millis(5));
                continue;
            };
            if !translated && let Some(src) = &source {
                match shared
                    .translator
                    .translate(src, &settings.translate_to, &part)
                {
                    Ok(translated) => {
                        show_translation(
                            reader,
                            generation,
                            index,
                            &translated,
                            recording.as_ref(),
                        );
                        part = if settings.translate_to == "es" {
                            crate::kitt::normalize::configured(&translated, &settings)
                        } else {
                            translated
                        };
                    }
                    Err(error) => {
                        shared.translator.error(&error);
                        source = None;
                        part = crate::kitt::normalize::configured(&part, &settings);
                    }
                }
                if preview {
                    let mut out = shared.preview.lock().unwrap_or_else(|e| e.into_inner());
                    if !out.output.is_empty() {
                        out.output.push(' ');
                    }
                    out.output.push_str(&part);
                    out.changed = true;
                }
                for sentence in speech_parts(&part).into_iter().flat_map(sentences).rev() {
                    queue.push_front((index, sentence.to_owned(), true));
                }
                continue;
            }
            if !translated && translating && source.is_none() {
                let normalized = crate::kitt::normalize::configured(&part, &settings);
                for sentence in speech_parts(&normalized)
                    .into_iter()
                    .flat_map(sentences)
                    .rev()
                {
                    queue.push_front((index, sentence.to_owned(), true));
                }
                continue;
            }
            let Ok(session) = model.session(&voice, &settings, shared) else {
                break 'parts;
            };
            let stream = match session.stream(&part) {
                Ok(stream) => stream,
                Err(error) => {
                    if player.current(generation) {
                        set_status(
                            status,
                            Status::Error(format!("No se pudo generar audio: {error}")),
                        );
                    }
                    break 'parts;
                }
            };
            reader
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .spans
                .push((index, pushed, None));
            unheard.push_back(Spoken {
                index,
                text: part,
                translated,
                start: pushed,
                end: None,
                pcm: Vec::new(),
            });
            let mut switch = None;
            // Canal acotado para atender cancelaciones mientras next() espera al modelo.
            let (chunks_tx, chunks_rx) = mpsc::sync_channel(1);
            let cancel = Arc::new(AtomicBool::new(false));
            let canceled = cancel.clone();
            thread::scope(|scope| {
                scope.spawn(move || {
                    for chunk in stream {
                        let sent = chunks_tx.send(chunk.map(Arc::<[f32]>::from)).is_ok();
                        if canceled.load(Ordering::Acquire) || !sent {
                            break;
                        }
                    }
                });
                let mut resampler = Resampler::new(player.rate());
                let mut samples = Vec::new();
                let mut offset = 0;
                let mut done = false;
                loop {
                    if shutdown.load(Ordering::Acquire) || !player.current(generation) {
                        break;
                    }
                    if reader
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .seek
                        .is_some()
                    {
                        break;
                    }
                    if let Ok(command) = rx.try_recv() {
                        pending = Some(command);
                        break;
                    }
                    if follow_voice && voice_changes.has_changed().unwrap_or(false) {
                        let name = voice_changes.borrow_and_update().voice_name.clone();
                        if name != chosen {
                            chosen = name.clone();
                            switch = Some(name);
                            let heard = player
                                .queued(generation)
                                .map_or(pushed, |q| pushed.saturating_sub(q));
                            // Si esta frase aún no suena se rehace ya; si suena, termina con su voz.
                            if unheard.back().is_some_and(|s| s.start > heard) {
                                break;
                            }
                        }
                    }
                    commit_heard(&mut unheard, pushed, player, generation, recording.as_ref());
                    log_first_sound(player);
                    if offset < samples.len() {
                        let written = player.push(generation, &samples[offset..]);
                        offset += written;
                        pushed += written;
                        reader.lock().unwrap_or_else(|e| e.into_inner()).pushed = pushed;
                        // Solo espera cuando la cola de diez segundos está llena.
                        if written == 0 {
                            thread::sleep(Duration::from_millis(2));
                        }
                        continue;
                    }
                    if done {
                        break;
                    }
                    match chunks_rx.recv_timeout(Duration::from_millis(5)) {
                        Ok(Ok(chunk)) => {
                            if !chunk.is_empty() && first && player.current(generation) {
                                tracing::info!(
                                    "primer PCM: {:.3} s",
                                    started.elapsed().as_secs_f64()
                                );
                                first = false;
                            }
                            samples = resampler.process(&chunk, false);
                            offset = 0;
                            if recording.is_some()
                                && let Some(spoken) = unheard.back_mut()
                            {
                                spoken.pcm.push(chunk);
                            }
                        }
                        Ok(Err(error)) => {
                            failed = true;
                            if player.current(generation) {
                                tracing::error!(%error, "Falló la generación de voz");
                                set_status(
                                    status,
                                    Status::Error(format!("No se pudo generar audio: {error}")),
                                );
                            }
                            break;
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => {
                            samples = resampler.process(&[], true);
                            offset = 0;
                            done = true;
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                    }
                }
                if done
                    && offset >= samples.len()
                    && let Some(spoken) = unheard.back_mut()
                {
                    spoken.end = Some(pushed);
                    if let Some(span) = reader
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .spans
                        .last_mut()
                    {
                        span.2 = Some(pushed);
                    }
                }
                cancel.store(true, Ordering::Release);
                drop(chunks_rx);
            });
            if pending.is_some() || failed {
                break 'parts;
            }
            if let Some(name) = switch {
                let heard = player.queued(generation).map(|q| pushed.saturating_sub(q));
                // Se conserva el tramo que suena; lo que viene detrás se rehace con la voz nueva.
                let keep = unheard
                    .iter()
                    .position(|s| heard.is_some_and(|h| s.start > h))
                    .unwrap_or(unheard.len());
                let redo: Vec<Spoken> = unheard.drain(keep..).collect();
                if let Some(cut) = redo.first().map(|s| s.start) {
                    player.truncate(generation, pushed - cut);
                    pushed = cut;
                    let mut r = reader.lock().unwrap_or_else(|e| e.into_inner());
                    r.pushed = cut;
                    r.spans.retain(|(_, start, _)| *start < cut);
                }
                for spoken in redo.into_iter().rev() {
                    queue.push_front((spoken.index, spoken.text, spoken.translated));
                }
                // Si el tramo que suena se cortó a medias, termina ahí.
                if let Some(spoken) = unheard.back_mut()
                    && spoken.end.is_none()
                {
                    spoken.end = Some(pushed);
                    if let Some(span) = reader
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .spans
                        .last_mut()
                    {
                        span.2 = Some(pushed);
                    }
                }
                match model.session(&name, &settings, shared) {
                    Ok(_) => {
                        tracing::info!(voz = name, "Cambio de voz durante la lectura");
                        if let Some(recording) = recording.as_ref() {
                            recording.voice(&name);
                        }
                        voice = name;
                    }
                    Err(error) => {
                        tracing::warn!(%error, voz = name, "No se pudo cambiar de voz");
                    }
                }
            }
        }
        // Lo generado y no descartado se guarda completo, también al detener.
        if let Some(recording) = recording.as_ref() {
            for spoken in unheard.drain(..) {
                recording.phrase(spoken.index);
                for chunk in spoken.pcm {
                    recording.push(chunk);
                }
            }
        }
        player.finish(generation);
    }
    player.clear();
}

#[cfg(test)]
pub(crate) fn replay_wav(
    path: &std::path::Path,
    player: &Player,
    generation: u64,
    shutdown: &AtomicBool,
) -> Result<()> {
    replay_wav_controlled(path, player, generation, shutdown, None)
}
fn replay_wav_controlled(
    path: &std::path::Path,
    player: &Player,
    generation: u64,
    shutdown: &AtomicBool,
    control: Option<&Mutex<Reader>>,
) -> Result<()> {
    let mut pushed = 0;
    let mut reader = hound::WavReader::open(path).context("No se pudo abrir el WAV")?;
    let spec = reader.spec();
    anyhow::ensure!(
        spec.channels == 1
            && spec.sample_rate == 24_000
            && spec.bits_per_sample == 16
            && spec.sample_format == hound::SampleFormat::Int,
        "El WAV debe ser PCM de 16 bits, mono y 24 kHz"
    );
    let mut resampler = Resampler::new(player.rate());
    let mut input = Vec::with_capacity(2048);
    let mut source = reader.samples::<i16>();
    loop {
        if control.is_some_and(|r| r.lock().unwrap_or_else(|e| e.into_inner()).seek.is_some()) {
            break;
        }
        if !player.current(generation) || shutdown.load(Ordering::Acquire) {
            break;
        }
        input.clear();
        for sample in source.by_ref().take(2048) {
            input.push(sample? as f32 / i16::MAX as f32);
        }
        let done = input.is_empty();
        let samples = resampler.process(&input, done);
        let mut offset = 0;
        while offset < samples.len()
            && player.current(generation)
            && !shutdown.load(Ordering::Acquire)
        {
            let written = player.push(generation, &samples[offset..]);
            offset += written;
            pushed += written;
            if let Some(control) = control {
                let mut r = control.lock().unwrap_or_else(|e| e.into_inner());
                r.pushed = pushed;
                if r.seek.is_some() {
                    return Ok(());
                }
            }
            if written == 0 {
                thread::sleep(Duration::from_millis(2));
            }
        }
        log_first_sound(player);
        if done {
            break;
        }
    }
    Ok(())
}

struct Spoken {
    translated: bool,
    index: usize,
    text: String,
    /// Muestras empujadas al reproductor antes y después de este tramo.
    start: usize,
    end: Option<usize>,
    pcm: Vec<Arc<[f32]>>,
}
/// Pasa al historial los tramos que ya empezaron a sonar; esos ya no se rehacen.
fn commit_heard(
    unheard: &mut std::collections::VecDeque<Spoken>,
    pushed: usize,
    player: &Player,
    generation: u64,
    recording: Option<&crate::kitt::history::Recording>,
) {
    let Some(queued) = player.queued(generation) else {
        return;
    };
    let heard = pushed.saturating_sub(queued);
    while unheard.len() > 1 && unheard.get(1).is_some_and(|next| next.start <= heard) {
        if let (Some(spoken), Some(recording)) = (unheard.pop_front(), recording) {
            recording.phrase(spoken.index);
            for chunk in spoken.pcm {
                recording.push(chunk);
            }
        }
    }
}

fn recording(
    history: Option<&History>,
    text: &str,
    save: bool,
    retention: crate::kitt::history::HistoryRetention,
    voice: &str,
    generation: u64,
) -> Option<crate::kitt::history::Recording> {
    if save && retention != crate::kitt::history::HistoryRetention::Off {
        history.map(|h| h.begin(text, voice, generation))
    } else {
        None
    }
}

struct Prepared {
    synth: Synth,
    sessions: std::collections::HashMap<String, Session>,
    registered: std::collections::HashSet<String>,
    speed: f32,
    variation: f32,
}
impl Prepared {
    fn load(settings: &Settings) -> Result<Self> {
        let start = Instant::now();
        let synth = load(settings)?;
        let session = synth.session(
            &SpeechOptions::default()
                .voice(&settings.voice_name)
                .temperature(settings.variation)
                .max_tokens_per_chunk(50),
            1024,
        )?;
        for chunk in session.stream("Hola.")? {
            chunk?;
        }
        tracing::info!(
            segundos = start.elapsed().as_secs_f64(),
            "Modelo y voz inicial preparados; las demás voces se cargan al usarlas"
        );
        Ok(Self {
            synth,
            sessions: std::collections::HashMap::from([(settings.voice_name.clone(), session)]),
            registered: std::collections::HashSet::from([settings.voice_name.clone()]),
            speed: settings.speed,
            variation: settings.variation,
        })
    }
    fn session(&mut self, voice: &str, settings: &Settings, shared: &Shared) -> Result<&Session> {
        if self.speed != settings.speed {
            self.synth
                .set_conditions(std::collections::HashMap::from([(
                    "duration_delta".into(),
                    speed_condition(settings.speed).to_string(),
                )]))?;
            self.speed = settings.speed;
            self.sessions.clear();
        }
        if self.variation != settings.variation {
            self.variation = settings.variation;
            self.sessions.clear();
        }
        if !self.registered.contains(voice) {
            let path = shared
                .voices
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .find(|v| v.name == voice)
                .map(|v| v.path.clone())
                .context("La voz ya no existe")?;
            self.synth.add_voice_file(voice, &path)?;
            self.registered.insert(voice.into());
        }
        if !self.sessions.contains_key(voice) {
            self.sessions.insert(
                voice.into(),
                self.synth.session(
                    &SpeechOptions::default()
                        .voice(voice)
                        .temperature(settings.variation)
                        .max_tokens_per_chunk(50),
                    1024,
                )?,
            );
        }
        self.sessions
            .get(voice)
            .context("No se pudo preparar la sesión")
    }
    fn manage_voice(&mut self, action: VoiceAction, shared: &Shared) -> Result<()> {
        use std::io::Write;
        let own = shared.own_dir();
        match action {
            VoiceAction::Import(path) => {
                anyhow::ensure!(
                    path.extension().is_some_and(|e| e == "safetensors"),
                    "Elige un archivo .safetensors"
                );
                let bytes = crate::kitt::voices::decode(&std::fs::read(&path)?)?;
                crate::kitt::voices::validate(&bytes)?;
                // El archivo temporal no se publica hasta que ptts acepte el tensor.
                let mut temporary = tempfile::Builder::new().suffix(".safetensors").tempfile()?;
                temporary.write_all(&bytes)?;
                let base = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .context("Nombre de archivo inválido")?;
                let name = {
                    let voices = shared.voices.lock().unwrap_or_else(|e| e.into_inner());
                    crate::kitt::voices::unique_name(base, |n| {
                        voices.iter().any(|v| v.name == n)
                            || own.join(format!("{n}.safetensors")).exists()
                    })
                };
                if name != base {
                    tracing::warn!(
                        archivo = base,
                        voz = name,
                        "Nombre repetido; se añade un sufijo"
                    );
                }
                self.synth
                    .add_voice_file(&name, temporary.path())
                    .context("Phonon no pudo cargar la voz")?;
                let session = self
                    .synth
                    .session(
                        &SpeechOptions::default()
                            .voice(&name)
                            .temperature(self.variation)
                            .max_tokens_per_chunk(50),
                        1024,
                    )
                    .context("Phonon no pudo acondicionar la voz")?;
                std::fs::create_dir_all(&own)?;
                let destination = own.join(format!("{name}.safetensors"));
                let mut staged = tempfile::NamedTempFile::new_in(&own)?;
                staged.write_all(&bytes)?;
                staged.as_file().sync_all()?;
                staged.persist_noclobber(&destination)?;
                shared
                    .voices
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push(crate::kitt::voices::Voice {
                        name: name.clone(),
                        path: destination,
                        accent: "Propia",
                        gender: "Sin especificar".into(),
                        own: true,
                    });
                self.sessions.insert(name.clone(), session);
                self.registered.insert(name);
                *shared
                    .voice_message
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = None;
            }
            VoiceAction::Rename(old, input) => {
                let (name, path) = {
                    let voices = shared.voices.lock().unwrap_or_else(|e| e.into_inner());
                    let name = crate::kitt::voices::validate_name(&input, &old, &voices)
                        .map_err(anyhow::Error::msg)?
                        .to_owned();
                    let entry = voices
                        .iter()
                        .find(|v| v.name == old)
                        .context("La voz ya no existe")?;
                    anyhow::ensure!(
                        entry.own && entry.path.parent() == Some(own.as_path()),
                        "Solo se pueden renombrar voces propias"
                    );
                    (name, entry.path.clone())
                };
                if name != old {
                    self.synth
                        .add_voice_file(&name, &path)
                        .context("Phonon no pudo cargar la voz renombrada")?;
                    crate::kitt::voices::rename(shared, &old, &name)?;
                    self.sessions.remove(&old);
                    self.sessions.remove(&name);
                    self.registered.remove(&old);
                    self.registered.insert(name);
                }
                *shared
                    .voice_message
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = None;
            }
            VoiceAction::Delete(name) => {
                let mut voices = shared.voices.lock().unwrap_or_else(|e| e.into_inner());
                let entry = voices
                    .iter()
                    .find(|v| v.name == name)
                    .context("La voz ya no existe")?;
                anyhow::ensure!(
                    entry.own && entry.path.parent() == Some(own.as_path()),
                    "Solo se pueden borrar voces propias"
                );
                let fallback = voices
                    .iter()
                    .find(|v| v.name == "Iker")
                    .map(|v| v.path.to_string_lossy().into_owned());
                // Guarda la elección válida antes de retirar el archivo.
                shared.update(|s| {
                    s.favorite_voices.retain(|v| v != &name);
                    if s.voice_name == name {
                        s.voice_name = "Iker".into();
                        if let Some(path) = fallback {
                            s.voice_file = path;
                        }
                    }
                })?;
                std::fs::remove_file(&entry.path)?;
                voices.retain(|v| v.name != name);
                self.sessions.remove(&name);
                self.registered.remove(&name);
                *shared
                    .voice_message
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = None;
            }
            VoiceAction::Sample(_)
            | VoiceAction::Preview(_)
            | VoiceAction::Parar
            | VoiceAction::Pausa => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn la_traduccion_reemplaza_la_parte_y_corre_los_rangos() {
        let text = "Hello world. How are you? Fine.".to_owned();
        let ranges = vec![0..12, 13..25, 26..31];
        let mut view = Reading {
            text,
            ranges,
            ..Default::default()
        };
        replace_part(&mut view, 1, "¿Cómo estás?");
        replace_part(&mut view, 0, "Hola mundo.");
        let parts: Vec<_> = view.ranges.iter().map(|r| &view.text[r.clone()]).collect();
        assert_eq!(parts, ["Hola mundo.", "¿Cómo estás?", "Fine."]);
        assert_eq!(view.text, "Hola mundo. ¿Cómo estás? Fine.");
        replace_part(&mut view, 9, "nada");
        assert_eq!(view.text, "Hola mundo. ¿Cómo estás? Fine.");
    }
    use super::*;
    #[test]
    fn frases_originales_con_abreviaturas_y_otros_idiomas() {
        assert_eq!(
            crate::kitt::translate::sentences(
                "Dr. Smith meets Mrs. Jones at 3.30 today. This is the next sentence."
            ),
            [
                "Dr. Smith meets Mrs. Jones at 3.30 today.",
                "This is the next sentence."
            ]
        );
        assert_eq!(
            crate::kitt::translate::sentences("El Sr. Pérez y A. López hablan. Después salen."),
            ["El Sr. Pérez y A. López hablan.", "Después salen."]
        );
        assert_eq!(
            crate::kitt::translate::sentences("你好。世界！"),
            ["你好。", "世界！"]
        );
    }

    #[test]
    fn frases_para_cambiar_de_voz() {
        assert_eq!(
            sentences("Hola. Esta es la segunda frase del texto. Y la tercera, que es la última."),
            [
                "Hola. Esta es la segunda frase del texto.",
                "Y la tercera, que es la última."
            ]
        );
        assert_eq!(sentences("Sin punto final"), ["Sin punto final"]);
        assert_eq!(
            sentences("Son las 3:30 en punto, más o menos."),
            ["Son las 3:30 en punto, más o menos."]
        );
    }

    #[test]
    fn next_favorite_is_saved_while_idle_and_reload_does_not_stop_playback() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("settings.json");
        let shared = Shared::new(
            Settings {
                favorite_voices: vec!["Iker".into(), "Noa".into()],
                random_favorite: true,
                ..Default::default()
            },
            path.clone(),
        );
        let (tx, rx) = mpsc::channel();
        let (reload, reload_rx) = mpsc::channel();
        let player = Player::for_test();
        let engine = Engine {
            dictation: Mutex::default(),
            reader: Arc::default(),
            shared: shared.clone(),
            tx,
            status: Arc::new(Mutex::new(Status::Listo)),
            player: player.clone(),
            worker: thread::spawn(|| {}),
            loader: thread::spawn(|| {}),
            reload,
            requested_quant: Mutex::new("q8_0".into()),
            force_next: AtomicBool::new(false),
            stop: Arc::new(AtomicBool::new(false)),
        };
        assert!(!engine.busy());
        assert_eq!(engine.next_voice()?.as_deref(), Some("Noa"));
        assert_eq!(Settings::load(&path).voice_name, "Noa");
        engine.speak("Hola".into(), Instant::now())?;
        let Command::Hablar(_, _, generation, voice, save, _) = rx.recv()? else {
            anyhow::bail!("Falta la lectura")
        };
        assert_eq!(voice.as_deref(), Some("Noa"));
        assert!(save);
        player.push(generation, &[0.5; 100]);
        let mut settings = shared.get();
        settings.quant = "q4k".into();
        settings.playback_rate = 1.5;
        engine.configure(&settings);
        assert_eq!(player.playback_rate(), 1.5);
        assert_eq!(reload_rx.recv()?.quant, "q4k");
        assert!(player.current(generation) && engine.busy());
        engine.stop();
        shared.update(|s| s.favorite_voices.clear())?;
        assert!(engine.next_voice()?.is_none());
        engine.action(VoiceAction::Sample("Iker".into()))?;
        assert!(matches!(
            rx.recv()?,
            Command::Hablar(_, _, _, _, false, false)
        ));
        engine.action(VoiceAction::Preview("A text to translate".into()))?;
        assert!(matches!(
            rx.recv()?,
            Command::Hablar(_, _, _, _, false, true)
        ));
        engine.shutdown();
        Ok(())
    }

    #[test]
    #[ignore = "Requiere el modelo y las voces locales; ejecutar en release"]
    fn import_delete_and_live_settings_real() -> Result<()> {
        use std::io::Write;
        let directory = tempfile::tempdir()?;
        let shared = Shared::new(Settings::default(), directory.path().join("settings.json"));
        let mut model = Prepared::load(&shared.get())?;
        let input = directory.path().join("Iker.safetensors");
        let invalid = [2u64.to_le_bytes().as_slice(), b"{}"].concat();
        std::fs::write(&input, invalid)?;
        assert!(
            model
                .manage_voice(VoiceAction::Import(input.clone()), &shared)
                .is_err()
        );
        assert!(!shared.own_dir().exists());
        let bytes = std::fs::read("/home/projects/ia/tts-prueba/voces/gradium/d2.safetensors")?;
        let mut file = std::fs::File::create(&input)?;
        for byte in &bytes {
            write!(file, "{byte:02X} ")?;
        }
        drop(file);
        model.manage_voice(VoiceAction::Import(input.clone()), &shared)?;
        model.manage_voice(VoiceAction::Import(input), &shared)?;
        assert_eq!(
            std::fs::read(shared.own_dir().join("Iker-2.safetensors"))?,
            bytes
        );
        assert!(shared.own_dir().join("Iker-3.safetensors").exists());
        let mut settings = shared.get();
        settings.speed = 0.5;
        settings.variation = 0.6;
        let samples = model.session("Iker-2", &settings, &shared)?.say("Hola.")?;
        assert!(!samples.is_empty() && samples.iter().all(|s| s.is_finite()));
        assert_eq!(shared.get().voice_name, "Iker");
        shared.update(|s| {
            s.voice_name = "Iker-2".into();
            s.favorite_voices.push("Iker-2".into());
        })?;
        assert!(
            model
                .manage_voice(VoiceAction::Delete("Iker".into()), &shared)
                .is_err()
        );
        model.manage_voice(
            VoiceAction::Rename("Iker-2".into(), "Renombrada".into()),
            &shared,
        )?;
        assert_eq!(shared.get().voice_name, "Renombrada");
        assert_eq!(shared.get().favorite_voices, ["Renombrada"]);
        assert!(!shared.own_dir().join("Iker-2.safetensors").exists());
        assert!(shared.own_dir().join("Renombrada.safetensors").exists());
        let samples = model
            .session("Renombrada", &shared.get(), &shared)?
            .say("Hola con el nombre nuevo.")?;
        assert!(!samples.is_empty() && samples.iter().all(|s| s.is_finite()));
        model.manage_voice(VoiceAction::Delete("Renombrada".into()), &shared)?;
        assert!(!shared.own_dir().join("Iker-2.safetensors").exists());
        assert_eq!(shared.get().voice_name, "Iker");
        assert!(shared.get().favorite_voices.is_empty());
        settings.quant = "q4k".into();
        let q4 = Prepared::load(&settings)?;
        assert_eq!(q4.synth.quant(), Quant::Q4k);
        assert!(
            !q4.synth
                .say_with("Hola.", &SpeechOptions::default().voice("Iker"))?
                .is_empty()
        );
        Ok(())
    }

    #[test]
    fn samples_never_create_audio_files() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let history = History::start(directory.path().to_path_buf())?;
        assert!(
            recording(
                Some(&history),
                "Muestra",
                false,
                crate::kitt::history::HistoryRetention::Week,
                "Iker",
                0
            )
            .is_none()
        );
        assert!(
            recording(
                Some(&history),
                "No guardar",
                true,
                crate::kitt::history::HistoryRetention::Off,
                "Iker",
                0
            )
            .is_none()
        );
        history.shutdown();
        assert_eq!(std::fs::read_dir(directory.path())?.count(), 0);
        // Una lectura ordinaria sí atraviesa el mismo escritor.
        let history = History::start(directory.path().to_path_buf())?;
        let ordinary = recording(
            Some(&history),
            "Lectura",
            true,
            crate::kitt::history::HistoryRetention::Week,
            "Iker",
            0,
        )
        .context("Falta grabación")?;
        ordinary.push(Arc::from(vec![0.2; 24_000]));
        drop(ordinary);
        history.shutdown();
        assert_eq!(std::fs::read_dir(directory.path())?.count(), 3);
        Ok(())
    }

    #[test]
    fn first_part_is_short_and_preserves_text() {
        for text in [
            "Hola.",
            "Buenos días a todos.",
            "Esta frase tiene quince palabras para comprobar que la primera parte llega pronto al reproductor.",
            "Buenos días, hoy vamos a probar una frase larga con tildes y puntuación.",
            "Uno dos tres cuatro cinco seis siete ocho nueve diez.",
            "La versión 0.7.0 procesa 1.5 segundos de audio por tramo.",
        ] {
            let parts = speech_parts(text);
            assert!(parts[0].split_whitespace().count() <= 6);
            assert_eq!(parts.join(" "), text);
            assert!(parts.iter().all(|part| !part.is_empty()));
        }
    }

    #[test]
    fn stop_rejects_late_audio_and_completion() {
        let player = Player::for_test();
        let (tx, rx) = mpsc::channel();
        let engine = Engine {
            dictation: Mutex::default(),
            reader: Arc::default(),
            tx,
            shared: Shared::new(Settings::default(), "/tmp/kitt-test.json".into()),
            status: Arc::new(Mutex::new(Status::Listo)),
            player: player.clone(),
            worker: thread::spawn(|| {}),
            loader: thread::spawn(|| {}),
            reload: mpsc::channel().0,
            requested_quant: Mutex::new("q8_0".into()),
            force_next: AtomicBool::new(false),
            stop: Arc::new(AtomicBool::new(false)),
        };
        engine
            .speak("Lectura cancelada".into(), Instant::now())
            .unwrap();
        let Command::Hablar(_, _, old, _, _, _) = rx.recv().unwrap() else {
            panic!("Se esperaba Hablar")
        };
        assert_eq!(player.push(old, &[0.5; 100]), 100);
        assert!(engine.busy());
        engine.stop();
        assert!(matches!(engine.status(), Status::Listo));
        // Representa al consumidor que terminó de generar después de stop().
        let late_player = player.clone();
        thread::spawn(move || {
            assert_eq!(late_player.push(old, &[0.5; 100]), 0);
            late_player.finish(old);
        })
        .join()
        .unwrap();
        assert!(matches!(engine.status(), Status::Listo));
        engine
            .speak("Nueva lectura".into(), Instant::now())
            .unwrap();
        let Command::Hablar(_, _, current, _, _, _) = rx.recv().unwrap() else {
            panic!("Se esperaba Hablar")
        };
        player.finish(old);
        assert_eq!(player.push(old, &[0.5]), 0);
        assert!(engine.busy());
        assert_eq!(player.push(current, &[0.5]), 1);
        engine.stop();
        assert!(matches!(engine.status(), Status::Listo));
        engine.shutdown();
    }

    #[test]
    #[ignore = "Requiere el modelo y la voz locales; medir en release"]
    fn first_pcm_real() -> Result<()> {
        let settings = Settings::default();
        let synth = load(&settings)?;
        let session = prepare_session(&synth, &settings.voice_name)?;
        for chunk in session.stream("Hola.")? {
            chunk?;
        }
        let options = SpeechOptions::default().voice(&settings.voice_name);
        for text in [
            "Hola.",
            "Buenos días a todos.",
            "Esta frase tiene quince palabras para comprobar que la primera parte llega pronto al reproductor.",
            "Esta es una selección larga sin pausas que permite comprobar el tiempo hasta el primer trozo de audio cuando el texto incluye muchas más palabras de las que caben en el tramo inicial de la lectura.",
        ] {
            for mode in [
                "stream_with",
                "sesión",
                "sesión y primer tramo",
                "sesión normalizada",
            ] {
                let start = Instant::now();
                let mut first = None;
                let normalized;
                let parts = if mode == "sesión normalizada" {
                    normalized = crate::kitt::normalize::configured(text, &settings);
                    speech_parts(&normalized)
                } else if mode == "sesión y primer tramo" {
                    speech_parts(text)
                } else {
                    vec![text]
                };
                let mut count = 0;
                for part in parts {
                    let stream = if mode == "stream_with" {
                        synth.stream_with(part, &options)?
                    } else {
                        session.stream(part)?
                    };
                    for chunk in stream {
                        let chunk = chunk?;
                        assert!(chunk.iter().all(|s| s.is_finite()));
                        if !chunk.is_empty() {
                            first.get_or_insert_with(|| start.elapsed());
                        }
                        count += chunk.len();
                    }
                }
                assert!(count > 0);
                eprintln!(
                    "{mode}: primer PCM {:.3} s, {} palabras",
                    first.unwrap().as_secs_f64(),
                    text.split_whitespace().count()
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod reader_tests {
    use super::*;
    #[test]
    fn posicion_por_caracteres_incluye_bordes_y_unicode() {
        let text = "Árbol con hojas verdes y raíces profundas. Otra frase suficientemente larga para probar el límite.";
        let ranges = phrase_ranges(text);
        assert!(ranges.len() >= 2);
        assert_eq!(phrase_at(text, &ranges, 0.0), 0);
        assert_eq!(phrase_at(text, &ranges, -1.0), 0);
        assert_eq!(phrase_at(text, &ranges, 1.0), ranges.len() - 1);
        assert_eq!(phrase_at(text, &ranges, 2.0), ranges.len() - 1);
        assert_eq!(phrase_at("áább", &[0..4, 4..6], 0.5), 1);
        for (i, r) in ranges.iter().enumerate() {
            assert!(text.get(r.clone()).is_some());
            let middle = (text[..r.start].chars().count() + text[r.clone()].chars().count() / 2)
                as f32
                / text.chars().count() as f32;
            assert_eq!(phrase_at(text, &ranges, middle), i);
        }
    }
    #[test]
    fn posicion_del_historial_excluye_la_cola_y_se_conserva_en_pausa() {
        let player = Player::for_test();
        let generation = player.begin(Instant::now());
        let mut reader = Reader {
            generation,
            pushed: player.rate() as usize,
            ..Default::default()
        };
        player.push(generation, &vec![0.; player.rate() as usize / 4]);
        let view = reader.snapshot(&player);
        assert_eq!(view.generation, generation);
        assert_eq!(view.source_ms, 750);
        player.pause();
        assert_eq!(reader.snapshot(&player).source_ms, 750);
        player.resume();
        assert_eq!(reader.snapshot(&player).source_ms, 750);
    }
    #[test]
    fn avance_monotono_aunque_crezca_la_frase_generada() {
        let player = Player::for_test();
        let generation = player.begin(Instant::now());
        let text = "Uno dos tres cuatro cinco seis siete ocho nueve diez.".to_owned();
        let ranges = phrase_ranges(&text);
        let mut reader = Reader {
            view: Reading {
                text,
                ranges,
                ..Default::default()
            },
            generation,
            pushed: 100,
            spans: vec![(0, 0, Some(100))],
            seek: None,
        };
        player.push(generation, &[0.0; 50]);
        let first = reader.snapshot(&player).progress;
        reader.spans[0].2 = Some(200);
        assert_eq!(reader.snapshot(&player).progress, first);
        player.truncate(generation, 50);
        reader.pushed = 200;
        assert!(reader.snapshot(&player).progress >= first);
        reader.spans.push((1, 200, Some(300)));
        reader.pushed = 300;
        assert!(reader.snapshot(&player).progress > first);
    }
    #[test]
    fn pedir_salto_conserva_generacion_y_pausa() {
        let player = Player::for_test();
        let generation = player.begin(Instant::now());
        let (tx, _rx) = mpsc::channel();
        let (reload, _) = mpsc::channel();
        let engine = Engine {
            dictation: Mutex::default(),
            reader: Arc::default(),
            tx,
            shared: Shared::new(Settings::default(), "/tmp/kitt-lector.json".into()),
            status: Arc::new(Mutex::new(Status::Listo)),
            player: player.clone(),
            worker: thread::spawn(|| {}),
            loader: thread::spawn(|| {}),
            reload,
            requested_quant: Mutex::new(String::new()),
            force_next: AtomicBool::new(false),
            stop: Arc::default(),
        };
        for paused in [false, true] {
            if paused {
                player.pause();
            }
            engine.seek(2);
            assert_eq!(engine.reader.lock().unwrap().seek, Some(2));
            assert!(player.current(generation));
            assert_eq!(player.is_paused(), paused);
        }
        engine.shutdown();
    }
}
