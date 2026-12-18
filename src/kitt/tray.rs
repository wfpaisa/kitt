#[cfg(test)]
use crate::kitt::tts::Status;
use anyhow::{Context, Result};
use ksni::blocking::TrayMethods;
use std::{
    env, fs,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::sync::mpsc::Sender;

#[derive(Clone, Copy, Debug)]
pub enum Action {
    DictationOptions,
    Dictate,
    SniPopup(bool, i32, i32),
    CopyDictation,
    DictationFolder,
    DictationSettings,
    PrimaryClick,
    Leer,
    LeerPrimaria,
    Saltar(usize),
    StepSentence(isize),
    SiguienteVoz,
    Popup,
    Ultima,
    Carpeta,
    Pausa,
    Detener,
    AbrirConfiguracion,
    AbrirVoces,
    Salir,
    /// GnomeKit asks to close the widget after a click outside it.
    DismissPopup,
    DismissDictationPopup,
}
// Shell Bridge conserva el doble clic. El plazo sobrevive a las otras ramas del select del servicio.
#[derive(Default)]
pub(super) struct Clicks {
    deadline: Option<tokio::time::Instant>,
}
impl Clicks {
    pub async fn next(&mut self, rx: &mut tokio::sync::mpsc::Receiver<Action>) -> Option<Action> {
        loop {
            let action = if let Some(deadline) = self.deadline {
                tokio::select! {
                    biased;
                    _=tokio::time::sleep_until(deadline)=>{
                        self.deadline=None;
                        return Some(Action::PrimaryClick);
                    }
                    action=rx.recv()=>action?,
                }
            } else {
                rx.recv().await?
            };
            if !matches!(action, Action::PrimaryClick) {
                self.deadline = None;
                return Some(action);
            }
            if self.deadline.take().is_some() {
                return Some(Action::Detener);
            }
            self.deadline = Some(tokio::time::Instant::now() + Duration::from_millis(300));
        }
    }
}

pub use crate::widget::model::{LastReading, View};
impl View {
    /// Color del icono: verde mientras habla, amarillo en pausa y el original en lo demás.
    fn tint(&self) -> Option<[u8; 3]> {
        match self.state {
            "hablando" => Some([0x33, 0xd1, 0x7a]),
            "en pausa" => Some([0xf6, 0xd3, 0x2d]),
            _ => None,
        }
    }
    pub(crate) fn tooltip(&self) -> String {
        format!(
            "Kitt · {} · {}",
            crate::kitt::i18n::tr(self.language, self.state),
            self.voice
        )
    }
    fn menu(&self) -> Vec<TrayItem> {
        self.menu_in(crate::i18n::current())
    }
    fn menu_in(&self, lang: crate::i18n::Lang) -> Vec<TrayItem> {
        let t = |key| crate::i18n::t_in(lang, key);
        vec![
            TrayItem::action("leer", t("app.sni.leer")),
            TrayItem::action("ultima", t("app.sni.ultima")),
            match self.state {
                "hablando" => TrayItem::action("pausa", t("app.pauseNow")),
                "en pausa" => TrayItem::action("reanudar", t("app.resume")),
                _ => TrayItem::action("pausa", t("app.sni.pausa")),
            },
            TrayItem::action("detener", t("app.stop")),
            TrayItem::action("carpeta", t("app.sni.carpeta")),
            TrayItem::Separator,
            TrayItem::action("configuracion", t("app.popup.settings")),
            TrayItem::action("salir", t("app.sni.salir")),
        ]
    }
}
fn dictation_menu(active: super::dictation::Capture) -> Vec<TrayItem> {
    use crate::i18n::t;
    vec![
        if active == super::dictation::Capture::Recording {
            TrayItem::action("fin", t("app.sni.fin"))
        } else {
            TrayItem::action("dictar", t("app.sni.dictar"))
        },
        TrayItem::action("copiar", t("app.sni.copiar")),
        TrayItem::action("dictados", t("app.sni.dictados")),
        TrayItem::Separator,
        TrayItem::action("voz", t("app.sni.voz")),
        TrayItem::action("salir", t("app.sni.salir")),
    ]
}
#[derive(Debug, PartialEq)]
enum TrayItem {
    Action { id: &'static str, label: String },
    Separator,
}
impl TrayItem {
    fn action(id: &'static str, label: &str) -> Self {
        Self::Action {
            id,
            label: label.into(),
        }
    }
}

pub const DICTATION_SVG: &str = include_str!("../../assets/icons/text-square.svg");
struct DictationTray {
    tx: Sender<Action>,
    active: super::dictation::Capture,
}
impl ksni::Tray for DictationTray {
    fn id(&self) -> String {
        format!("{}.Dictation", crate::identity::APP_ID)
    }
    fn title(&self) -> String {
        self.active.title().into()
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: self.title(),
            ..Default::default()
        }
    }
    fn activate(&mut self, x: i32, y: i32) {
        let _ = self.tx.try_send(Action::SniPopup(true, x, y));
    }
    fn secondary_activate(&mut self, _: i32, _: i32) {
        let _ = self.tx.try_send(Action::Dictate);
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        sni_menu(dictation_menu(self.active), |tray| &tray.tx)
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        use resvg::{tiny_skia, usvg};
        let bg = self.active.background().unwrap_or("none");
        let svg=DICTATION_SVG.replace("currentColor","#ffffff").replacen("<path",&format!(r#"<circle cx="12" cy="12" r="12" fill="{bg}"/><path transform="translate(0.6 0.6) scale(.95)""#),1);
        let Ok(tree) = usvg::Tree::from_str(&svg, &usvg::Options::default()) else {
            return vec![];
        };
        let mut pix = tiny_skia::Pixmap::new(32, 32).unwrap();
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(32. / 24., 32. / 24.),
            &mut pix.as_mut(),
        );
        let mut data = pix.take();
        for px in data.as_chunks_mut::<4>().0 {
            px.rotate_right(1);
        }
        vec![ksni::Icon {
            width: 32,
            height: 32,
            data,
        }]
    }
}

struct Tray {
    tx: Sender<Action>,
    view: View,
    icon: Option<&'static str>,
}
impl ksni::Tray for Tray {
    fn id(&self) -> String {
        crate::identity::APP_ID.into()
    }
    fn title(&self) -> String {
        crate::identity::APP_NAME.into()
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: self.view.tooltip(),
            ..Default::default()
        }
    }
    fn activate(&mut self, x: i32, y: i32) {
        let _ = self.tx.try_send(Action::SniPopup(false, x, y));
    }
    fn secondary_activate(&mut self, _: i32, _: i32) {
        let _ = self.tx.try_send(Action::Leer);
    }
    fn icon_name(&self) -> String {
        if self.view.tint().is_some() {
            String::new()
        } else {
            self.icon.unwrap_or_default().into()
        }
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let tint = self.view.tint();
        let mut data = include_bytes!("../../assets/tray-32.rgba").to_vec();
        for pixel in data.as_chunks_mut::<4>().0 {
            pixel.rotate_right(1);
            if let Some(rgb) = tint {
                pixel[1..].copy_from_slice(&rgb);
            }
        }
        vec![ksni::Icon {
            width: 32,
            height: 32,
            data,
        }]
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        sni_menu(self.view.menu(), |tray| &tray.tx)
    }
}
fn sni_menu<T: ksni::Tray>(
    items: Vec<TrayItem>,
    sender: fn(&T) -> &Sender<Action>,
) -> Vec<ksni::MenuItem<T>> {
    items
        .into_iter()
        .map(|item| match item {
            TrayItem::Separator => ksni::MenuItem::Separator,
            TrayItem::Action { id, label } => ksni::menu::StandardItem {
                label,
                icon_data: menu_icon(id).unwrap_or_default().to_vec(),
                activate: Box::new(move |tray: &mut T| {
                    if let Some(action) = menu_action(id) {
                        let _ = sender(tray).try_send(action);
                    }
                }),
                ..Default::default()
            }
            .into(),
        })
        .collect()
}

enum Backend {
    Sni(std::sync::mpsc::Sender<View>),
    Bridge(crate::kitt::shell_bridge::Bridge),
}
fn menu_icon(id: &str) -> Option<&'static [u8]> {
    static DARK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let dark = *DARK.get_or_init(|| {
        std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "color-scheme"])
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).contains("dark"))
            .unwrap_or(true)
    });
    macro_rules! png {
        ($id:literal) => {
            if dark {
                include_bytes!(concat!("../../assets/menu/", $id, "-claro.png")).as_slice()
            } else {
                include_bytes!(concat!("../../assets/menu/", $id, "-oscuro.png")).as_slice()
            }
        };
    }
    Some(match id {
        "leer" => png!("reanudar"),
        "copiar" => png!("copy-01"),
        "dictar" => png!("microphone"),
        "fin" => png!("detener"),
        "voz" => png!("configuracion"),
        "dictados" => png!("carpeta"),
        "ultima" => png!("ultima"),
        "carpeta" => png!("carpeta"),
        "pausa" => png!("pausa"),
        "reanudar" => png!("reanudar"),
        "detener" => png!("detener"),
        "configuracion" => png!("configuracion"),
        "salir" => png!("salir"),
        _ => return None,
    })
}
pub struct Indicator {
    lang: crate::i18n::Lang,
    /// `None` while GnomeKit shows Kitt's icons in the top bar.
    tray: Option<Backend>,
    view: View,
    tx: Sender<Action>,
    /// La barra de GNOME llega tarde: al iniciar sesión Kitt arranca antes que las extensiones.
    /// Mientras tanto se usa la bandeja y, cuando Shell Bridge responde, se cambia a la barra.
    upgrade: Option<tokio::sync::oneshot::Receiver<crate::kitt::shell_bridge::Bridge>>,
    /// GnomeKit's icons, preferred over Shell Bridge and the tray when allowed.
    kit: Option<crate::kitt::gnomekit::Indicators>,
    kit_changes: Option<tokio::sync::watch::Receiver<bool>>,
}
impl Indicator {
    pub fn uses_bridge(&self) -> bool {
        matches!(self.tray, Some(Backend::Bridge(_)))
    }
    /// GnomeKit or Shell Bridge integrate Kitt into GNOME Shell.
    pub fn integrated(&self) -> bool {
        self.kit_active() || self.uses_bridge()
    }
    pub async fn start(tx: Sender<Action>, view: View) -> Option<Self> {
        let kit = crate::kitt::gnomekit::Indicators::start(tx.clone(), view.clone());
        let mut kit_changes = kit.as_ref().map(crate::kitt::gnomekit::Indicators::changed);
        // When GnomeKit already allows the icons, wait for them briefly so that the
        // fallback icon does not flash in the meantime.
        if crate::kitt::gnomekit::with(&gnomekit::Capability::PanelIndicators).is_some()
            && let Some(changes) = kit_changes.as_mut()
        {
            let _ =
                tokio::time::timeout(Duration::from_millis(1500), changes.wait_for(|a| *a)).await;
        }
        let mut indicator = Self {
            lang: crate::i18n::current(),
            tray: None,
            view,
            tx,
            upgrade: None,
            kit,
            kit_changes,
        };
        if !indicator.kit_active() {
            let (tray, upgrade) = fallback(indicator.tx.clone(), indicator.view.clone()).await?;
            indicator.tray = Some(tray);
            indicator.upgrade = upgrade;
        }
        Some(indicator)
    }
    fn kit_active(&self) -> bool {
        self.kit
            .as_ref()
            .is_some_and(crate::kitt::gnomekit::Indicators::active)
    }
    /// Waits until GnomeKit's icons appear or go away. Never returns without GnomeKit.
    pub async fn kit_changed(&mut self) {
        match self.kit_changes.as_mut() {
            Some(changes) => {
                if changes.changed().await.is_err() {
                    self.kit_changes = None;
                }
            }
            None => std::future::pending().await,
        }
    }
    /// Uses GnomeKit's icons while they are shown and the fallback otherwise, so the
    /// top bar never shows Kitt twice.
    pub async fn switch(&mut self) {
        let active = self.kit_active();
        if active && self.tray.is_some() {
            if let Some(Backend::Bridge(bridge)) = &self.tray {
                bridge.shutdown().await;
            }
            // Dropping the SNI channel makes the tray thread withdraw its icons.
            self.tray = None;
            self.upgrade = None;
            tracing::info!("GnomeKit shows Kitt's icons; the fallback icon is withdrawn");
        } else if !active && self.tray.is_none() {
            tracing::info!("GnomeKit icons gone; Kitt goes back to its own icon");
            if let Some((tray, upgrade)) = fallback(self.tx.clone(), self.view.clone()).await {
                self.tray = Some(tray);
                self.upgrade = upgrade;
            }
        }
    }
    pub async fn shutdown(&self) {
        if let Some(Backend::Bridge(bridge)) = &self.tray {
            bridge.shutdown().await;
        }
    }
    /// Cambia la bandeja por la barra si Shell Bridge ya respondió.
    fn try_upgrade(&mut self) {
        let Some(rx) = self.upgrade.as_mut() else {
            return;
        };
        match rx.try_recv() {
            Ok(bridge) => {
                bridge.update(self.view.clone());
                // Al cerrar el canal, el hilo de bandeja retira los iconos SNI.
                self.tray = Some(Backend::Bridge(bridge));
                self.upgrade = None;
                tracing::info!("Shell Bridge disponible; el icono pasa a la barra");
            }
            Err(tokio::sync::oneshot::error::TryRecvError::Empty) => {}
            Err(tokio::sync::oneshot::error::TryRecvError::Closed) => self.upgrade = None,
        }
    }
    pub fn update(&mut self, view: View) {
        self.try_upgrade();
        if let Some(kit) = &self.kit {
            kit.update(view.clone());
        }
        let lang = crate::i18n::current();
        if (matches!(self.tray, Some(Backend::Sni(_))) && self.lang != lang)
            || self.view.dictating != view.dictating
            || self.view.state != view.state
            || self.view.language != view.language
            || self.view.voice != view.voice
        {
            match &self.tray {
                Some(Backend::Bridge(bridge)) => bridge.update(view.clone()),
                Some(Backend::Sni(tx)) => {
                    let _ = tx.send(view.clone());
                }
                None => {}
            }
            self.lang = lang;
            self.view = view;
        }
    }
}
type Upgrade = tokio::sync::oneshot::Receiver<crate::kitt::shell_bridge::Bridge>;
/// Kitt's own icon when GnomeKit does not show it: Shell Bridge on GNOME, or a
/// StatusNotifierItem tray (KDE and other desktops, or GNOME with AppIndicator).
async fn fallback(tx: Sender<Action>, view: View) -> Option<(Backend, Option<Upgrade>)> {
    let mut upgrade = None;
    let installed = install_symbolic()
        .await
        .inspect_err(|error| tracing::warn!(%error, "No se pudo instalar el icono simbólico"))
        .is_ok();
    if installed
        && let Some(path) = symbolic_path()
        && let Ok(icons) = crate::kitt::shell_bridge::Icons::write(&path).inspect_err(
            |error| tracing::warn!(%error, "No se pudieron escribir los iconos de la barra"),
        )
    {
        let connection =
            crate::kitt::shell_bridge::Bridge::start(tx.clone(), view.clone(), icons.clone());
        if let Some(bridge) = bridge_or_sni(connection).await {
            return Some((Backend::Bridge(bridge), None));
        }
        upgrade = Some(await_bridge(tx.clone(), view.clone(), icons));
    }
    let desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let dictation = DictationTray {
        tx: tx.clone(),
        active: Default::default(),
    };
    let tray = Tray {
        tx,
        view: view.clone(),
        icon: tray_icon_name(&desktop, installed),
    };
    // ksni usa su propio runtime. No ejecutar sus llamadas bloqueantes dentro de Tokio.
    let (updates, rx) = std::sync::mpsc::channel::<View>();
    std::thread::Builder::new()
        .name("bandeja-kitt".into())
        .spawn(move || match tray.assume_sni_available(true).spawn() {
            Ok(handle) => {
                let second = dictation
                    .disable_dbus_name(true)
                    .assume_sni_available(true)
                    .spawn()
                    .inspect_err(|error| tracing::warn!(%error,"Sin icono de dictado"))
                    .ok();
                while let Ok(view) = rx.recv() {
                    if let Some(second) = &second {
                        second.update(|d| d.active = view.dictating);
                    }
                    handle.update(|tray| tray.view = view);
                }
                // ksni mantiene el servicio D-Bus aunque se suelte el handle.
                // Al pasar a Shell Bridge hay que retirar ambos iconos SNI.
                let main_shutdown = handle.shutdown();
                if let Some(second) = second {
                    second.shutdown().wait();
                }
                main_shutdown.wait();
            }
            Err(error) => {
                tracing::warn!(%error,"Sin bandeja: instala la extensión AppIndicator")
            }
        })
        .inspect_err(|error| tracing::warn!(%error,"No se pudo iniciar la bandeja"))
        .ok()?;
    Some((Backend::Sni(updates), upgrade))
}
pub(crate) fn menu_action(id: &str) -> Option<Action> {
    Some(match id {
        "leer" => Action::Leer,
        "dictar" | "fin" => Action::Dictate,
        "voz" => Action::DictationSettings,
        "copiar" => Action::CopyDictation,
        "dictados" => Action::DictationFolder,
        "ultima" => Action::Ultima,
        "carpeta" => Action::Carpeta,
        "pausa" | "reanudar" => Action::Pausa,
        "detener" => Action::Detener,
        "configuracion" => Action::AbrirConfiguracion,
        "salir" => Action::Salir,
        _ => return None,
    })
}
fn tray_icon_name(desktop: &str, installed: bool) -> Option<&'static str> {
    // GNOME Shell puede desconocer los iconos instalados después de iniciar sesión.
    // Sin IconName, AppIndicator usa el pixmap en lugar del tema en caché.
    if installed && !desktop.contains("GNOME") {
        Some("kitt-symbolic")
    } else {
        None
    }
}

fn symbolic_path() -> Option<PathBuf> {
    let root = env::var_os("XDG_DATA_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    fs::canonicalize(root.join("icons/hicolor/scalable/apps/kitt-symbolic.svg")).ok()
}

/// Espera el aviso de D-Bus de que Shell Bridge apareció y entonces se conecta. No pregunta
/// en bucle: GNOME carga las extensiones después de arrancar las apps del inicio de sesión.
fn await_bridge(
    tx: Sender<Action>,
    view: View,
    icons: crate::kitt::shell_bridge::Icons,
) -> tokio::sync::oneshot::Receiver<crate::kitt::shell_bridge::Bridge> {
    let (done, rx) = tokio::sync::oneshot::channel();
    let mut done = done;
    tokio::spawn(async move {
        let ready = tokio::select! {
            _ = done.closed() => return,
            ready = crate::kitt::shell_bridge::wait_for_service() => ready,
        };
        if let Err(error) = ready {
            tracing::warn!(%error, "No se puede esperar a Shell Bridge; se queda la bandeja");
            return;
        }
        // La extensión toma el nombre al activarse; unos intentos cortos cubren el instante
        // en que todavía publica sus métodos.
        for _ in 0..5 {
            if done.is_closed() {
                return;
            }
            let connection =
                crate::kitt::shell_bridge::Bridge::start(tx.clone(), view.clone(), icons.clone());
            if let Ok(Ok(bridge)) = tokio::time::timeout(Duration::from_secs(2), connection).await {
                if let Err(unused) = done.send(bridge) {
                    unused.shutdown().await;
                }
                return;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        tracing::warn!("Shell Bridge apareció pero no aceptó el icono; se queda la bandeja");
    });
    rx
}

// Inyectar el intento de conexión permite comprobar el respaldo sin un bus de sesión.
async fn bridge_or_sni<T>(connection: impl std::future::Future<Output = Result<T>>) -> Option<T> {
    match tokio::time::timeout(Duration::from_secs(2), connection).await {
        Ok(result) => result
            .inspect_err(
                |error| tracing::warn!(%error, "Shell Bridge no disponible; se usa la bandeja SNI"),
            )
            .ok(),
        Err(error) => {
            tracing::warn!(%error, "Shell Bridge no respondió; se usa la bandeja SNI");
            None
        }
    }
}

pub(super) async fn install_symbolic() -> Result<()> {
    let root = match env::var_os("XDG_DATA_HOME").filter(|s| !s.is_empty()) {
        Some(root) => PathBuf::from(root),
        None => {
            PathBuf::from(env::var_os("HOME").context("No se encontró HOME")?).join(".local/share")
        }
    };
    install_symbolic_at(&root).await
}

const OLD_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32">
  <g class="ColorScheme-Text" style="color:#ffffff" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
    <path d="M8 5h16a4 4 0 0 1 4 4v12a4 4 0 0 1-4 4H13l-7 4v-5a4 4 0 0 1-2-3V9a4 4 0 0 1 4-4Z"/>
    <path d="M11 13v4m5-7v10m5-8v6"/>
  </g>
</svg>
"#;

async fn install_symbolic_at(root: &Path) -> Result<()> {
    let theme = root.join("icons/hicolor");
    let scalable = theme.join("scalable/apps");
    let png_dir = theme.join("512x512/apps");
    fs::create_dir_all(&scalable)?;
    fs::create_dir_all(&png_dir)?;
    let source = include_bytes!("../../assets/kitt-symbolic.svg");
    let mut changed = false;
    // Icono simbólico de la bandeja y el de la app (lo usan la ventana, el lanzador y el autoarranque).
    for (path, bytes) in [
        (
            scalable.join("kitt-dictation-symbolic.svg"),
            DICTATION_SVG.as_bytes(),
        ),
        (scalable.join("kitt-symbolic.svg"), source.as_slice()),
        (
            png_dir.join(format!("{}.png", crate::kitt::shortcuts::APP_ID)),
            include_bytes!("../../assets/kitt-512.png").as_slice(),
        ),
    ] {
        if fs::read(&path).ok().as_deref() != Some(bytes) {
            fs::write(path, bytes)?;
            changed = true;
        }
    }
    let legacy = theme.join("scalable/status/kitt-symbolic.svg");
    // Solo retiramos copias que coinciden con un icono distribuido por Kitt.

    if fs::read(&legacy)
        .ok()
        .is_some_and(|bytes| bytes == source || bytes == OLD_ICON)
    {
        fs::remove_file(legacy)?;
        changed = true;
    }
    if changed && theme.join("icon-theme.cache").exists() {
        refresh_icon_cache(&theme).await;
    }
    Ok(())
}

async fn refresh_icon_cache(theme: &Path) {
    let update = async {
        for tool in ["gtk-update-icon-cache", "gtk4-update-icon-cache"] {
            let result = tokio::process::Command::new(tool)
                .args(["-f", "-t"])
                .arg(theme)
                .kill_on_drop(true)
                .status()
                .await;
            match result {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => {
                    tracing::warn!(%error, tool, "No se pudo actualizar la caché de iconos")
                }
                Ok(status) if !status.success() => {
                    tracing::warn!(%status, tool, "Falló la actualización de la caché de iconos")
                }
                Ok(_) => return,
            }
            return;
        }
        tracing::warn!("No se encontró gtk-update-icon-cache ni gtk4-update-icon-cache");
    };
    if tokio::time::timeout(Duration::from_secs(1), update)
        .await
        .is_err()
    {
        tracing::warn!("La actualización de la caché de iconos superó un segundo; se canceló");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn bridge_caido_elige_sni() {
        for error in ["ServiceUnknown", "AccessDenied"] {
            assert!(
                bridge_or_sni::<()>(async { Err(anyhow::anyhow!(error)) })
                    .await
                    .is_none()
            );
        }
        assert!(bridge_or_sni(async { Ok(()) }).await.is_some());
    }
    #[tokio::test]
    async fn shell_bridge_clic_simple_doble_y_derecho() {
        let (tx, mut rx) = tokio::sync::mpsc::channel(4);
        let mut clicks = Clicks::default();
        tx.try_send(Action::PrimaryClick).unwrap();
        tx.try_send(Action::PrimaryClick).unwrap();
        tx.try_send(Action::Popup).unwrap();
        assert!(matches!(clicks.next(&mut rx).await, Some(Action::Detener)));
        assert!(matches!(clicks.next(&mut rx).await, Some(Action::Popup)));
        tx.try_send(Action::PrimaryClick).unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(10), clicks.next(&mut rx))
                .await
                .is_err()
        );
        assert!(matches!(
            clicks.next(&mut rx).await,
            Some(Action::PrimaryClick)
        ));
        assert!(clicks.deadline.is_none());
    }

    #[test]
    fn sni_publica_argb_y_envia_clic() {
        use ksni::Tray as _;
        let (tx, mut rx) = tokio::sync::mpsc::channel(1);
        let mut tray = Tray {
            tx,
            view: View::new(&Status::Hablando, true, false),
            icon: Some("kitt-symbolic"),
        };
        assert!(tray.icon_name().is_empty());
        let icons = tray.icon_pixmap();
        let pixels = icons[0].data.as_chunks::<4>().0;
        assert!(pixels.contains(&[255, 0x33, 0xd1, 0x7a]));
        tray.activate(0, 0);
        assert!(matches!(rx.try_recv(), Ok(Action::SniPopup(false, 0, 0))));
        tray.secondary_activate(0, 0);
        assert!(matches!(rx.try_recv(), Ok(Action::Leer)));
        let mut dictation = DictationTray {
            tx: tray.tx,
            active: Default::default(),
        };
        dictation.activate(123, 456);
        assert!(matches!(
            rx.try_recv(),
            Ok(Action::SniPopup(true, 123, 456))
        ));
        dictation.secondary_activate(0, 0);
        assert!(matches!(rx.try_recv(), Ok(Action::Dictate)));
    }

    #[test]
    fn color_del_icono_segun_estado() {
        assert_eq!(
            View::new(&Status::Hablando, true, true).tint(),
            Some([0x33, 0xd1, 0x7a])
        );
        assert_eq!(
            View::new(&Status::Pausa, true, true).tint(),
            Some([0xf6, 0xd3, 0x2d])
        );
        assert_eq!(View::new(&Status::Listo, false, true).tint(), None);
    }

    #[test]
    fn cada_elemento_del_menu_tiene_icono() {
        let view = View::new(&Status::Listo, false, false);
        for item in view
            .menu()
            .into_iter()
            .chain(dictation_menu(Default::default()))
            .chain(dictation_menu(super::super::dictation::Capture::Recording))
        {
            if let TrayItem::Action { id, .. } = item {
                assert!(menu_action(id).is_some());
                let png = menu_icon(id).unwrap_or_else(|| panic!("{id} sin icono"));
                assert!(png.starts_with(b"\x89PNG"), "{id}");
            }
        }
    }

    #[test]
    fn icon_name_depends_on_desktop_and_installation() {
        for desktop in ["GNOME", "ubuntu:GNOME", "GNOME:GNOME-Classic"] {
            assert_eq!(tray_icon_name(desktop, true), None, "{desktop}");
            assert_eq!(tray_icon_name(desktop, false), None, "{desktop}");
        }
        for desktop in ["KDE", "XFCE", ""] {
            assert_eq!(
                tray_icon_name(desktop, true),
                Some("kitt-symbolic"),
                "{desktop}"
            );
            assert_eq!(tray_icon_name(desktop, false), None, "{desktop}");
        }
    }

    #[tokio::test]
    async fn migrates_only_our_legacy_icon() {
        let root = tempfile::tempdir().unwrap();
        let theme = root.path().join("icons/hicolor");
        let legacy = theme.join("scalable/status/kitt-symbolic.svg");
        fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        fs::write(&legacy, OLD_ICON).unwrap();
        let png = theme.join("32x32/apps/dev.kitt.Kitt.png");
        fs::create_dir_all(png.parent().unwrap()).unwrap();
        fs::write(&png, b"PNG del instalador").unwrap();
        install_symbolic_at(root.path()).await.unwrap();
        assert!(!legacy.exists());
        assert_eq!(fs::read(&png).unwrap(), b"PNG del instalador");
        let installed = theme.join("scalable/apps/kitt-symbolic.svg");
        assert_eq!(
            fs::read(&installed).unwrap(),
            include_bytes!("../../assets/kitt-symbolic.svg")
        );

        fs::write(&legacy, b"icono personalizado").unwrap();
        let modified = fs::metadata(&installed).unwrap().modified().unwrap();
        install_symbolic_at(root.path()).await.unwrap();
        assert_eq!(fs::read(&legacy).unwrap(), b"icono personalizado");
        assert_eq!(
            fs::metadata(installed).unwrap().modified().unwrap(),
            modified
        );
    }

    #[test]
    fn menu_traducido() {
        let view =
            View::new(&Status::Listo, false, false).language(crate::kitt::i18n::Language::En);
        let menu = view.menu_in(crate::i18n::Lang::En);
        assert_eq!(menu[0], TrayItem::action("leer", "Read selection"));
        assert!(menu.contains(&TrayItem::action("configuracion", "Settings…")));
        assert_eq!(view.tooltip(), "Kitt · ready · Iker");
    }
    #[test]
    fn menu_states() {
        assert_eq!(
            dictation_menu(Default::default()),
            vec![
                TrayItem::action("dictar", "Dictar"),
                TrayItem::action("copiar", "Copiar último dictado"),
                TrayItem::action("dictados", "Abrir carpeta de dictados"),
                TrayItem::Separator,
                TrayItem::action("voz", "Configuración de voz a texto…"),
                TrayItem::action("salir", "Cerrar")
            ]
        );
        assert_eq!(
            dictation_menu(super::super::dictation::Capture::Recording)[0],
            TrayItem::action("fin", "Detener dictado")
        );
        for (status, busy, last, pause) in [
            (
                Status::Listo,
                false,
                false,
                TrayItem::action("pausa", "Pausar / Reanudar"),
            ),
            (
                Status::Cargando,
                false,
                true,
                TrayItem::action("pausa", "Pausar / Reanudar"),
            ),
            (
                Status::Hablando,
                true,
                true,
                TrayItem::action("pausa", "Pausar"),
            ),
            (
                Status::Pausa,
                true,
                true,
                TrayItem::action("reanudar", "Reanudar"),
            ),
        ] {
            let view = View::new(&status, busy, last);
            assert_eq!(
                view.menu(),
                vec![
                    TrayItem::action("leer", "Leer selección"),
                    TrayItem::action("ultima", "Leer última"),
                    pause,
                    TrayItem::action("detener", "Detener"),
                    TrayItem::action("carpeta", "Abrir carpeta de audios"),
                    TrayItem::Separator,
                    TrayItem::action("configuracion", "Configuración…"),
                    TrayItem::action("salir", "Cerrar"),
                ]
            );
            assert_eq!(view.tooltip(), format!("Kitt · {} · Iker", view.state));
        }
        assert_eq!(
            include_bytes!("../../assets/tray-32.rgba").len(),
            32 * 32 * 4
        );
    }
}
