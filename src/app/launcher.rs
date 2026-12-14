//! Lanzador del usuario en el directorio de datos XDG.
// kitt: el instalador y Ajustes comparten el PNG y la identidad del lanzador.
const APP_ICON_BYTES: &[u8] = include_bytes!("../../assets/kitt-512.png");
use crate::identity::{APP_ID, APP_NAME};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LauncherStatus {
    NotInstalled,
    Installed { exec_ok: bool },
}

fn data_home() -> io::Result<PathBuf> {
    env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| env::home_dir().map(|home| home.join(".local/share")))
        .ok_or_else(|| io::Error::other(crate::i18n::t("settings.launcher.directory")))
}

fn desktop_path(base: &Path) -> PathBuf {
    base.join(format!("applications/{APP_ID}.desktop"))
}

fn icon_path(base: &Path) -> PathBuf {
    base.join(format!("icons/hicolor/512x512/apps/{APP_ID}.png"))
}

pub fn path() -> io::Result<PathBuf> {
    data_home().map(|base| desktop_path(&base))
}

fn exec_value(exec: &Path) -> String {
    // En Exec, %% representa un porcentaje literal.
    let path = exec.to_string_lossy().replace('%', "%%");
    // kitt: install.sh siempre entrecomilla el ejecutable.
    let mut quoted = String::from("\"");
    for c in path.chars() {
        // El lector del archivo procesa los escapes antes de analizar Exec.
        match c {
            '\\' => quoted.push_str(r"\\\\"),
            '"' | '$' | '`' => {
                quoted.push_str(r"\\");
                quoted.push(c);
            }
            _ => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

// kitt: misma entrada visible que install.sh, incluso al cambiar el idioma.
fn desktop_entry(exec: &Path, icon: &Path) -> String {
    let exec = exec_value(exec);
    let icon = icon.display();
    format!(
        "[Desktop Entry]
Type=Application
Name={APP_NAME}
GenericName=Lector de texto en voz alta
GenericName[es]=Lector de texto en voz alta
GenericName[en]=Text to speech reader
Comment=Lee en voz alta el texto seleccionado
Comment[es]=Lee en voz alta el texto seleccionado
Comment[en]=Read selected text aloud
Exec={exec} app
Icon={icon}
Terminal=false
Categories=Utility;Accessibility;AudioVideo;
Keywords=voz;tts;leer;speech;read;
StartupWMClass={APP_ID}
StartupNotify=false
X-Kitt-Installed=true\n"
    )
}

fn status_in(base: &Path, exec: &Path) -> LauncherStatus {
    // Si no se puede leer, Instalar permitirá reintentar y mostrará el error.
    let Ok(contents) = fs::read_to_string(desktop_path(base)) else {
        return LauncherStatus::NotInstalled;
    };
    // kitt: la identidad oculta del portal no es un lanzador instalado.
    if contents.lines().any(|line| line == "X-Kitt-Identity=true") {
        return LauncherStatus::NotInstalled;
    }
    let expected = format!("Exec={} app", exec_value(exec));
    let exec_ok = contents.lines().any(|line| line == expected);
    LauncherStatus::Installed { exec_ok }
}

pub fn status() -> LauncherStatus {
    match (data_home(), env::current_exe()) {
        (Ok(base), Ok(exec)) => status_in(&base, &exec),
        // Al instalar se informa si falta alguna de las rutas.
        _ => LauncherStatus::NotInstalled,
    }
}

fn install_in(base: &Path, exec: &Path) -> io::Result<PathBuf> {
    if [base, exec]
        .iter()
        .any(|path| path.to_str().is_none_or(|s| s.contains(['\n', '\r'])))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            crate::i18n::t("settings.launcher.invalid"),
        ));
    }
    let desktop = desktop_path(base);
    let icon = icon_path(base);
    for (path, bytes) in [
        (&icon, APP_ICON_BYTES),
        (&desktop, desktop_entry(exec, &icon).as_bytes()),
    ] {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(path, bytes)?;
    }
    Ok(desktop)
}

pub fn install() -> io::Result<PathBuf> {
    let base = data_home()?;
    let desktop = install_in(&base, &env::current_exe()?)?;
    refresh(&base);
    Ok(desktop)
}

/// Avisa al escritorio que cambiaron el lanzador y el ícono. Las dos cachés
/// son opcionales: si faltan las herramientas, el escritorio las regenera.
fn refresh(base: &Path) {
    let _ = Command::new("update-desktop-database")
        .arg(base.join("applications"))
        .status();
    // Si la carpeta tiene caché de íconos y no se regenera, GNOME no ve el
    // ícono nuevo. Sin caché, los íconos se buscan en disco y no hace falta.
    let hicolor = base.join("icons/hicolor");
    if hicolor.join("icon-theme.cache").exists() {
        let _ = Command::new("gtk-update-icon-cache")
            .args(["--force", "--ignore-theme-index", "--quiet"])
            .arg(&hicolor)
            .status();
    }
}

fn uninstall_in(base: &Path) -> io::Result<()> {
    for path in [desktop_path(base), icon_path(base)] {
        match fs::remove_file(path) {
            Ok(()) => (),
            // También permite quitar una instalación incompleta.
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub fn uninstall() -> io::Result<()> {
    let base = data_home()?;
    uninstall_in(&base)?;
    refresh(&base);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        APP_ICON_BYTES, APP_ID, APP_NAME, LauncherStatus, desktop_entry, icon_path, install_in,
        status_in, uninstall_in,
    };
    use std::{env, fs, io, path::Path};

    #[test]
    fn desktop_entry_quotes_paths() {
        let icon = icon_path(Path::new("/tmp/datos"));
        let entry = desktop_entry(Path::new("/opt/Kitt %/kitt"), &icon);
        let template = include_str!("../../install.sh")
            .split_once("<<ENTRY\n")
            .unwrap()
            .1
            .split_once("ENTRY\n")
            .unwrap()
            .0;
        assert_eq!(
            entry,
            template
                .replace("$argument", r#""/opt/Kitt %%/kitt""#)
                .replace("$THEME", "/tmp/datos/icons/hicolor")
                .replace("$APP_ID", APP_ID)
        );
        assert!(entry.contains(&format!("Name={APP_NAME}\n")));
    }

    #[test]
    fn identidad_del_portal_no_es_un_lanzador() -> io::Result<()> {
        let base = tempfile::tempdir()?;
        let exec = Path::new("/opt/kitt");
        let file = install_in(base.path(), exec)?;
        fs::write(file, "NoDisplay=true\nX-Kitt-Identity=true\n")?;
        assert_eq!(status_in(base.path(), exec), LauncherStatus::NotInstalled);
        Ok(())
    }

    #[test]
    fn install_update_uninstall() -> io::Result<()> {
        let base = env::temp_dir().join(format!("plane-launcher-{}", std::process::id()));
        fs::create_dir(&base)?;
        let exec = Path::new("/opt/Plane base/plane");
        let moved = Path::new("/opt/plane");
        assert_eq!(status_in(&base, exec), LauncherStatus::NotInstalled);
        let file = install_in(&base, exec)?;
        assert_eq!(file, base.join(format!("applications/{APP_ID}.desktop")));
        assert_eq!(
            fs::read_to_string(&file)?,
            desktop_entry(exec, &icon_path(&base))
        );
        assert_eq!(
            fs::read(base.join(format!("icons/hicolor/512x512/apps/{APP_ID}.png")))?,
            APP_ICON_BYTES
        );
        assert_eq!(
            status_in(&base, exec),
            LauncherStatus::Installed { exec_ok: true }
        );
        assert_eq!(
            status_in(&base, moved),
            LauncherStatus::Installed { exec_ok: false }
        );
        install_in(&base, moved)?;
        assert_eq!(
            status_in(&base, moved),
            LauncherStatus::Installed { exec_ok: true }
        );
        uninstall_in(&base)?;
        assert!(!file.try_exists()? && !icon_path(&base).try_exists()?);
        fs::remove_dir_all(base)
    }
}
