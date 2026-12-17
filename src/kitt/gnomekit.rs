//! Optional GnomeKit1 backend. All handles belong to one session connection.
use super::{
    bridge::{UiEvent, UiHandle},
    dictation::Capture,
    i18n::{Language, tr},
    settings::{IndicatorMonitor, IndicatorPosition},
    shell_bridge::Monitor,
    tray::{Action, View},
};
use anyhow::{Context, Result, bail, ensure};
use futures_util::StreamExt;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, Weak},
    time::Duration,
};
use tokio::sync::oneshot;
use tokio::sync::{mpsc, watch};
use zbus::{
    Connection, Proxy,
    fdo::DBusProxy,
    zvariant::{OwnedValue, Value},
};

const NAME: &str = "dev.wfelipe.GnomeKit1";
const PATH: &str = "/dev/wfelipe/GnomeKit1";
const CAPS: &[&str] = &["panel.indicators", "windows.own"];
type Status = HashMap<String, String>;
type Options<'a> = HashMap<&'a str, Value<'a>>;

// GPUI requests a reservation only for a new window (never for a toggle-off).
pub type WindowCreated = oneshot::Sender<Option<u64>>;
pub type Reservation = oneshot::Sender<WindowCreated>;
pub type Open = oneshot::Sender<Reservation>;

type Icons = [&'static str; 2];
const IDLE: Icons = ["kitt-symbolic", "kitt-dictation-symbolic"];

pub struct Panel {
    task: tokio::task::JoinHandle<()>,
    fallback: watch::Receiver<bool>,
    icons: watch::Sender<Icons>,
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Panel {
    pub fn fallback(&self) -> bool {
        self.task.is_finished() || *self.fallback.borrow()
    }

    pub fn update(&self, view: &View) {
        let icons = state_icons(view);
        self.icons.send_if_modified(|old| {
            if *old == icons {
                return false;
            }
            *old = icons;
            true
        });
    }
}

fn state_icons(view: &View) -> Icons {
    [
        match view.state {
            "hablando" => "media-playback-start-symbolic",
            "en pausa" => "media-playback-pause-symbolic",
            _ => IDLE[0],
        },
        match view.dictating {
            Capture::Idle => IDLE[1],
            Capture::Recording => "media-record-symbolic",
            Capture::Loading(_) => "content-loading-symbolic",
        },
    ]
}

const FOCUS: &str = "windows.focused";
const POINTER: &str = "windows.pointer-anchor";

// None means a legacy provider. A dead weak reference means permission
// was denied, revoked, or the original provider disappeared.
#[derive(Clone, Default)]
pub struct FocusGate(Arc<Mutex<Option<Weak<Proxy<'static>>>>>);

pub enum FocusCheck {
    Legacy,
    Snapshot(Weak<Proxy<'static>>, String),
}

impl FocusGate {
    fn publish(&self, proxy: Option<&Arc<Proxy<'static>>>) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) =
            Some(proxy.map(Arc::downgrade).unwrap_or_default());
    }

    pub async fn capture(&self) -> Option<FocusCheck> {
        let current = self.0.lock().ok()?.clone();
        let Some(weak) = current else {
            return Some(FocusCheck::Legacy);
        };
        let proxy = weak.upgrade()?;
        let token: String =
            tokio::time::timeout(Duration::from_millis(250), proxy.call("CaptureFocus", &()))
                .await
                .ok()?
                .ok()?;
        (!token.is_empty()).then_some(FocusCheck::Snapshot(weak, token))
    }
}

impl FocusCheck {
    pub async fn matches(self) -> bool {
        let Self::Snapshot(weak, token) = self else {
            return true;
        };
        let Some(proxy) = weak.upgrade() else {
            return false;
        };
        matches!(
            tokio::time::timeout(
                Duration::from_millis(250),
                proxy.call::<_, _, bool>("CheckFocus", &(token,))
            )
            .await,
            Ok(Ok(true))
        )
    }
}

struct Session {
    focus: FocusGate,
    ui: UiHandle,
    actions: mpsc::Sender<Action>,
    language: Language,
    fallback: watch::Sender<bool>,
    icons: watch::Receiver<Icons>,
}

pub fn start(
    ui: UiHandle,
    actions: mpsc::Sender<Action>,
    language: Language,
    focus: FocusGate,
) -> Option<Panel> {
    if std::env::var("KITT_GNOMEKIT").as_deref() != Ok("1")
        || std::env::var("XDG_SESSION_TYPE").as_deref() != Ok("wayland")
    {
        return None;
    }
    let (tx, fallback) = watch::channel(false);
    let (icons, rx) = watch::channel(IDLE);
    let session = Session {
        focus,
        ui,
        actions,
        language,
        fallback: tx,
        icons: rx,
    };
    let task = tokio::spawn(async move {
        if let Err(error) = run(session).await {
            tracing::warn!(%error, "GnomeKit unavailable, restoring the standard tray");
        }
    });
    Some(Panel {
        task,
        fallback,
        icons,
    })
}

async fn run(session: Session) -> Result<()> {
    let bus = zbus::connection::Builder::session()?
        .method_timeout(Duration::from_secs(5))
        .build()
        .await?;
    monitor(bus, session).await
}

// Watch before querying the owner. A lost provider permits a new handshake,
// while an explicit refusal or revocation ends this task for the process.
async fn monitor(bus: Connection, mut session: Session) -> Result<()> {
    let dbus = DBusProxy::new(&bus).await?;
    let mut changes = dbus
        .receive_name_owner_changed_with_args(&[(0, NAME)])
        .await?;
    let mut owner = match dbus.get_name_owner(NAME.try_into()?).await {
        Ok(name) => Some(name.to_string()),
        Err(zbus::fdo::Error::NameHasNoOwner(_)) => None,
        Err(error) => return Err(error.into()),
    };
    loop {
        // Ignore a duplicate acquisition queued before the initial query.
        let wait_for_change = async {
            loop {
                let change = changes
                    .next()
                    .await
                    .context("GnomeKit owner monitor closed")?;
                let next = change.args()?.new_owner().as_ref().map(ToString::to_string);
                if next != owner {
                    return Ok::<_, anyhow::Error>(next);
                }
            }
        };
        let next = if let Some(name) = &owner {
            tokio::select! {
                biased;
                change = wait_for_change => change?,
                result = serve(&bus,name,&mut session) => return result,
            }
        } else {
            session.fallback.send_replace(true);
            wait_for_change.await?
        };
        tracing::info!("GnomeKit provider changed");
        session.fallback.send_replace(true);
        owner = next;
    }
}

const READER: &[(&str, Action)] = &[
    ("Abrir widget", Action::Popup),
    ("Leer última", Action::Ultima),
    ("Abrir carpeta de audios", Action::Carpeta),
    ("Pausar / Reanudar", Action::Pausa),
    ("Detener", Action::Detener),
    ("Configuración…", Action::AbrirConfiguracion),
    ("Cerrar", Action::Salir),
];
const DICTATION: &[(&str, Action)] = &[
    ("Voz a texto…", Action::DictationOptions),
    ("Configuración…", Action::AbrirConfiguracion),
];
const MENUS: [&[(&str, Action)]; 2] = [READER, DICTATION];

fn panel_action(index: usize, action: &str) -> Option<Action> {
    match (index, action) {
        (0, "middle") => Some(Action::Pausa),
        (1, "middle") => Some(Action::Dictate),
        (0, "scroll-up") => Some(Action::StepSentence(-1)),
        (0, "scroll-down") => Some(Action::StepSentence(1)),
        (_, other) => {
            let item = other.strip_prefix("menu:")?.parse::<usize>().ok()?;
            Some(MENUS.get(index)?.get(item)?.1)
        }
    }
}

const OVERLAY: &str = "windows.overlay";

// The receiver lives on the GPUI surface. Dropping it retires this anchor.
pub type HudMapped = oneshot::Sender<oneshot::Sender<()>>;

struct HudAnchor {
    options: Options<'static>,
    lifetime: oneshot::Sender<()>,
}

impl HudAnchor {
    async fn apply(&self, windows: &Proxy<'_>, handle: &str) -> bool {
        if self.lifetime.is_closed() || !self.options.contains_key("monitor") {
            return false;
        }
        match windows
            .call::<_, _, String>("PlaceOverlay", &(handle, &self.options))
            .await
        {
            Ok(result) => {
                tracing::info!(%result, "GnomeKit HUD anchor applied");
                true
            }
            Err(error) => {
                tracing::warn!(%error, "GnomeKit HUD reanchor failed");
                false
            }
        }
    }
}

struct PrepareHud {
    position: IndicatorPosition,
    monitor: IndicatorMonitor,
    reply: oneshot::Sender<HudMapped>,
}

#[derive(Clone)]
pub struct OverlayProvider {
    requests: mpsc::Sender<PrepareHud>,
    monitors: watch::Receiver<Vec<Monitor>>,
}

impl OverlayProvider {
    pub async fn prepare(
        &self,
        position: IndicatorPosition,
        monitor: IndicatorMonitor,
    ) -> Result<HudMapped> {
        let (reply, rx) = oneshot::channel();
        self.requests
            .try_send(PrepareHud {
                position,
                monitor,
                reply,
            })
            .map_err(|_| anyhow::anyhow!("Overlay provider unavailable"))?;
        Ok(tokio::time::timeout(Duration::from_secs(2), rx).await??)
    }

    pub async fn watch(mut self, tx: async_channel::Sender<Vec<Monitor>>) {
        loop {
            let snapshot = self.monitors.borrow_and_update().clone();
            if tx.send(snapshot).await.is_err() {
                break;
            }
            tokio::select! {
                _ = tx.closed() => break,
                update = self.monitors.changed() => if update.is_err() { break; }
            }
        }
    }
}

// Dropping serve on owner loss also retires the UI's old request channel.
struct OverlayLease(UiHandle);
impl Drop for OverlayLease {
    fn drop(&mut self) {
        self.0.send(UiEvent::OverlayProvider(None));
    }
}

type WorkArea = (u32, i32, i32, u32, u32, bool);

fn monitor_choices(areas: &[WorkArea]) -> Vec<Monitor> {
    areas
        .iter()
        .copied()
        .map(|(index, _, _, width, height, primary)| Monitor {
            index,
            width,
            height,
            primary,
        })
        .collect()
}

// Serialize reservations with panel popups on the same connection. If GPUI
// abandons a generation, cancel before another window can consume the slot.
async fn reserve_hud(
    windows: &Proxy<'_>,
    request: PrepareHud,
    pointer_allowed: bool,
) -> Result<Option<(String, HudAnchor)>> {
    if request.reply.is_closed() {
        return Ok(None);
    }
    let anchor = match request.position {
        IndicatorPosition::Cursor if pointer_allowed => "pointer",
        IndicatorPosition::Bottom => "bottom",
        _ => "top",
    };
    let mut options = Options::from([
        ("anchor", Value::from(anchor)),
        ("above", Value::from(true)),
    ]);
    if anchor == "pointer" {
        options.insert("x", Value::from(16_i32));
        options.insert("y", Value::from(20_i32));
    } else if let IndicatorMonitor::Index(index) = request.monitor {
        options.insert("monitor", Value::from(index));
    }
    let id: String = windows.call("PrepareOverlay", &(&options,)).await?;
    let (ack, opened) = oneshot::channel();
    if request.reply.send(ack).is_ok()
        && let Ok(Ok(lifetime)) = tokio::time::timeout(Duration::from_secs(2), opened).await
    {
        return Ok(Some((id, HudAnchor { options, lifetime })));
    }
    let _: () = windows.call("CancelPlacement", &(id,)).await?;
    Ok(None)
}

async fn serve(bus: &Connection, owner: &str, session: &mut Session) -> Result<()> {
    let desktop = Proxy::new(bus, owner, PATH, "dev.wfelipe.GnomeKit1.Desktop").await?;
    let permissions = Proxy::new(bus, owner, PATH, "dev.wfelipe.GnomeKit1.Permissions").await?;
    let panel = Proxy::new(bus, owner, PATH, "dev.wfelipe.GnomeKit1.Indicators").await?;
    let windows = Proxy::new(bus, owner, PATH, "dev.wfelipe.GnomeKit1.Windows").await?;
    let mut info: HashMap<String, OwnedValue> = desktop.call("GetCapabilities", &()).await?;
    let features = info
        .remove("features")
        .and_then(|v| Vec::<String>::try_from(v).ok())
        .unwrap_or_default();
    let extended = features.iter().any(|f| f == "indicator-actions");
    let dismiss = features.iter().any(|f| f == "dismiss-outside");
    let caps = Vec::<String>::try_from(
        info.remove("capabilities")
            .context("Missing capabilities")?,
    )?;
    ensure!(
        CAPS.iter().all(|c| caps.iter().any(|v| v == c)),
        "Unsupported GnomeKit capabilities"
    );
    let mut wanted = CAPS.to_vec();
    for cap in [OVERLAY, FOCUS, POINTER] {
        if caps.iter().any(|c| c == cap) {
            wanted.push(cap);
        }
    }
    if wanted.contains(&FOCUS) {
        session.focus.publish(None);
    }
    let mut changed = permissions.receive_signal("Changed").await?;
    let mut status: Status = permissions.call("GetStatus", &(&wanted,)).await?;
    wanted.retain(|cap| CAPS.contains(cap) || status.get(*cap).is_some_and(|s| s != "denied"));
    ensure!(
        CAPS.iter().all(|c| matches!(
            status.get(*c).map(String::as_str),
            Some("allowed" | "undecided")
        )),
        "Permission denied"
    );
    if wanted
        .iter()
        .any(|c| status.get(*c).is_some_and(|v| v == "undecided"))
    {
        let mut answers = permissions.receive_signal("RequestFinished").await?;
        let _: () = permissions
            .call("Request", &("kitt", &wanted, Options::new()))
            .await?;
        let answer = tokio::time::timeout(Duration::from_secs(90), answers.next())
            .await?
            .context("Consent interrupted")?;
        let (token, _, answer): (String, String, Status) = answer.body().deserialize()?;
        status.extend(answer);
        ensure!(
            token == "kitt"
                && CAPS
                    .iter()
                    .all(|c| status.get(*c).is_some_and(|v| v == "allowed")),
            "Consent not granted"
        );
    }
    let mut pointer_allowed = status.get(POINTER).is_some_and(|v| v == "allowed");
    let mut focus_proxy = None;
    if status.get(FOCUS).is_some_and(|v| v == "allowed") {
        let proxy = Arc::new(
            Proxy::new_owned(
                bus.clone(),
                owner.to_owned(),
                PATH,
                "dev.wfelipe.GnomeKit1.Windows",
            )
            .await?,
        );
        session.focus.publish(Some(&proxy));
        focus_proxy = Some(proxy);
    }
    super::tray::install_symbolic().await?;
    let mut finished = windows.receive_signal("PlacementFinished").await?;
    let mut clicks = panel.receive_signal("Clicked").await?;
    let mut handles = Vec::new();
    let mut actions = panel.receive_signal("Action").await?;
    let mut dismissals = windows.receive_signal("DismissRequested").await?;
    let mut current = None;
    let mut placed = None;
    let mut icons = IDLE;
    // Force a refresh if the provider returned during playback.
    session.icons.mark_changed();
    for (index, (name, label)) in [("reader", "Kitt"), ("dictation", "Kitt Dictation")]
        .into_iter()
        .enumerate()
    {
        let mut props = Options::from([
            ("icon-name", Value::from(IDLE[index])),
            ("accessible-name", Value::from(label)),
        ]);
        if extended {
            let labels: Vec<_> = MENUS[index]
                .iter()
                .map(|(text, _)| tr(session.language, text))
                .collect();
            props.insert("menu", Value::from(labels));
            props.insert("middle", Value::from(true));
            props.insert("scroll", Value::from(index == 0));
        }
        let handle: String = panel.call("Register", &(name, props)).await?;
        handles.push(handle);
    }
    let (requests, mut hud) = mpsc::channel(2);
    let (areas, snapshots) = watch::channel(Vec::new());
    let mut area_changes = windows.receive_signal("MonitorsChanged").await?;
    let mut lease = None;
    let mut hud_pending = HashMap::new();
    let mut anchored: Option<(String, HudAnchor)> = None;
    let mut layout = Vec::new();
    if status.get(OVERLAY).is_some_and(|s| s == "allowed") {
        match windows
            .call::<_, _, Vec<WorkArea>>("ListMonitors", &())
            .await
        {
            Ok(list) => {
                areas.send_replace(monitor_choices(&list));
                layout = list;
                session
                    .ui
                    .send(UiEvent::OverlayProvider(Some(OverlayProvider {
                        requests,
                        monitors: snapshots,
                    })));
                lease = Some(OverlayLease(session.ui.clone()));
            }
            Err(error) => tracing::warn!(%error, "GnomeKit monitor query failed"),
        }
    }
    session.fallback.send_replace(false);
    tracing::info!("GnomeKit indicators registered");
    loop {
        tokio::select! {
            Some(request) = hud.recv(), if lease.is_some() => {
                match reserve_hud(&windows, request, pointer_allowed).await {
                    Ok(Some((id, anchor))) => {
                        anchored = None;
                        hud_pending.insert(id, anchor);
                    }
                    Ok(None) => {}
                    Err(error) => tracing::warn!(%error, "GnomeKit HUD reservation failed"),
                }
            }
            Some(_) = area_changes.next(), if lease.is_some() => {
                if let Ok(list) = windows.call::<_, _, Vec<WorkArea>>("ListMonitors", &()).await
                    && list != layout {
                    areas.send_replace(monitor_choices(&list));
                    layout = list;
                    if let Some((handle, anchor)) = &anchored
                        && !anchor.apply(&windows, handle).await {
                        anchored = None;
                    }
                }
            }
            result = session.icons.changed() => {
                result?;
                let next = *session.icons.borrow_and_update();
                for i in 0..2 {
                    if icons[i] != next[i] {
                        let props = Options::from([("icon-name", Value::from(next[i]))]);
                        match panel.call::<_,_,()>("Update", &(&handles[i],props)).await {
                            Ok(()) => icons[i]=next[i],
                            Err(error) => tracing::warn!(%error,"Indicator icon update failed"),
                        }
                    }
                }
            }
            msg = dismissals.next() => {
                let (id,):(String,) = msg.context("Dismissal stream disconnected")?.body().deserialize()?;
                if let Some((handle,generation)) = &placed && *handle==id {
                    session.ui.send(UiEvent::PanelDismiss(*generation));
                    placed=None;
                }
            }
            msg = actions.next() => {
                let (handle,action,token):(String,String,String) = msg.context("Action stream disconnected")?.body().deserialize()?;
                let Some(i) = handles.iter().position(|h| h==&handle) else { continue };
                let Some(command) = panel_action(i, &action) else {continue};
                if matches!(command,Action::Popup|Action::DictationOptions) {
                    placed=None;
                    current=open(&session.ui,&windows,i==1,token,dismiss).await?;
                } else {
                    let _ = session.actions.try_send(command);
                }
            }
            msg = finished.next() => {
                let (id, outcome, handle): (String, String, String) =
                    msg.context("Placement stream disconnected")?.body().deserialize()?;
                if let Some(anchor) = hud_pending.remove(&id) {
                    if !matches!(outcome.as_str(), "placed" | "adjusted") {
                        tracing::warn!(%outcome, "GnomeKit HUD placement failed");
                    } else if lease.is_some() {
                        tracing::info!(%outcome, options=?anchor.options, "GnomeKit HUD placement");
                        if anchor.apply(&windows, &handle).await {
                            anchored = Some((handle, anchor));
                        }
                    }
                    continue;
                }
                let Some((pending, generation)) = &current else {continue};
                if *pending != id {continue;}
                placed=Some((handle,*generation));
                current=None;
                match outcome.as_str() {
                    "placed" | "adjusted" => tracing::debug!(%outcome, "GnomeKit placement"),
                    "timeout" => bail!("GnomeKit placement timed out. Check window ownership and bus pidfd support"),
                    _ => tracing::warn!(%outcome, "GnomeKit could not place the widget"),
                }
            }
            msg = changed.next() => {
                let status: Status = msg.context("Permissions disconnected")?.body().deserialize()?;
                if status.get(FOCUS).is_some_and(|s| s != "allowed") {
                    session.focus.publish(None);
                    drop(focus_proxy.take());
                }
                if status.get(POINTER).is_some_and(|s| s != "allowed") {
                    pointer_allowed = false;
                }
                if status.get(OVERLAY).is_some_and(|s| s != "allowed") {
                    anchored = None;
                    hud_pending.clear();
                    lease = None;
                    hud.close();
                }
                ensure!(!CAPS.iter().any(|c|status.get(*c).is_some_and(|s| s!="allowed")), "Permission revoked");
            }
            msg = clicks.next() => {
                let (handle,button,interaction): (String,u32,String) = msg.context("Panel disconnected")?.body().deserialize()?;
                if button==1 && handles.contains(&handle) {
                    placed=None;
                    current=open(&session.ui,&windows,handle==handles[1],interaction,dismiss).await?;
                }
            }
        }
    }
}

async fn open(
    ui: &UiHandle,
    windows: &Proxy<'_>,
    dictation: bool,
    interaction: String,
    dismiss: bool,
) -> Result<Option<(String, u64)>> {
    let (request, ready) = oneshot::channel();
    ui.send(UiEvent::PanelClick(dictation, request));
    let Ok(Ok(proceed)) = tokio::time::timeout(Duration::from_secs(1), ready).await else {
        return Ok(None);
    };
    let mut options = Options::new();
    if dismiss {
        options.insert("dismiss-outside", Value::from(true));
    }
    let placement: String = windows
        .call("PrepareBelowIndicator", &(interaction, options))
        .await?;
    let (ack, opened) = oneshot::channel();
    if proceed.send(ack).is_ok()
        && let Ok(Ok(Some(generation))) = tokio::time::timeout(Duration::from_secs(2), opened).await
    {
        return Ok(Some((placement, generation)));
    }
    let _: () = windows.call("CancelPlacement", &(placement,)).await?;
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_actions_are_scoped_to_the_indicator() {
        assert!(matches!(
            panel_action(0, "scroll-up"),
            Some(Action::StepSentence(-1))
        ));
        assert!(matches!(
            panel_action(0, "scroll-down"),
            Some(Action::StepSentence(1))
        ));
        assert!(matches!(panel_action(0, "middle"), Some(Action::Pausa)));
        assert!(matches!(panel_action(1, "middle"), Some(Action::Dictate)));
        assert!(matches!(
            panel_action(1, "menu:0"),
            Some(Action::DictationOptions)
        ));
        assert!(matches!(panel_action(0, "menu:0"), Some(Action::Popup)));
        assert!(panel_action(1, "scroll-up").is_none());
        assert!(panel_action(0, "menu:42").is_none());
    }

    #[test]
    fn state_icons_are_independent() {
        let mut view = View::new(&crate::kitt::tts::Status::Listo, false, false);
        assert_eq!(state_icons(&view), IDLE);
        view.dictating = Capture::Recording;
        view.state = "hablando";
        assert_eq!(
            state_icons(&view),
            ["media-playback-start-symbolic", "media-record-symbolic"]
        );
        view.dictating = Capture::Idle;
        view.state = "en pausa";
        assert_eq!(
            state_icons(&view),
            ["media-playback-pause-symbolic", IDLE[1]]
        );
    }

    fn test_session(ui: UiHandle) -> (Session, watch::Sender<Icons>) {
        let (icons, rx) = watch::channel(IDLE);
        (
            Session {
                focus: FocusGate::default(),
                ui,
                actions: mpsc::channel(2).0,
                language: Language::Es,
                fallback: watch::channel(false).0,
                icons: rx,
            },
            icons,
        )
    }

    #[tokio::test]
    #[ignore = "Requires a private session bus with the GnomeKit mock provider"]
    async fn mock_panel() -> Result<()> {
        let bus = Connection::session().await?;
        let mock = Proxy::new(
            &bus,
            NAME,
            "/dev/wfelipe/GnomeKit1/Testing",
            "dev.wfelipe.GnomeKit1.Testing",
        )
        .await?;
        let _: () = mock.call("SetConsentAnswer", &("deny",)).await?;
        let denied = tokio::time::timeout(
            Duration::from_secs(3),
            run(test_session(UiHandle::channel().0).0),
        )
        .await?;
        assert_eq!(denied.unwrap_err().to_string(), "Consent not granted");
        let _: () = mock.call("SetConsentAnswer", &("allow",)).await?;
        let (ui, events) = UiHandle::channel();
        let client = Connection::session().await?;
        let sender = client.unique_name().unwrap().to_string();
        let (session, _icons) = test_session(ui);
        let focus = session.focus.clone();
        let task = tokio::spawn(monitor(client, session));
        for _ in 0..100 {
            if task.is_finished() {
                return task.await?;
            }
            let items: Vec<String> = mock.call("Indicators", &()).await?;
            if items.len() == 2 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let UiEvent::OverlayProvider(Some(provider)) = events.recv().await? else {
            bail!("Missing overlay provider")
        };
        assert_eq!(provider.monitors.borrow().len(), 2);
        if matches!(focus.capture().await, Some(FocusCheck::Snapshot(..))) {
            let old = focus.capture().await.unwrap();
            let new = focus.capture().await.unwrap();
            assert!(!old.matches().await);
            assert!(new.matches().await);
        }
        let ack = provider
            .prepare(IndicatorPosition::Bottom, IndicatorMonitor::Index(1))
            .await?;
        let id: u32 = mock
            .call("CreateWindow", &(std::process::id(), 300u32, 100u32))
            .await?;
        let _: () = mock.call("CommitWindow", &(id,)).await?;
        let (lifetime, _surface) = oneshot::channel();
        ack.send(lifetime).unwrap();
        let pos: (i32, i32, bool) = mock.call("GetWindow", &(id,)).await?;
        assert_eq!(pos, (-790, 620, false));
        for (label, dictation) in [("Kitt", false), ("Kitt Dictation", true)] {
            let _: () = mock.call("ClickIndicator", &(label, 1u32)).await?;
            let UiEvent::PanelClick(card, request) =
                tokio::time::timeout(Duration::from_secs(2), events.recv()).await??
            else {
                bail!("Wrong event")
            };
            assert_eq!(card, dictation);
            let (go, rx) = oneshot::channel();
            request.send(go).unwrap();
            let ack = tokio::time::timeout(Duration::from_secs(2), rx).await??;
            let id: u32 = mock
                .call("CreateWindow", &(std::process::id(), 352u32, 180u32))
                .await?;
            let _: () = mock.call("CommitWindow", &(id,)).await?;
            ack.send(Some(1)).unwrap();
            let (_, y, held): (i32, i32, bool) = mock.call("GetWindow", &(id,)).await?;
            assert!(!held && y > 0);
        }
        let _: () = mock.call("Revoke", &(sender, "windows.own")).await?;
        let revoked = tokio::time::timeout(Duration::from_secs(3), task).await??;
        assert_eq!(revoked.unwrap_err().to_string(), "Permission revoked");
        Ok(())
    }
}
