//! GnomeKit integration.
//!
//! GnomeKit is a GNOME Shell extension shared by several apps. Through it Kitt shows
//! its top bar icons, places its widget below them, keeps the reading HUD above other
//! windows without taking focus or animating, checks that the window the user was in
//! still has focus before dictation inserts text, and shows short notices.
//!
//! Everything here is optional. Each capability is checked on its own: a denied or
//! revoked group switches off only what depends on it, and Kitt falls back to its own
//! Shell Bridge extension and to the StatusNotifierItem tray (KDE and other desktops)
//! for whatever GnomeKit does not cover. Nothing is retried in a loop: the session
//! follows the provider's own start and stop signals.

use crate::kitt::tray::{Action, View};
use anyhow::{Context, Result};
use futures_util::StreamExt;
use gnomekit::{
    Capability, Client, Event, FocusToken, IndicatorActions, IndicatorEmphasis, IndicatorId,
    IndicatorProperties, IndicatorUpdate, Notice, OverlayOptions, Placement, PlacementOptions,
    Status, StatusMap, WindowEffects, WindowRef,
};
use std::{
    collections::HashSet,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::sync::{
    mpsc::{Sender, UnboundedReceiver, UnboundedSender, unbounded_channel},
    watch,
};

/// Capabilities Kitt asks for, all in one consent dialog. `pointer.select` is not
/// asked: Kitt has no feature that selects an area yet.
pub const WANTED: [Capability; 6] = [
    Capability::PanelIndicators,
    Capability::WindowsOwn,
    Capability::WindowsOverlay,
    Capability::WindowsFocused,
    Capability::WindowsPointerAnchor,
    Capability::ShellOsd,
];
/// How long a reserved placement waits for Kitt's window to appear.
const PLACEMENT_TIMEOUT: Duration = Duration::from_secs(3);

/// A connection to a running GnomeKit provider and what it allows right now.
#[derive(Clone)]
pub struct Session {
    pub client: Client,
    features: Features,
    status: StatusMap,
    /// Changes every time the provider starts again; old handles are invalid then.
    pub instance: u64,
    /// GNOME Settings has a page for Kitt's GnomeKit permissions.
    manage: bool,
}
impl Session {
    pub fn allowed(&self, capability: &Capability) -> bool {
        self.status.get(capability) == Some(&Status::Allowed)
    }
    pub fn has(&self, feature: &str) -> bool {
        self.features.has(feature)
    }
}

/// The optional behaviours the running provider advertises.
#[derive(Clone, Default)]
struct Features(Arc<HashSet<String>>);
impl Features {
    fn new<I: IntoIterator<Item = String>>(features: I) -> Self {
        Self(Arc::new(features.into_iter().collect()))
    }
    fn has(&self, feature: &str) -> bool {
        self.0.contains(feature)
    }
}

static SESSION: OnceLock<watch::Sender<Option<Session>>> = OnceLock::new();
/// What the user asked the session loop to do.
#[derive(Clone, Copy, Debug)]
enum Ask {
    /// Request the undecided capabilities; `true` when the user asked explicitly
    /// (the settings button), `false` for a Kitt command.
    Request(bool),
    /// Open GNOME Settings at Kitt's permissions.
    Settings,
}
static ASK: OnceLock<UnboundedSender<Ask>> = OnceLock::new();
static AUTO_ASK: AtomicBool = AtomicBool::new(false);

/// Starts following GnomeKit. Kitt never shows the consent dialog on its own at
/// startup: it uses what was already allowed (GnomeKit remembers decisions for
/// verified apps), and asks only after a user action. With `ask_on_command`, the
/// first Kitt command of each provider start (reading, dictation, the widget) asks
/// for the capabilities that are still undecided; a denial is never asked again.
pub fn start(ask_on_command: bool) {
    AUTO_ASK.store(ask_on_command, Ordering::Relaxed);
    let sender = SESSION.get_or_init(|| watch::channel(None).0).clone();
    let (ask, asks) = unbounded_channel();
    if ASK.set(ask).is_err() {
        return;
    }
    tokio::spawn(run(sender, asks));
}
/// The user started a Kitt command: a good moment to ask for undecided capabilities.
pub fn user_action() {
    if AUTO_ASK.load(Ordering::Relaxed)
        && let Some(ask) = ASK.get()
    {
        let _ = ask.send(Ask::Request(false));
    }
}
/// The user asked to allow GnomeKit from the settings page.
pub fn ask() {
    if let Some(ask) = ASK.get() {
        let _ = ask.send(Ask::Request(true));
    }
}

/// Whether GNOME Settings can show Kitt's GnomeKit permissions.
pub fn can_manage() -> bool {
    session().is_some_and(|s| s.manage)
}
/// Opens GNOME Settings at Kitt's GnomeKit permissions (a user action).
pub fn open_settings() {
    if let Some(ask) = ASK.get() {
        let _ = ask.send(Ask::Settings);
    }
}

/// What the settings page shows about GnomeKit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// GnomeKit is not installed or not running.
    Absent,
    /// Nothing is allowed yet and something can still be asked.
    Undecided,
    /// Some capabilities are decided and others can still be asked.
    Partial,
    /// Some capabilities were denied and nothing is left to ask until GnomeKit or
    /// GNOME Shell restarts; the user can change it in GNOME Settings.
    Limited,
    /// Everything Kitt uses is allowed.
    Allowed,
}
impl Access {
    /// Whether asking again can change anything.
    pub fn can_ask(self) -> bool {
        matches!(self, Self::Undecided | Self::Partial)
    }
}
pub fn access() -> Access {
    match session() {
        None => Access::Absent,
        Some(session) => access_of(&session.status),
    }
}
fn access_of(status: &StatusMap) -> Access {
    let count = |wanted: &Status| status.values().filter(|s| *s == wanted).count();
    let (allowed, undecided) = (count(&Status::Allowed), count(&Status::Undecided));
    if status.is_empty() {
        Access::Absent
    } else if allowed == status.len() {
        Access::Allowed
    } else if undecided == status.len() {
        Access::Undecided
    } else if undecided > 0 {
        Access::Partial
    } else {
        Access::Limited
    }
}
/// The current session, if GnomeKit runs.
pub fn session() -> Option<Session> {
    SESSION.get().and_then(|s| s.borrow().clone())
}
/// Follows the session: `None` while GnomeKit is not running.
pub fn subscribe() -> Option<watch::Receiver<Option<Session>>> {
    SESSION.get().map(watch::Sender::subscribe)
}
/// The session when it allows `capability`.
pub fn with(capability: &Capability) -> Option<Session> {
    session().filter(|s| s.allowed(capability))
}

async fn run(sender: watch::Sender<Option<Session>>, mut asks: UnboundedReceiver<Ask>) {
    let mut instance = 0;
    loop {
        let client = match Client::connect().await {
            Ok(client) => client,
            Err(error) => {
                tracing::debug!(%error, "No session bus for GnomeKit");
                return;
            }
        };
        let mut events = match client.events().await {
            Ok(events) => events,
            Err(error) => {
                tracing::warn!(%error, "Cannot follow GnomeKit");
                return;
            }
        };
        let (answers, mut answered) = unbounded_channel();
        let mut asked = None;
        instance += 1;
        refresh(&client, &sender, instance).await;
        loop {
            tokio::select! {
                event = events.next() => match event {
                    Some(Event::PermissionsChanged(changes)) => merge(&sender, instance, changes),
                    Some(Event::ProviderChanged { available: true }) => {
                        instance += 1;
                        refresh(&client, &sender, instance).await;
                    }
                    Some(Event::ProviderChanged { available: false }) => {
                        tracing::info!("GnomeKit stopped; Kitt uses its fallbacks");
                        sender.send_replace(None);
                    }
                    Some(_) => {}
                    None => break,
                },
                Some((from, status)) = answered.recv() => merge(&sender, from, status),
                Some(ask) = asks.recv() => {
                    let current = sender.borrow().clone();
                    match (ask, current) {
                        // A command asks once per provider start; the settings
                        // button may ask again for what is still undecided.
                        (Ask::Request(explicit), Some(session))
                            if explicit || asked != Some(session.instance) =>
                        {
                            asked = Some(session.instance);
                            request(session, &answers);
                        }
                        (Ask::Settings, Some(session)) => {
                            tokio::spawn(async move {
                                if let Err(error) = session.client.open_settings().await {
                                    tracing::warn!(%error, "Cannot open GnomeKit permissions in GNOME Settings");
                                }
                            });
                        }
                        _ => {}
                    }
                }
            }
        }
        // The bus connection closed: start over with a new one.
        sender.send_replace(None);
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}
async fn refresh(client: &Client, sender: &watch::Sender<Option<Session>>, instance: u64) {
    let info = match client.provider_info().await {
        Ok(info) => info,
        Err(error) => {
            tracing::debug!(%error, "GnomeKit is not running");
            sender.send_replace(None);
            return;
        }
    };
    let offered: Vec<Capability> = WANTED
        .iter()
        .filter(|c| info.capabilities.contains(c))
        .cloned()
        .collect();
    let status = match client.status(&offered).await {
        Ok(status) => status,
        Err(error) => {
            tracing::warn!(%error, "Cannot read GnomeKit permissions");
            sender.send_replace(None);
            return;
        }
    };
    tracing::info!(provider = %info.provider, ?status, "GnomeKit available");
    sender.send_replace(Some(Session {
        client: client.clone(),
        manage: info.has_operation("Permissions.OpenSettings"),
        features: Features::new(info.features),
        status,
        instance,
    }));
}
/// Shows one consent dialog for the capabilities that are still undecided.
fn request(session: Session, answers: &UnboundedSender<(u64, StatusMap)>) {
    let undecided: Vec<Capability> = session
        .status
        .iter()
        .filter(|(_, status)| **status == Status::Undecided)
        .map(|(capability, _)| capability.clone())
        .collect();
    if undecided.is_empty() {
        return;
    }
    let answers = answers.clone();
    tokio::spawn(async move {
        let result = async { session.client.request(&undecided).await?.finished().await }.await;
        match result {
            Ok(result) => {
                let _ = answers.send((session.instance, result.status));
            }
            Err(error) => tracing::warn!(%error, "GnomeKit permission request failed"),
        }
    });
}
/// Applies a change to the capabilities it names; every other one keeps its status.
fn merge(sender: &watch::Sender<Option<Session>>, instance: u64, changes: StatusMap) {
    sender.send_if_modified(|session| match session {
        Some(session) if session.instance == instance => apply(&mut session.status, changes),
        _ => false,
    });
}
/// Folds `changes` into `status`; returns whether anything changed. A partial
/// revocation only touches the group it names, so the other groups keep working.
fn apply(status: &mut StatusMap, changes: StatusMap) -> bool {
    let before = status.clone();
    status.extend(changes);
    *status != before
}

/// Shows a short notice under the top bar, when the `screen` group is allowed.
pub fn notice(icon: &'static str, label: impl Into<String>) {
    let Some(session) = with(&Capability::ShellOsd) else {
        return;
    };
    let label = label.into();
    tokio::spawn(async move {
        let mut notice = Notice::new(icon);
        notice.label = Some(label.chars().take(64).collect());
        if let Err(error) = session.client.show_notice(&notice).await {
            tracing::debug!(%error, "GnomeKit notice not shown");
        }
    });
}

fn no_effects(features: &Features) -> WindowEffects {
    if features.has("window-effects") {
        WindowEffects {
            open: Some(false),
            close: Some(false),
        }
    } else {
        WindowEffects::default()
    }
}

// ---------------------------------------------------------------------------
// Top bar indicators

const MAIN: &str = "kitt";
const DICTATION: &str = "kitt-dictation";
/// Menú del ícono principal: id y clave de traducción. Son las mismas opciones que la
/// bandeja SNI más la que abre el widget bajo el ícono. GnomeKit fija las etiquetas al
/// registrar el ícono y admite hasta ocho, sin separadores: por eso las que cambian con
/// el estado en la bandeja (pausar o reanudar, dictar o detener) usan aquí un texto fijo.
const MENU: [(&str, &str); 8] = [
    ("widget", "app.sni.widget"),
    ("leer", "app.sni.leer"),
    ("ultima", "app.sni.ultima"),
    ("pausa", "app.sni.pausa"),
    ("detener", "app.stop"),
    ("carpeta", "app.sni.carpeta"),
    ("configuracion", "app.popup.settings"),
    ("salir", "app.sni.salir"),
];
const DICTATION_MENU: [(&str, &str); 6] = [
    ("dictado", "app.sni.dictationWidget"),
    ("dictar", "app.sni.dictar"),
    ("copiar", "app.sni.copiar"),
    ("dictados", "app.sni.dictados"),
    ("voz", "app.sni.voz"),
    ("salir", "app.sni.salir"),
];
/// Etiquetas del menú en el idioma de la interfaz, como la bandeja SNI.
fn menu_labels(menu: &[(&str, &'static str)], lang: crate::i18n::Lang) -> Vec<String> {
    menu.iter()
        .map(|(_, key)| crate::i18n::t_in(lang, key).to_owned())
        .collect()
}

/// Kitt's icons in the GNOME top bar, while GnomeKit allows them.
pub struct Indicators {
    view: watch::Sender<View>,
    active: watch::Receiver<bool>,
}
impl Indicators {
    pub fn start(tx: Sender<Action>, view: View) -> Option<Self> {
        let sessions = subscribe()?;
        let (view_tx, view_rx) = watch::channel(view);
        let (active_tx, active) = watch::channel(false);
        tokio::spawn(indicators(sessions, view_rx, tx, active_tx));
        Some(Self {
            view: view_tx,
            active,
        })
    }
    /// Whether the icons are in the top bar right now.
    pub fn active(&self) -> bool {
        *self.active.borrow()
    }
    /// Waits until the icons appear or go away.
    pub fn changed(&self) -> watch::Receiver<bool> {
        self.active.clone()
    }
    pub fn update(&self, view: View) {
        self.view.send_if_modified(|current| {
            let changed = *current != view;
            *current = view;
            changed
        });
    }
}

/// How the indicator shows Kitt's state. Red is reserved by GNOME Shell for
/// recording and screen sharing, so dictation uses the accent colour.
fn main_look(view: &View) -> (IndicatorEmphasis, bool) {
    match view.state {
        "hablando" => (IndicatorEmphasis::Success, true),
        "en pausa" => (IndicatorEmphasis::Warning, false),
        "cargando" => (IndicatorEmphasis::None, true),
        _ => (IndicatorEmphasis::None, false),
    }
}
fn dictation_look(view: &View) -> (IndicatorEmphasis, bool) {
    use crate::kitt::dictation::Capture;
    match view.dictating {
        Capture::Recording => (IndicatorEmphasis::Accent, true),
        Capture::Loading(_) => (IndicatorEmphasis::Warning, true),
        Capture::Idle => (IndicatorEmphasis::None, false),
    }
}

/// El ícono de dictado propio de Kitt; el micrófono del tema si no se pudo instalar.
fn dictation_icon(installed: bool) -> &'static str {
    if installed {
        "kitt-dictation-symbolic"
    } else {
        "audio-input-microphone-symbolic"
    }
}

struct Registered {
    main: gnomekit::Indicator,
    dictation: Option<gnomekit::Indicator>,
    language: crate::kitt::i18n::Language,
    /// Idioma de la interfaz con que se tradujeron los menús.
    lang: crate::i18n::Lang,
    look: ((IndicatorEmphasis, bool), (IndicatorEmphasis, bool)),
    tooltip: String,
}

async fn register(session: &Session, view: &View) -> Result<Registered> {
    // Los mismos íconos que la bandeja SNI y Shell Bridge. GnomeKit solo acepta
    // íconos del tema, así que se instalan antes de registrar.
    let own_icons = super::tray::install_symbolic()
        .await
        .inspect_err(|error| tracing::warn!(%error, "No se pudo instalar el icono simbólico"))
        .is_ok();
    let tr = |s| crate::kitt::i18n::tr(view.language, s).to_owned();
    let lang = crate::i18n::current();
    let emphasis = session.has("indicator-emphasis");
    let actions = session.has("indicator-actions");
    let (main_emphasis, main_pulse) = main_look(view);
    let mut properties = IndicatorProperties::new("kitt-symbolic", view.tooltip());
    if emphasis {
        properties = properties
            .with_emphasis(main_emphasis)
            .with_pulse(main_pulse);
    }
    let main_actions = if actions {
        IndicatorActions {
            menu: menu_labels(&MENU, lang),
            middle: true,
            scroll: false,
        }
    } else {
        IndicatorActions::default()
    };
    let main = session
        .client
        .register_indicator_with_actions(MAIN, &properties, &main_actions)
        .await
        .context("main indicator")?;
    let (dictation_emphasis, dictation_pulse) = dictation_look(view);
    let mut properties =
        IndicatorProperties::new(dictation_icon(own_icons), tr(view.dictating.title()));
    if emphasis {
        properties = properties
            .with_emphasis(dictation_emphasis)
            .with_pulse(dictation_pulse);
    }
    let dictation_actions = if actions {
        IndicatorActions {
            menu: menu_labels(&DICTATION_MENU, lang),
            middle: false,
            scroll: false,
        }
    } else {
        IndicatorActions::default()
    };
    // The dictation icon is secondary: Kitt keeps reading even if it fails.
    let dictation = session
        .client
        .register_indicator_with_actions(DICTATION, &properties, &dictation_actions)
        .await
        .inspect_err(|error| tracing::warn!(%error, "No GnomeKit dictation indicator"))
        .ok();
    Ok(Registered {
        main,
        dictation,
        language: view.language,
        lang,
        look: (main_look(view), dictation_look(view)),
        tooltip: view.tooltip(),
    })
}

async fn refresh_look(session: &Session, registered: &mut Registered, view: &View) {
    let look = (main_look(view), dictation_look(view));
    let tooltip = view.tooltip();
    if look == registered.look && tooltip == registered.tooltip {
        return;
    }
    let emphasis = session.has("indicator-emphasis");
    let update = |(e, p): (IndicatorEmphasis, bool), name: String| IndicatorUpdate {
        accessible_name: Some(name),
        emphasis: emphasis.then_some(e),
        pulse: emphasis.then_some(p),
        ..Default::default()
    };
    if let Err(error) = registered
        .main
        .update(&update(look.0, tooltip.clone()))
        .await
    {
        tracing::debug!(%error, "Indicator update failed");
    }
    if let Some(dictation) = &registered.dictation {
        let title = crate::kitt::i18n::tr(view.language, view.dictating.title()).to_owned();
        if let Err(error) = dictation.update(&update(look.1, title)).await {
            tracing::debug!(%error, "Indicator update failed");
        }
    }
    registered.look = look;
    registered.tooltip = tooltip;
}

async fn indicators(
    mut sessions: watch::Receiver<Option<Session>>,
    mut view: watch::Receiver<View>,
    tx: Sender<Action>,
    active: watch::Sender<bool>,
) {
    loop {
        let Some(session) = sessions
            .wait_for(|s| {
                s.as_ref()
                    .is_some_and(|s| s.allowed(&Capability::PanelIndicators))
            })
            .await
            .ok()
            .and_then(|s| s.clone())
        else {
            return;
        };
        // Subscribe before registering so that no click is missed.
        let Ok(mut events) = session.client.events().await else {
            tokio::time::sleep(Duration::from_secs(5)).await;
            continue;
        };
        let current = view.borrow_and_update().clone();
        let mut registered = match register(&session, &current).await {
            Ok(registered) => registered,
            Err(error) => {
                tracing::warn!(%error, "GnomeKit refused Kitt's indicator; using the fallback");
                // Wait for the next change (a new grant or a provider restart).
                if sessions.changed().await.is_err() {
                    return;
                }
                continue;
            }
        };
        tracing::info!("Kitt's icons are in the top bar through GnomeKit");
        active.send_replace(true);
        let main_id = registered.main.id().clone();
        let dictation_id = registered.dictation.as_ref().map(|d| d.id().clone());
        loop {
            tokio::select! {
                changed = sessions.changed() => {
                    let keep = changed.is_ok() && sessions.borrow().as_ref().is_some_and(|s| {
                        s.instance == session.instance && s.allowed(&Capability::PanelIndicators)
                    });
                    if !keep {
                        break;
                    }
                }
                changed = view.changed() => {
                    if changed.is_err() {
                        break;
                    }
                    let current = view.borrow_and_update().clone();
                    if current.language != registered.language
                        || crate::i18n::current() != registered.lang
                    {
                        // Menu labels are fixed at registration: register again.
                        break;
                    }
                    refresh_look(&session, &mut registered, &current).await;
                }
                event = events.next() => match event {
                    Some(event) => handle(&session, event, &main_id, dictation_id.as_ref(), &tx).await,
                    None => break,
                },
            }
        }
        active.send_replace(false);
        let _ = registered.main.remove().await;
        if let Some(dictation) = registered.dictation {
            let _ = dictation.remove().await;
        }
    }
}

async fn handle(
    session: &Session,
    event: Event,
    main: &IndicatorId,
    dictation: Option<&IndicatorId>,
    tx: &Sender<Action>,
) {
    let send = |action| {
        let _ = tx.try_send(action);
    };
    match event {
        Event::Click(click) if &click.indicator == main => send(Action::PrimaryClick),
        Event::Click(click) if Some(&click.indicator) == dictation => send(Action::Dictate),
        Event::IndicatorAction {
            indicator,
            action,
            interaction,
        } => {
            let is_main = &indicator == main;
            if action == "middle" && is_main {
                send(Action::Leer);
                return;
            }
            let Some(index) = action
                .strip_prefix("menu:")
                .and_then(|n| n.parse::<usize>().ok())
            else {
                return;
            };
            let id = if is_main {
                MENU.get(index).map(|(id, _)| *id)
            } else if Some(&indicator) == dictation {
                DICTATION_MENU.get(index).map(|(id, _)| *id)
            } else {
                None
            };
            let Some(id) = id else { return };
            match id {
                "widget" | "dictado" => {
                    let dictation_card = id == "dictado";
                    if let Some(interaction) = interaction {
                        reserve_popup(session, interaction, dictation_card).await;
                    }
                    send(if dictation_card {
                        Action::DictationOptions
                    } else {
                        Action::Popup
                    });
                }
                other => {
                    if let Some(action) = crate::kitt::tray::menu_action(other) {
                        send(action);
                    }
                }
            }
        }
        Event::DismissRequested(window) => {
            let current = POPUP_WINDOW
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take();
            match current {
                Some((ours, dictation_card)) if ours == window => send(if dictation_card {
                    Action::DismissDictationPopup
                } else {
                    Action::DismissPopup
                }),
                other => *POPUP_WINDOW.lock().unwrap_or_else(|e| e.into_inner()) = other,
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Widget below the indicator

struct PendingPopup {
    placement: Placement,
    dictation: bool,
    at: Instant,
}
static POPUP: Mutex<Option<PendingPopup>> = Mutex::new(None);
static POPUP_WINDOW: Mutex<Option<(WindowRef, bool)>> = Mutex::new(None);

async fn reserve_popup(session: &Session, interaction: gnomekit::Interaction, dictation: bool) {
    if !session.allowed(&Capability::WindowsOwn) {
        return;
    }
    let options = PlacementOptions {
        timeout: Some(PLACEMENT_TIMEOUT),
        effects: no_effects(&session.features),
        ..Default::default()
    };
    match session
        .client
        .prepare_popup(interaction, &options, session.has("dismiss-outside"))
        .await
    {
        Ok(placement) => {
            let old = POPUP
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .replace(PendingPopup {
                    placement,
                    dictation,
                    at: Instant::now(),
                });
            if let Some(old) = old {
                let _ = old.placement.canceller().cancel().await;
            }
        }
        Err(error) => tracing::warn!(%error, "GnomeKit did not reserve the widget's place"),
    }
}

/// The placement reserved for the widget that is about to open, if the user opened
/// it from GnomeKit's menu a moment ago. The widget opens its window right after.
pub fn take_popup(dictation: bool) -> Option<Placement> {
    let mut slot = POPUP.lock().unwrap_or_else(|e| e.into_inner());
    let pending = slot.take()?;
    (pending.dictation == dictation && pending.at.elapsed() < PLACEMENT_TIMEOUT)
        .then_some(pending.placement)
}
/// Ends a reservation that no window will use (the widget was closed instead).
pub fn cancel_popup(runtime: &tokio::runtime::Handle) {
    let pending = POPUP.lock().unwrap_or_else(|e| e.into_inner()).take();
    POPUP_WINDOW
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    if let Some(pending) = pending {
        let canceller = pending.placement.canceller();
        runtime.spawn(async move {
            let _ = canceller.cancel().await;
        });
    }
}
/// Waits for the widget's placement and remembers its window for outside dismissal.
pub async fn popup_placed(placement: Placement, dictation: bool) -> bool {
    match placement.finished().await {
        Ok(result) if result.outcome.is_placed() => {
            if let Some(window) = result.window {
                *POPUP_WINDOW.lock().unwrap_or_else(|e| e.into_inner()) = Some((window, dictation));
            }
            true
        }
        Ok(result) => {
            tracing::warn!(outcome = %result.outcome, "Widget not placed by GnomeKit");
            false
        }
        Err(error) => {
            tracing::warn!(%error, "Widget placement failed");
            false
        }
    }
}

// ---------------------------------------------------------------------------
// Reading HUD

/// Reserves the place of the reading HUD before its window is created: anchored at
/// the top or bottom of the work area, above other windows, on every workspace when
/// the provider can, without taking focus and without open or close animations.
pub async fn prepare_hud(
    session: Session,
    position: crate::kitt::settings::IndicatorPosition,
    monitor: crate::kitt::settings::IndicatorMonitor,
) -> Result<Placement> {
    use crate::kitt::settings::IndicatorPosition;
    let anchor = match position {
        // Junto al cursor solo si GnomeKit lo permite; si no, arriba como antes.
        IndicatorPosition::Cursor if session.allowed(&Capability::WindowsPointerAnchor) => {
            HudAnchor::Pointer
        }
        IndicatorPosition::Bottom => HudAnchor::Bottom,
        _ => HudAnchor::Top,
    };
    let monitor = match monitor {
        crate::kitt::settings::IndicatorMonitor::Active => None,
        // The monitor may have been unplugged since the setting was saved.
        crate::kitt::settings::IndicatorMonitor::Index(index) => session
            .client
            .list_monitors()
            .await
            .ok()
            .filter(|monitors| monitors.iter().any(|m| m.index == index))
            .map(|_| index),
    };
    let options = hud_options(&session.features, anchor, monitor);
    Ok(session.client.prepare_overlay(&options).await?)
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum HudAnchor {
    Top,
    Bottom,
    Pointer,
}
fn hud_options(features: &Features, anchor: HudAnchor, monitor: Option<u32>) -> OverlayOptions {
    let pointer = anchor == HudAnchor::Pointer;
    OverlayOptions {
        anchor: Some(
            match anchor {
                HudAnchor::Top => "top",
                HudAnchor::Bottom => "bottom",
                HudAnchor::Pointer => "pointer",
            }
            .into(),
        ),
        // El ancla al cursor no admite monitor: va donde esté el puntero.
        monitor: monitor.filter(|_| !pointer),
        x: if pointer { 16 } else { 0 },
        y: if pointer { 20 } else { 0 },
        margin: 0,
        above: true,
        all_workspaces: features.has("overlay-all-workspaces"),
        timeout: Some(PLACEMENT_TIMEOUT),
        effects: no_effects(features),
        focus: features.has("overlay-no-focus").then_some(false),
        ..Default::default()
    }
}
/// Waits for the HUD's placement; `false` means the window was not placed.
pub async fn hud_placed(placement: Placement) -> bool {
    match placement.finished().await {
        Ok(result) if result.outcome.is_placed() => true,
        Ok(result) => {
            tracing::warn!(outcome = %result.outcome, "HUD not placed by GnomeKit");
            false
        }
        Err(error) => {
            tracing::warn!(%error, "HUD placement failed");
            false
        }
    }
}
/// Monitors for the HUD settings, refreshed when they change.
pub async fn watch_monitors(
    tx: async_channel::Sender<Vec<crate::kitt::shell_bridge::Monitor>>,
) -> Result<()> {
    let session = with(&Capability::WindowsOverlay).context("GnomeKit overlay not allowed")?;
    let mut events = session.client.events().await?;
    loop {
        let monitors = session.client.list_monitors().await?;
        let list = monitors
            .into_iter()
            .map(|m| crate::kitt::shell_bridge::Monitor {
                index: m.index,
                width: m.width,
                height: m.height,
                primary: m.primary,
            })
            .collect();
        if tx.send(list).await.is_err() {
            return Ok(());
        }
        loop {
            match events.next().await {
                Some(Event::MonitorsChanged) => break,
                Some(Event::ProviderChanged { .. }) | None => {
                    anyhow::bail!("GnomeKit stopped")
                }
                Some(_) => {}
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Dictation target

/// Comprobación del foco para el dictado. GnomeKit recuerda qué ventana tenía el foco,
/// sin leer su título; Shell Bridge escribe el texto y hace su propia comprobación.
pub enum FocusCheck {
    /// Sin GnomeKit (o sin su permiso): solo comprueba Shell Bridge.
    Legacy,
    Snapshot(Client, FocusToken),
}
impl FocusCheck {
    /// Toma el foco actual. Sin permiso, o si GnomeKit tarda, queda en `Legacy`.
    pub async fn capture() -> Self {
        async {
            let session = with(&Capability::WindowsFocused)?;
            let token =
                tokio::time::timeout(Duration::from_millis(250), session.client.capture_focus())
                    .await
                    .ok()?
                    .ok()??;
            Some(Self::Snapshot(session.client, token))
        }
        .await
        .unwrap_or(Self::Legacy)
    }
    /// Si la misma ventana conserva el foco. Un reinicio o una revocación de GnomeKit
    /// no lo impide: Shell Bridge sigue comprobando la ventana.
    pub async fn matches(self) -> bool {
        let Self::Snapshot(client, token) = self else {
            return true;
        };
        match tokio::time::timeout(Duration::from_millis(250), client.check_focus(token)).await {
            Ok(Ok(same)) => same,
            Ok(Err(error)) => {
                tracing::debug!(%error, "GnomeKit focus check unavailable");
                true
            }
            Err(_) => {
                tracing::debug!("GnomeKit focus check timed out");
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indicator_states_avoid_red() {
        use crate::kitt::dictation::Capture;
        let mut view = View::new(&crate::kitt::tts::Status::Hablando, true, false);
        assert_eq!(main_look(&view), (IndicatorEmphasis::Success, true));
        view.state = "en pausa";
        assert_eq!(main_look(&view), (IndicatorEmphasis::Warning, false));
        view.state = "listo";
        assert_eq!(main_look(&view), (IndicatorEmphasis::None, false));
        view.dictating = Capture::Recording;
        assert_eq!(dictation_look(&view), (IndicatorEmphasis::Accent, true));
        view.dictating = Capture::Loading(false);
        assert_eq!(dictation_look(&view).0, IndicatorEmphasis::Warning);
    }

    #[test]
    fn every_menu_entry_has_an_action() {
        for (id, key) in MENU.into_iter().chain(DICTATION_MENU) {
            assert!(
                matches!(id, "widget" | "dictado") || crate::kitt::tray::menu_action(id).is_some(),
                "{id}"
            );
            for lang in crate::i18n::Lang::ALL {
                assert_ne!(crate::i18n::t_in(lang, key), key, "{key} sin traducir");
            }
        }
    }

    #[test]
    fn partial_revocation_keeps_other_groups() {
        let mut status: StatusMap = WANTED
            .iter()
            .map(|c| (c.clone(), Status::Allowed))
            .collect();
        let revoked: StatusMap = [(Capability::ShellOsd, Status::Denied)]
            .into_iter()
            .collect();
        assert!(apply(&mut status, revoked.clone()));
        assert_eq!(status.get(&Capability::ShellOsd), Some(&Status::Denied));
        assert_eq!(
            status.get(&Capability::PanelIndicators),
            Some(&Status::Allowed)
        );
        assert_eq!(
            status.get(&Capability::WindowsOverlay),
            Some(&Status::Allowed)
        );
        // The same change again is not news.
        assert!(!apply(&mut status, revoked));
    }

    #[test]
    fn access_summarises_each_group() {
        let with =
            |pairs: &[(Capability, Status)]| -> StatusMap { pairs.iter().cloned().collect() };
        assert_eq!(access_of(&StatusMap::new()), Access::Absent);
        let undecided = with(&[
            (Capability::PanelIndicators, Status::Undecided),
            (Capability::ShellOsd, Status::Undecided),
        ]);
        assert_eq!(access_of(&undecided), Access::Undecided);
        let partial = with(&[
            (Capability::PanelIndicators, Status::Allowed),
            (Capability::ShellOsd, Status::Denied),
        ]);
        assert_eq!(access_of(&partial), Access::Limited);
        let mixed = with(&[
            (Capability::PanelIndicators, Status::Allowed),
            (Capability::ShellOsd, Status::Undecided),
        ]);
        assert_eq!(access_of(&mixed), Access::Partial);
        let allowed = with(&[
            (Capability::PanelIndicators, Status::Allowed),
            (Capability::ShellOsd, Status::Allowed),
        ]);
        assert_eq!(access_of(&allowed), Access::Allowed);
        assert!(Access::Partial.can_ask() && !Access::Limited.can_ask());
    }

    #[test]
    fn hud_options_follow_the_provider() {
        let old = hud_options(&Features::default(), HudAnchor::Top, None);
        assert_eq!(old.anchor.as_deref(), Some("top"));
        assert!(!old.all_workspaces);
        assert_eq!(old.focus, None);
        assert_eq!(old.effects.open, None);
        let new = hud_options(
            &Features::new(
                [
                    "overlay-all-workspaces",
                    "overlay-no-focus",
                    "window-effects",
                ]
                .map(String::from),
            ),
            HudAnchor::Bottom,
            Some(1),
        );
        assert_eq!(new.anchor.as_deref(), Some("bottom"));
        assert_eq!(new.monitor, Some(1));
        assert!(new.all_workspaces && new.above);
        assert_eq!(new.focus, Some(false));
        assert_eq!(
            (new.effects.open, new.effects.close),
            (Some(false), Some(false))
        );
        let pointer = hud_options(&Features::default(), HudAnchor::Pointer, Some(1));
        assert_eq!(pointer.anchor.as_deref(), Some("pointer"));
        assert_eq!((pointer.monitor, pointer.x, pointer.y), (None, 16, 20));
    }
}
