//! PCM S16LE mono 16 kHz por stdin. Una línea por evento en stdout.
mod backend;
mod hypothesis;
mod worker;
use anyhow::{Context, Result};
use hypothesis::Hypothesis;
use std::{
    io::{self, Read},
    path::Path,
    sync::mpsc,
    time::Instant,
};
use worker::Engine as Backend;

const RATE: usize = 16000;
const FRAME: usize = 480;
// Acotar el trabajo de la última predicción al soltar el atajo.
const LIMIT: usize = 12 * RATE;
// Dos minutos de audio mono f32 (aprox. 7,7 MB), sin archivos temporales.
const QUEUED_FRAMES: usize = 120 * RATE / FRAME;
#[derive(Default)]
struct Segment {
    samples: Vec<f32>,
    voiced: usize,
    quiet: usize,
    last: usize,
}

impl Segment {
    fn reset(&mut self) {
        self.samples.clear();
        self.voiced = 0;
        self.quiet = 0;
        self.last = 0;
    }

    fn needs_preview(&self) -> bool {
        // Mantener el primer resultado rápido. Cuando crece el coste del
        // bloque, espaciar las hipótesis y evitar recalcular solo silencio.
        let interval = match self.samples.len() / RATE {
            0..=2 => 10,
            3..=5 => 15,
            6..=8 => 20,
            _ => 25,
        } * FRAME;
        let added = self.samples.len().saturating_sub(self.last);
        added >= interval && self.quiet < added
    }

    fn push(&mut self, frame: &[f32], speech: bool) {
        self.samples.extend_from_slice(frame);
        if speech {
            self.voiced += frame.len();
            self.quiet = 0;
        } else if self.voiced == 0 {
            let trim = self.samples.len().saturating_sub(RATE / 2);
            self.samples.drain(..trim);
        } else {
            self.quiet += frame.len();
        }
    }
    fn paused(&self) -> bool {
        self.quiet >= RATE || (self.samples.len() >= 6 * RATE && self.quiet >= RATE / 2)
    }
    fn finished(&self) -> bool {
        self.paused() || self.samples.len() >= LIMIT
    }
    fn audible(&self) -> bool {
        self.voiced >= RATE / 8
    }
}

fn capture(tx: mpsc::SyncSender<Vec<f32>>) -> io::Result<()> {
    read_frames(io::stdin().lock(), tx)
}

fn read_frames(mut input: impl Read, tx: mpsc::SyncSender<Vec<f32>>) -> io::Result<()> {
    let mut bytes = [0; FRAME * 2];
    loop {
        let mut n = 0;
        while n < bytes.len() {
            let count = input.read(&mut bytes[n..])?;
            if count == 0 {
                break;
            }
            n += count;
        }
        if n == 0 {
            return Ok(());
        }
        let frame: Vec<_> = bytes[..n]
            .chunks_exact(2)
            .map(|x| i16::from_le_bytes([x[0], x[1]]) as f32 / 32768.)
            .collect();
        println!("level {:.4}", level(&frame));
        if tx.send(frame).is_err() {
            return Ok(());
        }
    }
}
fn level(frame: &[f32]) -> f32 {
    (frame.iter().map(|x| x * x).sum::<f32>() / frame.len().max(1) as f32).sqrt()
}

struct Diagnostics;
impl log::Log for Diagnostics {
    fn enabled(&self, meta: &log::Metadata) -> bool {
        meta.level() <= log::max_level()
    }
    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!("{}", record.args());
        }
    }
    fn flush(&self) {}
}

fn main() -> Result<()> {
    log::set_logger(&Diagnostics).expect("registro del motor");
    log::set_max_level(
        if std::env::var("KITT_DICTATION_DEBUG").as_deref() == Ok("1") {
            log::LevelFilter::Debug
        } else {
            log::LevelFilter::Warn
        },
    );
    transcribe_cpp::init_logging();
    let mut args = std::env::args().skip(1);
    let dir = args.next().context("Falta el directorio de Cohere Nano")?;
    if dir == "--worker" {
        return worker::run(Path::new(&args.next().context("Falta el modelo")?));
    }
    if dir == "--serve" {
        return worker::serve(Path::new(&args.next().context("Falta el modelo")?));
    }
    if dir == "--list-devices" {
        return backend::list_devices();
    }
    let lang = args.next().unwrap_or_else(|| "es".into());
    let mut hypothesis = Hypothesis::default();
    hypothesis.automatic = args.next().as_deref() == Some("--auto");
    let start = Instant::now();
    // Empezar a drenar la tubería antes de inicializar CPU o Vulkan. La misma
    // cola conserva el orden y el EOF si el usuario detiene durante la carga.
    let (tx, rx) = mpsc::sync_channel(QUEUED_FRAMES);
    let reader = std::thread::spawn(move || capture(tx));
    let mut model = Backend::load(Path::new(&dir))?;
    eprintln!("Modelo cargado en {:?}", start.elapsed());
    println!("ready");
    let mut segment = Segment {
        samples: Vec::with_capacity(LIMIT + FRAME),
        ..Default::default()
    };
    let mut frame = rx.recv().ok();
    let mut elapsed = 0usize;
    while let Some(samples) = frame {
        elapsed += samples.len();
        segment.push(&samples, level(&samples) >= 0.008);
        // Saltar hipótesis atrasadas, sin descartar muestras ni cierres de frase.
        // Con EOF, ir directamente al resultado final sin repetir el mismo audio.
        let next = rx.try_recv();
        let eof = matches!(next, Err(mpsc::TryRecvError::Disconnected));
        frame = next.ok();
        let close = segment.finished();
        // El corte por duración conserva alrededor de un segundo para el
        // siguiente bloque. No insertar esa cola antes de conocer el corte.
        let partial = !eof
            && frame.is_none()
            && segment.needs_preview()
            && (!hypothesis.automatic || segment.samples.len() < LIMIT - 2 * RATE);
        if segment.audible() && (close || partial) {
            if let Some(cut) = transcribe(
                &mut hypothesis,
                &mut model,
                &lang,
                &segment.samples,
                elapsed - segment.samples.len(),
                close,
                close && !segment.paused() && !eof,
            )? {
                segment.samples.drain(..cut);
                segment.voiced = segment.samples.len().saturating_sub(segment.quiet);
                segment.last = 0;
                if frame.is_none() {
                    frame = rx.recv().ok();
                }
                continue;
            }
            segment.last = segment.samples.len();
        }
        if close {
            segment.reset();
        }
        if frame.is_none() {
            frame = rx.recv().ok();
        }
    }
    reader.join().expect("captura")?;
    if segment.audible() {
        transcribe(
            &mut hypothesis,
            &mut model,
            &lang,
            &segment.samples,
            elapsed - segment.samples.len(),
            true,
            false,
        )?;
    }
    println!("done");
    Ok(())
}

fn transcribe(
    hypothesis: &mut Hypothesis,
    model: &mut Backend,
    language: &str,
    samples: &[f32],
    offset: usize,
    final_result: bool,
    split: bool,
) -> Result<Option<usize>> {
    let timestamps = final_result && std::env::var("KITT_WORD_TIMESTAMPS").as_deref() == Ok("1");
    let clean = std::env::var("KITT_DICTATION_MODE").as_deref() == Ok("clean");
    let (mut text, mut words) = model.predict(samples, language, split || timestamps, clean)?;
    let mut cut = None;
    if split {
        for (i, pair) in words.windows(2).enumerate().rev() {
            let boundary = ((pair[0].2 + pair[1].1) * RATE as f64 / 2.) as usize;
            if boundary >= RATE && boundary <= samples.len().saturating_sub(RATE) {
                words.truncate(i + 1);
                text = words
                    .iter()
                    .map(|w| w.0.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                cut = Some(boundary);
                break;
            }
        }
    }
    if timestamps {
        for (_, start, end) in &mut words {
            *start += offset as f64 / RATE as f64;
            *end += offset as f64 / RATE as f64;
        }
        println!("words {}", serde_json::to_string(&words)?);
    }
    if final_result && !text.is_empty() && std::env::var("KITT_CHECKPOINT").as_deref() == Ok("1") {
        println!("checkpoint {text}");
    }
    emit(hypothesis, &text, final_result);
    Ok(cut)
}

fn emit(hypothesis: &mut Hypothesis, text: &str, end: bool) {
    let update = hypothesis.update(text, end);
    if end || !update.confirmed.is_empty() {
        println!("final {}", update.confirmed);
    }
    if !end {
        println!("partial {}", update.preview);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stop_during_load_preserves_the_first_and_last_samples() {
        let (tx, rx) = mpsc::sync_channel(QUEUED_FRAMES);
        let mut samples = vec![123i16; FRAME];
        samples.extend([456i16; 17]);
        let bytes: Vec<_> = samples.iter().flat_map(|x| x.to_le_bytes()).collect();
        read_frames(bytes.as_slice(), tx).unwrap();
        let received: Vec<_> = rx.into_iter().flatten().collect();
        assert_eq!(
            received,
            samples
                .into_iter()
                .map(|v| v as f32 / 32768.)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn preview_adapts_and_skips_silence() {
        let mut s = Segment::default();
        for _ in 0..10 {
            s.push(&[0.1; FRAME], true);
        }
        assert!(s.needs_preview());
        s.last = s.samples.len();
        for _ in 0..12 {
            s.push(&[0.; FRAME], false);
        }
        assert!(!s.needs_preview());
        for _ in 0..300 {
            s.push(&[0.1; FRAME], true);
        }
        s.last = s.samples.len() - 10 * FRAME;
        assert!(!s.needs_preview());
        s.last -= 15 * FRAME;
        assert!(s.needs_preview());
        let capacity = s.samples.capacity();
        s.reset();
        assert_eq!(s.samples.capacity(), capacity);
        assert!(!s.needs_preview());
    }
    #[test]
    fn silence_is_bounded_and_never_transcribed() {
        let mut s = Segment::default();
        for _ in 0..1000 {
            s.push(&[0.; FRAME], false);
        }
        assert_eq!(s.samples.len(), RATE / 2);
        assert!(!s.audible());
    }
    #[test]
    fn long_speech_ends_on_a_short_pause() {
        let mut s = Segment::default();
        for _ in 0..200 {
            s.push(&[0.1; FRAME], true);
        }
        assert!(!s.finished());
        for _ in 0..17 {
            s.push(&[0.; FRAME], false);
        }
        assert!(s.finished() && s.paused());
    }
    #[test]
    fn pause_closes_speech() {
        let mut s = Segment::default();
        for _ in 0..10 {
            s.push(&[0.1; FRAME], true);
        }
        assert!(s.audible() && !s.finished());
        for _ in 0..34 {
            s.push(&[0.; FRAME], false);
        }
        assert!(s.finished());
    }
}
