use std::{ffi::OsStr, path::Path};

pub(super) static CONFIGURED_BY_KITT: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[derive(Debug, PartialEq)]
enum Decision {
    Preserve,
    Set,
    Missing,
}
fn decide(existing: Option<&OsStr>, configured: &str, exists: bool) -> Decision {
    if existing.is_some() || configured.is_empty() {
        Decision::Preserve
    } else if exists {
        Decision::Set
    } else {
        Decision::Missing
    }
}
// Se llama en main antes de crear cualquier hilo, incluido el runtime de Tokio.
pub fn configure(configured: &str) {
    match decide(
        std::env::var_os("VK_DRIVER_FILES").as_deref(),
        configured,
        Path::new(configured).is_file(),
    ) {
        Decision::Preserve => {}
        Decision::Set => {
            // SAFETY: el arranque todavía es monohilo; ninguna biblioteca lee el entorno en paralelo.
            unsafe {
                std::env::set_var("VK_DRIVER_FILES", configured);
            }
            CONFIGURED_BY_KITT.store(true, std::sync::atomic::Ordering::Relaxed);
            tracing::info!(
                ruta = configured,
                "Controlador Vulkan configurado mediante VK_DRIVER_FILES"
            );
        }
        Decision::Missing => tracing::warn!(
            ruta = configured,
            "No existe el archivo vulkan_icd; se conserva la selección de Vulkan"
        ),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decisiones_sin_modificar_entorno() {
        assert_eq!(
            decide(Some(OsStr::new("otro")), "nvidia", true),
            Decision::Preserve
        );
        assert_eq!(
            decide(Some(OsStr::new("")), "nvidia", true),
            Decision::Preserve
        );
        assert_eq!(decide(None, "", false), Decision::Preserve);
        assert_eq!(decide(None, "ausente", false), Decision::Missing);
        assert_eq!(decide(None, "nvidia", true), Decision::Set);
    }
}
