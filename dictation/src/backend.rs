//! Una sesión de transcribe.cpp por motor. Los dictados y parciales reutilizan el modelo.
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use transcribe_cpp::{
    Backend as Engine, BackendMask, Device, Model, ModelOptions, RunOptions, Session,
    SessionOptions, TimestampKind, TranscriptStyle,
};

pub type Prediction = (String, Vec<(String, f64, f64)>);

fn init(gpu: bool) -> Result<()> {
    let modules = std::env::current_exe()?.with_file_name("transcribe");
    let mask = if gpu {
        BackendMask::for_backend(Engine::Vulkan)
    } else {
        BackendMask::CPU
    };
    transcribe_cpp::init_backends_with(Some(modules), mask)?;
    Ok(())
}

// El UUID de Vulkan coincide con el de NVIDIA. Mantener el prefijo permite
// intercambiar versiones sin reescribir las preferencias del usuario.
fn device_id(uuid: Option<&str>, pci: Option<&str>) -> Option<String> {
    uuid.filter(|id| !id.is_empty())
        .map(|id| format!("GPU-{id}"))
        .or_else(|| {
            pci.filter(|id| !id.is_empty())
                .map(|id| format!("PCI-{id}"))
        })
}

fn devices() -> impl Iterator<Item = (String, Device)> {
    transcribe_cpp::devices()
        .into_iter()
        .filter(|d| d.kind == "vulkan")
        .filter_map(|d| {
            Some((
                device_id(d.device_uuid.as_deref(), d.device_id.as_deref())?,
                d,
            ))
        })
}

pub fn list_devices() -> Result<()> {
    init(true)?;
    let list: Vec<_> = devices()
        .map(|(id, d)| {
            let name = if d.description.is_empty() {
                d.name
            } else {
                d.description
            };
            (
                id,
                format!("Vulkan · {}", name.trim_start_matches("NVIDIA ")),
            )
        })
        .collect();
    println!("{}", serde_json::to_string(&list)?);
    Ok(())
}

pub struct Backend {
    path: PathBuf,
    session: Session,
    gpu: bool,
}

fn open(path: &Path, device: Option<Device>) -> Result<Session> {
    let backend = if device.is_some() {
        Engine::Vulkan
    } else {
        Engine::Cpu
    };
    let model = Model::load_with(
        path,
        &ModelOptions {
            backend,
            device,
            ..Default::default()
        },
    )?;
    let session = model.session_with(&SessionOptions {
        n_threads: 6,
        ..Default::default()
    })?;
    eprintln!("Dictado con {}", model.device()?.description);
    Ok(session)
}

impl Backend {
    pub fn load(dir: &Path) -> Result<Self> {
        let file = include_str!("../nano.sha256")
            .split_whitespace()
            .nth(1)
            .context("Falta nombre GGUF")?;
        let path = dir.join(file);
        let choice = std::env::var("KITT_DICTATION_PROCESSOR").unwrap_or_default();
        init(!choice.is_empty())?;
        if !choice.is_empty() {
            if let Some((_, device)) =
                devices().find(|(id, _)| choice == "auto" || id.eq_ignore_ascii_case(&choice))
            {
                match open(&path, Some(device)) {
                    Ok(session) => {
                        return Ok(Self {
                            path,
                            session,
                            gpu: true,
                        });
                    }
                    Err(error) => eprintln!("Vulkan: {error}. Reintentando en CPU"),
                }
            } else {
                eprintln!("Dispositivo Vulkan no disponible, usando CPU");
            }
        }
        let session = open(&path, None)?;
        Ok(Self {
            path,
            session,
            gpu: false,
        })
    }

    pub fn predict(
        &mut self,
        samples: &[f32],
        language: &str,
        align: bool,
        clean: bool,
    ) -> Result<Prediction> {
        let options = RunOptions {
            language: (language != "auto").then(|| language.to_owned()),
            timestamps: if align {
                TimestampKind::Word
            } else {
                TimestampKind::None
            },
            transcript_style: if clean {
                TranscriptStyle::Clean
            } else {
                TranscriptStyle::Verbatim
            },
            ..Default::default()
        };
        let result = loop {
            match self.session.run(samples, &options) {
                Ok(t) => break t,
                Err(e) if e.partial().is_some() => {
                    eprintln!("Transcripción incompleta: {e}");
                    break e.partial().unwrap().clone();
                }
                Err(e) if self.gpu => {
                    eprintln!("Fallo Vulkan: {e}. Reintentando en CPU");
                    self.session = open(&self.path, None)?;
                    self.gpu = false;
                }
                Err(e) => return Err(e.into()),
            }
        };
        let words = result
            .words
            .into_iter()
            .map(|w| (w.text, w.t0_ms as f64 / 1000., w.t1_ms as f64 / 1000.))
            .collect();
        Ok((result.text, words))
    }
}

#[test]
fn stable_ids_preserve_nvidia_preferences() {
    assert_eq!(
        device_id(Some("abc"), Some("01")).as_deref(),
        Some("GPU-abc")
    );
    assert_eq!(device_id(None, Some("01")).as_deref(), Some("PCI-01"));
    assert_eq!(device_id(None, None), None);
}
