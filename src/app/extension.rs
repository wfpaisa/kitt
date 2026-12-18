//! Instalación por usuario de la extensión de Kitt para GNOME Shell.
use anyhow::{Context, Result, ensure};
use std::{env, process::Command};

pub const REPO: &str = "https://github.com/wfpaisa/kitt/tree/main/extension/kitt@wfelipe.com";
const UUID: &str = "kitt@wfelipe.com";
/// Archivos de la extensión, copiados tal cual en la carpeta de extensiones del usuario.
const FILES: &[(&str, &str)] = &[
    ("metadata.json", include_str!("../../extension/kitt@wfelipe.com/metadata.json")),
    ("extension.js", include_str!("../../extension/kitt@wfelipe.com/extension.js")),
    ("service.js", include_str!("../../extension/kitt@wfelipe.com/service.js")),
    ("indicators.js", include_str!("../../extension/kitt@wfelipe.com/indicators.js")),
    ("windows.js", include_str!("../../extension/kitt@wfelipe.com/windows.js")),
    ("switcher.js", include_str!("../../extension/kitt@wfelipe.com/switcher.js")),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Missing,
    Restart,
    Disabled,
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
        return Some(State::Active);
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

/// Copia la extensión en la carpeta de extensiones del usuario.
fn install() -> Result<()> {
    let base = env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::home_dir().map(|p| p.join(".local/share")))
        .context("HOME")?;
    let dir = base.join("gnome-shell/extensions").join(UUID);
    std::fs::create_dir_all(&dir)?;
    for (name, text) in FILES {
        std::fs::write(dir.join(name), text)?;
    }
    Ok(())
}

pub fn change(expected: State) -> Result<State> {
    let current = detect().context("GNOME Shell")?;
    if current != expected {
        return Ok(current);
    }
    match current {
        State::Missing => {
            install()?;
            let after = detect();
            if after != Some(State::Disabled) {
                return after
                    .filter(|s| *s != State::Missing)
                    .context("extensión de Kitt");
            }
        }
        State::Disabled => {}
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
