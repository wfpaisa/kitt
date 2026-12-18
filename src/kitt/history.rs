// Basado en Hex (https://github.com/anomalyco/hex, licencia MIT).
use anyhow::{Context, Result};
use std::{
    fs::{self, File, OpenOptions},
    io::BufWriter,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Sender},
    },
    thread::{self, JoinHandle},
    time::SystemTime,
};

const RATE: u32 = 24_000;
enum Message {
    Begin(SystemTime, String, String, u64),
    Chunk(Arc<[f32]>),
    Voice(String),
    Reader(ReaderArchive),
    /// El texto mostrado cambió (traducción por partes): conserva los tramos ya anotados.
    ReaderText(String, Vec<std::ops::Range<usize>>),
    Phrase(usize),
    End,
}
pub struct History {
    tx: Sender<Message>,
    worker: JoinHandle<()>,
}
pub struct Recording(Sender<Message>);
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ReaderArchive {
    pub text: String,
    pub ranges: Vec<std::ops::Range<usize>>,
    pub spans: Vec<(usize, usize, usize)>,
}
pub fn reader_archive(path: &Path) -> Option<ReaderArchive> {
    let metadata: Metadata =
        serde_json::from_slice(&fs::read(path.with_extension("json")).ok()?).ok()?;
    let archive = metadata.reader?;
    if archive
        .ranges
        .iter()
        .any(|r| archive.text.get(r.clone()).is_none())
        || archive
            .spans
            .iter()
            .any(|(index, start, end)| *index >= archive.ranges.len() || start > end)
    {
        return None;
    }
    Some(archive)
}
impl Recording {
    pub fn reader(&self, text: String, ranges: Vec<std::ops::Range<usize>>) {
        let _ = self.0.send(Message::Reader(ReaderArchive {
            text,
            ranges,
            spans: Vec::new(),
        }));
    }
    pub fn reader_text(&self, text: String, ranges: Vec<std::ops::Range<usize>>) {
        let _ = self.0.send(Message::ReaderText(text, ranges));
    }
    pub fn phrase(&self, index: usize) {
        let _ = self.0.send(Message::Phrase(index));
    }
    pub fn push(&self, samples: Arc<[f32]>) {
        // Canal sin espera: el disco no participa en la entrega del primer sonido.
        let _ = self.0.send(Message::Chunk(samples));
    }
}
impl Recording {
    /// La lectura siguió con otra voz: se anota «Iker → Abril».
    pub fn voice(&self, name: &str) {
        let _ = self.0.send(Message::Voice(name.to_owned()));
    }
}
impl Drop for Recording {
    fn drop(&mut self) {
        let _ = self.0.send(Message::End);
    }
}
impl History {
    #[cfg(test)]
    pub fn start(directory: PathBuf) -> Result<Self> {
        Self::start_protected(directory, Default::default())
    }
    pub fn start_protected(
        directory: PathBuf,
        access: Arc<std::sync::Mutex<Access>>,
    ) -> Result<Self> {
        let (tx, rx) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("kitt-escritor".into())
            .spawn(move || {
                let mut current: Option<Saved> = None;
                for message in rx {
                    let result = match message {
                        Message::Begin(time, text, voice, generation) => {
                            let stamp = chrono::DateTime::<chrono::Local>::from(time)
                                .format("%Y-%m-%d_%H-%M-%S")
                                .to_string();
                            match Saved::new(&directory, &stamp, text, voice, time) {
                                Ok(saved) => {
                                    let mut access =
                                        access.lock().unwrap_or_else(|e| e.into_inner());
                                    if access.generation == generation {
                                        access.active = Some(saved.wav.clone());
                                    }
                                    current = Some(saved);
                                    Ok(())
                                }
                                Err(error) => Err(error),
                            }
                        }
                        Message::Chunk(samples) => {
                            if let Some(saved) = current.as_mut() {
                                saved.push(&samples)
                            } else {
                                Ok(())
                            }
                        }
                        Message::Voice(name) => {
                            if let Some(saved) = current.as_mut()
                                && !saved.voice.ends_with(name.as_str())
                            {
                                saved.voice = format!("{} → {name}", saved.voice);
                            }
                            Ok(())
                        }
                        Message::Reader(archive) => {
                            if let Some(saved) = current.as_mut() {
                                saved.reader = Some(archive);
                            }
                            Ok(())
                        }
                        Message::ReaderText(text, ranges) => {
                            if let Some(saved) = current.as_mut() {
                                if let Some(reader) = saved.reader.as_mut() {
                                    reader.text = text.clone();
                                    reader.ranges = ranges;
                                }
                                // El historial y la ventanita muestran lo que se oyó.
                                saved.text = text;
                            }
                            Ok(())
                        }
                        Message::Phrase(index) => {
                            if let Some(saved) = current.as_mut() {
                                saved.phrase(index);
                            }
                            Ok(())
                        }
                        Message::End => {
                            if let Some(saved) = current.take() {
                                saved.finish()
                            } else {
                                Ok(())
                            }
                        }
                    };
                    if let Err(error) = result {
                        current = None;
                        tracing::warn!(%error, "No se pudo guardar la lectura");
                    }
                }
            })
            .context("No se pudo iniciar el escritor de audios")?;
        Ok(Self { tx, worker })
    }
    pub fn begin(&self, text: &str, voice: &str, generation: u64) -> Recording {
        let _ = self.tx.send(Message::Begin(
            SystemTime::now(),
            text.to_owned(),
            voice.to_owned(),
            generation,
        ));
        Recording(self.tx.clone())
    }
    pub fn shutdown(self) {
        drop(self.tx);
        if self.worker.join().is_err() {
            tracing::warn!("El escritor de audios terminó de forma inesperada");
        }
    }
}
struct Saved {
    reader: Option<ReaderArchive>,
    phrase: Option<(usize, usize)>,
    writer: Option<hound::WavWriter<BufWriter<File>>>,
    pending: PathBuf,
    wav: PathBuf,
    txt: PathBuf,
    text: String,
    voice: String,
    created: SystemTime,
    samples: usize,
    published: bool,
}
fn reserve(directory: &Path, stamp: &str) -> Result<(PathBuf, File)> {
    for suffix in 1u64.. {
        let name = if suffix == 1 {
            stamp.to_owned()
        } else {
            format!("{stamp}-{suffix}")
        };
        let path = directory.join(name).with_extension("txt");
        if ["txt", "wav", "json", "wav.part"]
            .iter()
            .any(|extension| path.with_extension(extension).exists())
        {
            continue;
        }
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path.with_extension("pending"))
        {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        }
    }
    anyhow::bail!("No se encontró un nombre libre para la lectura")
}
impl Saved {
    fn new(
        directory: &Path,
        stamp: &str,
        text: String,
        voice: String,
        created: SystemTime,
    ) -> Result<Self> {
        fs::create_dir_all(directory)?;
        let (txt, _) = reserve(directory, stamp)?;
        let wav = txt.with_extension("wav");
        let pending = txt.with_extension("wav.part");
        let mut saved = Self {
            reader: None,
            phrase: None,
            writer: None,
            pending,
            wav,
            txt,
            text,
            voice,
            created,
            samples: 0,
            published: false,
        };
        saved.writer = Some(hound::WavWriter::create(
            &saved.pending,
            hound::WavSpec {
                channels: 1,
                sample_rate: RATE,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )?);
        Ok(saved)
    }
    fn push(&mut self, samples: &[f32]) -> Result<()> {
        if let Some(writer) = self.writer.as_mut() {
            for &sample in samples {
                let value = if sample.is_finite() {
                    sample.clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                writer.write_sample((value * i16::MAX as f32).round() as i16)?;
            }
            self.samples += samples.len();
        }
        Ok(())
    }
    fn phrase(&mut self, index: usize) {
        if let Some((previous, start)) = self.phrase.take()
            && let Some(reader) = &mut self.reader
        {
            reader.spans.push((previous, start, self.samples));
        }
        self.phrase = Some((index, self.samples));
    }
    fn finish(mut self) -> Result<()> {
        self.phrase(0);
        self.phrase = None;
        if let Some(writer) = self.writer.take() {
            writer.finalize()?;
        }
        if self.samples < RATE as usize / 2 {
            return Ok(());
        }
        fs::write(&self.txt, &self.text)?;
        let metadata = Metadata {
            voice: self.voice.clone(),
            duration_s: self.samples as f64 / f64::from(RATE),
            created: chrono::DateTime::<chrono::Utc>::from(self.created).timestamp(),
            chars: self.text.chars().count(),
            reader: self.reader.take(),
        };
        crate::kitt::settings::write_atomic(
            &self.txt.with_extension("json"),
            &serde_json::to_vec(&metadata)?,
        )?;
        fs::rename(&self.pending, &self.wav)?;
        self.published = true;
        Ok(())
    }
}
impl Drop for Saved {
    fn drop(&mut self) {
        drop(self.writer.take());
        let _ = fs::remove_file(self.txt.with_extension("pending"));
        if !self.published {
            let _ = fs::remove_file(&self.pending);
            let _ = fs::remove_file(&self.txt);
            let _ = fs::remove_file(self.txt.with_extension("json"));
        }
    }
}
pub fn latest(directory: &Path) -> Result<Option<PathBuf>> {
    Ok(list(directory).into_iter().next().map(|e| e.wav))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HistoryRetention {
    Day,
    #[default]
    Week,
    Month,
    Forever,
    Off,
}
impl HistoryRetention {
    pub const ALL: [Self; 5] = [Self::Day, Self::Week, Self::Month, Self::Forever, Self::Off];
    pub fn days(self) -> Option<i64> {
        match self {
            Self::Day => Some(1),
            Self::Week => Some(7),
            Self::Month => Some(30),
            Self::Forever | Self::Off => None,
        }
    }
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Metadata {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reader: Option<ReaderArchive>,
    voice: String,
    duration_s: f64,
    created: i64,
    chars: usize,
}
#[derive(Clone, Debug)]
pub struct Entry {
    pub id: String,
    pub wav: PathBuf,
    pub text: String,
    pub voice: String,
    pub duration_s: f64,
    pub created: chrono::DateTime<chrono::Local>,
}
// Solo estos nombres pueden entrar al historial o a las operaciones de borrado.
pub fn valid_id(id: &str) -> bool {
    let Some(stamp) = id.get(..19) else {
        return false;
    };
    stamp.bytes().enumerate().all(|(i, c)| match i {
        4 | 7 | 13 | 16 => c == b'-',
        10 => c == b'_',
        _ => c.is_ascii_digit(),
    }) && chrono::NaiveDateTime::parse_from_str(stamp, "%Y-%m-%d_%H-%M-%S").is_ok()
        && (id.len() == 19
            || id.get(19..20) == Some("-")
                && id.get(20..).is_some_and(|n| {
                    !n.is_empty()
                        && n.bytes().all(|c| c.is_ascii_digit())
                        && n.parse::<u64>().is_ok_and(|n| n >= 2)
                }))
}
fn read_entry(wav: PathBuf) -> Option<Entry> {
    use chrono::TimeZone;
    let id = wav.file_stem()?.to_str()?.to_owned();
    if !valid_id(&id)
        || wav.with_extension("wav.part").exists()
        || wav.with_extension("pending").exists()
    {
        return None;
    }
    let text = fs::read_to_string(wav.with_extension("txt")).ok()?;
    if text.trim().is_empty() {
        return None;
    }
    let reader = hound::WavReader::open(&wav).ok()?;
    let spec = reader.spec();
    if spec.sample_rate == 0 || spec.channels == 0 || reader.duration() == 0 {
        return None;
    }
    let expected = u64::from(reader.len()) * u64::from(spec.bits_per_sample.div_ceil(8));
    if fs::metadata(&wav).ok()?.len() < expected.saturating_add(44) {
        return None;
    }
    let duration = f64::from(reader.duration()) / f64::from(spec.sample_rate);
    let metadata = match fs::read(wav.with_extension("json")) {
        Ok(raw) => Some(serde_json::from_slice::<Metadata>(&raw).ok()?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return None,
    };
    let created = if let Some(m) = &metadata {
        if !m.duration_s.is_finite() || m.duration_s < 0.0 {
            return None;
        }
        chrono::Local.timestamp_opt(m.created, 0).single()?
    } else {
        chrono::NaiveDateTime::parse_from_str(id.get(..19)?, "%Y-%m-%d_%H-%M-%S")
            .ok()
            .and_then(|d| chrono::Local.from_local_datetime(&d).earliest())
            .or_else(|| {
                fs::metadata(&wav)
                    .ok()?
                    .modified()
                    .ok()
                    .map(chrono::DateTime::from)
            })?
    };
    Some(Entry {
        id,
        wav,
        text,
        voice: metadata
            .as_ref()
            .map_or_else(|| "—".into(), |m| m.voice.clone()),
        duration_s: metadata.map_or(duration, |m| m.duration_s),
        created,
    })
}
pub fn list(directory: &Path) -> Vec<Entry> {
    let Ok(files) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut entries: Vec<_> = files
        .flatten()
        .filter(|f| f.file_type().is_ok_and(|t| t.is_file()))
        .map(|f| f.path())
        .filter(|p| p.extension().is_some_and(|e| e == "wav"))
        .filter_map(read_entry)
        .collect();
    entries.sort_by(|a, b| {
        b.created.cmp(&a.created).then_with(|| {
            let suffix = |id: &str| {
                id.get(20..)
                    .and_then(|n| n.parse::<u64>().ok())
                    .unwrap_or(1)
            };
            suffix(&b.id).cmp(&suffix(&a.id))
        })
    });
    entries
}
pub fn delete(directory: &Path, id: &str) -> Result<()> {
    anyhow::ensure!(valid_id(id), "Identificador de lectura inválido");
    let base = directory.join(id);
    // La reserva protege la grabación hasta que se publica el WAV completo.
    if base.with_extension("wav.part").exists() || base.with_extension("pending").exists() {
        return Ok(());
    }
    for extension in ["txt", "json", "wav"] {
        match fs::remove_file(base.with_extension(extension)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
#[derive(Default)]
pub struct Access {
    pub active: Option<PathBuf>,
    pub generation: u64,
    deleting: std::collections::HashSet<PathBuf>,
}
fn ids(directory: &Path) -> Result<Vec<String>> {
    let files = match fs::read_dir(directory) {
        Ok(files) => files,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut ids = std::collections::HashSet::new();
    for file in files {
        let path = file?.path();
        if path
            .extension()
            .is_some_and(|e| e == "wav" || e == "txt" || e == "json")
            && let Some(id) = path
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|id| valid_id(id))
        {
            ids.insert(id.to_owned());
        }
    }
    Ok(ids.into_iter().collect())
}
#[allow(
    dead_code,
    reason = "La aplicación usa el borrado protegido; esta operación base se verifica por separado"
)]
pub fn delete_all(directory: &Path) -> Result<()> {
    for id in ids(directory)? {
        delete(directory, &id)?;
    }
    Ok(())
}
fn delete_guarded(directory: &Path, id: &str, access: &std::sync::Mutex<Access>) -> Result<bool> {
    let path = directory.join(id).with_extension("wav");
    {
        let mut access = access.lock().unwrap_or_else(|e| e.into_inner());
        if access.active.as_ref() == Some(&path) {
            return Ok(false);
        }
        access.deleting.insert(path.clone());
    }
    let result = delete(directory, id);
    access
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .deleting
        .remove(&path);
    result.map(|()| !path.exists())
}
pub fn prune(
    directory: &Path,
    retention: HistoryRetention,
    now: i64,
    access: &std::sync::Mutex<Access>,
) -> Result<usize> {
    let mut removed = 0;
    if let Some(days) = retention.days() {
        for entry in list(directory) {
            if entry.created.timestamp() < now.saturating_sub(days * 86_400)
                && delete_guarded(directory, &entry.id, access)?
            {
                removed += 1;
            }
        }
    }
    Ok(removed)
}
impl Access {
    pub fn replay(&mut self, path: &Path) -> Result<()> {
        anyhow::ensure!(!self.deleting.contains(path), "La lectura se está borrando");
        self.active = Some(path.to_owned());
        Ok(())
    }
}
#[derive(Clone)]
pub enum Action {
    Play(String),
    Read(String),
    Delete(String),
    DeleteAll,
    Folder,
}
#[derive(Default)]
pub struct Catalog {
    pub entries: Arc<Vec<Entry>>,
    pub bytes: u64,
    pub revision: u64,
    pub error: Option<String>,
}
pub enum Maintenance {
    Retention(HistoryRetention),
    Delete(String),
    DeleteAll,
}
pub struct Monitor {
    pub tx: Sender<Maintenance>,
    stop: Arc<std::sync::atomic::AtomicBool>,
    worker: Option<JoinHandle<()>>,
}
impl Monitor {
    pub fn start(directory: PathBuf, shared: crate::kitt::settings::Shared) -> Result<Self> {
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let shutdown = stop.clone();
        let worker = thread::Builder::new()
            .name("kitt-historial".into())
            .spawn(move || {
                let mut retention = shared.get().history_retention;
                let mut prune_at = std::time::Instant::now();
                let mut stamp = None;
                let mut reload = true;
                while !shutdown.load(std::sync::atomic::Ordering::Acquire) {
                    let message = rx.recv_timeout(std::time::Duration::from_millis(500)).ok();
                    let result: Result<()> = (|| {
                        if let Some(message) = message {
                            match message {
                                Maintenance::Retention(value) => {
                                    retention = value;
                                    prune_at = std::time::Instant::now();
                                }
                                Maintenance::Delete(id) => {
                                    delete_guarded(&directory, &id, &shared.history_active)?;
                                }
                                Maintenance::DeleteAll => {
                                    for id in ids(&directory)? {
                                        delete_guarded(&directory, &id, &shared.history_active)?;
                                    }
                                }
                            }
                            reload = true;
                        }
                        if std::time::Instant::now() >= prune_at {
                            let count = prune(
                                &directory,
                                retention,
                                chrono::Utc::now().timestamp(),
                                &shared.history_active,
                            )?;
                            tracing::info!(borradas = count, "Retención del historial aplicada");
                            prune_at =
                                std::time::Instant::now() + std::time::Duration::from_secs(3600);
                            reload = true;
                        }
                        let changed = fs::metadata(&directory).and_then(|m| m.modified()).ok();
                        if reload || stamp != changed {
                            let entries = Arc::new(list(&directory));
                            let bytes = fs::read_dir(&directory)
                                .into_iter()
                                .flatten()
                                .flatten()
                                .filter_map(|f| f.metadata().ok())
                                .filter(|m| m.is_file())
                                .map(|m| m.len())
                                .sum();
                            let mut catalog =
                                shared.history.lock().unwrap_or_else(|e| e.into_inner());
                            catalog.entries = entries;
                            catalog.bytes = bytes;
                            catalog.revision += 1;
                            catalog.error = None;
                            stamp = changed;
                            reload = false;
                        }
                        Ok(())
                    })();
                    if let Err(error) = result {
                        tracing::warn!(%error, "No se pudo actualizar el historial");
                        let mut catalog = shared.history.lock().unwrap_or_else(|e| e.into_inner());
                        catalog.error = Some(error.to_string());
                        catalog.revision += 1;
                    }
                }
            })?;
        Ok(Self {
            tx,
            stop,
            worker: Some(worker),
        })
    }
    pub fn shutdown(self) {
        drop(self);
    }
}
impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Release);
        if self
            .worker
            .take()
            .is_some_and(|worker| worker.join().is_err())
        {
            tracing::warn!("El hilo del historial terminó de forma inesperada");
        }
    }
}

pub fn open_folder(directory: PathBuf) {
    tokio::spawn(async move {
        let outcome: Result<()> = async {
            fs::create_dir_all(&directory)?;
            let mut command = tokio::process::Command::new("xdg-open");
            super::gpu::scrub(command.as_std_mut());
            let status = command.arg(directory).status().await?;
            anyhow::ensure!(status.success(), "xdg-open terminó con {status}");
            Ok(())
        }
        .await;
        if let Err(error) = outcome {
            tracing::warn!(%error, "No se pudo abrir la carpeta de audios");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn save_at(dir: &Path, stamp: &str, created: i64) -> Result<PathBuf> {
        let time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(created as u64);
        let mut saved = Saved::new(
            dir,
            stamp,
            "Texto original con ñ".into(),
            "Noa".into(),
            time,
        )?;
        let wav = saved.wav.clone();
        saved.push(&vec![0.25; 24_000])?;
        saved.finish()?;
        Ok(wav)
    }
    #[test]
    fn metadata_and_legacy_pairs() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let created = 1_794_480_000;
        let wav = save_at(dir.path(), "2026-11-12_10-00-00", created)?;
        let metadata: Metadata = serde_json::from_slice(&fs::read(wav.with_extension("json"))?)?;
        assert_eq!(metadata.voice, "Noa");
        assert_eq!(metadata.duration_s, 1.0);
        assert_eq!(metadata.created, created);
        assert_eq!(metadata.chars, "Texto original con ñ".chars().count());
        let entries = list(dir.path());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].voice, "Noa");
        assert_eq!(entries[0].duration_s, 1.0);
        assert_eq!(entries[0].created.timestamp(), created);
        fs::remove_file(wav.with_extension("json"))?;
        let entries = list(dir.path());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].voice, "—");
        assert_eq!(entries[0].duration_s, 1.0);
        assert_eq!(
            entries[0].created.format("%Y-%m-%d_%H-%M-%S").to_string(),
            "2026-11-12_10-00-00"
        );
        Ok(())
    }
    #[test]
    fn broken_and_pending_files_are_ignored() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let wav = save_at(dir.path(), "2026-11-12_10-00-00", 1_794_480_000)?;
        for pending in ["pending", "wav.part"] {
            fs::write(wav.with_extension(pending), [])?;
            assert!(list(dir.path()).is_empty());
            fs::remove_file(wav.with_extension(pending))?;
        }
        fs::write(wav.with_extension("json"), b"{incompleto")?;
        assert!(list(dir.path()).is_empty());
        fs::remove_file(wav.with_extension("json"))?;
        fs::remove_file(wav.with_extension("txt"))?;
        assert!(list(dir.path()).is_empty());
        fs::write(wav.with_extension("txt"), "Texto")?;
        let bytes = fs::read(&wav)?;
        fs::write(&wav, &bytes[..bytes.len() - 100])?;
        assert!(list(dir.path()).is_empty());
        fs::write(&wav, b"roto")?;
        assert!(list(dir.path()).is_empty());
        fs::remove_file(&wav)?;
        assert!(list(dir.path()).is_empty());
        Ok(())
    }
    #[test]
    fn retention_with_injected_clock_and_active_reading() -> Result<()> {
        let now = 1_794_480_000;
        for retention in HistoryRetention::ALL {
            let dir = tempfile::tempdir()?;
            let ages = [0, 1, 2, 7, 8, 30, 31];
            for (i, days) in ages.into_iter().enumerate() {
                save_at(
                    dir.path(),
                    &format!("2026-11-12_10-00-0{i}"),
                    now - days * 86_400,
                )?;
            }
            let access = std::sync::Mutex::new(Access::default());
            let expected = retention.days().map_or(0, |limit| {
                ages.into_iter().filter(|days| *days > limit).count()
            });
            assert_eq!(prune(dir.path(), retention, now, &access)?, expected);
            assert_eq!(list(dir.path()).len(), ages.len() - expected);
        }
        let dir = tempfile::tempdir()?;
        let wav = save_at(dir.path(), "2026-11-12_10-00-00", now - 40 * 86_400)?;
        let access = std::sync::Mutex::new(Access {
            active: Some(wav.clone()),
            ..Default::default()
        });
        assert_eq!(prune(dir.path(), HistoryRetention::Day, now, &access)?, 0);
        assert!(!delete_guarded(dir.path(), "2026-11-12_10-00-00", &access)?);
        assert!(wav.exists());
        access.lock().unwrap().active = None;
        assert_eq!(prune(dir.path(), HistoryRetention::Day, now, &access)?, 1);
        Ok(())
    }
    #[test]
    fn deletion_is_scoped_and_keeps_recordings_in_progress() -> Result<()> {
        let dir = tempfile::tempdir()?;
        for name in [
            "notas.txt",
            "otro.wav",
            "2026-1-12_10-00-00.txt",
            "2026-11-12_10-00-00.backup",
            "2026-11-12_10-00-00-0.json",
        ] {
            fs::write(dir.path().join(name), b"ajeno")?;
        }
        let wav = save_at(dir.path(), "2026-11-12_10-00-00", 1_794_480_000)?;
        assert!(delete(dir.path(), "../notas").is_err());
        delete(dir.path(), "2026-11-12_10-00-00")?;
        assert!(!wav.exists());
        assert!(!wav.with_extension("txt").exists());
        assert!(!wav.with_extension("json").exists());
        save_at(dir.path(), "2026-11-12_10-00-01", 1_794_480_001)?;
        let mut recording = Saved::new(
            dir.path(),
            "2026-11-12_10-00-02",
            "En curso".into(),
            "Iker".into(),
            SystemTime::now(),
        )?;
        recording.push(&vec![0.2; 12_000])?;
        delete_all(dir.path())?;
        assert!(recording.pending.exists());
        recording.finish()?;
        assert_eq!(list(dir.path()).len(), 1);
        delete_all(dir.path())?;
        assert_eq!(fs::read_dir(dir.path())?.count(), 5);
        Ok(())
    }
    #[test]
    fn writer_protects_the_saved_audio_until_playback_ends() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let access = Arc::new(std::sync::Mutex::new(Access {
            generation: 42,
            ..Default::default()
        }));
        let history = History::start_protected(dir.path().to_owned(), access.clone())?;
        let recording = history.begin("Sigue sonando", "Iker", 42);
        recording.push(Arc::from(vec![0.2; 24_000]));
        drop(recording);
        history.shutdown();
        let wav = latest(dir.path())?.context("Falta WAV")?;
        assert_eq!(access.lock().unwrap().active.as_ref(), Some(&wav));
        assert_eq!(
            prune(
                dir.path(),
                HistoryRetention::Day,
                chrono::Utc::now().timestamp() + 3 * 86_400,
                &access
            )?,
            0
        );
        Ok(())
    }
    #[test]
    fn monitor_refreshes_only_on_changes_and_applies_new_retention() -> Result<()> {
        fn wait_for(mut condition: impl FnMut() -> bool) {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
            while !condition() {
                assert!(
                    std::time::Instant::now() < deadline,
                    "El historial no se actualizó"
                );
                thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        let dir = tempfile::tempdir()?;
        let audios = dir.path().join("audios");
        fs::create_dir_all(&audios)?;
        let shared = crate::kitt::settings::Shared::new(
            crate::kitt::settings::Settings {
                history_retention: HistoryRetention::Forever,
                ..Default::default()
            },
            dir.path().join("settings.json"),
        );
        let monitor = Monitor::start(audios.clone(), shared.clone())?;
        wait_for(|| shared.history.lock().unwrap().revision > 0);
        let revision = shared.history.lock().unwrap().revision;
        let wav = save_at(
            &audios,
            "2026-11-12_10-00-00",
            chrono::Utc::now().timestamp() - 3 * 86_400,
        )?;
        wait_for(|| shared.history.lock().unwrap().entries.len() == 1);
        assert!(shared.history.lock().unwrap().revision > revision);
        monitor
            .tx
            .send(Maintenance::Retention(HistoryRetention::Day))?;
        wait_for(|| shared.history.lock().unwrap().entries.is_empty());
        assert!(!wav.exists());
        monitor.shutdown();
        Ok(())
    }
    #[test]
    fn deletion_claim_prevents_replay() -> Result<()> {
        let path = PathBuf::from("/tmp/lectura.wav");
        let mut access = Access::default();
        access.deleting.insert(path.clone());
        assert!(access.replay(&path).is_err());
        assert!(access.active.is_none());
        access.deleting.clear();
        access.replay(&path)?;
        assert_eq!(access.active, Some(path));
        Ok(())
    }
    #[test]
    fn writer_drains_partial_recording_on_shutdown() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let history = History::start(dir.path().to_owned())?;
        let recording = history.begin("Lectura interrumpida", "Iker", 0);
        recording.push(Arc::from(vec![0.25; 8_000]));
        recording.push(Arc::from(vec![0.5; 4_000]));
        drop(recording);
        history.shutdown();
        let wav = latest(dir.path())?.unwrap();
        assert_eq!(hound::WavReader::open(&wav)?.duration(), 12_000);
        assert_eq!(
            fs::read_to_string(wav.with_extension("txt"))?,
            "Lectura interrumpida"
        );
        assert_eq!(fs::read_dir(dir.path())?.count(), 3);
        Ok(())
    }

    #[test]
    fn collision_and_latest() -> Result<()> {
        let dir = tempfile::tempdir()?;
        assert_eq!(latest(dir.path())?, None);
        for suffix in 1..=12 {
            let mut saved = Saved::new(
                dir.path(),
                "2026-11-12_10-00-00",
                "Texto".into(),
                "Iker".into(),
                SystemTime::now(),
            )?;
            let expected = if suffix == 1 {
                "2026-11-12_10-00-00.txt".into()
            } else {
                format!("2026-11-12_10-00-00-{suffix}.txt")
            };
            assert_eq!(saved.txt.file_name().unwrap(), expected.as_str());
            saved.push(&vec![0.25; 12_000])?;
            saved.finish()?;
        }
        assert_eq!(
            latest(dir.path())?.unwrap().file_name().unwrap(),
            "2026-11-12_10-00-00-12.wav"
        );
        fs::write(dir.path().join("2026-11-13_01-00-00.wav"), [])?;
        assert_eq!(
            latest(dir.path())?.unwrap().file_name().unwrap(),
            "2026-11-12_10-00-00-12.wav"
        );
        Ok(())
    }
    #[test]
    fn wav_header_samples_text_and_short_discard() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let text = " Texto con tildes.\nSin recortar. ";
        let mut saved = Saved::new(
            dir.path(),
            "2026-11-12_11-00-00",
            text.into(),
            "Iker".into(),
            SystemTime::now(),
        )?;
        saved.push(&vec![0.5; 11_999])?;
        saved.finish()?;
        assert_eq!(fs::read_dir(dir.path())?.count(), 0);
        let mut saved = Saved::new(
            dir.path(),
            "2026-11-12_11-00-00",
            text.into(),
            "Iker".into(),
            SystemTime::now(),
        )?;
        saved.push(&vec![0.5; 12_000])?;
        saved.finish()?;
        let path = latest(dir.path())?.unwrap();
        let mut reader = hound::WavReader::open(&path)?;
        assert_eq!(reader.spec().sample_rate, RATE);
        assert_eq!(reader.spec().channels, 1);
        assert_eq!(reader.spec().bits_per_sample, 16);
        assert_eq!(reader.duration(), 12_000);
        assert!(reader.samples::<i16>().all(|s| s.unwrap() == 16_384));
        assert_eq!(fs::read_to_string(path.with_extension("txt"))?, text);
        Ok(())
    }
}

#[cfg(test)]
mod reader_tests {
    use super::*;
    #[test]
    fn historial_con_saltos_guarda_orden_generado_y_limites() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let history = History::start(dir.path().into())?;
        let recording = history.begin("Primera frase. Segunda frase.", "Iker", 1);
        recording.reader("Primera frase. Segunda frase.".into(), vec![0..14, 15..29]);
        for index in [0, 1, 0] {
            recording.phrase(index);
            recording.push(vec![index as f32 * 0.1; 6000].into());
        }
        drop(recording);
        history.shutdown();
        let path = latest(dir.path())?.unwrap();
        let archive = reader_archive(&path).unwrap();
        assert_eq!(
            archive.spans,
            [(0, 0, 6000), (1, 6000, 12000), (0, 12000, 18000)]
        );
        assert_eq!(hound::WavReader::open(path)?.duration(), 18000);
        Ok(())
    }
}
