//! PCM S16LE mono 16 kHz por stdin. Una línea por evento en stdout.
mod hypothesis;
use anyhow::{Context, Result};
use cohere_transcribe_rs::model::{Model, TranscribeOptions};
use hypothesis::Hypothesis;
use std::{
    io::{self, Read},
    path::Path,
    sync::mpsc,
    time::Instant,
};

const RATE: usize = 16000;
const FRAME: usize = 480;
const LIMIT: usize = 20 * RATE;
#[derive(Default)]
struct Segment {
    samples: Vec<f32>,
    voiced: usize,
    quiet: usize,
    last: usize,
}

impl Segment {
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
    fn finished(&self) -> bool {
        self.quiet >= RATE || self.samples.len() >= LIMIT
    }
    fn audible(&self) -> bool {
        self.voiced >= RATE / 8
    }
}

fn capture(tx: mpsc::SyncSender<Vec<f32>>) -> io::Result<()> {
    let mut input = io::stdin().lock();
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

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let dir = args.next().context("Falta el directorio de Cohere Nano")?;
    let lang = args.next().unwrap_or_else(|| "es".into());
    let mut hypothesis = Hypothesis::default();
    hypothesis.automatic = args.next().as_deref() == Some("--auto");
    let start = Instant::now();
    let model = Model::load(Path::new(&dir))?;
    eprintln!("Modelo cargado en {:?}", start.elapsed());
    println!("ready");
    let (tx, rx) = mpsc::sync_channel(400);
    let reader = std::thread::spawn(move || capture(tx));
    let mut segment = Segment::default();
    let mut frame = rx.recv().ok();
    while let Some(samples) = frame {
        segment.push(&samples, level(&samples) >= 0.008);
        // Saltar hipótesis atrasadas, sin descartar muestras ni cierres de frase.
        frame = rx.try_recv().ok();
        let close = segment.finished();
        let partial = frame.is_none() && segment.samples.len() >= segment.last + 4800;
        if segment.audible() && (close || partial) {
            if let Some(cut) = transcribe(
                &mut hypothesis,
                &model,
                &lang,
                &segment.samples,
                close,
                close && segment.quiet < RATE,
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
            segment = Segment::default();
        }
        if frame.is_none() {
            frame = rx.recv().ok();
        }
    }
    reader.join().expect("captura")?;
    if segment.audible() {
        transcribe(
            &mut hypothesis,
            &model,
            &lang,
            &segment.samples,
            true,
            false,
        )?;
    }
    println!("done");
    Ok(())
}

fn transcribe(
    hypothesis: &mut Hypothesis,
    model: &Model,
    language: &str,
    samples: &[f32],
    final_result: bool,
    split: bool,
) -> Result<Option<usize>> {
    let options = TranscribeOptions {
        language,
        word_timestamps: split,
        ..Default::default()
    };
    let result = model.transcribe_detailed(samples, &options)?;
    // Cortar en el hueco entre palabras y volver a procesar solo la cola.
    if split && let Some(words) = result.words {
        for (i, pair) in words.windows(2).enumerate().rev() {
            let cut = ((pair[0].end + pair[1].start) * RATE as f64 / 2.) as usize;
            if cut >= RATE && cut + RATE <= samples.len() {
                let prefix = words[..=i]
                    .iter()
                    .map(|w| w.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                emit(hypothesis, &prefix, true);
                return Ok(Some(cut));
            }
        }
    }
    emit(hypothesis, &result.text, final_result);
    Ok(None)
}

fn emit(hypothesis: &mut Hypothesis, text: &str, end: bool) {
    let update = hypothesis.update(text, end);
    if update.review {
        println!("review {}", update.preview);
        return;
    }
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
    fn silence_is_bounded_and_never_transcribed() {
        let mut s = Segment::default();
        for _ in 0..1000 {
            s.push(&[0.; FRAME], false);
        }
        assert_eq!(s.samples.len(), RATE / 2);
        assert!(!s.audible());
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
