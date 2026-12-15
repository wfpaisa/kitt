//! Mantener una sola instancia por sesión. La ruta CUDA usa un intérprete
//! externo opcional, sin cargar dos versiones de LibTorch en un mismo proceso.
use anyhow::{Context, Result, ensure};
use cohere_transcribe_rs::model::{Model, TranscribeOptions};
use std::{
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Command, Stdio},
};

struct Cuda {
    process: Child,
    output: BufReader<ChildStdout>,
}
impl Drop for Cuda {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}
impl Cuda {
    fn start(dir: &Path, lang: &str, device: &str) -> Result<Self> {
        let python = std::env::var_os("KITT_CUDA_PYTHON").context("Falta Python CUDA")?;
        let mut process = Command::new(python)
            .args(["-I", "-B", "-u", "-c", include_str!("cuda.py")])
            .arg(dir)
            .arg(lang)
            .env_remove("LD_LIBRARY_PATH")
            .env("CUDA_VISIBLE_DEVICES", device)
            .env("HF_HUB_OFFLINE", "1")
            .env("HF_HUB_DISABLE_PROGRESS_BARS", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let output = BufReader::new(process.stdout.take().context("Sin salida CUDA")?);
        let mut worker = Self { process, output };
        let mut line = String::new();
        worker.output.read_line(&mut line)?;
        ensure!(line.trim() == "ready", "CUDA no pudo preparar el modelo");
        Ok(worker)
    }
    fn predict(&mut self, samples: &[f32], split: bool) -> Result<(String, Option<usize>)> {
        let pipe = self.process.stdin.as_mut().context("Sin entrada CUDA")?;
        let mut bytes = Vec::with_capacity(samples.len() * 4 + 5);
        bytes.extend_from_slice(&(samples.len() as u32).to_le_bytes());
        bytes.push(split as u8);
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        pipe.write_all(&bytes)?;
        let mut line = String::new();
        self.output.read_line(&mut line)?;
        Ok(serde_json::from_str(&line)?)
    }
}
pub struct Backend {
    dir: PathBuf,
    gpu: Option<Cuda>,
    cpu: Option<Model>,
}
impl Backend {
    pub fn load(dir: &Path, lang: &str) -> Result<Self> {
        let gpu = std::env::var("KITT_CUDA_DEVICE")
            .ok()
            .filter(|id| !id.is_empty())
            .and_then(|id| {
                Cuda::start(dir, lang, &id)
                    .inspect_err(|e| eprintln!("{e}: usando CPU"))
                    .ok()
            });
        let cpu = if gpu.is_none() {
            Some(Model::load(dir)?)
        } else {
            None
        };
        Ok(Self {
            dir: dir.into(),
            gpu,
            cpu,
        })
    }
    pub fn predict(
        &mut self,
        samples: &[f32],
        language: &str,
        split: bool,
    ) -> Result<(String, Option<usize>)> {
        if let Some(gpu) = &mut self.gpu {
            match gpu.predict(samples, split) {
                Ok(output) => return Ok(output),
                Err(error) => {
                    eprintln!("Fallo CUDA: {error}. Reintentando en CPU");
                    self.gpu = None;
                    self.cpu = Some(Model::load(&self.dir)?);
                }
            }
        }
        let options = TranscribeOptions {
            language,
            word_timestamps: split,
            ..Default::default()
        };
        let result = self
            .cpu
            .as_ref()
            .context("Sin motor")?
            .transcribe_detailed(samples, &options)?;
        if split && let Some(words) = result.words {
            for (i, pair) in words.windows(2).enumerate().rev() {
                let cut = ((pair[0].end + pair[1].start) * super::RATE as f64 / 2.) as usize;
                if cut >= super::RATE && cut + super::RATE <= samples.len() {
                    let prefix = words[..=i]
                        .iter()
                        .map(|w| w.text.as_str())
                        .collect::<Vec<_>>()
                        .join(" ");
                    return Ok((prefix, Some(cut)));
                }
            }
        }
        Ok((result.text, None))
    }
}
