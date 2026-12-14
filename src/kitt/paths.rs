use anyhow::{Context, Result};
use std::{env, path::PathBuf};

pub struct Paths {
    pub data: PathBuf,
    pub logs: PathBuf,
    pub audios: PathBuf,
    pub voices: PathBuf,
    pub socket: PathBuf,
    pub lock: PathBuf,
}

impl Paths {
    pub fn discover() -> Result<Self> {
        let root = match env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
            Some(root) => PathBuf::from(root),
            None => PathBuf::from(env::var_os("HOME").context("No se encontró HOME")?)
                .join(".local/share"),
        };
        let data = root.join("kitt");
        migrate_legacy(&root.join("plane-voz"), &data);
        migrate_legacy(&root.join("kit"), &data);
        let runtime = env::var_os("XDG_RUNTIME_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| data.clone());
        Ok(Self {
            logs: data.join("logs"),
            audios: data.join("audios"),
            voices: data.join("voces"),
            socket: runtime.join("kitt.sock"),
            lock: runtime.join("kitt.lock"),
            data,
        })
    }
}

/// La app se llamó «Plane Voz» y luego «Kit»: sus datos (audios, voces, ajustes) pasan a la carpeta nueva.
fn migrate_legacy(old: &std::path::Path, new: &std::path::Path) {
    if old.is_dir() && !new.exists() {
        if let Err(error) = std::fs::rename(old, new) {
            eprintln!(
                "No se pudieron mover los datos de {}: {error}",
                old.display()
            );
            return;
        }
        // Los ajustes guardan rutas absolutas (la voz activa).
        let settings = new.join("settings.json");
        if let (Ok(text), Some(from), Some(to)) = (
            std::fs::read_to_string(&settings),
            old.to_str(),
            new.to_str(),
        ) {
            let _ = std::fs::write(
                &settings,
                text.replace(&format!("{from}/"), &format!("{to}/")),
            );
        }
    }
}

/// Carpeta de datos dentro del AppImage (`$APPDIR/usr/share/kitt/<name>`), si existe.
pub fn bundled(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(env::var_os("APPDIR").filter(|v| !v.is_empty())?)
        .join("usr/share/kitt")
        .join(name);
    path.exists().then_some(path)
}

/// Ejecutable para lanzadores y autoarranque: dentro de un AppImage es el `.AppImage`, no el
/// binario montado en /tmp, que cambia en cada arranque.
pub fn executable() -> Result<PathBuf> {
    if let Some(image) = env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
    {
        return Ok(image);
    }
    env::current_exe().context("No se encontró el ejecutable actual")
}

#[cfg(test)]
mod tests {
    #[test]
    fn mueve_los_datos_antiguos_solo_si_no_hay_nuevos() {
        let d = tempfile::tempdir().unwrap();
        let (old, new) = (d.path().join("plane-voz"), d.path().join("kitt"));
        std::fs::create_dir_all(old.join("voces")).unwrap();
        let voz = format!(
            "{{\"voice_file\":\"{}/voces/A.safetensors\"}}",
            old.display()
        );
        std::fs::write(old.join("settings.json"), voz).unwrap();
        super::migrate_legacy(&old, &new);
        assert!(new.join("voces").is_dir() && !old.exists());
        let ajustes = std::fs::read_to_string(new.join("settings.json")).unwrap();
        assert!(ajustes.contains(&format!("{}/voces/A", new.display())));
        std::fs::create_dir_all(&old).unwrap();
        super::migrate_legacy(&old, &new);
        assert!(old.exists());
    }
}
