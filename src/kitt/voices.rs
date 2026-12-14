use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

pub const DEFAULT_DIR: &str = "/home/projects/ia/tts-prueba/.cache/huggingface/hub/models--gradium--phonon-voices/snapshots/da6c9ec0d47be8df5c87c730a3aa97187f3229c3";

/// Voces del AppImage si las trae; si no, las del entorno de desarrollo.
pub fn default_dir() -> String {
    crate::kitt::paths::bundled("phonon-voices")
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| DEFAULT_DIR.into())
}
#[derive(Clone, Debug)]
pub struct Voice {
    pub name: String,
    pub path: PathBuf,
    pub accent: &'static str,
    pub gender: String,
    pub own: bool,
}
#[derive(Deserialize)]
struct Entry {
    filename: String,
    name: String,
    language: String,
    locale: String,
    gender: Option<String>,
}
pub fn catalog(directory: &Path) -> Result<Vec<Voice>> {
    let raw = std::fs::read_to_string(directory.join("voices.jsonl"))?;
    raw.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let e: Entry = serde_json::from_str(line)?;
            Ok(e.language.starts_with("es").then(|| Voice {
                name: e.name,
                path: directory.join(e.filename),
                accent: if e.locale == "es-mx" {
                    "México"
                } else {
                    "España"
                },
                gender: match e.gender.as_deref().unwrap_or("") {
                    "male" => "Masculina",
                    "female" => "Femenina",
                    _ => "Sin especificar",
                }
                .into(),
                own: false,
            }))
        })
        .filter_map(|result: Result<Option<Voice>>| result.transpose())
        .collect()
}
pub fn unique_name(base: &str, mut exists: impl FnMut(&str) -> bool) -> String {
    if !exists(base) {
        return base.into();
    }
    for n in 2.. {
        let name = format!("{base}-{n}");
        if !exists(&name) {
            return name;
        }
    }
    unreachable!()
}
pub fn list(directory: &Path, own: &Path) -> Result<Vec<Voice>> {
    let mut voices = catalog(directory).unwrap_or_else(|error| {
        tracing::warn!(%error, "No se pudo leer el catálogo; se muestran las voces propias");
        Vec::new()
    });
    if own.exists() {
        let mut files = std::fs::read_dir(own)?
            .map(|e| e.map(|e| e.path()))
            .collect::<std::io::Result<Vec<_>>>()?;
        files.sort();
        for path in files
            .into_iter()
            .filter(|p| p.extension().is_some_and(|e| e == "safetensors"))
        {
            let Some(base) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let name = unique_name(base, |n| voices.iter().any(|v| v.name == n));
            if name != base {
                tracing::warn!(
                    archivo = base,
                    voz = name,
                    "Nombre de voz repetido; se añade un sufijo"
                );
            }
            voices.push(Voice {
                name,
                path,
                accent: "Propia",
                gender: "Sin especificar".into(),
                own: true,
            });
        }
    }
    Ok(voices)
}
pub fn validate_name<'a>(
    input: &'a str,
    old: &str,
    voices: &[Voice],
) -> std::result::Result<&'a str, &'static str> {
    let name = input.trim();
    if name.is_empty() {
        return Err("El nombre no puede estar vacío");
    }
    if name.contains(['/', '\0']) {
        return Err("El nombre no puede contener / ni un carácter nulo");
    }
    if name.starts_with('.') {
        return Err("El nombre no puede empezar por un punto");
    }
    if name.chars().count() > 64 {
        return Err("El nombre no puede superar los 64 caracteres");
    }
    if voices
        .iter()
        .any(|v| v.name != old && v.name.to_lowercase() == name.to_lowercase())
    {
        return Err("Ya existe una voz con ese nombre");
    }
    Ok(name)
}

// renameat2 evita sobrescribir incluso si otro proceso crea el destino tras validar.
fn rename_noreplace(from: &Path, to: &Path) -> Result<()> {
    use std::os::unix::ffi::OsStrExt;
    unsafe extern "C" {
        fn renameat2(
            olddirfd: i32,
            oldpath: *const std::ffi::c_char,
            newdirfd: i32,
            newpath: *const std::ffi::c_char,
            flags: u32,
        ) -> i32;
    }
    let from = std::ffi::CString::new(from.as_os_str().as_bytes())?;
    let to = std::ffi::CString::new(to.as_os_str().as_bytes())?;
    // Ambas cadenas terminan en NUL y viven durante toda la llamada.
    if unsafe { renameat2(-100, from.as_ptr(), -100, to.as_ptr(), 1) } != 0 {
        return Err(std::io::Error::last_os_error())
            .context("No se pudo renombrar el archivo de voz");
    }
    Ok(())
}

pub fn rename(shared: &crate::kitt::settings::Shared, old: &str, input: &str) -> Result<()> {
    let mut voices = shared.voices.lock().unwrap_or_else(|e| e.into_inner());
    let name = validate_name(input, old, &voices)
        .map_err(anyhow::Error::msg)?
        .to_owned();
    let voice = voices
        .iter_mut()
        .find(|v| v.name == old)
        .context("La voz ya no existe")?;
    ensure!(
        voice.own && voice.path.parent() == Some(shared.own_dir().as_path()),
        "Solo se pueden renombrar voces propias"
    );
    if name == old {
        return Ok(());
    }
    let destination = shared.own_dir().join(format!("{name}.safetensors"));
    rename_noreplace(&voice.path, &destination)?;
    if let Err(error) = shared.update(|s| {
        if s.voice_name == old {
            s.voice_name = name.clone();
            s.voice_file = destination.to_string_lossy().into_owned();
        }
        for favorite in &mut s.favorite_voices {
            if favorite == old {
                *favorite = name.clone();
            }
        }
    }) {
        rename_noreplace(&destination, &voice.path)
            .context("No se pudo recuperar el nombre anterior tras fallar los ajustes")?;
        return Err(error);
    }
    voice.name = name;
    voice.path = destination;
    tracing::info!(anterior = old, voz = voice.name, "Voz propia renombrada");
    Ok(())
}

pub fn decode(bytes: &[u8]) -> Result<Vec<u8>> {
    if !bytes.is_empty()
        && bytes
            .iter()
            .all(|b| b.is_ascii_hexdigit() || b.is_ascii_whitespace())
    {
        let digits: Vec<_> = bytes
            .iter()
            .copied()
            .filter(|b| !b.is_ascii_whitespace())
            .collect();
        ensure!(
            !digits.is_empty() && digits.len().is_multiple_of(2),
            "El texto hexadecimal debe tener una longitud par"
        );
        let nibble = |b: u8| {
            if b <= b'9' {
                b - b'0'
            } else {
                b.to_ascii_lowercase() - b'a' + 10
            }
        };
        Ok(digits
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| nibble(p[0]) * 16 + nibble(p[1]))
            .collect())
    } else {
        Ok(bytes.to_vec())
    }
}
pub fn validate(bytes: &[u8]) -> Result<()> {
    let header: [u8; 8] = bytes
        .get(..8)
        .context("Falta la cabecera safetensors de 8 bytes")?
        .try_into()?;
    let len = usize::try_from(u64::from_le_bytes(header))?;
    ensure!(
        len > 0 && len <= bytes.len() - 8,
        "Longitud de cabecera safetensors inválida"
    );
    let json: serde_json::Value = serde_json::from_slice(&bytes[8..8 + len])
        .context("La cabecera safetensors no contiene JSON válido")?;
    ensure!(
        json.is_object(),
        "La cabecera safetensors debe ser un objeto JSON"
    );
    Ok(())
}
pub fn favorites(settings: &crate::kitt::settings::Settings, voices: &[Voice]) -> Vec<String> {
    let mut seen = HashSet::new();
    settings
        .favorite_voices
        .iter()
        .filter(|n| voices.iter().any(|v| &v.name == *n) && seen.insert((*n).clone()))
        .cloned()
        .collect()
}
pub fn next(favorites: &[String], current: &str) -> Option<String> {
    if favorites.is_empty() {
        return None;
    }
    let index = favorites
        .iter()
        .position(|n| n == current)
        .map_or(0, |i| (i + 1) % favorites.len());
    Some(favorites[index].clone())
}
pub fn random(favorites: &[String], previous: &str, entropy: u64) -> Option<String> {
    let choices: Vec<_> = favorites
        .iter()
        .filter(|n| favorites.len() == 1 || n.as_str() != previous)
        .collect();
    choices
        .get((entropy as usize).checked_rem(choices.len())?)
        .map(|s| (*s).clone())
}
pub fn entropy() -> u64 {
    use std::io::Read;
    let mut bytes = [0; 8];
    if std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .is_ok()
    {
        u64::from_ne_bytes(bytes)
    } else {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn own_voice(name: &str, path: PathBuf) -> Voice {
        Voice {
            name: name.into(),
            path,
            accent: "Propia",
            gender: "Sin especificar".into(),
            own: true,
        }
    }
    #[test]
    fn rename_validation() -> Result<()> {
        let mut voices = catalog(Path::new(DEFAULT_DIR))?;
        voices.push(own_voice("Mía", "Mía.safetensors".into()));
        voices.push(own_voice("Otra", "Otra.safetensors".into()));
        for name in [
            "",
            "   ",
            "a/b",
            "a\0b",
            ".oculta",
            "iker",
            "IKER",
            "otra",
            "OTRA",
            &"á".repeat(65),
        ] {
            assert!(validate_name(name, "Mía", &voices).is_err(), "{name:?}");
        }
        assert_eq!(validate_name(" Nueva ", "Mía", &voices), Ok("Nueva"));
        assert_eq!(validate_name("MÍA", "Mía", &voices), Ok("MÍA"));
        assert!(validate_name(&"á".repeat(64), "Mía", &voices).is_ok());
        Ok(())
    }
    #[test]
    fn rename_file_active_and_favorites_without_overwriting() -> Result<()> {
        use crate::kitt::settings::{Settings, Shared};
        let dir = tempfile::tempdir()?;
        let shared = Shared::new(
            Settings {
                voice_name: "Mía".into(),
                favorite_voices: vec!["Iker".into(), "Mía".into(), "Noa".into()],
                ..Default::default()
            },
            dir.path().join("settings.json"),
        );
        let own = shared.own_dir();
        std::fs::create_dir_all(&own)?;
        let source = own.join("Mía.safetensors");
        std::fs::write(&source, b"voz")?;
        *shared.voices.lock().unwrap_or_else(|e| e.into_inner()) =
            vec![own_voice("Mía", source.clone())];
        shared.update(|s| {
            s.voice_name = "Mía".into();
            s.voice_file = source.to_string_lossy().into_owned();
        })?;
        let target = own.join("Nueva.safetensors");
        std::fs::write(&target, b"ajena")?;
        assert!(rename(&shared, "Mía", "Nueva").is_err());
        assert_eq!(std::fs::read(&target)?, b"ajena");
        assert_eq!(shared.get().voice_name, "Mía");
        std::fs::remove_file(&target)?;
        rename(&shared, "Mía", " Nueva ")?;
        assert!(!source.exists());
        assert_eq!(std::fs::read(&target)?, b"voz");
        let settings = shared.get();
        assert_eq!(settings.voice_name, "Nueva");
        assert_eq!(settings.voice_file, target.to_string_lossy());
        assert_eq!(settings.favorite_voices, ["Iker", "Nueva", "Noa"]);
        assert_eq!(
            Settings::load(&dir.path().join("settings.json")).voice_name,
            "Nueva"
        );
        assert_eq!(
            shared.voices.lock().unwrap_or_else(|e| e.into_inner())[0].name,
            "Nueva"
        );
        Ok(())
    }
    #[test]
    fn rename_rolls_back_when_settings_cannot_be_saved() -> Result<()> {
        use crate::kitt::settings::{Settings, Shared};
        let dir = tempfile::tempdir()?;
        let settings_path = dir.path().join("settings.json");
        let shared = Shared::new(Settings::default(), settings_path.clone());
        std::fs::create_dir_all(&settings_path)?;
        let own = shared.own_dir();
        std::fs::create_dir_all(&own)?;
        let source = own.join("Mía.safetensors");
        std::fs::write(&source, b"voz")?;
        *shared.voices.lock().unwrap_or_else(|e| e.into_inner()) =
            vec![own_voice("Mía", source.clone())];
        assert!(rename(&shared, "Mía", "Nueva").is_err());
        assert_eq!(std::fs::read(source)?, b"voz");
        assert!(!own.join("Nueva.safetensors").exists());
        Ok(())
    }
    #[test]
    fn spanish_catalog() -> Result<()> {
        let voices = catalog(Path::new(DEFAULT_DIR))?;
        assert_eq!(voices.len(), 25);
        assert!(voices.iter().any(|v| v.name == "Iker"));
        assert!(
            voices
                .iter()
                .all(|v| ["España", "México"].contains(&v.accent))
        );
        Ok(())
    }
    #[test]
    fn own_catalog_collision_keeps_both_files() -> Result<()> {
        let directory = tempfile::tempdir()?;
        std::fs::write(directory.path().join("Iker.safetensors"), b"propia")?;
        let voices = list(Path::new(DEFAULT_DIR), directory.path())?;
        assert_eq!(voices.len(), 26);
        assert!(voices.iter().any(|v| v.name == "Iker" && !v.own));
        assert!(
            voices
                .iter()
                .any(|v| v.name == "Iker-2" && v.own && v.accent == "Propia")
        );
        assert_eq!(
            std::fs::read(directory.path().join("Iker.safetensors"))?,
            b"propia"
        );
        Ok(())
    }

    #[test]
    fn hexadecimal_and_header() -> Result<()> {
        assert_eq!(decode(b" aF 01\n")?, [175, 1]);
        assert!(decode(b"abc").is_err());
        for bytes in [b"00zz".as_slice(), &[0, 255, 1, 9]] {
            assert_eq!(decode(bytes)?, bytes);
            assert!(validate(bytes).is_err());
        }
        let mut valid = 2u64.to_le_bytes().to_vec();
        valid.extend(b"{}");
        validate(&valid)?;
        for bytes in [
            vec![],
            vec![255; 12],
            [2u64.to_le_bytes().as_slice(), b"xx"].concat(),
        ] {
            assert!(validate(&bytes).is_err());
        }
        Ok(())
    }
    #[test]
    fn collisions_and_favorites() {
        assert_eq!(
            unique_name("Iker", |n| ["Iker", "Iker-2"].contains(&n)),
            "Iker-3"
        );
        let f = vec!["Iker".into(), "Noa".into(), "Lalo".into()];
        assert_eq!(next(&f, "Lalo").as_deref(), Some("Iker"));
        assert_eq!(next(&f, "ausente").as_deref(), Some("Iker"));
        assert_eq!(next(&[], "Iker"), None);
        for n in 0..100 {
            assert_ne!(random(&f, "Noa", n).as_deref(), Some("Noa"));
        }
        assert_eq!(random(&[], "Iker", 0), None);
    }
}

#[derive(Clone, Debug)]
pub enum VoiceAction {
    Sample(String),
    Preview(String),
    Import(PathBuf),
    Delete(String),
    Rename(String, String),
    /// Para lo que suena (muestra o lectura) desde la ventana.
    Parar,
    /// Pausa o reanuda lo que suena desde la ventana.
    Pausa,
}
