extern crate self as kitt;
// Sustituto del proveedor de foco para compilar los ajustes sin el escritorio.
mod gnomekit {
    #[derive(Clone, Default)]
    pub struct FocusGate;
}
#[allow(dead_code)]
#[path = "../src/kitt/history.rs"]
mod history;
#[path = "../src/kitt/i18n.rs"]
mod i18n;
#[allow(dead_code)]
#[path = "../src/kitt/normalize/mod.rs"]
mod normalize;
#[allow(dead_code)]
#[path = "../src/kitt/paths.rs"]
mod paths;
#[allow(dead_code)] // La prueba del modelo solo usa los ajustes del motor.
#[path = "../src/kitt/settings.rs"]
mod settings;
#[allow(dead_code)]
#[path = "../src/kitt/translate.rs"]
mod translate;
#[allow(dead_code)]
#[path = "../src/kitt/voices.rs"]
mod voices;
use ptts::{
    checkpoint::{Checkpoint, ResolveOptions},
    preprocess::Normalize,
    synth::{DeviceKind, Quant, SpeechOptions},
};

#[test]
#[ignore = "Requiere el modelo y la voz locales de Phonon"]
fn genera_audio_real() -> anyhow::Result<()> {
    let s = settings::Settings::default();
    let checkpoint = Checkpoint::resolve(
        &s.model_dir,
        ResolveOptions {
            quant: Quant::Q80,
            weights: None,
        },
    )?;
    let synth = checkpoint
        .builder(Normalize::OFF)
        .device(DeviceKind::Cpu)
        .add_voice(&s.voice_name, &s.voice_file)
        .build()?;
    let mut count = 0;
    for chunk in synth.stream_with(
        "Hola, esta es una prueba de Kitt.",
        &SpeechOptions::default().voice(s.voice_name),
    )? {
        let chunk = chunk?;
        assert!(chunk.iter().all(|s| s.is_finite()));
        count += chunk.len();
    }
    assert!(count > 0);
    Ok(())
}

#[test]
#[ignore = "Requiere el modelo y las voces locales; ejecutar en release"]
fn dos_voces_y_hex_real() -> anyhow::Result<()> {
    use std::{io::Write, path::Path, time::Instant};
    let s = settings::Settings::default();
    let start = Instant::now();
    let voices = voices::catalog(Path::new(&s.voices_dir))?;
    eprintln!(
        "Catálogo: {} voces en {:.4} s",
        voices.len(),
        start.elapsed().as_secs_f64()
    );
    let checkpoint = Checkpoint::resolve(
        &s.model_dir,
        ResolveOptions {
            quant: Quant::Q80,
            weights: None,
        },
    )?;
    let mut synth = checkpoint
        .builder(Normalize::OFF)
        .device(DeviceKind::Cpu)
        .build()?;
    let mut previous = None;
    for voice in voices.iter().take(2) {
        synth.add_voice_file(&voice.name, &voice.path)?;
        let session = synth.session(&SpeechOptions::default().voice(&voice.name), 1024)?;
        for chunk in session.stream("Hola.")? {
            chunk?;
        }
        let start = Instant::now();
        let mut samples = Vec::new();
        for chunk in session.stream("Buenos días a todos.")? {
            let chunk = chunk?;
            if samples.is_empty() {
                eprintln!(
                    "{}: primer PCM {:.3} s",
                    voice.name,
                    start.elapsed().as_secs_f64()
                );
            }
            samples.extend(chunk);
        }
        assert!(!samples.is_empty() && samples.iter().all(|v| v.is_finite()));
        if let Some(previous) = previous {
            assert_ne!(samples, previous);
        }
        previous = Some(samples);
    }
    let source = std::fs::read("/home/projects/ia/tts-prueba/voces/gradium/d2.safetensors")?;
    let hex = source
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let bytes = voices::decode(hex.as_bytes())?;
    assert_eq!(bytes, source);
    voices::validate(&bytes)?;
    let mut file = tempfile::Builder::new().suffix(".safetensors").tempfile()?;
    file.write_all(&bytes)?;
    synth.add_voice_file("Convertida", file.path())?;
    synth.set_conditions(std::collections::HashMap::from([(
        "duration_delta".into(),
        "-0.15".into(),
    )]))?;
    let samples = synth.say_with(
        "Hola, esta voz viene de hexadecimal.",
        &SpeechOptions::default()
            .voice("Convertida")
            .temperature(0.5),
    )?;
    assert!(!samples.is_empty() && samples.iter().all(|v| v.is_finite()));
    Ok(())
}
