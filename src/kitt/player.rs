use anyhow::{Context, Result, bail};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

struct Queue {
    samples: VecDeque<f32>,
    stretch: Wsola,
    generation: u64,
    rendered: u64,
    generating: bool,
    /// El productor ya no tiene más texto y espera a que la cola se vacíe: el estirador
    /// suelta su margen final como al terminar (si no, la cola nunca llega a cero).
    draining: bool,
    paused: bool,
    started: Option<Instant>,
    sounding_until: Option<Instant>,
}
#[derive(Clone)]
pub struct Player {
    queue: Arc<Mutex<Queue>>,
    first_sound: Arc<AtomicU64>,
    levels: Arc<Levels>,
    sounded: Arc<AtomicBool>,
    rate: u32,
    gain: Arc<AtomicU32>,
    playback_rate: Arc<AtomicU32>,
    broken: Arc<AtomicBool>,
    /// Cortes (xrun) desde la última apertura. ALSA los recupera solo, pero si se repiten el
    /// búfer es demasiado pequeño para este equipo (por ejemplo, una máquina virtual).
    xruns: Arc<AtomicU32>,
    /// Multiplicador del búfer de 10 ms; 0 es el predeterminado del dispositivo. Crece con
    /// los cortes repetidos y con cada recuperación que vuelve a fallar enseguida.
    buffer_scale: Arc<AtomicU32>,
}
#[derive(Default)]
struct Levels {
    rms: AtomicU32,
    peak: AtomicU32,
}
impl Levels {
    fn store(&self, rms: f32, peak: f32) {
        self.rms.store(rms.to_bits(), Ordering::Relaxed);
        self.peak.store(peak.to_bits(), Ordering::Relaxed);
    }
}
#[derive(Default)]
struct BlockLevel {
    squares: f32,
    peak: f32,
}
impl BlockLevel {
    fn add(&mut self, sample: f32) {
        self.squares += sample * sample;
        self.peak = self.peak.max(sample.abs());
    }
    fn finish(self, frames: usize) -> (f32, f32) {
        ((self.squares / frames.max(1) as f32).sqrt(), self.peak)
    }
}

impl Player {
    #[cfg(test)]
    pub fn for_test() -> Self {
        Self {
            queue: Arc::new(Mutex::new(Queue {
                samples: VecDeque::with_capacity(24_000 * 10),
                stretch: Wsola::new(24_000),
                generation: 0,
                rendered: 0,
                generating: false,
                draining: false,
                paused: false,
                started: None,
                sounding_until: None,
            })),
            first_sound: Arc::new(AtomicU64::new(0)),
            levels: Arc::default(),
            sounded: Arc::default(),
            rate: 24_000,
            gain: Arc::new(AtomicU32::new(1.0_f32.to_bits())),
            playback_rate: Arc::new(AtomicU32::new(1.0_f32.to_bits())),
            broken: Arc::default(),
            xruns: Arc::default(),
            buffer_scale: Arc::new(AtomicU32::new(1)),
        }
    }

    pub fn open(gain: f32) -> Result<(Self, cpal::Stream)> {
        let (device, config) = output_config(None)?;
        let player = Self::with_rate(gain, config.sample_rate());
        let stream = player.start(&device, &config)?;
        Ok((player, stream))
    }
    /// A player with no output yet, marked broken so that the audio recovery opens
    /// it as soon as a device appears. Used when no device works at startup, so Kitt
    /// keeps its tray, dictation and settings instead of exiting.
    pub fn detached(gain: f32) -> Self {
        let player = Self::with_rate(gain, 24_000);
        player.broken.store(true, Ordering::Release);
        player
    }
    fn with_rate(gain: f32, rate: u32) -> Self {
        Self {
            queue: Arc::new(Mutex::new(Queue {
                samples: VecDeque::with_capacity(rate as usize * 10),
                stretch: Wsola::new(rate),
                generation: 0,
                rendered: 0,
                generating: false,
                draining: false,
                paused: false,
                started: None,
                sounding_until: None,
            })),
            first_sound: Arc::new(AtomicU64::new(0)),
            levels: Arc::default(),
            sounded: Arc::default(),
            rate,
            gain: Arc::new(AtomicU32::new(gain.to_bits())),
            playback_rate: Arc::new(AtomicU32::new(1.0_f32.to_bits())),
            broken: Arc::default(),
            xruns: Arc::default(),
            buffer_scale: Arc::new(AtomicU32::new(1)),
        }
    }
    /// Uses a larger output buffer on the next reopen: doubles it up to
    /// [`MAX_BUFFER_SCALE`], then hands the choice to the device. Returns `false` when
    /// the buffer cannot grow any more.
    pub fn grow_buffer(&self) -> bool {
        let scale = self.buffer_scale.load(Ordering::Acquire);
        let next = next_buffer_scale(scale);
        self.buffer_scale.store(next, Ordering::Release);
        next != scale
    }
    /// Abre de nuevo la salida tras un fallo del dispositivo, con la misma frecuencia.
    pub fn reopen(&self) -> Result<cpal::Stream> {
        let (device, config) = output_config(Some(self.rate))?;
        self.broken.store(false, Ordering::Release);
        self.xruns.store(0, Ordering::Release);
        self.start(&device, &config)
    }
    /// Cortes acumulados desde la última apertura.
    pub fn xruns(&self) -> u32 {
        self.xruns.load(Ordering::Acquire)
    }
    pub fn reset_xruns(&self) {
        self.xruns.store(0, Ordering::Release);
    }
    /// Multiplicador actual del búfer de 10 ms (0: predeterminado del dispositivo).
    pub fn buffer_scale(&self) -> u32 {
        self.buffer_scale.load(Ordering::Acquire)
    }
    /// Indica si la salida falló y hay que reabrirla.
    pub fn broken(&self) -> bool {
        self.broken.load(Ordering::Acquire)
    }
    fn start(
        &self,
        device: &cpal::Device,
        config: &cpal::SupportedStreamConfig,
    ) -> Result<cpal::Stream> {
        let mut stream_config = config.config();
        stream_config.sample_rate = self.rate;
        stream_config.buffer_size = output_buffer(
            self.rate,
            config.buffer_size(),
            self.buffer_scale.load(Ordering::Acquire),
        );
        let stream = match self.build_format(device, &stream_config, config.sample_format()) {
            Ok(stream) => stream,
            Err(error) if stream_config.buffer_size != cpal::BufferSize::Default => {
                tracing::warn!(%error, "El dispositivo rechazó el búfer pequeño; se usa el predeterminado");
                stream_config.buffer_size = cpal::BufferSize::Default;
                self.build_format(device, &stream_config, config.sample_format())?
            }
            Err(error) => return Err(error),
        };
        tracing::info!(frecuencia = self.rate, buffer = ?stream_config.buffer_size, "Salida de audio preparada");
        stream
            .play()
            .context("No se pudo iniciar la salida de audio")?;
        Ok(stream)
    }
    fn build_format(
        &self,
        device: &cpal::Device,
        config: &cpal::StreamConfig,
        format: cpal::SampleFormat,
    ) -> Result<cpal::Stream> {
        match format {
            cpal::SampleFormat::F32 => self.build::<f32>(device, config),
            cpal::SampleFormat::I16 => self.build::<i16>(device, config),
            cpal::SampleFormat::U16 => self.build::<u16>(device, config),
            cpal::SampleFormat::I24 => self.build::<cpal::I24>(device, config),
            cpal::SampleFormat::U24 => self.build::<cpal::U24>(device, config),
            cpal::SampleFormat::I64 => self.build::<i64>(device, config),
            cpal::SampleFormat::U64 => self.build::<u64>(device, config),
            cpal::SampleFormat::I32 => self.build::<i32>(device, config),
            cpal::SampleFormat::U8 => self.build::<u8>(device, config),
            cpal::SampleFormat::I8 => self.build::<i8>(device, config),
            cpal::SampleFormat::U32 => self.build::<u32>(device, config),
            cpal::SampleFormat::F64 => self.build::<f64>(device, config),
            other => bail!("Formato de audio no admitido: {other:?}"),
        }
    }
    fn build<T>(&self, device: &cpal::Device, config: &cpal::StreamConfig) -> Result<cpal::Stream>
    where
        T: cpal::SizedSample + cpal::FromSample<f32>,
    {
        let player = self.clone();
        let broken = self.broken.clone();
        let xruns = self.xruns.clone();
        let channels = config.channels as usize;
        Ok(device.build_output_stream(
            *config,
            move |output: &mut [T], info: &cpal::OutputCallbackInfo| {
                let latency = info
                    .timestamp()
                    .playback
                    .duration_since(info.timestamp().callback);
                player.render(output, channels, latency);
            },
            // ALSA repite el error en cada sondeo; solo se registra el primero.
            move |error| {
                // cpal ya recupera el corte (prepare + start): solo se cuenta.
                if error.kind() == cpal::ErrorKind::Xrun {
                    xruns.fetch_add(1, Ordering::AcqRel);
                    return;
                }
                if !broken.swap(true, Ordering::AcqRel) {
                    tracing::error!(%error, "Falló la salida de audio");
                }
            },
            None,
        )?)
    }
    fn render<T: cpal::Sample + cpal::FromSample<f32>>(
        &self,
        output: &mut [T],
        channels: usize,
        latency: Duration,
    ) -> usize {
        output.fill(T::from_sample(0.0));
        self.levels.store(0.0, 0.0);
        let mut meter = BlockLevel::default();
        let mut rendered = 0;
        // El callback nunca espera el candado ni reserva memoria.
        if let Ok(mut queue) = self.queue.try_lock() {
            if queue.paused {
                return 0;
            }
            let now = Instant::now();
            let gain = f32::from_bits(self.gain.load(Ordering::Relaxed));
            let rate = self.playback_rate();
            let mut last_frame = None;
            for (index, frame) in output.chunks_mut(channels).enumerate() {
                let Queue {
                    samples,
                    stretch,
                    generating,
                    draining,
                    ..
                } = &mut *queue;
                let Some(sample) = stretch.next(samples, rate, !*generating || *draining) else {
                    break;
                };
                let sample = limit(sample, gain);
                frame.fill(T::from_sample(sample));
                meter.add(sample);
                last_frame = Some(index);
                rendered += 1;
                if let Some(started) = queue.started.take() {
                    self.first_sound.store(
                        (started.elapsed()
                            + latency
                            + Duration::from_secs_f64(index as f64 / self.rate as f64))
                        .as_nanos()
                        .min(u64::MAX as u128) as u64
                            + 1,
                        Ordering::Release,
                    );
                }
            }
            queue.rendered += rendered as u64;
            let (rms, peak) = meter.finish(output.len() / channels);
            self.levels.store(rms, peak);
            if let Some(index) = last_frame {
                self.sounded.store(true, Ordering::Release);
                queue.sounding_until = Some(
                    now + latency + Duration::from_secs_f64((index + 1) as f64 / self.rate as f64),
                );
            }
        }
        rendered
    }
    pub fn begin(&self, started: Instant) -> u64 {
        let mut q = self
            .queue
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.sounded.store(false, Ordering::Release);
        self.levels.store(0.0, 0.0);
        q.generation += 1;
        q.rendered = 0;
        q.paused = false;
        q.samples.clear();
        q.stretch.reset();
        q.sounding_until = None;
        q.started = Some(started);
        q.generating = true;
        q.draining = false;
        self.first_sound.store(0, Ordering::Release);
        q.generation
    }
    pub fn current(&self, generation: u64) -> bool {
        self.queue.lock().is_ok_and(|q| q.generation == generation)
    }
    pub fn continue_generation(&self, generation: u64) {
        if let Ok(mut q) = self.queue.lock()
            && q.generation == generation
        {
            q.generating = true;
            q.draining = false;
        }
    }
    /// Avisa que no viene más audio por ahora (ver `Queue::draining`); un `push` lo anula.
    pub fn drain(&self, generation: u64) {
        if let Ok(mut q) = self.queue.lock()
            && q.generation == generation
        {
            q.draining = true;
        }
    }
    pub fn finish(&self, generation: u64) {
        if let Ok(mut q) = self.queue.lock()
            && q.generation == generation
        {
            q.generating = false;
        }
    }
    pub fn push(&self, generation: u64, samples: &[f32]) -> usize {
        if let Ok(mut q) = self.queue.lock() {
            // Se comprueba bajo el mismo candado que clear(): un envío tardío no revive la lectura.
            if q.generation != generation {
                return 0;
            }
            let n = samples
                .len()
                .min((self.rate as usize * 10).saturating_sub(q.samples.len()));
            q.samples.extend(samples[..n].iter().copied());
            if n > 0 {
                q.draining = false;
            }
            n
        } else {
            0
        }
    }
    /// Tiempo entregado al dispositivo, descontando pausas y respetando la velocidad real.
    pub fn elapsed_tenths(&self, generation: u64) -> u64 {
        self.queue
            .lock()
            .ok()
            .filter(|q| q.generation == generation)
            .map_or(0, |q| q.rendered * 10 / u64::from(self.rate))
    }
    /// Muestras de origen que aún esperan en la cola.
    pub fn queued(&self, generation: u64) -> Option<usize> {
        self.queue
            .lock()
            .ok()
            .filter(|q| q.generation == generation)
            .map(|q| q.samples.len())
    }
    /// Descarta las últimas `drop` muestras de la cola (lo aún no oído).
    pub fn truncate(&self, generation: u64, drop: usize) {
        if let Ok(mut q) = self.queue.lock()
            && q.generation == generation
        {
            let keep = q.samples.len().saturating_sub(drop);
            q.samples.truncate(keep);
            q.stretch.reset();
        }
    }
    pub fn clear(&self) {
        if let Ok(mut q) = self.queue.lock() {
            self.sounded.store(false, Ordering::Release);
            self.levels.store(0.0, 0.0);
            q.generation += 1;
            q.generating = false;
            q.paused = false;
            q.samples.clear();
            q.stretch.reset();
            q.started = None;
            q.sounding_until = None;
            self.first_sound.store(0, Ordering::Release);
        }
    }
    pub fn pause(&self) {
        if let Ok(mut q) = self.queue.lock() {
            q.paused = q.generating
                || !q.samples.is_empty()
                || !q.stretch.is_empty()
                || q.sounding_until.is_some_and(|end| end > Instant::now());
        }
    }
    pub fn resume(&self) {
        if let Ok(mut q) = self.queue.lock() {
            q.paused = false;
        }
    }
    pub fn is_paused(&self) -> bool {
        self.queue.lock().is_ok_and(|q| q.paused)
    }
    pub fn is_playing(&self) -> bool {
        self.queue.lock().is_ok_and(|q| {
            q.generating
                || !q.samples.is_empty()
                || !q.stretch.is_empty()
                || q.sounding_until.is_some_and(|end| end > Instant::now())
        })
    }
    pub fn first_sound(&self) -> Option<Duration> {
        self.first_sound
            .swap(0, Ordering::AcqRel)
            .checked_sub(1)
            .map(Duration::from_nanos)
    }
    pub fn level(&self) -> (f32, f32) {
        if self.is_paused() {
            return (0.0, 0.0);
        }
        (
            f32::from_bits(self.levels.rms.load(Ordering::Relaxed)),
            f32::from_bits(self.levels.peak.load(Ordering::Relaxed)),
        )
    }
    pub fn sounding(&self) -> bool {
        self.sounded.load(Ordering::Acquire) && self.is_playing()
    }
    pub fn set_gain(&self, gain: f32) {
        self.gain
            .store(gain.clamp(0.0, 2.0).to_bits(), Ordering::Relaxed);
    }
    pub fn set_playback_rate(&self, rate: f32) {
        self.playback_rate.store(
            crate::kitt::settings::playback_rate(rate).to_bits(),
            Ordering::Relaxed,
        );
    }
    pub fn playback_rate(&self) -> f32 {
        f32::from_bits(self.playback_rate.load(Ordering::Relaxed))
    }
    pub fn rate(&self) -> u32 {
        self.rate
    }
}
/// Elige el dispositivo y la configuración de salida. `rate` fija la frecuencia al reabrir.
fn output_config(rate: Option<u32>) -> Result<(cpal::Device, cpal::SupportedStreamConfig)> {
    let device = cpal::default_host()
        .default_output_device()
        .context("No hay dispositivo de salida de audio")?;
    let rate = rate.unwrap_or(24_000);
    let preferred = device
        .supported_output_configs()
        .ok()
        .and_then(|mut configs| {
            configs
                .find(|c| {
                    c.channels() == 1
                        && c.sample_format() == cpal::SampleFormat::F32
                        && c.min_sample_rate() <= rate
                        && c.max_sample_rate() >= rate
                })
                .map(|c| c.with_sample_rate(rate))
        });
    let config = preferred
        .map(Ok)
        .unwrap_or_else(|| device.default_output_config())
        .context("No se pudo elegir la configuración de audio")?;
    Ok((device, config))
}
/// Largest multiple of the 10 ms buffer tried before falling back to the device default.
pub const MAX_BUFFER_SCALE: u32 = 8;
/// 1 → 2 → 4 → 8 → 0 (device default), which stays.
fn next_buffer_scale(scale: u32) -> u32 {
    match scale {
        0 => 0,
        s if s >= MAX_BUFFER_SCALE => 0,
        s => s * 2,
    }
}
/// A 10 ms buffer times `scale`, inside the device limits; `scale` 0 is the default.
fn output_buffer(rate: u32, supported: &cpal::SupportedBufferSize, scale: u32) -> cpal::BufferSize {
    match *supported {
        _ if scale == 0 => cpal::BufferSize::Default,
        cpal::SupportedBufferSize::Range { min, max } => {
            cpal::BufferSize::Fixed((rate / 100).max(1).saturating_mul(scale).clamp(min, max))
        }
        cpal::SupportedBufferSize::Unknown => cpal::BufferSize::Default,
    }
}

pub fn limit(sample: f32, gain: f32) -> f32 {
    let value = sample * gain;
    if !value.is_finite() {
        return 0.0;
    }
    if value.abs() <= 0.9 {
        value
    } else {
        value.signum() * (0.9 + 0.1 * ((value.abs() - 0.9) / 0.1).tanh())
    }
}

// La fase y la última muestra se conservan entre trozos para evitar saltos.
pub struct Resampler {
    rate: u32,
    input: Vec<f32>,
    position: f64,
}
impl Resampler {
    pub fn new(rate: u32) -> Self {
        Self {
            rate,
            input: Vec::new(),
            position: 0.0,
        }
    }
    pub fn process(&mut self, samples: &[f32], finish: bool) -> Vec<f32> {
        self.input.extend_from_slice(samples);
        let mut output = Vec::new();
        let step = 24_000.0 / self.rate as f64;
        while self.position < self.input.len() as f64
            && (finish || self.position + 1.0 < self.input.len() as f64)
        {
            let i = self.position.floor() as usize;
            let a = self.input[i];
            let b = self.input.get(i + 1).copied().unwrap_or(a);
            output.push(a + (b - a) * self.position.fract() as f32);
            self.position += step;
        }
        let consumed = (self.position.floor() as usize).min(self.input.len());
        self.input.drain(..consumed);
        self.position -= consumed as f64;
        output
    }
}
/// WSOLA mono: entrada a 1× en Queue; solo reserva memoria al construirse.
/// La posición nominal no acumula los desplazamientos de correlación.
struct Wsola {
    position: f64,
    tail: Vec<f32>,
    output: Vec<f32>,
    fade: Vec<f32>,
    read: usize,
    ready: usize,
    active: bool,
    hop: usize,
    search: usize,
}
impl Wsola {
    fn new(sample_rate: u32) -> Self {
        let hop = (sample_rate as usize * 12 / 1000).max(1);
        Self {
            position: 0.0,
            tail: vec![0.0; hop],
            output: vec![0.0; hop],
            fade: (0..hop)
                .map(|i| 0.5 - 0.5 * (std::f32::consts::PI * i as f32 / hop as f32).cos())
                .collect(),
            read: 0,
            ready: 0,
            active: false,
            hop,
            search: sample_rate as usize * 8 / 1000,
        }
    }
    fn reset(&mut self) {
        self.position = 0.0;
        self.read = 0;
        self.ready = 0;
        self.active = false;
    }
    fn is_empty(&self) -> bool {
        !self.active && self.read == self.ready
    }
    fn next(&mut self, input: &mut VecDeque<f32>, rate: f32, finish: bool) -> Option<f32> {
        if self.read == self.ready {
            if rate == 1.0 && !self.active {
                return input.pop_front();
            }
            if input.is_empty() {
                // Sin entrada y sin generación pendiente: vuelve a reposo; si no, la lectura
                // nunca termina (is_playing seguía en verdadero y el icono quedaba en verde).
                if finish {
                    self.reset();
                }
                return None;
            }
            let nominal = self.position.round() as usize;
            let needed = if self.active {
                nominal + self.search + 2 * self.hop
            } else {
                2 * self.hop
            };
            if !finish && input.len() < needed {
                return None;
            }
            let count = if finish {
                (((input.len() as f64 - self.position).max(0.0) / f64::from(rate)).round() as usize)
                    .min(self.hop)
            } else {
                self.hop
            };
            if count == 0 {
                input.clear();
                self.reset();
                return None;
            }
            let start = if self.active {
                self.alignment(input, nominal)
            } else {
                0
            };
            for i in 0..count {
                let sample = Self::sample(input, start + i);
                self.output[i] = if self.active {
                    self.tail[i] * (1.0 - self.fade[i]) + sample * self.fade[i]
                } else {
                    sample
                };
            }
            for i in 0..self.hop {
                self.tail[i] = Self::sample(input, start + self.hop + i);
            }
            self.active = true;
            self.read = 0;
            self.ready = count;
            self.position += count as f64 * f64::from(rate);
            // Se conserva el margen de búsqueda en la propia cola a 1×. No hay
            // copia ni segunda cola de entrada, y queued sigue en unidades de origen.
            let discard = (self.position.floor() as usize)
                .saturating_sub(self.search)
                .min(input.len());
            input.drain(..discard);
            self.position -= discard as f64;
            if finish
                && ((input.len() as f64 - self.position).max(0.0) / f64::from(rate)).round() < 1.0
            {
                input.clear();
                self.position = 0.0;
                self.active = false;
            }
        }
        let sample = self.output[self.read];
        self.read += 1;
        Some(sample)
    }
    fn sample(input: &VecDeque<f32>, index: usize) -> f32 {
        let sample = input[index.min(input.len() - 1)];
        if sample.is_finite() {
            sample.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }
    fn alignment(&self, input: &VecDeque<f32>, nominal: usize) -> usize {
        let maximum = input.len().saturating_sub(self.hop * 2);
        let center = nominal.min(maximum);
        let low = nominal.saturating_sub(self.search).min(maximum);
        let high = (nominal + self.search).min(maximum);
        // Correlación submuestreada: mantiene la búsqueda a resolución de una
        // muestra sin recorrer cada ventana completa en el hilo de audio.
        let energy: f32 = self.tail.iter().step_by(4).map(|s| s * s).sum();
        let score = |start: usize| {
            let mut dot = 0.0_f32;
            let mut power = 0.0_f32;
            for i in (0..self.hop).step_by(4) {
                let new = Self::sample(input, start + i);
                dot += self.tail[i] * new;
                power += new * new;
            }
            dot / (energy * power).sqrt().max(1e-12) - start.abs_diff(center) as f32 * 1e-7
        };
        let mut best = center;
        let mut best_score = score(center);
        for start in (low..=high).step_by(2) {
            let candidate = score(start);
            if candidate > best_score {
                best_score = candidate;
                best = start;
            }
        }
        for start in best.saturating_sub(1).max(low)..=(best + 1).min(high) {
            let candidate = score(start);
            if candidate > best_score {
                best_score = candidate;
                best = start;
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn el_estirador_vuelve_a_reposo_si_la_cola_se_vacia_al_terminar() {
        let mut w = Wsola::new(24_000);
        let mut input: VecDeque<f32> = (0..2400).map(|i| (i as f32 * 0.05).sin() * 0.3).collect();
        // Mientras se genera, consume hasta vaciar la cola con el estirador activo.
        while w.next(&mut input, 1.5, false).is_some() {}
        input.clear();
        while w.next(&mut input, 1.5, false).is_some() {}
        assert!(w.active);
        assert!(w.next(&mut input, 1.5, true).is_none());
        assert!(w.is_empty());
    }
    #[test]
    fn la_cola_se_vacia_al_drenar_aunque_siga_generando() {
        for rate in crate::kitt::settings::PLAYBACK_RATES {
            let player = Player::for_test();
            player.set_playback_rate(rate);
            let generation = player.begin(Instant::now());
            player.push(generation, &sine(4_800));
            let mut block = [0.0_f32; 240];
            for _ in 0..100 {
                player.render(&mut block, 1, Duration::ZERO);
            }
            // Sin drenar, a otra velocidad el estirador se queda con su margen.
            if rate != 1.0 {
                assert!(player.queued(generation).unwrap() > 0, "{rate}");
            }
            player.drain(generation);
            for _ in 0..10 {
                player.render(&mut block, 1, Duration::ZERO);
            }
            assert_eq!(player.queued(generation), Some(0), "{rate}");
            // Un envío nuevo anula el drenaje y vuelve a sonar.
            player.push(generation, &sine(4_800));
            assert!(player.render(&mut block, 1, Duration::ZERO) > 0, "{rate}");
        }
    }
    #[test]
    fn replay_estirado_conserva_wav_y_mide_la_cola_real() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("normal.wav");
        let mut writer = hound::WavWriter::create(
            &path,
            hound::WavSpec {
                channels: 1,
                sample_rate: 24_000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )?;
        for sample in sine(24_000) {
            writer.write_sample((sample * i16::MAX as f32) as i16)?;
        }
        writer.finalize()?;
        let original = std::fs::read(&path)?;
        let player = Player::for_test();
        for rate in crate::kitt::settings::PLAYBACK_RATES {
            player.set_playback_rate(rate);
            let generation = player.begin(Instant::now());
            crate::kitt::tts::replay_wav(&path, &player, generation, &AtomicBool::new(false))?;
            let count = (24_000.0 / rate).round() as usize;
            assert_eq!(player.queued(generation), Some(24_000));
            player.pause();
            let mut output = [0.0_f32; 240];
            player.render(&mut output, 1, Duration::ZERO);
            assert_eq!(player.queued(generation), Some(24_000));
            assert_eq!(player.level(), (0.0, 0.0));
            player.resume();
            let mut emitted = player.render(&mut output, 1, Duration::ZERO);
            let rms = (output.iter().map(|s| s * s).sum::<f32>() / 240.0).sqrt();
            assert!((player.level().0 - rms).abs() < 1e-6);
            player.finish(generation);
            loop {
                let n = player.render(&mut output, 1, Duration::ZERO);
                emitted += n;
                if n == 0 {
                    break;
                }
            }
            assert_eq!(emitted, count);
            assert_eq!(player.queued(generation), Some(0));
            player.clear();
            assert_eq!(player.push(generation, &[0.5]), 0);
            assert_eq!(std::fs::read(&path)?, original);
        }
        Ok(())
    }

    fn sine(length: usize) -> Vec<f32> {
        (0..length)
            .map(|i| 0.8 * (std::f32::consts::TAU * 440.0 * i as f32 / 24_000.0).sin())
            .collect()
    }
    fn drain(player: &Player, output: &mut Vec<f32>) {
        let mut block = [0.0; 240];
        loop {
            let n = player.render(&mut block, 1, Duration::ZERO);
            output.extend_from_slice(&block[..n]);
            if n == 0 {
                break;
            }
        }
    }
    fn stretched(input: &[f32], rate: f32, block: usize) -> Vec<f32> {
        let player = Player::for_test();
        player.set_playback_rate(rate);
        let generation = player.begin(Instant::now());
        let mut output = Vec::new();
        for chunk in input.chunks(block) {
            assert_eq!(player.push(generation, chunk), chunk.len());
            drain(&player, &mut output);
        }
        player.finish(generation);
        drain(&player, &mut output);
        assert!(player.queue.lock().unwrap().stretch.is_empty());
        output
    }
    #[test]
    fn render_identidad_duracion_tono_y_bloques() {
        let input = sine(48_000);
        for rate in crate::kitt::settings::PLAYBACK_RATES {
            let whole = stretched(&input, rate, input.len());
            let blocks = stretched(&input, rate, 137);
            assert_eq!(whole, blocks, "Bloques a {rate}");
            if rate == 1.0 {
                assert_eq!(whole, input);
            }
            assert!((whole.len() as f32 / (input.len() as f32 / rate) - 1.0).abs() < 0.03);
            let middle = &whole[2400..whole.len() - 2400];
            let crossings = middle
                .windows(2)
                .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
                .count();
            let frequency = crossings as f32 * 24_000.0 / middle.len() as f32;
            assert!(
                (frequency / 440.0 - 1.0).abs() < 0.02,
                "{rate}: {frequency}"
            );
            assert!(whole.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        }
    }
    #[test]
    fn render_primera_salida_y_velocidad_en_siguiente_callback() {
        for rate in crate::kitt::settings::PLAYBACK_RATES {
            let player = Player::for_test();
            player.set_playback_rate(rate);
            let generation = player.begin(Instant::now());
            let mut first = 0;
            for sample in sine(720) {
                first += 1;
                player.push(generation, &[sample]);
                if player.render(&mut [0.0_f32; 1], 1, Duration::ZERO) != 0 {
                    break;
                }
            }
            assert!(first <= 576);
            if rate == 1.0 {
                assert_eq!(first, 1);
            }
        }
        let player = Player::for_test();
        let generation = player.begin(Instant::now());
        player.push(generation, &sine(48_000));
        let mut block = [0.0_f32; 240];
        player.render(&mut block, 1, Duration::ZERO);
        let before = player.queued(generation).unwrap();
        assert_eq!(48_000 - before, 240);
        player.set_playback_rate(2.0);
        player.render(&mut block, 1, Duration::ZERO);
        assert!(before - player.queued(generation).unwrap() > 240);

        let mut output = Vec::new();
        for rate in [2.0, 0.8, 1.5, 1.0, 1.25] {
            player.set_playback_rate(rate);
            for _ in 0..6 {
                player.render(&mut block, 1, Duration::ZERO);
                output.extend_from_slice(&block);
            }
        }
        player.finish(generation);
        drain(&player, &mut output);
        assert!(output.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        assert!(output.windows(2).all(|s| (s[1] - s[0]).abs() < 0.2));
    }
    #[test]
    fn render_reinicia_estirador_y_pausa_conserva_su_salida() {
        let player = Player::for_test();
        player.set_playback_rate(1.5);
        let generation = player.begin(Instant::now());
        player.push(generation, &sine(2400));
        player.render(&mut [0.0_f32; 20], 1, Duration::ZERO);
        player.pause();
        let queued = player.queued(generation);
        let state = {
            let q = player.queue.lock().unwrap();
            (q.stretch.read, q.stretch.position)
        };
        assert_eq!(player.render(&mut [0.0_f32; 240], 1, Duration::ZERO), 0);
        assert_eq!(player.queued(generation), queued);
        {
            let q = player.queue.lock().unwrap();
            assert_eq!((q.stretch.read, q.stretch.position), state);
        }
        player.resume();
        player.truncate(generation, 100);
        assert_eq!(player.queued(generation), queued.map(|n| n - 100));
        assert!(player.queue.lock().unwrap().stretch.is_empty());
        player.set_playback_rate(1.0);
        let expected = player.queue.lock().unwrap().samples[0];
        let mut block = [0.0_f32; 1];
        player.render(&mut block, 1, Duration::ZERO);
        assert_eq!(block[0], expected);
        player.set_playback_rate(2.0);
        player.render(&mut block, 1, Duration::ZERO);
        player.clear();
        assert!(player.queue.lock().unwrap().stretch.is_empty());
        assert_eq!(player.render(&mut block, 1, Duration::ZERO), 0);
        let generation = player.begin(Instant::now());
        player.push(generation, &sine(2400));
        player.render(&mut block, 1, Duration::ZERO);
        player.begin(Instant::now());
        assert!(player.queue.lock().unwrap().stretch.is_empty());
    }
    #[test]
    fn render_costo_callback_diez_ms_a_doble_velocidad() {
        for frequency in [24_000, 48_000] {
            let mut player = Player::for_test();
            player.rate = frequency;
            player.queue.lock().unwrap().stretch = Wsola::new(frequency);
            player.set_playback_rate(2.0);
            let generation = player.begin(Instant::now());
            let input = sine(frequency as usize * 4);
            player.push(generation, &input);
            player.finish(generation);
            let mut block = vec![0.0_f32; frequency as usize / 100];
            let mut times = Vec::new();
            for _ in 0..150 {
                let start = Instant::now();
                assert_eq!(player.render(&mut block, 1, Duration::ZERO), block.len());
                times.push(start.elapsed());
            }
            times.sort();
            eprintln!(
                "render 2× {frequency} Hz, 10 ms: media {:?}, p95 {:?}, máximo {:?}",
                times.iter().sum::<Duration>() / times.len() as u32,
                times[142],
                times[149]
            );
        }
    }
    #[test]
    fn wsola_silencio_y_entradas_cortas() {
        for rate in [0.8, 1.25, 1.5, 2.0] {
            let input: Vec<_> = (0..2400)
                .map(|i| [f32::NAN, f32::INFINITY, -3.0, 1.0][i % 4])
                .collect();
            assert!(
                stretched(&input, rate, 137)
                    .iter()
                    .all(|s| s.is_finite() && s.abs() <= 1.0)
            );
        }

        for length in [0, 1, 100, 575, 576, 577, 24_000] {
            for rate in crate::kitt::settings::PLAYBACK_RATES {
                let input = vec![0.0; length];
                let output = stretched(&input, rate, 53);
                assert!(output.iter().all(|s| *s == 0.0));
                assert_eq!(
                    output.len(),
                    (length as f64 / f64::from(rate)).round() as usize
                );
            }
        }
    }

    #[test]
    fn saved_wav_uses_current_gain_resampling_and_cancellation() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("lectura.wav");
        let mut writer = hound::WavWriter::create(
            &path,
            hound::WavSpec {
                channels: 1,
                sample_rate: 24_000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )?;
        for _ in 0..240 {
            writer.write_sample(16_384_i16)?;
        }
        writer.finalize()?;
        let original = std::fs::read(&path)?;
        let mut player = Player::for_test();
        player.rate = 48_000;
        player.set_gain(2.0);
        let generation = player.begin(Instant::now());
        crate::kitt::tts::replay_wav(
            &path,
            &player,
            generation,
            &std::sync::atomic::AtomicBool::new(false),
        )?;
        player.finish(generation);
        assert_eq!(player.queue.lock().unwrap().samples.len(), 480);
        let mut output = [0.0_f32; 960];
        player.render(&mut output, 2, Duration::ZERO);
        let expected = limit(16_384.0 / i16::MAX as f32, 2.0);
        assert!(output.iter().all(|s| (*s - expected).abs() < 0.0001));
        player.clear();
        crate::kitt::tts::replay_wav(
            &path,
            &player,
            generation,
            &std::sync::atomic::AtomicBool::new(false),
        )?;
        assert!(!player.is_playing());
        assert_eq!(std::fs::read(&path)?, original);
        assert_eq!(std::fs::read_dir(directory.path())?.count(), 1);
        Ok(())
    }

    #[test]
    fn nivel_del_bloque_emitido_tras_ganancia_y_limitador() {
        let player = Player::for_test();
        player.set_gain(2.0);
        let generation = player.begin(Instant::now());
        player.push(generation, &[0.1, -0.2, 0.9]);
        let mut output = [0.0_f32; 8];
        player.render(&mut output, 2, Duration::ZERO);
        let limited = limit(0.9, 2.0);
        let (rms, peak) = player.level();
        assert!((rms - ((0.04 + 0.16 + limited * limited) / 4.0).sqrt()).abs() < 1e-6);
        assert!((peak - limited).abs() < 1e-6);
        assert_eq!(output, [0.2, 0.2, -0.4, -0.4, limited, limited, 0.0, 0.0]);
        player.pause();
        assert_eq!(player.level(), (0.0, 0.0));
        player.render(&mut output, 2, Duration::ZERO);
        assert_eq!(player.level(), (0.0, 0.0));
        player.clear();
        assert_eq!(player.level(), (0.0, 0.0));
    }

    #[test]
    fn sustitucion_real_no_reinicia_el_indicador() {
        use crate::hud::{HudEvent, feeder::Feeder};
        let player = Player::for_test();
        let mut feeder = Feeder::default();
        let mut events = Vec::new();
        let now = Instant::now();
        let first = player.begin(now);
        player.push(first, &[0.5; 100]);
        player.render(&mut [0.0_f32; 10], 1, Duration::ZERO);
        feeder.update(player.sounding(), player.level(), now, |e| events.push(e));
        player.clear();
        let next = player.begin(now);
        feeder.update(
            player.sounding(),
            player.level(),
            now + Duration::from_millis(25),
            |e| events.push(e),
        );
        assert_eq!(player.push(first, &[0.8; 100]), 0);
        player.push(next, &[0.3; 100]);
        player.render(&mut [0.0_f32; 10], 1, Duration::ZERO);
        feeder.update(
            player.sounding(),
            player.level(),
            now + Duration::from_millis(175),
            |e| events.push(e),
        );
        assert_eq!(
            events.iter().filter(|e| **e == HudEvent::Started).count(),
            1
        );
        assert!(!events.contains(&HudEvent::Ended));
        assert!(feeder.active());
    }

    #[test]
    fn alimentador_observa_salida_pausa_fin_y_cancelacion() {
        use crate::hud::{HudEvent, feeder::Feeder};
        for natural in [true, false] {
            let player = Player::for_test();
            let mut feeder = Feeder::default();
            let mut events = Vec::new();
            let now = Instant::now();
            let generation = player.begin(now);
            feeder.update(player.sounding(), player.level(), now, |e| events.push(e));
            assert!(events.is_empty());
            player.push(generation, &[0.5; 100]);
            player.render(&mut [0.0_f32; 10], 1, Duration::ZERO);
            feeder.update(player.sounding(), player.level(), now, |e| events.push(e));
            assert_eq!(
                events,
                vec![
                    HudEvent::Started,
                    HudEvent::Meter {
                        average: 0.5,
                        peak: 0.5
                    }
                ]
            );
            player.pause();
            feeder.update(player.sounding(), player.level(), now, |e| events.push(e));
            assert_eq!(
                events.last(),
                Some(&HudEvent::Meter {
                    average: 0.0,
                    peak: 0.0
                })
            );
            player.resume();
            if natural {
                player.finish(generation);
                player.render(&mut [0.0_f32; 100], 1, Duration::ZERO);
                // La cola conserva hasta la latencia física del último bloque.
                player.queue.lock().unwrap().sounding_until = Some(now);
            } else {
                player.clear();
            }
            assert!(!player.sounding());
            feeder.update(player.sounding(), player.level(), now, |e| events.push(e));
            feeder.update(
                player.sounding(),
                player.level(),
                now + Duration::from_millis(251),
                |e| events.push(e),
            );
            assert_eq!(events.last(), Some(&HudEvent::Ended));
            assert!(!feeder.active());
        }
    }

    #[test]
    fn ganancia_en_vivo_sobre_audio_ya_encolado() {
        let player = Player::for_test();
        let generation = player.begin(Instant::now());
        player.push(generation, &[0.2; 4]);
        let mut output = [0.0_f32; 2];
        player.render(&mut output, 1, Duration::ZERO);
        assert_eq!(output, [0.2; 2]);
        player.set_gain(1.5);
        player.render(&mut output, 1, Duration::ZERO);
        assert_eq!(output, [0.3; 2]);
    }

    #[test]
    fn pause_preserves_queue_and_outputs_silence() {
        let player = Player::for_test();
        let generation = player.begin(Instant::now());
        player.push(generation, &[0.2, 0.4, 0.6]);
        player.finish(generation);
        player.pause();
        let mut output = [1.0_f32; 4];
        player.render(&mut output, 2, Duration::ZERO);
        assert_eq!(output, [0.0; 4]);
        assert_eq!(player.queue.lock().unwrap().samples.len(), 3);
        assert!(player.is_playing());
        assert!(player.is_paused());
        player.resume();
        player.render(&mut output, 2, Duration::ZERO);
        assert_eq!(output, [0.2, 0.2, 0.4, 0.4]);
        assert_eq!(player.queue.lock().unwrap().samples.len(), 1);
        player.pause();
        player.clear();
        assert!(!player.is_paused());
        assert!(!player.is_playing());
        let generation = player.begin(Instant::now());
        player.pause();
        player.begin(Instant::now());
        assert!(!player.is_paused());
        assert!(!player.current(generation));
    }

    #[test]
    fn small_output_buffer_respects_device_limits() {
        use cpal::{BufferSize, SupportedBufferSize};
        assert_eq!(
            output_buffer(
                48_000,
                &SupportedBufferSize::Range { min: 64, max: 4096 },
                1
            ),
            BufferSize::Fixed(480)
        );
        assert_eq!(
            output_buffer(
                24_000,
                &SupportedBufferSize::Range {
                    min: 512,
                    max: 1024
                },
                1
            ),
            BufferSize::Fixed(512)
        );
        assert_eq!(
            output_buffer(48_000, &SupportedBufferSize::Range { min: 64, max: 256 }, 1),
            BufferSize::Fixed(256)
        );
        assert_eq!(
            output_buffer(24_000, &SupportedBufferSize::Unknown, 1),
            BufferSize::Default
        );
    }
    #[test]
    fn output_buffer_grows_after_unstable_recoveries() {
        use cpal::{BufferSize, SupportedBufferSize};
        let range = SupportedBufferSize::Range { min: 64, max: 4096 };
        assert_eq!(output_buffer(48_000, &range, 4), BufferSize::Fixed(1920));
        assert_eq!(output_buffer(48_000, &range, 0), BufferSize::Default);
        let small = SupportedBufferSize::Range { min: 64, max: 1024 };
        assert_eq!(output_buffer(48_000, &small, 8), BufferSize::Fixed(1024));
        let scales: Vec<_> = std::iter::successors(Some(1), |&s| Some(next_buffer_scale(s)))
            .take(6)
            .collect();
        assert_eq!(scales, [1, 2, 4, 8, 0, 0]);
        let player = Player::for_test();
        assert!(player.grow_buffer());
        assert!(player.grow_buffer());
        assert!(player.grow_buffer());
        assert!(player.grow_buffer());
        assert!(!player.grow_buffer(), "the device default is the last step");
    }
    #[test]
    fn detached_player_waits_for_recovery() {
        let player = Player::detached(1.0);
        assert!(player.broken());
    }

    #[test]
    fn stop_clears_device_tail_from_busy_state() {
        let player = Player::for_test();
        player.queue.lock().unwrap().sounding_until = Some(Instant::now() + Duration::from_secs(1));
        assert!(player.is_playing());
        player.clear();
        assert!(!player.is_playing());
    }

    #[test]
    fn limiter() {
        for i in -10000..=10000 {
            assert!(limit(i as f32 / 100.0, 2.0).abs() <= 1.0);
        }
        assert_eq!(limit(0.4, 1.0), 0.4);
    }
    #[test]
    fn resampling() {
        for rate in [16_000, 24_000, 44_100, 48_000] {
            let mut r = Resampler::new(rate);
            let input = vec![0.5; 2400];
            let mut out = Vec::new();
            for chunk in input.chunks(137) {
                out.extend(r.process(chunk, false));
            }
            out.extend(r.process(&[], true));
            assert_eq!(out.len(), rate as usize / 10);
            assert!(out.iter().all(|v| (*v - 0.5).abs() < 0.0001));
        }
    }
}
