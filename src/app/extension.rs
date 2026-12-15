//! Instalación por usuario. Solo se autoriza el ejecutable actual al confirmar la instalación o activación.
use anyhow::{Context, Result, ensure};
use std::{env, process::Command};

pub const REPO: &str = "https://github.com/wfpaisa/shell-bridge";
const UUID: &str = "shell-bridge@wfelipe.com";
const ZIP: &[u8] = include_bytes!("../../assets/extensions/shell-bridge.zip");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Missing,
    Restart,
    Disabled,
    Unauthorized,
    Active,
    Unsupported,
}

impl State {
    pub fn needs_prompt(state: Option<Self>, dismissed: bool, seen: bool) -> bool {
        state == Some(Self::Missing) && !dismissed && !seen
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Missing => "bridge.missing",
            Self::Restart => "bridge.restart",
            Self::Disabled => "bridge.disabled",
            Self::Unauthorized => "bridge.unauthorized",
            Self::Active => "bridge.active",
            Self::Unsupported => "bridge.unsupported",
        }
    }
}

fn owns_name(name: &str) -> Option<bool> {
    let out = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--timeout",
            "3",
            "-d",
            "org.freedesktop.DBus",
            "-o",
            "/org/freedesktop/DBus",
            "-m",
            "org.freedesktop.DBus.NameHasOwner",
            name,
        ])
        .output()
        .ok()?;
    match out.stdout.trim_ascii() {
        b"(true,)" => Some(true),
        b"(false,)" => Some(false),
        _ => None,
    }
}

fn extension_dir() -> Option<std::path::PathBuf> {
    let user = env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::home_dir().map(|p| p.join(".local/share")));
    let dirs = env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    user.into_iter()
        .chain(env::split_paths(&dirs))
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join("gnome-shell/extensions").join(UUID))
        .find(|dir| dir.join("metadata.json").is_file())
}

// Pasar la ruta como argumento evita interpolarla en código o en un GVariant.
fn permission(operation: &str) -> Result<bool> {
    let exe = env::current_exe()?;
    ensure!(
        exe.is_absolute() && exe.to_str().is_some() && exe.is_file(),
        "{}",
        exe.display()
    );
    let mut cmd = Command::new("gjs");
    if let Some(dir) = extension_dir() {
        let schemas = dir.join("schemas");
        if schemas.join("gschemas.compiled").is_file() {
            cmd.env("GSETTINGS_SCHEMA_DIR", schemas);
        }
    }
    let out = cmd
        .args(["-c", include_str!("bridge_permissions.js"), operation])
        .arg(exe)
        .output()
        .context("gjs")?;
    ensure!(
        out.status.success(),
        "Shell Bridge: {}",
        String::from_utf8_lossy(&out.stderr).trim()
    );
    match out.stdout.trim_ascii() {
        b"allowed" => Ok(true),
        b"missing" => Ok(false),
        _ => anyhow::bail!("Shell Bridge: allowed-clients"),
    }
}

fn authorize() -> Result<()> {
    // Verificar desde otro proceso: el backend puede rechazar la escritura.
    ensure!(
        permission("grant")? || permission("check")?,
        "Shell Bridge: allowed-clients"
    );
    Ok(())
}

fn supported(version: &str) -> bool {
    version
        .split_whitespace()
        .find_map(|s| s.split('.').next()?.parse::<u32>().ok())
        .is_some_and(|v| matches!(v, 49..=51))
}

pub fn detect() -> Option<State> {
    if !owns_name("org.gnome.Shell")? {
        return None;
    }
    if owns_name(crate::kitt::shell_bridge::SERVICE)? {
        return Some(if permission("check").unwrap_or(false) {
            State::Active
        } else {
            State::Unauthorized
        });
    }
    let out = Command::new("gnome-shell").arg("--version").output().ok()?;
    if !supported(&String::from_utf8_lossy(&out.stdout)) {
        return Some(State::Unsupported);
    }
    if Command::new("gnome-extensions")
        .args(["info", UUID])
        .output()
        .is_ok_and(|o| o.status.success())
    {
        Some(State::Disabled)
    } else if extension_dir().is_some() {
        Some(State::Restart)
    } else {
        Some(State::Missing)
    }
}

fn run(operation: &str, arg: &std::ffi::OsStr) -> Result<()> {
    let out = Command::new("gnome-extensions")
        .arg(operation)
        .arg(arg)
        .output()
        .context("gnome-extensions")?;
    ensure!(
        out.status.success(),
        "gnome-extensions {operation}: {}",
        String::from_utf8_lossy(&out.stderr).trim()
    );
    Ok(())
}

pub fn change(expected: State) -> Result<State> {
    let current = detect().context("GNOME Shell")?;
    if current != expected {
        return Ok(current);
    }
    match current {
        State::Missing => {
            let tmp = tempfile::tempdir()?;
            let file = tmp.path().join("shell-bridge.zip");
            std::fs::write(&file, ZIP)?;
            run("install", file.as_os_str())?;
            authorize()?;
            let after = detect();
            if after != Some(State::Disabled) {
                return after
                    .filter(|s| *s != State::Missing)
                    .context("Shell Bridge");
            }
        }
        State::Disabled => authorize()?,
        State::Unauthorized => {
            authorize()?;
            return detect().context("Shell Bridge");
        }
        State::Active => {
            run("prefs", UUID.as_ref())?;
            return Ok(current);
        }
        _ => return Ok(current),
    }
    run("enable", UUID.as_ref())?;
    for _ in 0..10 {
        if owns_name(crate::kitt::shell_bridge::SERVICE) == Some(true) {
            return Ok(State::Active);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    detect().context("GNOME Shell")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_open_notice() {
        assert!(State::needs_prompt(Some(State::Missing), false, false));
        assert!(!State::needs_prompt(Some(State::Missing), true, false));
        assert!(!State::needs_prompt(Some(State::Missing), false, true));
        for state in [
            None,
            Some(State::Active),
            Some(State::Disabled),
            Some(State::Unauthorized),
            Some(State::Restart),
            Some(State::Unsupported),
        ] {
            assert!(!State::needs_prompt(state, false, false));
        }
    }

    #[test]
    fn compatible_shell_versions() {
        for version in ["GNOME Shell 49.0", "GNOME Shell 50", "GNOME Shell 51.2"] {
            assert!(supported(version));
        }
        for version in ["GNOME Shell 48.9", "GNOME Shell 52", ""] {
            assert!(!supported(version));
        }
    }
}
