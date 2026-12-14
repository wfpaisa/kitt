//! Identidad de la app. Es lo único que un proyecto derivado cambia para dejar de
//! ser «Plane base»; el resto del código la lee de aquí.
//!
//! El id sale de `name` en `Cargo.toml`: con cambiarlo ahí cambian a la vez el
//! binario, el `app_id` de Wayland, el lanzador y la carpeta de preferencias.

/// Id técnico: nombre del binario, `app_id`, archivo `.desktop` e ícono.
pub const APP_ID: &str = env!("CARGO_PKG_NAME");

/// Nombre visible en la barra lateral y en el lanzador.
pub const APP_NAME: &str = "Plane base";
