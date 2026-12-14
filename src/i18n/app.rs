//! Textos propios de la app. El base solo trae los de su identidad; un proyecto
//! derivado agrega aquí sus claves (con el prefijo `app.`) y no toca las tablas
//! de `es.rs`, `en.rs`, etc., que son del base.
//!
//! Cada idioma debe tener las mismas claves que `ES`: lo comprueba
//! `translations_are_complete`.

pub const ES: &[(&str, &str)] = &[("app.comment", "Base de aplicación de escritorio con GPUI")];
pub const EN: &[(&str, &str)] = &[("app.comment", "Desktop application starter with GPUI")];
pub const ZH: &[(&str, &str)] = &[("app.comment", "基于 GPUI 的桌面应用模板")];
pub const HI: &[(&str, &str)] = &[("app.comment", "GPUI के साथ डेस्कटॉप ऐप का आधार")];
pub const FR: &[(&str, &str)] = &[("app.comment", "Base d’application de bureau avec GPUI")];
