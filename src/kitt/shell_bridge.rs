use super::settings::IndicatorMonitor;
use crate::kitt::tray::{Action, View};
use futures_util::StreamExt;
use serde::Serialize;
use tokio::sync::{mpsc, watch};

/// Nombre de la extensión de Kitt (`extension/kitt@wfelipe.com`) en el bus de sesión.
pub const SERVICE: &str = "dev.kitt.Kitt.Shell";

/// Espera, sin preguntar en bucle, a que la extensión tome su nombre en el bus.
/// Al iniciar sesión Kitt arranca antes que las extensiones de GNOME.
pub async fn wait_for_service() -> anyhow::Result<()> {
    let conn = zbus::Connection::session().await?;
    let dbus = zbus::fdo::DBusProxy::new(&conn).await?;
    // Primero la suscripción y después la consulta: así no se pierde un aviso entre las dos.
    let mut owners = dbus
        .receive_name_owner_changed_with_args(&[(0, SERVICE)])
        .await?;
    if dbus.name_has_owner(SERVICE.try_into()?).await? {
        return Ok(());
    }
    while let Some(signal) = owners.next().await {
        if signal.args()?.new_owner().is_some() {
            return Ok(());
        }
    }
    anyhow::bail!("se cerró la conexión con el bus de sesión")
}

#[zbus::proxy(
    interface = "dev.kitt.Kitt.Shell",
    default_service = "dev.kitt.Kitt.Shell",
    default_path = "/dev/kitt/Kitt/Shell"
)]
trait Raw {
    #[zbus(signal)]
    fn monitors_changed(&self, json: String) -> zbus::Result<()>;
    fn get_focused_window(&self) -> zbus::Result<String>;
    fn get_window(&self, id: u64) -> zbus::Result<String>;
    fn activate(&self, id: u64) -> zbus::Result<()>;
    fn send_keys(&self, combo: &str) -> zbus::Result<()>;
    fn list_monitors(&self) -> zbus::Result<String>;
    fn place_mine(&self, filter: &str, options: &str, timeout_ms: u32) -> zbus::Result<u64>;
    fn register_indicator(&self, id: &str, options: &str) -> zbus::Result<()>;
    fn update_indicator(&self, id: &str, options: &str) -> zbus::Result<()>;
    fn remove_indicator(&self, id: &str) -> zbus::Result<()>;
    #[zbus(signal)]
    fn indicator_clicked(&self, id: String, button: u32, rect: String) -> zbus::Result<()>;
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndicatorOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<Style>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_style: Option<Style>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub box_style: Option<Style>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<Vec<Part>>,
    /// Siempre se manda, también como `null`: la extensión mezcla cada actualización con la
    /// anterior y, sin el `null`, el parpadeo seguía después de terminar la lectura.
    pub animation: Option<Animation>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Style {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub padding: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub margin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub css: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Part {
    Icon {
        #[serde(skip_serializing_if = "Option::is_none")]
        icon: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        style: Option<Style>,
        #[serde(skip_serializing_if = "Option::is_none")]
        animation: Option<Animation>,
    },
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Animation {
    #[serde(rename = "type")]
    pub kind: AnimationKind,
    /// Milisegundos de cada vuelta.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<u32>,
    /// -1 infinito (por defecto), 0 una sola vez.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repeat: Option<i32>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AnimationKind {
    Pulse,
    Blink,
}

/// Iconos de la barra con el color ya puesto. No llevan «-symbolic» en el nombre para que
/// GNOME Shell no los recoloree: al recolorear el trazo salía borroso y raro.
#[derive(Debug, Clone)]
pub struct Icons {
    pub dictation: String,
    pub light: String,
    pub dark: String,
}
impl Icons {
    /// Escribe las dos variantes junto al icono simbólico instalado.
    pub fn write(symbolic: &std::path::Path) -> std::io::Result<Self> {
        let dir = symbolic.parent().unwrap_or(std::path::Path::new("."));
        let source =
            String::from_utf8_lossy(include_bytes!("../../assets/kitt-symbolic.svg")).into_owned();
        // GNOME Shell guarda la imagen por ruta: si el dibujo cambia, la ruta también, o
        // seguiría el icono anterior hasta cerrar sesión.
        let stamp = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            source.hash(&mut h);
            format!("{:08x}", h.finish() as u32)
        };
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name.starts_with("kitt-bar-") && !name.contains(&stamp) {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
        let mut paths = Vec::new();
        for (name, color) in [("light", "#ffffff"), ("dark", "#1e1e1e")] {
            let path = dir.join(format!("kitt-bar-{name}-{stamp}.svg"));
            let svg = source.replace("color:#ffffff", &format!("color:{color}"));
            if std::fs::read_to_string(&path).ok().as_deref() != Some(svg.as_str()) {
                std::fs::write(&path, svg)?;
            }
            paths.push(path.to_string_lossy().into_owned());
        }
        let dark = paths.pop().unwrap_or_default();
        let light = paths.pop().unwrap_or_default();
        let path = dir.join("kitt-dictation.svg");
        std::fs::write(
            &path,
            crate::kitt::tray::DICTATION_SVG.replace("currentColor", "#ffffff"),
        )?;
        Ok(Self {
            light,
            dark,
            dictation: path.to_string_lossy().into_owned(),
        })
    }
}

pub fn look(state: &str, icons: &Icons) -> IndicatorOptions {
    // El fondo va en la caja interior y no en el botón: la extensión anima la caja, así la
    // cápsula entera parpadea mientras lee.
    let background = match state {
        "hablando" => "#e01b24",
        "en pausa" => "#f6d32d",
        _ => "transparent",
    };
    IndicatorOptions {
        style: Some(Style {
            background: Some("transparent".into()),
            // Sin relleno lateral: la cápsula de color llena justo el área del hover de GNOME
            // (el botón menos su borde transparente de 3 px), con la misma forma.
            css: Some("-natural-hpadding: 0; -minimum-hpadding: 0;".into()),
            ..Default::default()
        }),
        box_style: Some(Style {
            background: Some(background.into()),
            radius: Some(99),
            padding: Some("0 4px".into()),
            // La caja llena todo el botón, también su borde transparente de 3 px; el hover de
            // GNOME se pinta por dentro de ese borde. Con este margen miden lo mismo.
            margin: Some("3px".into()),
            ..Default::default()
        }),
        icon_style: Some(Style {
            size: Some(18),
            ..Default::default()
        }),
        // Reemplazar content también quita la animación anterior al pasar a pausa/reposo.
        content: Some(vec![Part::Icon {
            icon: Some(
                if state == "en pausa" {
                    &icons.dark
                } else {
                    &icons.light
                }
                .clone(),
            ),
            style: None,
            animation: (state == "cargando").then_some(Animation {
                kind: AnimationKind::Pulse,
                duration: Some(2400),
                repeat: Some(-1),
            }),
        }]),
        animation: (state == "hablando").then_some(Animation {
            kind: AnimationKind::Blink,
            duration: Some(700),
            repeat: Some(-1),
        }),
        ..Default::default()
    }
}
fn dictation_options(active: super::dictation::Capture, icons: &Icons) -> String {
    let mut options = look("listo", icons);
    if let Some(style) = options.box_style.as_mut() {
        style.background = Some(active.background().unwrap_or("transparent").into());
    }
    options.icon = Some(icons.dictation.clone());
    options.content = Some(vec![Part::Icon {
        icon: options.icon.clone(),
        style: None,
        animation: None,
    }]);
    options.tooltip = Some(active.title().into());
    options.animation = None;
    serde_json::to_string(&options).expect("opciones válidas")
}
fn registration(view: &View, icons: &Icons) -> IndicatorOptions {
    IndicatorOptions {
        icon: Some(icons.light.clone()),
        tooltip: Some(view.tooltip()),
        ..look(view.state, icons)
    }
}

fn indicator_click(button: u32) -> Option<Action> {
    match button {
        1 => Some(Action::PrimaryClick),
        2 => Some(Action::Leer),
        3 => Some(Action::Popup),
        _ => None,
    }
}

// Shell Bridge 1.0 solo prepara automáticamente el popup para el botón izquierdo.
// Pedir la posición antes de mostrarlo y repetirla cuando Mutter termine de
// asignar el tamaño inicial. La segunda llamada no debe recuperar el foco.
// GPUI puede crear la ventana mucho antes de que Mutter la muestre. Esperar
// un dibujo transparente antes de pedir la posición evita competir con el mapa inicial.
pub fn after_map(window: &gpui::Window, ready: tokio::sync::oneshot::Sender<()>) {
    window.on_next_frame(move |window, _| {
        window.on_next_frame(move |_, _| {
            let _ = ready.send(());
        });
    });
}

type Mapped = tokio::sync::oneshot::Receiver<()>;

async fn place_mapped(
    proxy: &RawProxy<'_>,
    title: String,
    mut options: serde_json::Value,
    mapped: Mapped,
) -> anyhow::Result<()> {
    let filter = serde_json::json!({"title": title}).to_string();
    options["hideUntilPlaced"] = true.into();
    let options = options.to_string();
    place_when_ready(mapped, |ms| proxy.place_mine(&filter, &options, ms)).await
}

async fn place_when_ready<F: Future<Output = zbus::Result<u64>>>(
    mapped: Mapped,
    mut place: impl FnMut(u32) -> F,
) -> anyhow::Result<()> {
    use std::time::Duration;
    // Un compositor puede suspender los callbacks de ventanas ocluidas.
    if let Ok(result) = tokio::time::timeout(Duration::from_millis(500), mapped).await {
        result?;
    }
    // Si el título aún no llegó, PlaceMine solo escucha ventanas nuevas.
    // Reconsultar las existentes con espera creciente en ese caso.
    for ms in [60, 180, 600] {
        match place(ms).await {
            Ok(_) => return Ok(()),
            Err(zbus::Error::MethodError(_, Some(message), _))
                if message.contains("no apareció ninguna ventana") => {}
            Err(error) => return Err(error.into()),
        }
    }
    place(1000).await?;
    Ok(())
}

pub async fn place_widget(
    title: String,
    indicator: &'static str,
    mapped: Mapped,
) -> anyhow::Result<()> {
    let conn = hud_connection().await?;
    let proxy = RawProxy::new(&conn).await?;
    let options = serde_json::json!({
        "belowIndicator":indicator, "margin":6, "above":true,
        "skipSwitcher":true, "focus":true
    });
    place_mapped(&proxy, title, options, mapped).await
}

pub struct Bridge {
    proxy: RawProxy<'static>,
    updates: watch::Sender<View>,
    worker: tokio::task::JoinHandle<()>,
}
impl Bridge {
    pub async fn start(tx: mpsc::Sender<Action>, view: View, icons: Icons) -> anyhow::Result<Self> {
        let conn = zbus::Connection::session().await?;
        let proxy = RawProxy::new(&conn).await?;
        let mut clicks = proxy.receive_indicator_clicked().await?;
        // Si la extensión se reinicia (al actualizarla o desactivarla y activarla), el icono
        // se pierde: con este aviso se vuelve a registrar solo.
        let mut owners = zbus::fdo::DBusProxy::new(&conn)
            .await?
            .receive_name_owner_changed_with_args(&[(0, SERVICE)])
            .await?;
        proxy
            .register_indicator(
                "kitt",
                &serde_json::to_string(&registration(&view, &icons))?,
            )
            .await?;
        let mut active = view.dictating;
        if let Err(error) = proxy
            .register_indicator("kitt-dictation", &dictation_options(active, &icons))
            .await
        {
            tracing::warn!(%error,"Sin indicador de dictado");
        }
        let (updates, mut rx) = watch::channel(view);
        let updater = proxy.clone();
        let worker = tokio::spawn(async move {
            let mut warned = false;
            loop {
                tokio::select! {
                    signal = clicks.next() => {
                        let Some(signal) = signal else { break };
                        if let Ok(args)=signal.args() && args.id=="kitt-dictation" {
                            let action=match args.button{
                                1 | 2=>Action::Dictate,
                                3=>Action::DictationOptions,
                                _=>continue,
                            };
                            let _=tx.try_send(action);
                        }
                        if let Ok(args) = signal.args() && args.id == "kitt"
                            && let Some(action) = indicator_click(args.button) { let _ = tx.try_send(action); }
                    }
                    owner = owners.next() => {
                        let Some(owner) = owner else { break };
                        if owner.args().is_ok_and(|args| args.new_owner().is_some()) {
                            let view = rx.borrow().clone();
                            let options = serde_json::to_string(&registration(&view, &icons)).expect("opciones válidas");
                            let _=updater.register_indicator("kitt-dictation",&dictation_options(view.dictating,&icons)).await;
                            match updater.register_indicator("kitt", &options).await {
                                Ok(()) => tracing::info!("Shell Bridge se reinició; el icono se registró de nuevo"),
                                Err(error) => tracing::warn!(%error, "No se pudo registrar de nuevo el icono"),
                            }
                        }
                    }
                    changed = rx.changed() => {
                        if changed.is_err() { break; }
                        let view = rx.borrow_and_update().clone();
                        if active!=view.dictating && updater.update_indicator("kitt-dictation",&dictation_options(view.dictating,&icons)).await.is_ok(){active=view.dictating;}
                        let options = IndicatorOptions { tooltip: Some(view.tooltip()), ..look(view.state, &icons) };
                        if let Err(error) = updater.update_indicator("kitt", &serde_json::to_string(&options).expect("opciones válidas")).await && !warned {
                            warned = true;
                            tracing::warn!(%error, "No se pudo actualizar Shell Bridge");
                        }
                    }
                }
            }
        });
        Ok(Self {
            proxy,
            updates,
            worker,
        })
    }
    pub fn update(&self, view: View) {
        self.updates.send_replace(view);
    }
    pub async fn shutdown(&self) {
        let _ = tokio::time::timeout(std::time::Duration::from_secs(1), async {
            tokio::join!(
                self.proxy.remove_indicator("kitt"),
                self.proxy.remove_indicator("kitt-dictation")
            )
        })
        .await;
        self.worker.abort();
    }
}
impl Drop for Bridge {
    fn drop(&mut self) {
        self.worker.abort();
    }
}

pub const HUD_TITLE: &str = "kitt-hud";
/// Margen de la ventana del indicador alrededor de la píldora, en píxeles lógicos.
pub const HUD_PAD: f32 = 40.;

pub async fn hud_connection() -> anyhow::Result<zbus::Connection> {
    let conn = zbus::Connection::session().await?;
    let bus = zbus::fdo::DBusProxy::new(&conn).await?;
    anyhow::ensure!(
        bus.name_has_owner(SERVICE.try_into()?).await?,
        "la extensión de Kitt no está activa"
    );
    Ok(conn)
}
// Algunos editores dibujan el texto sin publicar un campo editable por AT-SPI.
// Limitar el teclado virtual a la ventana y al documento que iniciaron el dictado.
#[derive(serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EditorTarget {
    id: u64,
    pid: i64,
    title: String,
    app_id: Option<String>,
    wm_class: Option<String>,
    wm_class_instance: Option<String>,
    #[serde(rename = "type")]
    kind: String,
}

// Mutter solo escribe teclas de la distribución activa: «á», «ñ» o «¿» se pierden
// al simularlas. Pegamos el dictado y luego restauramos el portapapeles.
async fn paste(
    proxy: &RawProxy<'_>,
    text: &str,
    target: &EditorTarget,
    focus: super::gnomekit::FocusCheck,
) -> anyhow::Result<()> {
    use crate::kitt::clipboard::{Clip, own, own_text};
    let value = text.to_owned();
    let saved = tokio::task::spawn_blocking(move || {
        let saved = Clip::connect("CLIPBOARD").map(|c| c.snapshot());
        own_text(&value).map(|_| saved)
    })
    .await?
    .ok_or_else(|| anyhow::anyhow!("No se pudo usar el portapapeles"))?;
    // Mutter refleja el dueño X11 en Wayland de forma asíncrona.
    tokio::time::sleep(std::time::Duration::from_millis(60)).await;
    // Keep the transcript available if the window changed during propagation.
    if !focus.matches().await || !target.is_focused(proxy).await {
        tracing::info!("Dictation focus unavailable, transcript left on clipboard");
        return Ok(());
    }
    proxy.send_keys(target.paste_shortcut()).await?;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    if let Some(saved) = saved {
        tokio::task::spawn_blocking(move || own(saved)).await?;
    }

    Ok(())
}

impl EditorTarget {
    // Electron puede ignorar Shift+Insert. Las aplicaciones empaquetadas
    // suelen usar su propia clase, pero conservan los recursos de Chromium.
    fn paste_shortcut(&self) -> &'static str {
        let chromium = [&self.wm_class, &self.wm_class_instance, &self.app_id]
            .into_iter()
            .flatten()
            .any(|name| {
                matches!(
                    name.to_ascii_lowercase().as_str(),
                    "electron"
                        | "code"
                        | "code-oss"
                        | "code-insiders"
                        | "com.visualstudio.code"
                        | "chromium"
                        | "google-chrome"
                )
            });
        if chromium
            || std::fs::read_link(format!("/proc/{}/exe", self.pid))
                .ok()
                .is_some_and(|exe| {
                    exe.with_file_name("resources.pak").is_file()
                        && exe.with_file_name("icudtl.dat").is_file()
                })
        {
            "ctrl+v"
        } else {
            "shift+Insert"
        }
    }

    fn parse(json: &str) -> Option<Self> {
        let target: Self = serde_json::from_str(json).ok()?;
        (target.kind == "normal"
            && target.id != 0
            && target.pid > 0
            && target.pid != i64::from(std::process::id()))
        .then_some(target)
    }

    pub async fn focused() -> Option<Self> {
        tokio::time::timeout(std::time::Duration::from_millis(250), async {
            let conn = hud_connection().await.ok()?;
            let proxy = RawProxy::new(&conn).await.ok()?;
            Self::parse(&proxy.get_focused_window().await.ok()?)
        })
        .await
        .ok()
        .flatten()
    }

    async fn is_focused(&self, proxy: &RawProxy<'_>) -> bool {
        proxy
            .get_focused_window()
            .await
            .is_ok_and(|json| Self::parse(&json).as_ref() == Some(self))
    }

    async fn return_to_editor(&self, proxy: &RawProxy<'_>) -> zbus::Result<bool> {
        let current = Self::parse(&proxy.get_focused_window().await?);
        if current.as_ref() == Some(self) {
            return Ok(true);
        }
        // A different document in the same window is not the original target.
        if current.is_some_and(|w| w.id == self.id)
            || Self::parse(&proxy.get_window(self.id).await?).as_ref() != Some(self)
        {
            return Ok(false);
        }
        proxy.activate(self.id).await?;
        for _ in 0..10 {
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
            if self.is_focused(proxy).await {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub async fn insert(
        self,
        text: &str,
        focus: super::gnomekit::FocusCheck,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            !text.chars().any(char::is_control),
            "Texto con teclas de control"
        );
        // Dar tiempo a soltar los modificadores del atajo antes de escribir.
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        let start = std::time::Instant::now();
        let ready = tokio::time::timeout(std::time::Duration::from_millis(650), async {
            let conn = hud_connection().await.ok()?;
            let proxy = RawProxy::new(&conn).await.ok()?;
            self.return_to_editor(&proxy).await.ok()?.then_some(proxy)
        })
        .await
        .ok()
        .flatten();
        let Some(proxy) = ready else {
            let value = text.to_owned();
            tokio::task::spawn_blocking(move || super::clipboard::own_text(&value))
                .await?
                .ok_or_else(|| anyhow::anyhow!("No se pudo copiar el dictado"))?;
            tracing::info!("Dictation target changed, transcript copied");
            return Ok(());
        };
        paste(&proxy, text, &self, focus).await?;
        tracing::debug!(
            elapsed_ms = start.elapsed().as_millis(),
            "Inserción del dictado por Shell Bridge"
        );
        Ok(())
    }
}

#[test]
fn dictation_paste_shortcut() {
    let mut target =
        EditorTarget::parse(r#"{"type":"normal","id":2,"pid":99999999,"title":"Editor"}"#).unwrap();
    for class in ["dev.zed.Zed-Preview", "org.gnome.Terminal"] {
        target.wm_class = Some(class.into());
        assert_eq!(target.paste_shortcut(), "shift+Insert");
    }
    for class in ["Code", "Electron", "chromium"] {
        target.wm_class = Some(class.into());
        assert_eq!(target.paste_shortcut(), "ctrl+v");
    }
}

#[test]
fn dictation_target_requires_same_window() {
    let window =
        r#"{"type":"normal","id":2,"pid":470001,"title":"a.rs","wmClass":"dev.zed.Zed-Preview"}"#;
    let target = EditorTarget::parse(window);
    assert!(target.is_some());
    assert!(target != EditorTarget::parse(&window.replace("a.rs", "b.rs")));
    assert!(target != EditorTarget::parse(&window.replace("47", "48")));
    for class in ["Code", "Electron", "OtroEditor"] {
        assert!(EditorTarget::parse(&window.replace("dev.zed.Zed-Preview", class)).is_some());
    }
    assert!(EditorTarget::parse(&window.replace("normal", "dialog")).is_none());
    assert!(EditorTarget::parse("null").is_none());
}

/// Título de cada ventana del indicador. Lleva la generación: al reabrir seguido, la
/// ventana anterior aún existe y PlaceMine la tomaría en lugar de la nueva.
pub fn hud_title(generation: u64) -> String {
    format!("{HUD_TITLE}-{generation}")
}
#[derive(Clone, serde::Deserialize)]
pub struct Monitor {
    pub index: u32,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
}

async fn monitors(proxy: &RawProxy<'_>) -> anyhow::Result<Vec<Monitor>> {
    Ok(serde_json::from_str(&proxy.list_monitors().await?)?)
}

pub async fn watch_monitors(tx: async_channel::Sender<Vec<Monitor>>) -> anyhow::Result<()> {
    let conn = hud_connection().await?;
    let proxy = RawProxy::new(&conn).await?;
    // Suscribirse antes de consultar para no perder una desconexión entre ambas.
    let mut changes = proxy.receive_monitors_changed().await?;
    let mut list = monitors(&proxy).await?;
    while tx.send(list).await.is_ok() {
        tokio::select! {
            _ = tx.closed() => break,
            signal = changes.next() => {
                let Some(signal) = signal else { break };
                list = serde_json::from_str(&signal.args()?.json)?;
            }
        }
    }
    Ok(())
}

fn hud_options(
    bottom: bool,
    monitor: IndicatorMonitor,
    available: &[Monitor],
) -> serde_json::Value {
    let mut options = serde_json::json!({"anchor":if bottom{"bottom"}else{"top"},"margin":0,"above":true,"sticky":true,"skipSwitcher":true,"focus":false});
    if let IndicatorMonitor::Index(index) = monitor
        && available.iter().any(|m| m.index == index)
    {
        options["monitor"] = index.into();
    }
    options
}

pub async fn place_hud(
    conn: zbus::Connection,
    title: String,
    bottom: bool,
    monitor: IndicatorMonitor,
    mapped: Mapped,
) -> anyhow::Result<()> {
    let proxy = RawProxy::new(&conn).await?;
    // El monitor puede haberse desconectado desde que se guardó el ajuste.
    let available = match monitor {
        IndicatorMonitor::Active => Vec::new(),
        IndicatorMonitor::Index(_) => monitors(&proxy).await.unwrap_or_default(),
    };
    let options = hud_options(bottom, monitor, &available);
    place_mapped(&proxy, title, options, mapped).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[tokio::test]
    #[ignore = "Requires xvfb-run and dbus-run-session"]
    async fn dictation_returns_to_original_or_copies() {
        use crate::kitt::{clipboard::Clip, gnomekit::FocusCheck};
        const ORIGINAL: &str = r#"{"type":"normal","id":2,"pid":470001,"title":"a.rs"}"#;
        const OTHER: &str = r#"{"type":"normal","id":3,"pid":470001,"title":"b.rs"}"#;
        #[derive(Default)]
        struct Bridge {
            activated: bool,
            pasted: bool,
        }
        #[zbus::interface(name = "dev.kitt.Kitt.Shell")]
        impl Bridge {
            fn get_focused_window(&self) -> String {
                if self.activated { ORIGINAL } else { OTHER }.into()
            }
            fn get_window(&self, id: u64) -> zbus::fdo::Result<String> {
                if id == 2 {
                    Ok(ORIGINAL.into())
                } else {
                    Err(zbus::fdo::Error::Failed("Closed".into()))
                }
            }
            fn activate(&mut self, id: u64) {
                assert_eq!(id, 2);
                self.activated = true;
            }
            fn send_keys(&mut self, _combo: &str) {
                assert!(self.activated && !self.pasted);
                self.pasted = true;
            }
        }
        let path = "/dev/kitt/Kitt/Shell";
        let server = zbus::connection::Builder::session()
            .unwrap()
            .name(SERVICE)
            .unwrap()
            .serve_at(path, Bridge::default())
            .unwrap()
            .build()
            .await
            .unwrap();
        let bridge = server
            .object_server()
            .interface::<_, Bridge>(path)
            .await
            .unwrap();
        EditorTarget::parse(ORIGINAL)
            .unwrap()
            .insert("first", FocusCheck::Legacy)
            .await
            .unwrap();
        assert!(bridge.get().await.pasted);
        let closed = ORIGINAL.replace(":2,", ":4,");
        EditorTarget::parse(&closed)
            .unwrap()
            .insert("second", FocusCheck::Legacy)
            .await
            .unwrap();
        let clip = Clip::connect("CLIPBOARD").unwrap();
        assert_eq!(
            clip.get("UTF8_STRING", std::time::Duration::from_secs(1))
                .unwrap(),
            b"second"
        );
    }

    #[tokio::test]
    async fn placement_waits_for_frame_and_moves_once() {
        let (ready, mapped) = tokio::sync::oneshot::channel();
        let mut calls = 0;
        let placement = place_when_ready(mapped, |_| {
            calls += 1;
            std::future::ready(Ok(1))
        });
        let frame = async {
            tokio::task::yield_now().await;
            ready.send(()).unwrap();
        };
        let (result, ()) = tokio::join!(placement, frame);
        result.unwrap();
        assert_eq!(calls, 1);
    }

    #[tokio::test]
    async fn closed_before_map_skips_placement() {
        let (ready, mapped) = tokio::sync::oneshot::channel();
        drop(ready);
        assert!(
            place_when_ready(mapped, |_| async { panic!("ventana cerrada") })
                .await
                .is_err()
        );
    }

    fn icons() -> Icons {
        Icons {
            dictation: "/i/dictation.svg".into(),
            light: "/i/light.svg".into(),
            dark: "/i/dark.svg".into(),
        }
    }
    #[test]
    fn fondo_del_dictado() {
        use crate::kitt::dictation::Capture::*;
        for (state, color) in [
            (Idle, "transparent"),
            (Loading(true), "#ed5b00"),
            (Loading(false), "transparent"),
            (Recording, "#e01b24"),
        ] {
            let json: serde_json::Value =
                serde_json::from_str(&dictation_options(state, &icons())).unwrap();
            assert_eq!(json["iconStyle"]["size"], 18);
            assert_eq!(json["boxStyle"]["background"], color);
        }
    }
    #[test]
    fn monitor_en_place_mine() {
        let available: Vec<Monitor> = serde_json::from_value(json!([
            {"index":0,"width":2560,"height":1440,"primary":true,"scale":1}
        ]))
        .unwrap();
        let active = hud_options(false, IndicatorMonitor::Active, &available);
        assert!(active.get("monitor").is_none());
        assert_eq!(
            hud_options(false, IndicatorMonitor::Index(1), &available),
            active
        );
        assert_eq!(
            hud_options(true, IndicatorMonitor::Index(0), &available)["monitor"],
            0
        );
    }
    #[test]
    fn aspecto_por_estado() {
        for (state, background, icon, pulse, blink) in [
            ("listo", "transparent", "/i/light.svg", false, false),
            ("error", "transparent", "/i/light.svg", false, false),
            ("cargando", "transparent", "/i/light.svg", true, false),
            ("hablando", "#e01b24", "/i/light.svg", false, true),
            ("en pausa", "#f6d32d", "/i/dark.svg", false, false),
        ] {
            let mut part = json!({"type":"icon", "icon":icon});
            if pulse {
                part["animation"] = json!({"type":"pulse", "duration":2400, "repeat":-1});
            }
            let mut expected = json!({
                "style":{"background":"transparent","css":"-natural-hpadding: 0; -minimum-hpadding: 0;"},
                "boxStyle":{"background":background,"radius":99,"padding":"0 4px","margin":"3px"},
                "iconStyle":{"size":18},
                "content":[part],
                // Siempre se manda: la extensión mezcla las actualizaciones y, sin la clave,
                // el parpadeo seguía al terminar.
                "animation":null
            });
            if blink {
                expected["animation"] = json!({"type":"blink", "duration":700, "repeat":-1});
            }
            assert_eq!(
                serde_json::to_value(look(state, &icons())).unwrap(),
                expected
            );
        }
    }
    #[test]
    fn iconos_con_color_fijo() {
        let dir = tempfile::tempdir().unwrap();
        let icons = Icons::write(&dir.path().join("kitt-symbolic.svg")).unwrap();
        assert!(
            std::fs::read_to_string(&icons.light)
                .unwrap()
                .contains("color:#ffffff")
        );
        assert!(
            std::fs::read_to_string(&icons.dark)
                .unwrap()
                .contains("color:#1e1e1e")
        );
        assert!(!icons.dark.contains("symbolic"));
        // Un icono de otra versión se borra al escribir el nuevo.
        let old = dir.path().join("kitt-bar-light-00000000.svg");
        std::fs::write(&old, "viejo").unwrap();
        Icons::write(&dir.path().join("kitt-symbolic.svg")).unwrap();
        assert!(!old.exists() && std::path::Path::new(&icons.light).exists());
    }
    #[test]
    fn botones_del_indicador() {
        let view = View::new(&crate::kitt::tts::Status::Listo, false, false);
        let value = serde_json::to_value(registration(&view, &icons())).unwrap();
        assert!(value.get("popup").is_none());
        assert!(matches!(indicator_click(1), Some(Action::PrimaryClick)));
        assert!(matches!(indicator_click(3), Some(Action::Popup)));
        assert!(matches!(indicator_click(2), Some(Action::Leer)));
        assert!(indicator_click(4).is_none());
        assert_eq!(value["icon"], "/i/light.svg");
        assert_eq!(value["tooltip"], view.tooltip());
    }
}
