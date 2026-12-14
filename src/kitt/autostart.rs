// Basado en Hex (https://github.com/anomalyco/hex, licencia MIT).
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
};
const MARK: &str = "X-Kitt-Managed=true";

pub fn path() -> Result<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .context("No se encontró la carpeta de configuración")?;
    Ok(config.join("autostart/kitt.desktop"))
}
pub fn enabled(path: &Path) -> bool {
    fs::read_to_string(path).is_ok_and(|s| {
        s.lines().any(|l| l.trim() == "Type=Application")
            && s.lines().any(|l| {
                l.trim()
                    .strip_prefix("Exec=")
                    .is_some_and(|v| !v.trim().is_empty())
            })
            && !s
                .lines()
                .any(|l| matches!(l.trim(), "Hidden=true" | "X-GNOME-Autostart-enabled=false"))
    })
}
pub fn set(path: &Path, executable: &Path, on: bool) -> Result<()> {
    if let Ok(metadata) = fs::symlink_metadata(path) {
        ensure!(
            metadata.is_file(),
            "El autoarranque no es un archivo propio; no se modificó"
        );
    }
    match fs::read_to_string(path) {
        Ok(s) => ensure!(
            s.lines().any(|l| l.trim() == MARK),
            "El archivo de autoarranque pertenece al usuario; no se modificó"
        ),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    if on {
        let argument = exec_argument(
            executable
                .to_str()
                .context("La ruta del ejecutable no es UTF-8")?,
        )?;
        crate::kitt::settings::write_atomic(path, format!("[Desktop Entry]\nType=Application\nName=Kitt\nExec={argument} app\nIcon={icon}\nTerminal=false\n{MARK}\n", icon = icon_path()?).as_bytes())?;
    } else if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}
fn icon_path() -> Result<String> {
    let paths = crate::kitt::paths::Paths::discover()?;
    Ok(paths
        .data
        .parent()
        .context("No se encontró la carpeta de datos")?
        .join(format!(
            "icons/hicolor/512x512/apps/{}.png",
            crate::kitt::shortcuts::APP_ID
        ))
        .to_string_lossy()
        .into_owned())
}

pub fn reconcile(path: &Path, executable: &Path) -> Result<()> {
    let Ok(entry) = fs::read_to_string(path) else {
        return Ok(());
    };
    if enabled(path) && entry.lines().any(|line| line.trim() == MARK) {
        let expected = format!(
            "Exec={} app",
            exec_argument(
                executable
                    .to_str()
                    .context("La ruta del ejecutable no es UTF-8")?
            )?
        );
        let icon = format!("Icon={}", icon_path()?);
        if !entry.lines().any(|line| line == expected) || !entry.lines().any(|line| line == icon) {
            set(path, executable, true)?;
        }
    }
    Ok(())
}

pub fn exec_argument(value: &str) -> Result<String> {
    let mut out = String::from("\"");
    for ch in value.chars() {
        match ch {
            '\n' | '\r' => anyhow::bail!("La ruta contiene un salto de línea"),
            '"' | '`' | '$' => {
                out.push_str("\\\\");
                out.push(ch);
            }
            '\\' => out.push_str("\\\\\\\\"),
            '%' => out.push_str("%%"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actualiza_solo_el_autoarranque_gestionado_y_activo() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("autostart.desktop");
        set(&path, Path::new("/desarrollo/kitt"), true)?;
        reconcile(&path, Path::new("/instalada/kitt"))?;
        let entry = fs::read_to_string(&path)?;
        assert!(entry.contains("Exec=\"/instalada/kitt\" app"));
        assert!(entry.contains(&format!("Icon={}", icon_path()?)));
        let modified = fs::metadata(&path)?.modified()?;
        reconcile(&path, Path::new("/instalada/kitt"))?;
        assert_eq!(fs::metadata(&path)?.modified()?, modified);
        for foreign in [
            entry.replace(MARK, "X-Usuario=true"),
            format!("{entry}Hidden=true\n"),
        ] {
            fs::write(&path, &foreign)?;
            reconcile(&path, Path::new("/otro/binario"))?;
            assert_eq!(fs::read_to_string(&path)?, foreign);
        }
        Ok(())
    }
    #[test]
    fn solo_gestiona_su_archivo() -> Result<()> {
        let d = tempfile::tempdir()?;
        let p = d.path().join("autostart/kitt.desktop");
        let exe = Path::new("/home/a b/100%/voz$");
        set(&p, exe, true)?;
        assert!(enabled(&p));
        fs::write(&p, format!("{MARK}\nHidden=true\n"))?;
        assert!(!enabled(&p));
        set(&p, exe, true)?;
        assert!(enabled(&p));
        assert!(fs::read_to_string(&p)?.contains("Exec=\"/home/a b/100%%/voz\\\\$\" app"));
        set(&p, exe, false)?;
        assert!(!p.exists());
        let foreign = "[Desktop Entry]\nType=Application\nExec=/ruta/elegida app\n";
        fs::write(&p, foreign)?;
        assert!(enabled(&p));
        assert!(set(&p, exe, true).is_err());
        assert!(set(&p, exe, false).is_err());
        assert_eq!(fs::read_to_string(&p)?, foreign);
        Ok(())
    }
}
