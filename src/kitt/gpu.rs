use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

pub(super) static CONFIGURED_BY_KITT: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// The default `vulkan_icd`. Some distributions install the NVIDIA manifest under
/// `/etc` instead, so that path is tried when the default one is missing.
const DEFAULT_ICD: &str = "/usr/share/vulkan/icd.d/nvidia_icd.json";
const ALTERNATE_ICDS: &[&str] = &["/etc/vulkan/icd.d/nvidia_icd.json"];

#[derive(Debug, PartialEq)]
enum Decision {
    Preserve,
    Set(PathBuf),
    Missing,
    Invalid(PathBuf, String),
}
/// What the loader would find for one manifest path.
#[derive(Debug, PartialEq)]
enum Manifest {
    Usable,
    Missing,
    Invalid(String),
}
fn decide(
    existing: Option<&OsStr>,
    configured: &str,
    probe: impl Fn(&Path) -> Manifest,
) -> Decision {
    if existing.is_some() || configured.is_empty() {
        return Decision::Preserve;
    }
    let mut candidates = vec![PathBuf::from(configured)];
    if configured == DEFAULT_ICD {
        candidates.extend(ALTERNATE_ICDS.iter().map(PathBuf::from));
    }
    let mut invalid = None;
    for candidate in candidates {
        match probe(&candidate) {
            Manifest::Usable => return Decision::Set(candidate),
            Manifest::Missing => {}
            Manifest::Invalid(reason) => {
                invalid.get_or_insert((candidate, reason));
            }
        }
    }
    match invalid {
        Some((path, reason)) => Decision::Invalid(path, reason),
        None => Decision::Missing,
    }
}
/// Reads a Vulkan ICD manifest and checks that the driver library it names exists.
/// A manifest whose library is gone would hide every GPU from the loader, so Kitt's
/// window would not open at all; it is better to leave Vulkan's own choice.
fn probe(path: &Path) -> Manifest {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Manifest::Missing;
    };
    let library = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|json| json["ICD"]["library_path"].as_str().map(str::to_owned));
    let Some(library) = library else {
        return Manifest::Invalid("the manifest has no ICD.library_path".into());
    };
    library_status(path, &library)
}
fn library_status(manifest: &Path, library: &str) -> Manifest {
    // A bare file name is looked up by the dynamic loader on its own search path.
    if !library.contains('/') {
        return Manifest::Usable;
    }
    let library = Path::new(library);
    let resolved = if library.is_absolute() {
        library.to_path_buf()
    } else {
        manifest.parent().unwrap_or(Path::new("/")).join(library)
    };
    if resolved.is_file() {
        Manifest::Usable
    } else {
        Manifest::Invalid(format!("{} does not exist", resolved.display()))
    }
}
// Se llama en main antes de crear cualquier hilo, incluido el runtime de Tokio.
pub fn configure(configured: &str) {
    match decide(
        std::env::var_os("VK_DRIVER_FILES").as_deref(),
        configured,
        probe,
    ) {
        Decision::Preserve => {}
        Decision::Set(path) => {
            // SAFETY: el arranque todavía es monohilo; ninguna biblioteca lee el entorno en paralelo.
            unsafe {
                std::env::set_var("VK_DRIVER_FILES", &path);
            }
            CONFIGURED_BY_KITT.store(true, std::sync::atomic::Ordering::Relaxed);
            tracing::info!(
                ruta = %path.display(),
                "Controlador Vulkan configurado mediante VK_DRIVER_FILES"
            );
        }
        Decision::Missing => tracing::warn!(
            ruta = configured,
            "No existe el archivo vulkan_icd; se conserva la selección de Vulkan"
        ),
        Decision::Invalid(path, reason) => tracing::warn!(
            ruta = %path.display(),
            %reason,
            "The vulkan_icd manifest is unusable; Vulkan keeps its own driver choice"
        ),
    }
}
/// Removes the driver Kitt chose for its own window from a child's environment, so that
/// programs Kitt starts (file managers, helpers) see every GPU as usual. A
/// `VK_DRIVER_FILES` that the user set themselves is passed on unchanged.
pub fn scrub(command: &mut std::process::Command) {
    if CONFIGURED_BY_KITT.load(std::sync::atomic::Ordering::Relaxed) {
        command.env_remove("VK_DRIVER_FILES");
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decisiones_sin_modificar_entorno() {
        let usable = |_: &Path| Manifest::Usable;
        let missing = |_: &Path| Manifest::Missing;
        assert_eq!(
            decide(Some(OsStr::new("otro")), "nvidia", usable),
            Decision::Preserve
        );
        assert_eq!(
            decide(Some(OsStr::new("")), "nvidia", usable),
            Decision::Preserve
        );
        assert_eq!(decide(None, "", missing), Decision::Preserve);
        assert_eq!(decide(None, "ausente", missing), Decision::Missing);
        assert_eq!(
            decide(None, "nvidia", usable),
            Decision::Set("nvidia".into())
        );
    }
    #[test]
    fn default_manifest_falls_back_to_etc() {
        let only_etc = |path: &Path| {
            if path.starts_with("/etc") {
                Manifest::Usable
            } else {
                Manifest::Missing
            }
        };
        assert_eq!(
            decide(None, DEFAULT_ICD, only_etc),
            Decision::Set(ALTERNATE_ICDS[0].into())
        );
        // A custom path is the user's choice: no other file is tried.
        assert_eq!(decide(None, "/opt/icd.json", only_etc), Decision::Missing);
    }
    #[test]
    fn broken_manifest_is_not_applied() {
        let broken = |_: &Path| Manifest::Invalid("gone".into());
        assert_eq!(
            decide(None, "/opt/icd.json", broken),
            Decision::Invalid("/opt/icd.json".into(), "gone".into())
        );
    }
    #[test]
    fn manifest_library_is_resolved_like_the_loader() {
        let dir = tempfile::tempdir().expect("tempdir");
        let manifest = dir.path().join("icd.json");
        std::fs::write(dir.path().join("libdriver.so"), b"").expect("library");
        let write = |library: &str| {
            std::fs::write(
                &manifest,
                format!(
                    r#"{{"file_format_version":"1.0.0","ICD":{{"library_path":"{library}"}}}}"#
                ),
            )
            .expect("manifest");
        };
        write("libGLX_nvidia.so.0");
        assert_eq!(probe(&manifest), Manifest::Usable);
        write("./libdriver.so");
        assert_eq!(probe(&manifest), Manifest::Usable);
        write(&dir.path().join("libdriver.so").display().to_string());
        assert_eq!(probe(&manifest), Manifest::Usable);
        write("/nonexistent/libnvidia.so");
        assert!(matches!(probe(&manifest), Manifest::Invalid(_)));
        std::fs::write(&manifest, "{}").expect("manifest");
        assert!(matches!(probe(&manifest), Manifest::Invalid(_)));
        assert_eq!(probe(&dir.path().join("absent.json")), Manifest::Missing);
    }
}
