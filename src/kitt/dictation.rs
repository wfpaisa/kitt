//! Una barra por servicio. Cerrar el canal también cancela la captura al salir.
use super::settings::Settings;
use anyhow::{Context, Result};
use std::{
    io::Write,
    process::{Child, Command, Stdio},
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
    // instalar-dev copia únicamente kitt. Los auxiliares permanecen en el proyecto.
    #[cfg(debug_assertions)]
    let path = {
        let local =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/release/kitt-dictation");
        if local.is_file() { local } else { path }
    };
    Ok(path)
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

#[derive(Default)]
pub struct Session(Option<Child>, Option<std::thread::JoinHandle<()>>);
impl Session {
    pub fn active(&mut self) -> bool {
        self.0
            .as_mut()
            .is_some_and(|child| matches!(child.try_wait(), Ok(None)))
            && self.1.as_ref().is_some_and(|task| !task.is_finished())
    }
    pub fn toggle(&mut self, settings: &Settings) -> Result<&'static str> {
        if let Some(child) = &mut self.0
            && child.try_wait()?.is_none()
        {
            child
                .stdin
                .as_mut()
                .context("Sin canal de dictado")?
                .write_all(b"s")?;
            return Ok("deteniendo dictado");
        }
        if let Some(task) = self.1.take() {
            let _ = task.join();
        }
        let path = helper()?;
        let mut command = Command::new(path);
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
        for (name, enabled) in [
            ("KITT_DICTATION_TOP", settings.dictation_top),
            ("KITT_DICTATION_WAVE", settings.dictation_wave),
            ("KITT_DICTATION_TIMER", settings.dictation_timer),
        ] {
            command.env(name, if enabled { "1" } else { "0" });
        }
        if settings.dictation_auto {
            command.arg("--auto");
        }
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
        self.0 = Some(
            command
                .stdin(Stdio::piped())
                .spawn()
                .context("No se pudo iniciar la barra de dictado")?,
        );
        if let Some(mut pipe) = self.0.as_mut().and_then(|c| c.stdout.take()) {
            // El auxiliar avisa al soltar el micrófono. EOF también restaura tras un fallo.
            self.1 = Some(std::thread::spawn(move || {
                use std::io::Read;
                let _ = pipe.read(&mut [0u8; 1]);
                drop(port);
            }));
        }
        Ok("dictando")
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        if let Some(child) = &mut self.0 {
            drop(child.stdin.take());
            let _ = child.wait();
        }
        if let Some(task) = self.1.take() {
            let _ = task.join();
        }
    }
}
