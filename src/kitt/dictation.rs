//! Una barra por servicio. Cerrar el canal también cancela la captura al salir.
use super::{dictations, history::HistoryRetention, settings::Shared};
use anyhow::{Context, Result};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

pub fn helper() -> Result<std::path::PathBuf> {
    let dir = std::env::current_exe()?
        .parent()
        .context("Sin directorio del ejecutable")?
        .to_owned();
    let helper = dir.join("../libexec/kitt/kitt-dictation");
    let path = if helper.is_file() {
        helper
    } else {
        dir.join("kitt-dictation")
    };
    // install-app-dev copia únicamente kitt. Los auxiliares permanecen en el proyecto.
    #[cfg(debug_assertions)]
    let path = {
        let local =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/release/kitt-dictation");
        if local.is_file() { local } else { path }
    };
    Ok(path)
}

// El controlador elegido por Kitt para la interfaz no debe ocultar las demás
// tarjetas al dictado. Se respeta VK_DRIVER_FILES si lo definió el usuario.
fn dictation_drivers(command: &mut Command) {
    if super::gpu::CONFIGURED_BY_KITT.load(Ordering::Relaxed) {
        command.env_remove("VK_DRIVER_FILES");
    }
}

pub fn accelerators() -> Vec<(String, String)> {
    let Ok(bar) = helper() else { return vec![] };
    let mut query = Command::new(bar.with_file_name("kitt-cohere"));
    dictation_drivers(&mut query);
    query
        .arg("--list-devices")
        .output()
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| serde_json::from_slice(&out.stdout).ok())
        .unwrap_or_default()
}

pub fn sources() -> Result<Vec<serde_json::Value>> {
    let output = Command::new("pactl")
        .args(["-f", "json", "list", "sources"])
        .output()?;
    anyhow::ensure!(
        output.status.success(),
        "No se pudieron consultar las entradas de audio"
    );
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn current_port(device: &str) -> Option<String> {
    sources().ok()?.into_iter().find(|v| v["name"] == device)?["active_port"]
        .as_str()
        .map(String::from)
}
struct Port {
    device: String,
    selected: String,
    previous: String,
}
impl Port {
    fn select(device: &str, selected: &str) -> Result<Option<Self>> {
        let previous = current_port(device).context("El micrófono no está disponible")?;
        if previous == selected {
            return Ok(None);
        }
        anyhow::ensure!(
            Command::new("pactl")
                .args(["set-source-port", device, selected])
                .status()?
                .success(),
            "No se pudo cambiar el puerto de audio"
        );
        Ok(Some(Self {
            device: device.into(),
            selected: selected.into(),
            previous,
        }))
    }
}
impl Drop for Port {
    fn drop(&mut self) {
        if current_port(&self.device).as_deref() == Some(self.selected.as_str()) {
            let _ = Command::new("pactl")
                .args(["set-source-port", &self.device, &self.previous])
                .status();
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Capture {
    #[default]
    Idle,
    Loading(bool),
    Recording,
}
impl Capture {
    pub fn background(self) -> Option<&'static str> {
        match self {
            // Naranja de acento de GNOME: el ícono blanco se distingue mejor que sobre amarillo.
            Self::Loading(true) => Some("#ed5b00"),
            Self::Recording => Some("#e01b24"),
            _ => None,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Idle => "Voz a texto",
            Self::Loading(_) => "Preparando dictado…",
            Self::Recording => "Detener dictado",
        }
    }
}

#[derive(Default)]
pub struct Session {
    pub(super) ui: Option<super::bridge::UiHandle>,
    released: Arc<AtomicBool>,
    child: Option<Child>,
    listener: Option<std::thread::JoinHandle<()>>,
    started: Option<Instant>,
    recording: Arc<AtomicBool>,
}
impl Session {
    pub fn state(&mut self) -> Capture {
        if !self
            .child
            .as_mut()
            .is_some_and(|child| matches!(child.try_wait(), Ok(None)))
            || self.released.load(Ordering::Relaxed)
            || self.listener.as_ref().is_none_or(|task| task.is_finished())
        {
            return Capture::Idle;
        }
        if self.recording.load(Ordering::Relaxed) {
            return Capture::Recording;
        }
        let elapsed = self.started.map_or(0, |t| t.elapsed().as_millis());
        Capture::Loading((elapsed / 350).is_multiple_of(2))
    }
    /// Oculta la barra y pide insertar el texto pendiente al pasar a lectura.
    pub fn finish(&mut self) -> Result<bool> {
        if self.state() == Capture::Idle {
            return Ok(false);
        }
        let child = self.child.as_mut().context("Sin dictado")?;
        child
            .stdin
            .as_mut()
            .context("Sin canal de dictado")?
            .write_all(b"r")?;
        if let Some(ui) = &self.ui {
            ui.send(super::bridge::UiEvent::HideDictationPopup);
        }
        Ok(true)
    }
    pub fn toggle(
        &mut self,
        shared: &Shared,
        mut editor: Option<(
            super::shell_bridge::EditorTarget,
            super::gnomekit::FocusCheck,
        )>,
        mut paste: Option<Option<String>>,
    ) -> Result<&'static str> {
        if let Some(child) = &mut self.child
            && child.try_wait()?.is_none()
        {
            child
                .stdin
                .as_mut()
                .context("Sin canal de dictado")?
                .write_all(b"s")?;
            return Ok("deteniendo dictado");
        }
        if let Some(task) = self.listener.take() {
            let _ = task.join();
        }
        let settings = shared.get();
        let shared = shared.clone();
        let path = helper()?;
        let mut command = Command::new(path);
        let runtime = tokio::runtime::Handle::current();
        command.env(
            "KITT_EDITOR_BRIDGE",
            if editor.is_some() { "1" } else { "0" },
        );
        command.env("KITT_PASTE", if paste.is_some() { "1" } else { "0" });
        let prefs = crate::app::prefs::Prefs::saved();
        let color = prefs.accent.color_with(prefs.custom_rgb());
        let byte = |channel: f32| (channel * 255.).round() as u8;
        command.env(
            "KITT_ACCENT",
            format!(
                "#{:02x}{:02x}{:02x}",
                byte(color.r),
                byte(color.g),
                byte(color.b)
            ),
        );
        command.env("KITT_FONT", prefs.font);
        command.env(
            "KITT_DICTATION_MODE",
            if settings.dictation_clean {
                "clean"
            } else {
                "verbatim"
            },
        );
        for (name, enabled) in [
            // Los tiempos por palabra se calculan siempre al cerrar cada tramo para ofrecer SRT.
            ("KITT_WORD_TIMESTAMPS", true),
            (
                "KITT_CHECKPOINT",
                settings.dictation_retention != HistoryRetention::Off,
            ),
            ("KITT_DICTATION_TOP", settings.dictation_top),
            ("KITT_DICTATION_WAVE", settings.dictation_wave),
            ("KITT_DICTATION_TIMER", settings.dictation_timer),
            ("KITT_DICTATION_SRT", settings.dictation_srt_button),
        ] {
            command.env(name, if enabled { "1" } else { "0" });
        }
        if settings.dictation_auto {
            command.arg("--auto");
        }
        dictation_drivers(&mut command);
        command.env("KITT_DICTATION_PROCESSOR", &settings.dictation_processor);
        command.env("KITT_DICTATION_LANGUAGE", &settings.dictation_language);
        command.env("KITT_MONITOR", settings.dictation_monitor.as_str());
        let mut port = None;
        if !settings.dictation_device.is_empty() {
            let device = if let Some((device, name)) = settings.dictation_device.split_once('|') {
                port = Port::select(device, name)?;
                device
            } else {
                &settings.dictation_device
            };
            command.env("PULSE_SOURCE", device);
        }
        command.env("KITT_PORT_SIGNAL", "1").stdout(Stdio::piped());
        self.child = Some(
            command
                .stdin(Stdio::piped())
                .spawn()
                .context("No se pudo iniciar la barra de dictado")?,
        );
        if let Some(pipe) = self.child.as_mut().and_then(|c| c.stdout.take()) {
            self.started = Some(Instant::now());
            self.recording.store(false, Ordering::Relaxed);
            let recording = self.recording.clone();
            self.released.store(false, Ordering::Relaxed);
            let released = self.released.clone();
            let ui = self.ui.clone();
            // Mantener el puerto elegido hasta el cierre, incluso tras recibir audio.
            self.listener = Some(std::thread::spawn(move || {
                let mut words = Vec::new();
                let mut draft = Draft::new(shared);
                let mut completed = false;
                for line in BufReader::new(pipe)
                    .lines()
                    .map_while(std::result::Result::ok)
                {
                    match line.as_str() {
                        line if line.starts_with("words ") => {
                            if let Ok(batch) = serde_json::from_str::<Vec<Word>>(&line[6..]) {
                                words.extend(batch);
                            }
                        }
                        line if line.starts_with("checkpoint ") => {
                            draft.append(&line[11..], &words);
                        }
                        "discard" if !completed => draft.discard(),
                        "recording" => recording.store(true, Ordering::Relaxed),
                        "released" => {
                            released.store(true, Ordering::Relaxed);
                            drop(port.take());
                        }
                        _ => {
                            if let Some(ui) = &ui
                                && let Some((event, text)) = line.split_once(' ')
                                && matches!(event, "last" | "copy" | "srt" | "insert")
                                && !text.is_empty()
                            {
                                if event == "insert"
                                    && let Some((target, focus)) = editor.take()
                                {
                                    let value = text.to_owned();
                                    runtime.spawn(async move {
                                        if let Err(error) = target.insert(&value, focus).await {
                                            tracing::warn!(%error, "No se pudo insertar en el editor. Dictado guardado en el widget");
                                        }
                                    });
                                }
                                if event == "insert"
                                    && let Some(start) = paste.take()
                                {
                                    let value = text.to_owned();
                                    runtime.spawn(async move {
                                        paste_transcript(start, value).await;
                                    });
                                }
                                let srt = subtitles(&words);
                                if !completed {
                                    draft.finish(text, srt.clone());
                                    completed = true;
                                }
                                ui.send(super::bridge::UiEvent::DictationText {
                                    text: text.to_owned(),
                                    copy: match event {
                                        "copy" => Some(false),
                                        "srt" => Some(true),
                                        _ => None,
                                    },
                                    srt,
                                });
                            }
                        }
                    }
                }
                // Si la barra desaparece sin confirmar ni cancelar, recuperar
                // solo lo consolidado. Nunca escribir en un editor sin foco.
                if !completed
                    && !draft.entry.text.is_empty()
                    && let Some(ui) = &ui
                {
                    ui.send(super::bridge::UiEvent::DictationText {
                        text: draft.entry.text,
                        srt: draft.entry.srt,
                        copy: None,
                    });
                }
                drop(port);
            }));
        }
        Ok("dictando")
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            drop(child.stdin.take());
            let _ = child.wait();
        }
        if let Some(task) = self.listener.take() {
            let _ = task.join();
        }
    }
}

// Un único archivo atómico por sesión, escrito en orden por el lector de la
// barra. "No guardar" se consulta de nuevo antes de cada escritura.
struct Draft {
    shared: Shared,
    directory: std::path::PathBuf,
    entry: dictations::Entry,
    enabled: bool,
}
impl Draft {
    fn new(shared: Shared) -> Self {
        let enabled = shared.get().dictation_retention != HistoryRetention::Off;
        let directory = dictations::directory(shared.own_dir().parent().unwrap());
        Self {
            shared,
            directory,
            enabled,
            entry: dictations::Entry::new(String::new(), None, chrono::Local::now()),
        }
    }
    fn append(&mut self, part: &str, words: &[Word]) {
        if !self.enabled || part.is_empty() {
            return;
        }
        if !self.entry.text.is_empty() {
            self.entry.text.push(' ');
        }
        self.entry.text.push_str(part);
        self.entry.srt = subtitles(words);
        self.persist();
    }
    fn finish(&mut self, text: &str, srt: Option<String>) {
        if !self.enabled {
            return;
        }
        self.entry.text = text.to_owned();
        self.entry.srt = srt;
        self.persist();
    }
    fn persist(&mut self) {
        if self.shared.get().dictation_retention == HistoryRetention::Off {
            self.discard();
        } else if let Err(error) = dictations::save(&self.directory, &self.entry) {
            tracing::warn!(%error, "No se pudo guardar el dictado");
        }
    }
    fn discard(&mut self) {
        if self.enabled
            && let Err(error) = dictations::delete(&self.directory, &self.entry.id)
        {
            tracing::warn!(%error, "No se pudo eliminar el borrador");
        }
        self.enabled = false;
        self.entry.text.clear();
    }
}

#[test]
fn checkpoint_recovers_replaces_and_respects_privacy() {
    use super::settings::Settings;
    let root = tempfile::tempdir().unwrap();
    let shared = Shared::new(
        Settings {
            dictation_retention: HistoryRetention::Day,
            ..Default::default()
        },
        root.path().join("settings.json"),
    );
    let mut draft = Draft::new(shared);
    draft.append("Hola", &[("Hola".into(), 0., 1.)]);
    draft.append(
        "mundo",
        &[("Hola".into(), 0., 1.), ("mundo".into(), 1., 2.)],
    );
    let dir = draft.directory.clone();
    let recovered = dictations::list(&dir);
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].text, "Hola mundo");
    assert_eq!(recovered[0].duration_s(), Some(2.));
    draft.finish("Hola mundo.", None);
    assert_eq!(dictations::list(&dir), [draft.entry.clone()]);
    draft.discard();
    assert!(dictations::list(&dir).is_empty());
    let mut off = Draft::new(Shared::new(
        Settings {
            dictation_retention: HistoryRetention::Off,
            ..Default::default()
        },
        root.path().join("settings.json"),
    ));
    off.append("privado", &[]);
    off.finish("privado", None);
    assert!(dictations::list(&dir).is_empty());
}

type Word = (String, f64, f64);

fn subtitles(words: &[Word]) -> Option<String> {
    use std::fmt::Write;
    fn stamp(ms: u64) -> String {
        format!(
            "{:02}:{:02}:{:02},{:03}",
            ms / 3600000,
            ms / 60000 % 60,
            ms / 1000 % 60,
            ms % 1000
        )
    }
    let mut output = String::new();
    let mut first = 0;
    let mut number = 1;
    let mut previous_end = 0u64;
    for (i, (word, _, end)) in words.iter().enumerate() {
        if i - first < 6
            && !word.ends_with(['.', '!', '?', '。', '？', '！'])
            && words.get(i + 1).is_some_and(|next| next.1 - end <= 0.8)
        {
            continue;
        }
        let start = previous_end.max((words[first].1 * 1000.).round() as u64);
        previous_end = ((end * 1000.).round() as u64).max(start + 1);
        let line = words[first..=i]
            .iter()
            .flat_map(|w| w.0.split_whitespace())
            .collect::<Vec<_>>()
            .join(" ");
        first = i + 1;
        if line.is_empty() {
            continue;
        }
        writeln!(
            output,
            "{number}\n{} --> {}\n{line}\n",
            stamp(start),
            stamp(previous_end)
        )
        .unwrap();
        number += 1;
    }
    (!output.is_empty()).then_some(output)
}

#[test]
fn subtitulos_por_pausa_frase_y_longitud() {
    assert_eq!(subtitles(&[]), None);
    let mut words = vec![("Hola.".into(), 0.125, 0.5), ("Sí".into(), 0.6, 1.)];
    words.extend((0..8).map(|i| (i.to_string(), 3602. + i as f64, 3603. + i as f64)));
    assert_eq!(
        subtitles(&words).unwrap(),
        "1\n00:00:00,125 --> 00:00:00,500\nHola.\n\n2\n00:00:00,600 --> 00:00:01,000\nSí\n\n3\n01:00:02,000 --> 01:00:09,000\n0 1 2 3 4 5 6\n\n4\n01:00:09,000 --> 01:00:10,000\n7\n\n"
    );
}

async fn paste_transcript(start: Option<String>, text: String) {
    use super::{data_control, keyboard, kwin};
    use std::time::Duration;
    let prepared = tokio::task::spawn_blocking(move || {
        let saved = data_control::Clip::connect(false)?.snapshot();
        let lost = super::clipboard::own_text(&text)?;
        // Crear el teclado puede tardar 800 ms. Comprobar el foco después de esa espera.
        if start.is_none()
            || keyboard::prepare().is_err()
            || !keyboard::wait_release(Duration::from_secs(2))
        {
            return None;
        }
        Some((saved, lost, start?))
    })
    .await;
    if let Ok(Some((saved, lost, start))) = prepared
        && data_control::enabled()
        && kwin::active().await.as_ref() == Some(&start)
        && matches!(lost.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty))
        && tokio::task::spawn_blocking(keyboard::paste)
            .await
            .is_ok_and(|r| r.is_ok())
    {
        tokio::time::sleep(Duration::from_millis(300)).await;
        let _ = tokio::task::spawn_blocking(move || {
            if matches!(lost.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty)) {
                data_control::own(saved);
            }
        })
        .await;
    } else {
        super::notifications::show(crate::i18n::t("app.dictation.targetChanged").into());
    }
}
