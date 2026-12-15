//! Una barra por servicio. Cerrar el canal también cancela la captura al salir.
use super::settings::Settings;
use anyhow::{Context, Result};
use std::{
    io::Write,
    process::{Child, Command, Stdio},
};

#[derive(Default)]
pub struct Session(Option<Child>);
impl Session {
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
            let local = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("target/release/kitt-dictation");
            if local.is_file() { local } else { path }
        };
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
        if !settings.dictation_device.is_empty() {
            command.env("PULSE_SOURCE", &settings.dictation_device);
        }
        self.0 = Some(
            command
                .stdin(Stdio::piped())
                .spawn()
                .context("No se pudo iniciar la barra de dictado")?,
        );
        Ok("dictando")
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        if let Some(child) = &mut self.0 {
            drop(child.stdin.take());
            let _ = child.wait();
        }
    }
}
