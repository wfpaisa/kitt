//! Textos propios de la app. El base solo trae los de su identidad; un proyecto
//! derivado agrega aquí sus claves (con el prefijo `app.`) y no toca las tablas
//! de `es.rs`, `en.rs`, etc., que son del base.
//!
//! Cada idioma debe tener las mismas claves que `ES`: lo comprueba
//! `translations_are_complete`.

pub const ES: &[(&str, &str)] = &[("app.comment", "Lee en voz alta el texto seleccionado")];
pub const EN: &[(&str, &str)] = &[("app.comment", "Reads selected text aloud")];
pub const ZH: &[(&str, &str)] = &[("app.comment", "朗读所选文本")];
pub const HI: &[(&str, &str)] = &[("app.comment", "चुने हुए पाठ को ज़ोर से पढ़ता है")];
pub const FR: &[(&str, &str)] = &[("app.comment", "Lit le texte sélectionné à voix haute")];
