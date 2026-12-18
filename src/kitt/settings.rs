use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IndicatorPosition {
    #[default]
    Top,
    Bottom,
    Cursor,
    Hidden,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IndicatorMonitor {
    #[default]
    Active,
    #[serde(untagged)]
    Index(u32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IndicatorStyle {
    #[default]
    Kitt,
    Dots,
    Ring,
    Ribbon,
    Mirror,
}
impl IndicatorStyle {
    pub const ALL: [Self; 5] = [
        Self::Kitt,
        Self::Dots,
        Self::Ring,
        Self::Ribbon,
        Self::Mirror,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Kitt => "Kitt",
            Self::Dots => "Puntos",
            Self::Ring => "Anillo",
            Self::Ribbon => "Cinta",
            Self::Mirror => "Espejo",
        }
    }
    pub fn dimensions(self) -> (f32, f32) {
        match self {
            Self::Ring => (120.0, 120.0),
            // Kitt, Puntos, Cinta y Espejo comparten la misma píldora.
            _ => (240.0, 48.0),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IndicatorColor {
    #[default]
    Aurora,
    Ocean,
    Red,
    Fire,
    Forest,
    Rose,
    Mono,
}
impl IndicatorColor {
    pub const ALL: [Self; 7] = [
        Self::Aurora,
        Self::Ocean,
        Self::Red,
        Self::Fire,
        Self::Forest,
        Self::Rose,
        Self::Mono,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Aurora => "Aurora",
            Self::Ocean => "Océano",
            Self::Red => "Rojo",
            Self::Fire => "Fuego",
            Self::Forest => "Bosque",
            Self::Rose => "Rosa",
            Self::Mono => "Mono",
        }
    }
    pub fn palette(self) -> [u32; 3] {
        match self {
            Self::Aurora => [0x7a5cff, 0x33c8ff, 0xff4fd8],
            Self::Ocean => [0x2f6bff, 0x22d3ee, 0x5eead4],
            Self::Red => [0xb81622, 0xf12938, 0xc91a28],
            Self::Fire => [0xe82433, 0xff8a3d, 0xffd36e],
            Self::Forest => [0x16a34a, 0x4ade80, 0xd9f99d],
            Self::Rose => [0xf43f5e, 0xec4899, 0xfda4af],
            Self::Mono => [0x9ca3af, 0xe5e7eb, 0xffffff],
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IndicatorSize {
    Small,
    #[default]
    Medium,
    Large,
}
impl IndicatorSize {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];
    pub fn name(self) -> &'static str {
        match self {
            Self::Small => "Pequeño",
            Self::Medium => "Mediano",
            Self::Large => "Grande",
        }
    }
    pub fn scale(self) -> f32 {
        match self {
            Self::Small => 0.8,
            Self::Medium => 1.0,
            Self::Large => 1.25,
        }
    }
}

fn vulkan_icd() -> String {
    "/usr/share/vulkan/icd.d/nvidia_icd.json".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub history_retention: crate::kitt::history::HistoryRetention,
    #[serde(default)]
    pub normalizer: crate::kitt::normalize::Normalizer,
    #[serde(default)]
    pub translate: bool,
    #[serde(default = "translate_to")]
    pub translate_to: String,
    #[serde(default)]
    pub normalize_rules: crate::kitt::normalize::Reglas,
    #[serde(default = "voices_dir")]
    pub voices_dir: String,
    #[serde(default)]
    pub favorite_voices: Vec<String>,
    #[serde(default)]
    pub random_favorite: bool,
    #[serde(default)]
    pub next_voice_shortcut: String,
    #[serde(default = "dictation_shortcut")]
    pub dictation_shortcut: String,
    #[serde(default)]
    pub dictation_auto: bool,
    #[serde(default)]
    pub dictation_top: bool,
    #[serde(default = "enabled")]
    pub dictation_wave: bool,
    #[serde(default = "enabled")]
    pub dictation_timer: bool,
    #[serde(default = "dictation_language")]
    pub dictation_language: String,
    #[serde(default)]
    pub dictation_device: String,
    #[serde(default)]
    pub dictation_monitor: String,
    #[serde(default)]
    pub dictation_processor: String,
    #[serde(default)]
    pub dictation_clean: bool,
    #[serde(default)]
    pub dictation_srt_button: bool,
    #[serde(default)]
    pub dictation_retention: crate::kitt::history::HistoryRetention,
    #[serde(default)]
    pub launch_at_login: bool,
    #[serde(default = "enabled")]
    pub pause_media: bool,
    /// Libera Phonon tras 15 minutos sin leer.
    #[serde(default)]
    pub release_phonon: bool,
    #[serde(default)]
    pub blur: bool,
    #[serde(default)]
    pub copy_selection: bool,
    #[serde(default)]
    pub language: crate::kitt::i18n::Language,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
    #[serde(default = "vulkan_icd")]
    pub vulkan_icd: String,
    /// Use GnomeKit (the shared GNOME Shell extension) for the top bar icons, window
    /// placement, focus checks and notices. When `true`, the first Kitt command after
    /// GnomeKit starts shows its consent dialog for what is still undecided. `false`
    /// never asks on its own (the settings page still can); what was already allowed
    /// keeps working.
    #[serde(default = "enabled")]
    pub gnomekit: bool,
    #[serde(default)]
    pub indicator_position: IndicatorPosition,
    #[serde(default)]
    pub indicator_monitor: IndicatorMonitor,
    #[serde(default)]
    pub indicator_click_through: bool,
    #[serde(default)]
    pub indicator_style: IndicatorStyle,
    #[serde(default)]
    pub indicator_color: IndicatorColor,
    #[serde(default)]
    pub indicator_size: IndicatorSize,
    #[serde(default = "model_dir")]
    pub model_dir: String,
    #[serde(default = "voice_file")]
    pub voice_file: String,
    #[serde(default = "voice_name")]
    pub voice_name: String,
    #[serde(default = "quant")]
    pub quant: String,
    #[serde(default)]
    pub threads: usize,
    #[serde(default)]
    pub speed: f32,
    #[serde(default = "gain")]
    pub playback_rate: f32,
    // Automático sigue la velocidad predeterminada, incluso si cambia en otra versión.
    #[serde(default)]
    pub playback_auto: bool,
    #[serde(default = "popup_style")]
    pub popup_style: String,
    #[serde(default = "variation")]
    pub variation: f32,
    #[serde(default = "gain")]
    pub gain: f32,
    #[serde(default = "shortcut")]
    pub shortcut: String,
}
pub const PLAYBACK_RATES: [f32; 5] = [0.8, 1.0, 1.25, 1.5, 2.0];
pub fn playback_rate(value: f32) -> f32 {
    if !value.is_finite() {
        return 1.0;
    }
    PLAYBACK_RATES
        .into_iter()
        .min_by(|a, b| (a - value).abs().total_cmp(&(b - value).abs()))
        .unwrap_or(1.0)
}
pub fn rate_label(rate: f32, language: crate::kitt::i18n::Language) -> String {
    let label = format!("{rate}×");
    if language == crate::kitt::i18n::Language::Es {
        label.replace('.', ",")
    } else {
        label
    }
}
fn popup_style() -> String {
    "lector".into()
}
fn translate_to() -> String {
    "es".into()
}
fn enabled() -> bool {
    true
}
fn model_dir() -> String {
    crate::kitt::paths::bundled("phonon-40m-es")
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "/home/projects/ia/tts-prueba/.cache/huggingface/hub/models--gradium--phonon-40m-es/snapshots/e5e052b26e31abd5918ade71d3135e69d51a66f8".into())
}
fn voices_dir() -> String {
    crate::kitt::voices::default_dir()
}
fn voice_file() -> String {
    format!("{}/voices/t-_TS1e-0GzDAX02.safetensors", voices_dir())
}
fn voice_name() -> String {
    "Iker".into()
}
fn quant() -> String {
    "q8_0".into()
}
fn variation() -> f32 {
    0.3
}
fn gain() -> f32 {
    1.0
}
fn dictation_shortcut() -> String {
    "<Super><Alt>d".into()
}
fn dictation_language() -> String {
    "es".into()
}
fn shortcut() -> String {
    "<Control><Alt>l".into()
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            history_retention: Default::default(),
            normalizer: Default::default(),
            translate: false,
            translate_to: translate_to(),
            normalize_rules: Default::default(),
            voices_dir: voices_dir(),
            favorite_voices: Vec::new(),
            random_favorite: false,
            next_voice_shortcut: String::new(),
            dictation_shortcut: dictation_shortcut(),
            dictation_auto: false,
            dictation_top: false,
            dictation_wave: true,
            dictation_timer: true,
            dictation_language: dictation_language(),
            dictation_device: String::new(),
            dictation_monitor: String::new(),
            dictation_processor: String::new(),
            dictation_clean: false,
            dictation_srt_button: false,
            dictation_retention: Default::default(),
            launch_at_login: false,
            pause_media: true,
            release_phonon: false,
            blur: false,
            copy_selection: false,
            language: Default::default(),
            extra: Default::default(),
            vulkan_icd: vulkan_icd(),
            gnomekit: true,
            indicator_position: IndicatorPosition::Bottom,
            indicator_monitor: Default::default(),
            indicator_click_through: false,
            indicator_style: Default::default(),
            indicator_color: IndicatorColor::Red,
            indicator_size: IndicatorSize::Small,
            model_dir: model_dir(),
            voice_file: voice_file(),
            voice_name: voice_name(),
            quant: quant(),
            threads: 0,
            speed: 0.0,
            playback_rate: 1.0,
            playback_auto: false,
            popup_style: popup_style(),
            variation: variation(),
            gain: gain(),
            shortcut: shortcut(),
        }
    }
}
impl Settings {
    /// Rutas que ya no existen (otro equipo, o el AppImage montado en otra carpeta) vuelven a
    /// las predeterminadas; la voz elegida se busca con el mismo nombre de archivo.
    fn fix_missing_paths(&mut self) {
        if !Path::new(&self.model_dir).is_dir() {
            self.model_dir = model_dir();
        }
        if !Path::new(&self.voices_dir).is_dir() {
            self.voices_dir = voices_dir();
        }
        if !Path::new(&self.voice_file).is_file() {
            self.voice_file = Path::new(&self.voice_file)
                .file_name()
                .map(|name| Path::new(&self.voices_dir).join("voices").join(name))
                .filter(|p| p.is_file())
                .map_or_else(voice_file, |p| p.to_string_lossy().into_owned());
        }
    }
    pub fn phonon_modified(&self) -> bool {
        let defaults = Self::default();
        self.playback_auto != defaults.playback_auto
            || self.playback_rate != defaults.playback_rate
            || self.speed != defaults.speed
            || self.variation != defaults.variation
            || self.quant != defaults.quant
            || self.threads != defaults.threads
    }
    pub fn reset_phonon(&mut self) {
        let defaults = Self::default();
        self.playback_rate = defaults.playback_rate;
        self.playback_auto = defaults.playback_auto;
        self.speed = defaults.speed;
        self.variation = defaults.variation;
        self.quant = defaults.quant;
        self.threads = defaults.threads;
    }

    pub fn ensure_file(path: &Path) -> anyhow::Result<()> {
        use std::io::Write;
        let parent = path
            .parent()
            .ok_or_else(|| anyhow::anyhow!("La ruta no tiene carpeta"))?;
        std::fs::create_dir_all(parent)?;
        let mut staged = tempfile::NamedTempFile::new_in(parent)?;
        staged.write_all(&serde_json::to_vec_pretty(&Self::default())?)?;
        staged.as_file().sync_all()?;
        match staged.persist_noclobber(path) {
            Ok(_) => {
                std::fs::File::open(parent)?.sync_all()?;
                Ok(())
            }
            Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    pub fn load(path: &Path) -> Self {
        let defaults = Self::default();
        let raw = match std::fs::read(path) {
            Ok(raw) => raw,
            Err(error) => {
                tracing::warn!(%error, ruta = %path.display(), "No se pudieron leer los ajustes; se usan los valores por defecto");
                if error.kind() == std::io::ErrorKind::NotFound
                    && let Err(error) = Self::ensure_file(path)
                {
                    tracing::warn!(%error, "No se pudieron guardar los ajustes");
                }
                return defaults;
            }
        };
        let mut value = match serde_json::from_slice::<serde_json::Value>(&raw) {
            Ok(serde_json::Value::Object(value)) => value,
            result => {
                tracing::warn!(
                    ?result,
                    "Ajustes inválidos; se usan los valores por defecto"
                );
                return defaults;
            }
        };
        // Los archivos anteriores conservan los valores de serde si faltan campos o son inválidos.
        let defaults = Self {
            indicator_position: Default::default(),
            indicator_color: Default::default(),
            indicator_size: Default::default(),
            ..defaults
        };
        let Ok(serde_json::Value::Object(default_values)) = serde_json::to_value(&defaults) else {
            return defaults;
        };
        for (key, fallback) in default_values {
            if let Some(candidate) = value.get(&key) {
                let probe = serde_json::json!({key.clone(): candidate});
                let invalid = serde_json::from_value::<Self>(probe).is_err()
                    || matches!(
                        key.as_str(),
                        "model_dir" | "voices_dir" | "voice_file" | "voice_name" | "shortcut"
                    ) && candidate.as_str().is_none_or(|v| v.trim().is_empty())
                    || key == "quant" && !matches!(candidate.as_str(), Some("q8_0" | "q4k"));
                if invalid {
                    tracing::warn!(campo = %key, "Campo inválido; se usa el valor por defecto");
                    value.insert(key, fallback);
                }
            }
        }
        // Los ajustes antiguos elegían también por archivo; esa ruta tiene prioridad al migrar.
        if (!value.contains_key("voices_dir") || !value.contains_key("voice_name"))
            && let Some(file) = value.get("voice_file").and_then(|v| v.as_str())
        {
            let directory = value
                .get("voices_dir")
                .and_then(|v| v.as_str())
                .unwrap_or(crate::kitt::voices::DEFAULT_DIR);
            let catalog = crate::kitt::voices::catalog(Path::new(directory)).unwrap_or_default();
            let existing = value.get("voice_name").and_then(|v| v.as_str());
            let name = catalog
                .iter()
                .find(|v| v.path == Path::new(file))
                .map(|v| v.name.clone())
                .or_else(|| {
                    existing
                        .filter(|name| !catalog.iter().any(|v| v.name == *name))
                        .map(str::to_owned)
                })
                .or_else(|| {
                    Path::new(file)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .map(str::to_owned)
                });
            if let Some(name) = name {
                value.insert("voice_name".into(), name.into());
            }
        }
        let mut settings: Self = serde_json::from_value(value.into()).unwrap_or_else(|error| {
            tracing::warn!(%error, "Ajustes inválidos");
            defaults
        });
        if !crate::kitt::translate::valid_target(&settings.translate_to) {
            settings.translate_to = translate_to();
        }
        settings.playback_rate = if settings.playback_auto {
            Self::default().playback_rate
        } else {
            playback_rate(settings.playback_rate)
        };
        if !matches!(settings.popup_style.as_str(), "lector" | "c" | "d") {
            settings.popup_style = popup_style();
        }
        settings.fix_missing_paths();
        settings.threads = settings.threads.min(xn::get_num_cpus());
        settings.speed = settings.speed.clamp(-5.0, 5.0);
        settings.variation = settings.variation.clamp(0.0, 1.4);
        settings.gain = settings.gain.clamp(0.0, 2.0);
        settings
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn playback_rate_corrige_al_cargar() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.json");
        for (value, expected) in [
            (serde_json::json!(1.39), 1.5),
            (serde_json::json!(-1), 0.8),
            (serde_json::json!(8), 2.0),
            (serde_json::json!(null), 1.0),
            (serde_json::json!("rápido"), 1.0),
        ] {
            std::fs::write(
                &path,
                serde_json::to_vec(&serde_json::json!({"playback_rate": value, "speed": 0.7}))?,
            )?;
            let s = Settings::load(&path);
            assert_eq!(s.playback_rate, expected);
            assert_eq!(s.speed, 0.7);
            assert_eq!(s.popup_style, "lector");
        }
        assert_eq!(playback_rate(f32::NAN), 1.0);
        Ok(())
    }
    #[test]
    fn estilos_colores_y_tamanos_invalidos_usan_predeterminados() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.json");
        for value in [
            serde_json::Value::Null,
            serde_json::json!(42),
            serde_json::json!("otro"),
        ] {
            std::fs::write(
                &path,
                serde_json::to_vec(
                    &serde_json::json!({"indicator_style":value,"indicator_color":value,"indicator_size":value,"gain":1.4}),
                )?,
            )?;
            let s = Settings::load(&path);
            assert_eq!(s.indicator_style, IndicatorStyle::Kitt);
            assert_eq!(s.indicator_color, IndicatorColor::Aurora);
            assert_eq!(s.indicator_size, IndicatorSize::Medium);
            assert_eq!(s.gain, 1.4);
        }
        for style in IndicatorStyle::ALL {
            for color in IndicatorColor::ALL {
                for size in IndicatorSize::ALL {
                    std::fs::write(
                        &path,
                        serde_json::to_vec(
                            &serde_json::json!({"indicator_style":style,"indicator_color":color,"indicator_size":size}),
                        )?,
                    )?;
                    let s = Settings::load(&path);
                    assert_eq!(
                        (s.indicator_style, s.indicator_color, s.indicator_size),
                        (style, color, size)
                    );
                }
            }
        }
        std::fs::write(&path, "{}")?;
        let s = Settings::load(&path);
        assert_eq!(
            (s.indicator_style, s.indicator_color, s.indicator_size),
            (
                IndicatorStyle::Kitt,
                IndicatorColor::Aurora,
                IndicatorSize::Medium
            )
        );
        Ok(())
    }
    #[test]
    fn retencion_invalida_o_ausente_usa_semana() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.json");
        for raw in [
            "{}",
            r#"{"history_retention":"otro"}"#,
            r#"{"history_retention":null}"#,
            r#"{"history_retention":7}"#,
        ] {
            std::fs::write(&path, raw)?;
            assert_eq!(
                Settings::load(&path).history_retention,
                crate::kitt::history::HistoryRetention::Week
            );
        }
        for retention in crate::kitt::history::HistoryRetention::ALL {
            std::fs::write(
                &path,
                serde_json::to_vec(&serde_json::json!({"history_retention":retention}))?,
            )?;
            assert_eq!(Settings::load(&path).history_retention, retention);
        }
        Ok(())
    }
    #[test]
    fn monitor_del_indicador() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        for (raw, expected) in [
            (r#"{}"#, IndicatorMonitor::Active),
            (
                r#"{"indicator_monitor":"active"}"#,
                IndicatorMonitor::Active,
            ),
            (r#"{"indicator_monitor":0}"#, IndicatorMonitor::Index(0)),
            (r#"{"indicator_monitor":2}"#, IndicatorMonitor::Index(2)),
        ] {
            std::fs::write(&path, raw).unwrap();
            let s = Settings::load(&path);
            assert_eq!(s.indicator_monitor, expected);
            let value = serde_json::to_value(s).unwrap();
            let original: serde_json::Value = serde_json::from_str(raw).unwrap();
            assert_eq!(
                value["indicator_monitor"],
                original
                    .get("indicator_monitor")
                    .cloned()
                    .unwrap_or(serde_json::json!("active"))
            );
        }
    }

    #[test]
    fn indicator_input_defaults_to_interactive() {
        let mut settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(!settings.indicator_click_through);
        settings.indicator_click_through = true;
        let restored: Settings =
            serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
        assert!(restored.indicator_click_through);
    }

    #[test]
    fn ajustes_del_indicador_y_vulkan() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        for (raw, position, icd) in [
            (r#"{}"#, IndicatorPosition::Top, vulkan_icd()),
            (
                r#"{"indicator_position":"bottom","vulkan_icd":"/tmp/controlador.json"}"#,
                IndicatorPosition::Bottom,
                "/tmp/controlador.json".into(),
            ),
            (
                r#"{"indicator_position":"hidden","vulkan_icd":""}"#,
                IndicatorPosition::Hidden,
                String::new(),
            ),
            (
                r#"{"indicator_position":"otro","vulkan_icd":false}"#,
                IndicatorPosition::Top,
                vulkan_icd(),
            ),
            (
                r#"{"indicator_position":null,"vulkan_icd":null}"#,
                IndicatorPosition::Top,
                vulkan_icd(),
            ),
        ] {
            std::fs::write(&path, raw).unwrap();
            let s = Settings::load(&path);
            assert_eq!(s.indicator_position, position);
            assert_eq!(s.vulkan_icd, icd);
        }
    }

    #[test]
    fn absent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/settings.json");
        let new = Settings::load(&path);
        assert_eq!(new.voice_name, "Iker");
        assert_eq!(new.indicator_style, IndicatorStyle::Kitt);
        assert_eq!(new.indicator_position, IndicatorPosition::Bottom);
        assert_eq!(new.indicator_size, IndicatorSize::Small);
        assert_eq!(new.indicator_color, IndicatorColor::Red);
        let saved: Settings = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            serde_json::to_value(saved).unwrap(),
            serde_json::to_value(Settings::default()).unwrap()
        );
    }
    #[test]
    fn ensure_file_preserves_existing_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let raw = r#"{"gain":1.5}"#;
        std::fs::write(&path, raw).unwrap();
        Settings::ensure_file(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), raw);
    }
    #[test]
    fn invalid_file_is_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        for raw in ["{invalid", "null", r#"{"speed":"rápido"}"#] {
            std::fs::write(&path, raw).unwrap();
            assert_eq!(Settings::load(&path).speed, 0.0);
            assert_eq!(std::fs::read_to_string(&path).unwrap(), raw);
        }
    }
    #[test]
    fn traduccion_predeterminada_y_destino_desconocido() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{}")?;
        let s = Settings::load(&path);
        assert!(!s.translate);
        assert_eq!(s.translate_to, "es");
        std::fs::write(&path, r#"{"translate":true,"translate_to":"xx"}"#)?;
        let s = Settings::load(&path);
        assert!(s.translate);
        assert_eq!(s.translate_to, "es");
        // Elegir inglés no requiere un par en→en ni ninguna conexión.
        let shared = Shared::new(Settings::default(), path.clone());
        shared.update(|s| {
            s.translate = true;
            s.translate_to = "en".into();
        })?;
        assert!(shared.get().translate);
        assert_eq!(Settings::load(&path).translate_to, "en");
        Ok(())
    }

    #[test]
    fn invalid_field() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{"speed":"rápido","quant":"otro","threads":-1,"gain":1.5}"#,
        )
        .unwrap();
        let s = Settings::load(&path);
        assert_eq!(s.speed, 0.0);
        assert_eq!(s.quant, "q8_0");
        assert_eq!(s.threads, 0);
        assert_eq!(s.gain, 1.5);
    }
    #[test]
    fn ranges() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"speed":-9,"variation":8,"gain":9}"#).unwrap();
        let s = Settings::load(&path);
        assert_eq!((s.speed, s.variation, s.gain), (-5.0, 1.4, 2.0));
    }
}

// El temporal vive en el mismo directorio: rename publica un JSON completo de una vez.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    use std::io::Write;
    let parent = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("La ruta no tiene carpeta"))?;
    std::fs::create_dir_all(parent)?;
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    staged.write_all(bytes)?;
    staged.as_file().sync_all()?;
    staged.persist(path)?;
    std::fs::File::open(parent)?.sync_all()?;
    Ok(())
}

#[derive(Clone, Debug, Default)]
pub struct PortalState {
    pub granted: Option<String>,
    pub next_granted: Option<String>,
    pub retained: bool,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct Preview {
    pub input: String,
    pub target: String,
    pub output: String,
    pub changed: bool,
}

#[derive(Clone)]
pub struct Shared {
    pub preview: std::sync::Arc<std::sync::Mutex<Preview>>,
    pub translator: std::sync::Arc<crate::kitt::translate::Translator>,
    pub indicator_preview: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub history: std::sync::Arc<std::sync::Mutex<crate::kitt::history::Catalog>>,
    pub history_active: std::sync::Arc<std::sync::Mutex<crate::kitt::history::Access>>,
    pub history_actions: std::sync::Arc<std::sync::Mutex<Vec<crate::kitt::history::Action>>>,
    pub voices: std::sync::Arc<std::sync::Mutex<Vec<crate::kitt::voices::Voice>>>,
    pub actions: std::sync::Arc<std::sync::Mutex<Vec<crate::kitt::voices::VoiceAction>>>,
    pub voice_message: std::sync::Arc<std::sync::Mutex<Option<String>>>,
    inner: std::sync::Arc<std::sync::Mutex<Settings>>,
    pub portal: std::sync::Arc<std::sync::Mutex<PortalState>>,
    path: std::path::PathBuf,
    changes: tokio::sync::watch::Sender<Settings>,
    /// La ventana está grabando un atajo: el portal suelta los globales para que lleguen las teclas.
    pub recording: std::sync::Arc<tokio::sync::watch::Sender<bool>>,
}
impl Shared {
    pub fn new(mut settings: Settings, path: std::path::PathBuf) -> Self {
        let own = path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("voces");
        let mut voices = crate::kitt::voices::list(Path::new(&settings.voices_dir), &own)
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "No se pudo leer el catálogo de voces");
                Vec::new()
            });
        // Conserva una voz antigua externa aunque todavía no esté en la carpeta de datos.
        if !voices.iter().any(|v| v.name == settings.voice_name)
            && Path::new(&settings.voice_file).is_file()
            && settings.voice_file != voice_file()
        {
            voices.push(crate::kitt::voices::Voice {
                name: settings.voice_name.clone(),
                path: settings.voice_file.clone().into(),
                accent: "Propia",
                gender: "Sin especificar".into(),
                own: false,
            });
        }
        if !voices
            .iter()
            .any(|v| v.name == settings.voice_name && v.path.is_file())
        {
            tracing::warn!(
                voz = settings.voice_name,
                "La voz guardada ya no existe; se usa Iker"
            );
            settings.voice_name = "Iker".into();
        }
        if let Some(voice) = voices.iter().find(|v| v.name == settings.voice_name) {
            settings.voice_file = voice.path.to_string_lossy().into();
        }
        let (changes, _) = tokio::sync::watch::channel(settings.clone());
        Self {
            translator: std::sync::Arc::new(crate::kitt::translate::Translator::new(
                path.parent()
                    .unwrap_or_else(|| Path::new("."))
                    .join("traductor"),
            )),
            preview: Default::default(),
            indicator_preview: Default::default(),
            voices: std::sync::Arc::new(std::sync::Mutex::new(voices)),
            history: Default::default(),
            history_active: Default::default(),
            history_actions: Default::default(),
            actions: Default::default(),
            voice_message: Default::default(),
            inner: std::sync::Arc::new(std::sync::Mutex::new(settings)),
            portal: Default::default(),
            path,
            changes,
            recording: std::sync::Arc::new(tokio::sync::watch::channel(false).0),
        }
    }
    pub fn own_dir(&self) -> std::path::PathBuf {
        self.path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("voces")
    }
    pub fn get(&self) -> Settings {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn subscribe(&self) -> tokio::sync::watch::Receiver<Settings> {
        self.changes.subscribe()
    }
    pub fn update(&self, change: impl FnOnce(&mut Settings)) -> anyhow::Result<()> {
        let mut current = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut next = current.clone();
        change(&mut next);
        next.playback_rate = playback_rate(next.playback_rate);
        if !crate::kitt::translate::valid_target(&next.translate_to) {
            next.translate_to = translate_to();
        }
        let prepare_translation =
            next.translate && (!current.translate || current.translate_to != next.translate_to);
        write_atomic(&self.path, &serde_json::to_vec_pretty(&next)?)?;
        *current = next.clone();
        self.changes.send_replace(next.clone());
        drop(current);
        if prepare_translation {
            self.translator.download("en", &next.translate_to);
        }
        Ok(())
    }
}

#[cfg(test)]
mod persistence_tests {
    use super::*;
    #[test]
    fn migrates_old_voice_choice_and_falls_back_when_missing() -> anyhow::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("settings.json");
        let catalog = crate::kitt::voices::catalog(Path::new(crate::kitt::voices::DEFAULT_DIR))?;
        let noa = catalog
            .iter()
            .find(|v| v.name == "Noa")
            .ok_or_else(|| anyhow::anyhow!("Falta Noa"))?;
        std::fs::write(
            &path,
            serde_json::to_vec(&serde_json::json!({"voice_file": noa.path, "gain": 1.4}))?,
        )?;
        let shared = Shared::new(Settings::load(&path), path.clone());
        assert_eq!(shared.get().voice_name, "Noa");
        assert_eq!(shared.get().gain, 1.4);
        shared.update(|s| s.favorite_voices = vec!["Noa".into()])?;
        assert_eq!(Settings::load(&path).voice_name, "Noa");
        std::fs::write(&path, r#"{"voice_name":"Ausente"}"#)?;
        assert_eq!(
            Shared::new(Settings::load(&path), path.clone())
                .get()
                .voice_name,
            "Iker"
        );
        let external = directory.path().join("Mi voz.safetensors");
        std::fs::copy(&noa.path, &external)?;
        std::fs::write(
            &path,
            serde_json::to_vec(
                &serde_json::json!({"voice_name": "Personal", "voice_file": external}),
            )?,
        )?;
        std::fs::write(
            &path,
            serde_json::to_vec(&serde_json::json!({"voice_name": "Iker", "voice_file": external}))?,
        )?;
        assert_eq!(Settings::load(&path).voice_name, "Mi voz");
        std::fs::write(
            &path,
            serde_json::to_vec(
                &serde_json::json!({"voice_name": "Personal", "voice_file": external}),
            )?,
        )?;
        let shared = Shared::new(Settings::load(&path), path);
        assert_eq!(shared.get().voice_name, "Personal");
        assert!(
            shared
                .voices
                .lock()
                .unwrap()
                .iter()
                .any(|v| v.name == "Personal")
        );
        Ok(())
    }

    #[test]
    fn guardado_atomico_conserva_campos_y_no_publica_un_fallo() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{"voice_name":"Noa","speed":0.7,"futuro":{"x":42}}"#,
        )?;
        let shared = Shared::new(Settings::load(&path), path.clone());
        let mut changes = shared.subscribe();
        shared.update(|s| s.gain = 1.6)?;
        assert!(changes.has_changed()?);
        changes.borrow_and_update();
        let saved = Settings::load(&path);
        assert_eq!(saved.voice_name, "Noa");
        assert_eq!(saved.speed, 0.7);
        assert_eq!(saved.extra["futuro"]["x"], 42);
        assert_eq!(saved.gain, 1.6);
        assert_eq!(std::fs::read_dir(dir.path())?.count(), 1);
        let failing = Shared::new(saved, path.join("imposible"));
        assert!(failing.update(|s| s.gain = 0.2).is_err());
        assert_eq!(failing.get().gain, 1.6);
        assert_eq!(Settings::load(&path).gain, 1.6);
        Ok(())
    }
}

#[cfg(test)]
mod reset_tests {
    use super::*;
    #[test]
    fn reset_only_phonon_fields() -> anyhow::Result<()> {
        let mut settings = Settings {
            speed: 0.7,
            variation: 0.8,
            quant: "q4k".into(),
            threads: 3,
            gain: 1.8,
            voice_name: "Propia".into(),
            favorite_voices: vec!["Propia".into()],
            ..Default::default()
        };
        assert!(settings.phonon_modified());
        let mut expected = serde_json::to_value(&settings)?;
        let defaults = serde_json::to_value(Settings::default())?;
        for key in ["speed", "variation", "quant", "threads"] {
            expected[key] = defaults[key].clone();
        }
        settings.reset_phonon();
        assert!(!settings.phonon_modified());
        assert_eq!(serde_json::to_value(settings)?, expected);
        Ok(())
    }
}
