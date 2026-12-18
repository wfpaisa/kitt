use super::bridge::{UiEvent, UiHandle};
use crate::kitt::{
    history,
    paths::Paths,
    player::Player,
    selection,
    settings::Shared,
    shortcuts,
    tray::{self, Indicator, View},
    tts::{Engine, Status},
};
use anyhow::{Context, Result, bail};
use fs2::FileExt;
use std::{
    fs::{File, OpenOptions},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{UnixListener, UnixStream},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Abrir,
    Leer,
    Dictar,
    Parar,
    Pausa,
    Ultima,
    Reproducir(String),
    Estado,
    SiguienteVoz,
    /// Abre o cierra el widget de la barra (también sin Shell Bridge).
    Widget,
    Indicador,
    Salir,
}
impl Command {
    pub fn parse(line: &str) -> Option<Self> {
        if let Some(id) = line.trim().strip_prefix("reproducir ") {
            return history::valid_id(id).then(|| Self::Reproducir(id.to_owned()));
        }
        match line.trim() {
            "abrir" => Some(Self::Abrir),
            "dictar" => Some(Self::Dictar),
            "leer" => Some(Self::Leer),
            "parar" => Some(Self::Parar),
            "pausa" => Some(Self::Pausa),
            "ultima" => Some(Self::Ultima),
            "estado" => Some(Self::Estado),
            "siguiente-voz" => Some(Self::SiguienteVoz),
            "indicador" => Some(Self::Indicador),
            "widget" => Some(Self::Widget),
            "salir" => Some(Self::Salir),
            _ => None,
        }
    }
    pub fn as_str(&self) -> String {
        match self {
            Self::Reproducir(id) => return format!("reproducir {id}"),
            Self::Abrir => "abrir",
            Self::Dictar => "dictar",
            Self::Leer => "leer",
            Self::Parar => "parar",
            Self::Pausa => "pausa",
            Self::Ultima => "ultima",
            Self::Estado => "estado",
            Self::SiguienteVoz => "siguiente-voz",
            Self::Indicador => "indicador",
            Self::Widget => "widget",
            Self::Salir => "salir",
        }
        .to_owned()
    }
}
/// What the audio recovery needs from the output, so it can be tested without a device.
trait AudioOutput {
    type Stream;
    fn broken(&self) -> bool;
    fn reopen(&self) -> Result<Self::Stream>;
    fn grow_buffer(&self) -> bool;
    /// Cortes (xrun) desde la última apertura; cpal ya los recupera.
    fn xruns(&self) -> u32 {
        0
    }
    fn reset_xruns(&self) {}
}
impl AudioOutput for Player {
    type Stream = cpal::Stream;
    fn broken(&self) -> bool {
        Player::broken(self)
    }
    fn reopen(&self) -> Result<cpal::Stream> {
        Player::reopen(self)
    }
    fn grow_buffer(&self) -> bool {
        Player::grow_buffer(self)
    }
    fn xruns(&self) -> u32 {
        Player::xruns(self)
    }
    fn reset_xruns(&self) {
        Player::reset_xruns(self)
    }
}
/// Reopens the audio output when the device fails, waiting longer between attempts so
/// that neither the CPU nor the log fill up.
///
/// A reopen that breaks again before [`AudioRecovery::STABLE`] counts as a failure: the
/// wait grows and the next attempt uses a larger buffer. After
/// [`AudioRecovery::MAX_FAILURES`] failures in a row the recovery parks until the next
/// playback command, so a dead device never turns into an endless loop.
struct AudioRecovery<S> {
    stream: Option<S>,
    backoff: Backoff,
    opened: Option<Instant>,
    failures: u32,
    parked: bool,
    /// Inicio de la ventana en que se cuentan los cortes.
    xrun_window: Option<Instant>,
}
impl<S> AudioRecovery<S> {
    const STABLE: Duration = Duration::from_secs(10);
    const MAX_FAILURES: u32 = 8;
    fn new(stream: Option<S>) -> Self {
        Self {
            stream,
            backoff: Backoff::default(),
            opened: None,
            failures: 0,
            parked: false,
            xrun_window: None,
        }
    }
    fn check(&mut self, output: &impl AudioOutput<Stream = S>, now: Instant) {
        self.check_xruns(output, now);
        if !output.broken() {
            if self
                .opened
                .is_some_and(|at| now.duration_since(at) >= Self::STABLE)
            {
                if self.failures > 0 {
                    tracing::info!("Audio output is stable again");
                }
                self.opened = None;
                self.failures = 0;
                self.backoff.reset();
            }
            return;
        }
        // Dropping the broken stream stops the ALSA thread that repeated the error.
        self.stream = None;
        if self.parked {
            return;
        }
        if self.opened.take().is_some() {
            let grew = output.grow_buffer();
            let wait = self.fail(now);
            tracing::warn!(espera = ?wait, buffer_mayor = grew, "Audio output broke again right after reopening");
        }
        if self.parked || !self.backoff.due(now) {
            return;
        }
        match output.reopen() {
            Ok(stream) => {
                tracing::info!("Salida de audio recuperada");
                self.stream = Some(stream);
                self.opened = Some(now);
            }
            Err(error) => {
                let wait = self.fail(now);
                tracing::warn!(%error, espera = ?wait, "No se pudo reabrir la salida de audio");
            }
        }
    }
    fn fail(&mut self, now: Instant) -> Duration {
        self.failures += 1;
        if self.failures >= Self::MAX_FAILURES {
            self.parked = true;
            tracing::error!(
                intentos = self.failures,
                "Audio output keeps failing; retrying on the next playback command"
            );
        }
        self.backoff.failed(now)
    }
    /// A playback command asks for sound: try again right away, even if parked.
    fn resume(&mut self) {
        if self.parked || self.failures > 0 {
            self.parked = false;
            self.failures = 0;
            self.backoff.reset();
        }
    }
}
/// Commands that play audio and therefore wake a parked audio recovery.
fn plays_audio(command: &Command) -> bool {
    matches!(
        command,
        Command::Leer | Command::Ultima | Command::Reproducir(_)
    )
}
impl<S> AudioRecovery<S> {
    /// Más de `XRUN_LIMIT` cortes en `XRUN_WINDOW` agrandan el búfer.
    const XRUN_LIMIT: u32 = 3;
    const XRUN_WINDOW: Duration = Duration::from_secs(10);
    fn check_xruns(&mut self, output: &impl AudioOutput<Stream = S>, now: Instant) {
        if output.xruns() == 0 || self.stream.is_none() {
            self.xrun_window = None;
            return;
        }
        let started = *self.xrun_window.get_or_insert(now);
        if output.xruns() <= Self::XRUN_LIMIT {
            if now.duration_since(started) > Self::XRUN_WINDOW {
                // Cortes aislados: se cuenta de nuevo desde cero.
                output.reset_xruns();
                self.xrun_window = None;
            }
            return;
        }
        self.xrun_window = None;
        if !output.grow_buffer() {
            output.reset_xruns();
            return;
        }
        // Se abre el flujo nuevo antes de soltar el viejo: si falla, sigue sonando el actual.
        match output.reopen() {
            Ok(stream) => {
                tracing::info!("Cortes de audio repetidos; se amplía el búfer");
                self.stream = Some(stream);
            }
            Err(error) => tracing::warn!(%error, "No se pudo ampliar el búfer de audio"),
        }
    }
}
#[derive(Default)]
struct Backoff {
    next: Option<Instant>,
    wait: Duration,
}
impl Backoff {
    const FIRST: Duration = Duration::from_secs(1);
    const MAX: Duration = Duration::from_secs(60);
    fn due(&self, now: Instant) -> bool {
        self.next.is_none_or(|next| now >= next)
    }
    fn failed(&mut self, now: Instant) -> Duration {
        self.wait = if self.wait.is_zero() {
            Self::FIRST
        } else {
            (self.wait * 2).min(Self::MAX)
        };
        self.next = Some(now + self.wait);
        self.wait
    }
    fn reset(&mut self) {
        self.next = None;
        self.wait = Duration::ZERO;
    }
}
struct Guard {
    socket: PathBuf,
    _lock: File,
}
impl Drop for Guard {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_file(&self.socket)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(%error, "No se pudo borrar el socket");
        }
    }
}

pub async fn client(paths: &Paths, command: Command) -> Result<String> {
    let mut stream = UnixStream::connect(&paths.socket)
        .await
        .context("Kitt no está corriendo; ejecuta `kitt app`")?;
    stream
        .write_all(format!("{}\n", command.as_str()).as_bytes())
        .await?;
    let mut line = String::new();
    tokio::time::timeout(
        Duration::from_secs(5),
        BufReader::new(stream).read_line(&mut line),
    )
    .await
    .context("Kitt no respondió en cinco segundos")??;
    if line.is_empty() {
        bail!("Kitt cerró la conexión sin responder");
    }
    Ok(line.trim_end().to_owned())
}
/// Avisa al indicador en cuanto llega una orden que va a leer: abre su ventana mientras se
/// toma la selección y se sintetiza la primera frase. Devuelve si avisó.
fn prepare_hud(hud: Option<&crate::hud::HudSender>, engine: &Engine, command: &Command) -> bool {
    let reads = matches!(command, Command::Ultima | Command::Reproducir(_))
        || (*command == Command::Leer && !engine.busy());
    if reads && let Some(hud) = hud {
        hud.send(crate::hud::HudEvent::Prepare);
    }
    reads
}
/// Si la orden no terminó leyendo (sin selección, error), cierra la ventana preparada.
fn settle_hud(hud: Option<&crate::hud::HudSender>, prepared: bool, response: &str) {
    if prepared
        && response != "hablando"
        && let Some(hud) = hud
    {
        hud.send(crate::hud::HudEvent::Ended);
    }
}
async fn execute(engine: &Engine, paths: &Paths, command: Command, started: Instant) -> String {
    execute_selection(engine, paths, command, started, false).await
}

async fn execute_selection(
    engine: &Engine,
    paths: &Paths,
    command: Command,
    started: Instant,
    primary: bool,
) -> String {
    match command {
        Command::Dictar => match engine.dictate().await {
            Ok(status) => status.into(),
            Err(error) => {
                tracing::warn!(%error,"Dictado");
                format!("error: {error:#}")
            }
        },
        Command::SiguienteVoz => match engine.next_voice() {
            Ok(Some(name)) => {
                crate::kitt::notifications::voice(name.clone(), engine.language());
                format!("Voz: {name}")
            }
            Ok(None) => "No hay voces favoritas".into(),
            Err(error) => format!("error: {error:#}"),
        },
        Command::Abrir => "configuración abierta".into(),
        Command::Estado => match engine.status() {
            Status::Cargando => "cargando".into(),
            Status::Listo => "listo".into(),
            Status::Hablando => "hablando".into(),
            Status::Pausa => "en pausa".into(),
            Status::Error(message) => format!("error: {message}"),
        },
        Command::Pausa => {
            engine.toggle_pause();
            if matches!(engine.status(), Status::Pausa) {
                "en pausa".into()
            } else if engine.busy() {
                "hablando".into()
            } else {
                "listo".into()
            }
        }
        Command::Reproducir(id) => {
            match engine.replay(paths.audios.join(id).with_extension("wav"), started) {
                Ok(()) => "hablando".into(),
                Err(error) => format!("error: {error:#}"),
            }
        }
        Command::Ultima => match history::latest(&paths.audios) {
            Ok(Some(path)) => match engine.replay(path, started) {
                Ok(()) => "hablando".into(),
                Err(error) => format!("error: {error:#}"),
            },
            Ok(None) => "No hay lecturas guardadas".into(),
            Err(error) => format!("error: {error:#}"),
        },
        Command::Parar => {
            engine.stop();
            "parado".into()
        }
        Command::Indicador => "indicador".into(),
        Command::Widget => "widget".into(),
        Command::Salir => "cerrando".into(),
        Command::Leer => {
            if engine.busy() {
                engine.stop();
                return "parado".into();
            }
            match engine.status() {
                Status::Cargando => return "cargando".into(),
                Status::Error(message) => return format!("error: {message}"),
                _ => {}
            }
            let selection_started = Instant::now();
            let selection = selection::read(!primary && engine.copy_selection()).await;
            tracing::info!(
                "leer selección: {:.3} s",
                selection_started.elapsed().as_secs_f64()
            );
            match selection {
                Some(text) => match engine.speak(text, started) {
                    Ok(()) => "hablando".into(),
                    Err(error) => format!("error: {error:#}"),
                },
                None => {
                    engine.finish_dictation();
                    tracing::info!("No hay texto seleccionado");
                    "No hay texto seleccionado".into()
                }
            }
        }
    }
}
pub async fn app(
    paths: &Paths,
    shared: Shared,
    hud: Option<crate::hud::HudSender>,
    stop: Arc<AtomicBool>,
    window: UiHandle,
    mut hud_actions: tokio::sync::mpsc::Receiver<crate::hud::HudAction>,
    tray_channel: (
        tokio::sync::mpsc::Sender<tray::Action>,
        tokio::sync::mpsc::Receiver<tray::Action>,
    ),
) -> Result<()> {
    std::fs::create_dir_all(&paths.data)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o600)
        .open(&paths.lock)
        .context("No se pudo abrir el candado")?;
    if let Err(error) = lock.try_lock_exclusive() {
        if error.kind() == std::io::ErrorKind::WouldBlock {
            client(paths, Command::Abrir).await?;
            return Ok(());
        }
        return Err(error).context("No se pudo tomar el candado");
    }
    if shared.get().copy_selection {
        crate::kitt::keyboard::warm_up();
    }
    if let Err(error) = std::fs::remove_file(&paths.socket)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        return Err(error).context("No se pudo borrar el socket huérfano");
    }
    let listener =
        UnixListener::bind(&paths.socket).context("No se pudo abrir el socket de control")?;
    let _guard = Guard {
        socket: paths.socket.clone(),
        _lock: lock,
    };
    std::fs::set_permissions(&paths.socket, std::fs::Permissions::from_mode(0o600))?;
    let sigint = signal_hook::flag::register(signal_hook::consts::SIGINT, stop.clone())?;
    let sigterm = signal_hook::flag::register(signal_hook::consts::SIGTERM, stop.clone())?;
    let mut settings = shared.get();
    let mut changes = shared.subscribe();
    // GnomeKit first: its icons and placements are preferred when it runs.
    crate::kitt::gnomekit::start(settings.gnomekit);
    let media = crate::kitt::media::Media::start()?;
    let mut media_active = false;
    let (player, stream) = match Player::open(settings.gain) {
        Ok((player, stream)) => (player, Some(stream)),
        Err(error) => {
            // Kitt still offers dictation, history and settings without a speaker.
            tracing::error!(%error, "No audio output at startup; it will be retried");
            (Player::detached(settings.gain), None)
        }
    };
    let mut audio = AudioRecovery::new(stream);
    let monitor = history::Monitor::start(paths.audios.clone(), shared.clone())?;
    let engine = Engine::start(shared.clone(), player.clone(), paths.audios.clone())?;
    engine.connect_dictation(window.clone());
    let (tray_tx, mut tray_rx) = tray_channel;
    let mut clicks = tray::Clicks::default();
    let mut popup_view: Option<View> = None;
    let mut popup_progress_at = Instant::now();
    let mut indicator = Indicator::start(
        tray_tx.clone(),
        View::new(&engine.status(), engine.busy(), false)
            .language(settings.language)
            .voice(&settings.voice_name),
    )
    .await;
    super::data_control::set_integrated(indicator.as_ref().is_some_and(Indicator::integrated));
    let mut feeder = crate::hud::feeder::Feeder::default();
    let mut meter_refresh = tokio::time::interval(Duration::from_millis(25));
    meter_refresh.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut refresh = tokio::time::interval(Duration::from_millis(50));
    let mut voice_view = (0, None, crate::kitt::translate::State::Idle);
    let mut playback_view = 0;
    let mut paused_view = false;
    let mut active_view = None;
    let mut history_revision = 0;
    let mut history_error = None;
    let mut has_last = false;
    let (shortcut_tx, mut shortcut_rx) = tokio::sync::mpsc::channel(8);
    let portal = tokio::spawn(shortcuts::run(shared.clone(), shortcut_tx, window.clone()));
    let (requests_tx, mut requests_rx) = tokio::sync::mpsc::channel(32);
    let mut connections = tokio::task::JoinSet::new();
    tracing::info!("Kitt está corriendo");
    let outcome: Result<()> = async {
        while !stop.load(Ordering::Acquire) {
            tokio::select! {
                result = changes.changed() => {
                    if result.is_ok() {
                        let next = changes.borrow_and_update().clone();
                        if settings.history_retention != next.history_retention {
                            let _ = monitor.tx.send(history::Maintenance::Retention(next.history_retention));
                        }
                        settings = next;
                        engine.configure(&settings);
                        player.set_gain(settings.gain);
                        if let Some(hud) = &hud { hud.configure(&settings); }
                        window.send(UiEvent::Refresh);

                    }
                }
                connection = listener.accept() => {
                    let (stream, _) = connection.context("Falló el socket de control")?;
                    let tx = requests_tx.clone();
                    connections.spawn(async move {
                        let (read, mut write) = stream.into_split();
                        let mut reader = BufReader::new(read);
                        let mut line = Vec::new();
                        let read = tokio::time::timeout(Duration::from_secs(2), async {
                            loop {
                                let buffer = reader.fill_buf().await?;
                                if buffer.is_empty() { return Ok::<bool, std::io::Error>(false); }
                                let n = buffer.iter().position(|b| *b == b'\n').map(|i| i+1).unwrap_or(buffer.len());
                                if line.len()+n>256 { return Ok(false); }
                                line.extend_from_slice(&buffer[..n]); reader.consume(n);
                                if line.last() == Some(&b'\n') { return Ok(true); }
                            }
                        }).await;
                        let response: String = if matches!(read, Ok(Ok(true))) {
                            if let Some(command) = std::str::from_utf8(&line).ok().and_then(Command::parse) {
                                let (reply_tx,reply_rx) = tokio::sync::oneshot::channel();
                                if tx.send((command,Instant::now(),reply_tx)).await.is_err() { return; }
                                reply_rx.await.unwrap_or_else(|_| "error: La app se está cerrando".into())
                            } else { "error: Orden desconocida".into() }
                        } else { "error: Se esperaba una línea de hasta 256 bytes".into() };
                        let response = response.replace(['\n','\r'], " ");
                        let _ = tokio::time::timeout(Duration::from_secs(2),write.write_all(format!("{response}\n").as_bytes())).await;
                    });
                }
                Some((command,started,reply)) = requests_rx.recv() => {
                    crate::kitt::gnomekit::user_action();
                    if command == Command::Abrir { window.send(UiEvent::OpenWindow); }
                    if command == Command::Indicador {
                        shared.indicator_preview.store(true, Ordering::Release);
                    }
                    if command == Command::Widget { window.send(UiEvent::PopupToggle); let _ = reply.send("widget".into()); continue; }
                    if matches!(command, Command::Leer | Command::Ultima | Command::Reproducir(_) | Command::Parar) { window.send(UiEvent::ClearSample); }
                    if plays_audio(&command) { audio.resume(); audio.check(&player, Instant::now()); }
                    let prepared = prepare_hud(hud.as_ref(), &engine, &command);
                    let response = execute(&engine,paths,command.clone(),started).await;
                    settle_hud(hud.as_ref(), prepared, &response);
                    let _ = reply.send(response);
                    if command == Command::Salir { break; }
                }
                Some(command) = shortcut_rx.recv() => {
                    crate::kitt::gnomekit::user_action();
                    if matches!(command, Command::Leer | Command::Ultima | Command::Reproducir(_) | Command::Parar) { window.send(UiEvent::ClearSample); }
                    if plays_audio(&command) { audio.resume(); audio.check(&player, Instant::now()); }
                    let prepared = prepare_hud(hud.as_ref(), &engine, &command);
                    let response = execute(&engine,paths,command.clone(),Instant::now()).await;
                    settle_hud(hud.as_ref(), prepared, &response); }
                Some(action) = clicks.next(&mut tray_rx) => {
                    if !matches!(action, tray::Action::DismissPopup | tray::Action::DismissDictationPopup) { crate::kitt::gnomekit::user_action(); }
                    let command = match action {
                        tray::Action::PrimaryClick if engine.busy() => Command::Pausa,
                        tray::Action::PrimaryClick => Command::Leer,
                        tray::Action::StepSentence(step) => {
                            if engine.busy() {
                                let reading = engine.reading();
                                let next = reading.current.saturating_add_signed(step);
                                if next < reading.ranges.len() && next != reading.current {
                                    engine.seek(next);
                                }
                            }
                            continue;
                        }
                        tray::Action::Saltar(index) => {
                            if engine.busy() { engine.seek(index); }
                            else if let Ok(Some(path)) = history::latest(&paths.audios)
                                && let Ok(text) = std::fs::read_to_string(path.with_extension("txt")) {
                                if let Err(error) = engine.reread(text, Instant::now()) { tracing::warn!(%error, "No se pudo saltar a la frase"); }
                                else { engine.seek(index); }
                            }
                            continue;
                        }
                        tray::Action::SniPopup(dictation, x, y) => {
                            let point = ((x, y) != (0, 0)).then_some((x, y));
                            window.send(UiEvent::SniPopup(dictation, point));
                            continue;
                        }
                        tray::Action::DictationSettings => {
                            window.send(UiEvent::DictationSettings);
                            continue;
                        }
                        tray::Action::DictationFolder => {
                            history::open_folder(super::dictations::directory(&paths.data));
                            continue;
                        }
                        tray::Action::CopyDictation => {
                            window.send(UiEvent::CopyDictation(super::dictations::directory(&paths.data)));
                            continue;
                        }
                        tray::Action::DictationOptions => { window.send(UiEvent::DictationPopup); continue; }
                        tray::Action::Dictate => Command::Dictar,
                        tray::Action::Ultima => Command::Ultima,
                        tray::Action::SiguienteVoz => Command::SiguienteVoz,
                        tray::Action::Pausa => Command::Pausa,
                        tray::Action::Detener => Command::Parar,
                        tray::Action::Salir => Command::Salir,
                        tray::Action::Leer | tray::Action::LeerPrimaria => Command::Leer,
                        tray::Action::Popup => { window.send(UiEvent::PopupToggle); continue; }
                        tray::Action::DismissPopup => { window.send(UiEvent::PopupHide); continue; }
                        tray::Action::DismissDictationPopup => { window.send(UiEvent::HideDictationPopup); continue; }
                        tray::Action::AbrirVoces => {
                            window.send(UiEvent::OpenVoices);
                            continue;
                        }
                        tray::Action::AbrirConfiguracion => {
                            window.send(UiEvent::OpenWindow);
                            window.send(UiEvent::Refresh);
                            continue;
                        }
                        tray::Action::Carpeta => {
                            history::open_folder(paths.audios.clone());
                            continue;
                        }
                    };
                    if matches!(command, Command::Leer | Command::Ultima | Command::Reproducir(_) | Command::Parar) { window.send(UiEvent::ClearSample); }
                    if plays_audio(&command) { audio.resume(); audio.check(&player, Instant::now()); }
                    let prepared = prepare_hud(hud.as_ref(), &engine, &command);
                    let response = execute_selection(&engine,paths,command.clone(),Instant::now(),matches!(action, tray::Action::LeerPrimaria | tray::Action::PrimaryClick)).await;
                    settle_hud(hud.as_ref(), prepared, &response);
                    tracing::debug!(%response, "Orden de la bandeja atendida");
                    if command == Command::Salir { break; }
                }
                Some(action) = hud_actions.recv() => {
                    let command = match action { crate::hud::HudAction::TogglePause => Command::Pausa, crate::hud::HudAction::Stop => Command::Parar };
                    if command == Command::Parar { window.send(UiEvent::ClearSample); }
                    let _ = execute(&engine,paths,command,Instant::now()).await;
                }
                Some(_) = connections.join_next(), if !connections.is_empty() => {}
                () = async { match indicator.as_mut() { Some(i) => i.kit_changed().await, None => std::future::pending().await } } => {
                    if let Some(indicator) = indicator.as_mut() { indicator.switch().await; }
                }
                _ = meter_refresh.tick(), if hud.as_ref().is_some_and(crate::hud::HudSender::enabled) && (player.is_playing() || feeder.active()) => {
                    if let Some(hud) = &hud {
                        feeder.update(player.sounding(), player.level(), Instant::now(), |event| hud.send(event));
                    }
                }
                _ = refresh.tick() => {
                    audio.check(&player, Instant::now());
                    if shared.indicator_preview.swap(false, Ordering::AcqRel) && !engine.busy()
                        && let Some(hud) = &hud { hud.send(crate::hud::HudEvent::Preview); }

                    let actions = {
                        let mut actions = shared.actions.lock().unwrap_or_else(|e| e.into_inner());
                        if engine.busy() { let mut ready = Vec::new(); actions.retain(|a| { if matches!(a, crate::kitt::tts::VoiceAction::Sample(_) | crate::kitt::tts::VoiceAction::Preview(_) | crate::kitt::tts::VoiceAction::Parar | crate::kitt::tts::VoiceAction::Pausa) { ready.push(a.clone()); false } else { true } }); ready }
                        else { std::mem::take(&mut *actions) }
                    };
                    if actions.iter().any(|a| matches!(a, crate::kitt::tts::VoiceAction::Sample(_) | crate::kitt::tts::VoiceAction::Preview(_))) { audio.resume(); }
                    for action in actions { if let Err(error) = engine.action(action) { tracing::warn!(%error, "No se pudo atender la petición de voces"); } }
                    let current_voice_view = (shared.voices.lock().unwrap_or_else(|e| e.into_inner()).len(), shared.voice_message.lock().unwrap_or_else(|e| e.into_inner()).clone(), shared.translator.state());
                    if std::mem::take(&mut shared.preview.lock().unwrap_or_else(|e| e.into_inner()).changed) {
                        window.send(UiEvent::Refresh);
                    }
                    if voice_view != current_voice_view {
                        if voice_view.1 != current_voice_view.1 && let Some(detail) = &current_voice_view.1 {
                            window.send(UiEvent::VoiceError(detail.clone()));
                        }
                        voice_view = current_voice_view;
                        window.send(UiEvent::Refresh);
                    }
                    let actions = std::mem::take(&mut *shared.history_actions.lock().unwrap_or_else(|e| e.into_inner()));
                    for action in actions {
                        let result = match action {
                            history::Action::Play(id) => {
                                let path = paths.audios.join(&id).with_extension("wav");
                                let active = shared.history_active.lock().unwrap_or_else(|e| e.into_inner()).active.as_ref() == Some(&path);
                                if active && engine.busy() { engine.toggle_pause(); Ok(()) }
                                else { engine.replay(path, Instant::now()) }
                            },
                            history::Action::Read(id) => {
                                let text = shared.history.lock().unwrap_or_else(|e| e.into_inner()).entries.iter().find(|e| e.id == id).map(|e| e.text.clone());
                                if let Some(text) = text { engine.reread(text, Instant::now()) } else { Ok(()) }
                            },
                            history::Action::Delete(id) => monitor.tx.send(history::Maintenance::Delete(id)).map_err(Into::into),
                            history::Action::DeleteAll => monitor.tx.send(history::Maintenance::DeleteAll).map_err(Into::into),
                            history::Action::Folder => { history::open_folder(paths.audios.clone()); Ok(()) },
                        };
                        if let Err(error) = result {
                            tracing::warn!(%error, "No se pudo atender la petición del historial");
                            let detail = error.to_string();
                            window.send(UiEvent::HistoryError(detail));
                        }
                    }
                    let catalog = shared.history.lock().unwrap_or_else(|e| e.into_inner());
                    if catalog.revision != history_revision {
                        history_revision = catalog.revision;
                        if history_error != catalog.error {
                            history_error = catalog.error.clone();
                            if let Some(detail) = &history_error { window.send(UiEvent::HistoryError(detail.clone())); }
                        }
                        has_last = !catalog.entries.is_empty();
                        window.send(UiEvent::Refresh);
                    }

                }
            }
            if !engine.busy() { shared.history_active.lock().unwrap_or_else(|e| e.into_inner()).active = None; }
            let active = shared.history_active.lock().unwrap_or_else(|e| e.into_inner()).active.clone();
            if active != active_view { active_view = active; window.send(UiEvent::Refresh); }
            let paused = matches!(engine.status(), Status::Pausa);
            if paused != paused_view {
                paused_view = paused;
                if let Some(hud) = &hud { hud.send(crate::hud::HudEvent::Paused(paused)); }
            }
            let playback = match engine.status() { Status::Hablando=>1, Status::Pausa=>2, _=>0 };
            if playback != playback_view {
                playback_view=playback;
                window.send(UiEvent::PlaybackStatus(playback));
            }
            media_active = settings.pause_media && (player.sounding() || (media_active && engine.busy()));
            media.set(media_active);
            let mut view = View::new(&engine.status(), engine.busy(), has_last).language(settings.language).voice(&settings.voice_name);
            view.dictating=engine.dictating();
            if let Some(indicator) = indicator.as_mut() { indicator.update(view.clone()); }
            super::data_control::set_integrated(indicator.as_ref().is_some_and(Indicator::integrated));
            if popup_progress_at.elapsed() >= Duration::from_millis(100) || popup_view.as_ref().is_none_or(|old| old.busy != view.busy || old.paused != view.paused) {
                view.reading = engine.reading();
                popup_progress_at = Instant::now();
            } else if let Some(old) = &popup_view { view.reading = old.reading.clone(); }
            view.voices = crate::widget::model::reader_voices(&settings, &shared.voices.lock().unwrap_or_else(|e| e.into_inner())).iter().map(|v| (v.name.clone(), v.path.to_string_lossy().into_owned())).collect();
            view.latest = shared.history.lock().unwrap_or_else(|e| e.into_inner()).entries.first().map(|e| crate::kitt::tray::LastReading { text: e.text.clone(), created: e.created.timestamp(), duration: e.duration_s.round() as u64 });
            if popup_view.as_ref() != Some(&view) {
                popup_view = Some(view.clone());

                window.send(UiEvent::PopupView(view));
            }

        }
        Ok(())
    }.await;
    if let Some(hud) = &hud {
        hud.send(crate::hud::HudEvent::Reset);
    }
    if let Some(indicator) = &indicator {
        indicator.shutdown().await;
    }
    portal.abort();
    let _ = portal.await;
    // Da tiempo a entregar la respuesta de salir antes de cerrar las conexiones.
    let _ = tokio::time::timeout(Duration::from_millis(100), async {
        while connections.join_next().await.is_some() {}
    })
    .await;
    connections.abort_all();
    engine.shutdown();
    monitor.shutdown();
    media.shutdown();
    signal_hook::low_level::unregister(sigint);
    signal_hook::low_level::unregister(sigterm);
    tracing::info!("Kitt se cerró");
    outcome
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audio_retry_waits_longer_each_time_up_to_a_minute() {
        let now = Instant::now();
        let mut backoff = Backoff::default();
        assert!(backoff.due(now));
        assert_eq!(backoff.failed(now), Duration::from_secs(1));
        assert!(!backoff.due(now + Duration::from_millis(500)));
        assert!(backoff.due(now + Duration::from_secs(1)));
        let waits: Vec<_> = (0..8).map(|_| backoff.failed(now).as_secs()).collect();
        assert_eq!(waits, [2, 4, 8, 16, 32, 60, 60, 60]);
        backoff.reset();
        assert!(backoff.due(now));
        assert_eq!(backoff.failed(now), Duration::from_secs(1));
    }
    /// A fake output whose reopen succeeds but breaks again unless the buffer is big
    /// enough, like an overloaded device.
    struct FlakyOutput {
        broken: std::cell::Cell<bool>,
        reopens: std::cell::Cell<u32>,
        scale: std::cell::Cell<u32>,
        works_from_scale: Option<u32>,
        open_fails: bool,
    }
    impl FlakyOutput {
        fn new(works_from_scale: Option<u32>, open_fails: bool) -> Self {
            Self {
                broken: std::cell::Cell::new(true),
                reopens: std::cell::Cell::new(0),
                scale: std::cell::Cell::new(1),
                works_from_scale,
                open_fails,
            }
        }
        /// The device thread runs: the stream breaks again unless the buffer is enough.
        fn run(&self) {
            if self.works_from_scale.is_none_or(|w| self.scale.get() < w) {
                self.broken.set(true);
            }
        }
    }
    impl AudioOutput for FlakyOutput {
        type Stream = ();
        fn broken(&self) -> bool {
            self.broken.get()
        }
        fn reopen(&self) -> Result<()> {
            self.reopens.set(self.reopens.get() + 1);
            if self.open_fails {
                bail!("no device");
            }
            self.broken.set(false);
            Ok(())
        }
        fn grow_buffer(&self) -> bool {
            let next = (self.scale.get() * 2).min(16);
            let grew = next != self.scale.get();
            self.scale.set(next);
            grew
        }
    }
    #[test]
    fn audio_recovery_does_not_loop_when_reopen_breaks_again() {
        let output = FlakyOutput::new(None, false);
        let mut audio = AudioRecovery::<()>::new(None);
        let start = Instant::now();
        // Ten minutes of 50 ms ticks.
        for tick in 0..12_000u32 {
            audio.check(&output, start + Duration::from_millis(50) * tick);
            output.run();
        }
        assert_eq!(
            output.reopens.get(),
            AudioRecovery::<()>::MAX_FAILURES,
            "parks after the limit instead of reopening every tick"
        );
        assert!(audio.parked);
        assert!(
            output.scale.get() > 1,
            "each unstable recovery grows the buffer"
        );
        // A playback command tries again once.
        audio.resume();
        audio.check(&output, start + Duration::from_secs(601));
        assert_eq!(output.reopens.get(), AudioRecovery::<()>::MAX_FAILURES + 1);
    }
    #[test]
    fn audio_recovery_settles_with_a_bigger_buffer() {
        let output = FlakyOutput::new(Some(4), false);
        let mut audio = AudioRecovery::<()>::new(None);
        let start = Instant::now();
        for tick in 0..2_000u32 {
            audio.check(&output, start + Duration::from_millis(50) * tick);
            output.run();
        }
        assert!(!output.broken());
        assert_eq!(output.scale.get(), 4);
        assert_eq!(output.reopens.get(), 3);
        assert!(!audio.parked);
        assert_eq!(
            audio.failures, 0,
            "a stable output clears the failure count"
        );
    }
    #[test]
    fn audio_recovery_waits_between_failed_opens() {
        let output = FlakyOutput::new(None, true);
        let mut audio = AudioRecovery::<()>::new(None);
        let start = Instant::now();
        for tick in 0..200u32 {
            audio.check(&output, start + Duration::from_millis(50) * tick);
        }
        // Ten seconds: attempts at 0 s, 1 s, 3 s and 7 s.
        assert_eq!(output.reopens.get(), 4);
    }
    #[test]
    fn only_playback_commands_wake_the_audio() {
        assert!(plays_audio(&Command::Leer));
        assert!(plays_audio(&Command::Reproducir("x".into())));
        assert!(!plays_audio(&Command::Dictar));
        assert!(!plays_audio(&Command::Parar));
    }
    #[test]
    fn protocol() {
        for c in [
            Command::Abrir,
            Command::Leer,
            Command::Dictar,
            Command::Parar,
            Command::Pausa,
            Command::Ultima,
            Command::Reproducir("2026-11-12_10-00-00-2".into()),
            Command::Estado,
            Command::SiguienteVoz,
            Command::Salir,
        ] {
            assert_eq!(Command::parse(&format!("{}\n", c.as_str())), Some(c));
        }
        for invalid in [
            "",
            "hablar",
            "leer\nparar",
            "leer texto",
            "reproducir ../otro",
            "reproducir",
            "reproducir 2026-11-12_10-00-00/otro",
        ] {
            assert_eq!(Command::parse(invalid), None);
        }
    }
}
