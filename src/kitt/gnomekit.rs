//! Optional GnomeKit1 backend. All handles belong to one session connection.
use super::bridge::{UiEvent, UiHandle};
use anyhow::{Context, Result, bail, ensure};
use futures_util::StreamExt;
use std::{collections::HashMap, time::Duration};
use tokio::sync::oneshot;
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
pub type WindowCreated = oneshot::Sender<bool>;
pub type Reservation = oneshot::Sender<WindowCreated>;
pub type Open = oneshot::Sender<Reservation>;

pub fn start(ui: UiHandle) -> Option<tokio::task::JoinHandle<()>> {
    if std::env::var("KITT_GNOMEKIT").as_deref() != Ok("1")
        || std::env::var("XDG_SESSION_TYPE").as_deref() != Ok("wayland")
    {
        return None;
    }
    Some(tokio::spawn(async move {
        if let Err(error) = run(ui).await {
            tracing::warn!(%error, "GnomeKit unavailable, restoring the standard tray");
        }
    }))
}

async fn run(ui: UiHandle) -> Result<()> {
    let bus = zbus::connection::Builder::session()?
        .method_timeout(Duration::from_secs(5))
        .build()
        .await?;
    monitor(bus, ui).await
}

async fn monitor(bus: Connection, ui: UiHandle) -> Result<()> {
    let dbus = DBusProxy::new(&bus).await?;
    let mut changes = dbus
        .receive_name_owner_changed_with_args(&[(0, NAME)])
        .await?;
    let owner = dbus.get_name_owner(NAME.try_into()?).await?;
    tokio::select! {
        _ = changes.next() => bail!("GnomeKit provider changed"),
        result = serve(&bus, owner.as_str(), ui) => result,
    }
}

async fn serve(bus: &Connection, owner: &str, ui: UiHandle) -> Result<()> {
    let desktop = Proxy::new(bus, owner, PATH, "dev.wfelipe.GnomeKit1.Desktop").await?;
    let permissions = Proxy::new(bus, owner, PATH, "dev.wfelipe.GnomeKit1.Permissions").await?;
    let panel = Proxy::new(bus, owner, PATH, "dev.wfelipe.GnomeKit1.Indicators").await?;
    let windows = Proxy::new(bus, owner, PATH, "dev.wfelipe.GnomeKit1.Windows").await?;
    let mut info: HashMap<String, OwnedValue> = desktop.call("GetCapabilities", &()).await?;
    let caps = Vec::<String>::try_from(
        info.remove("capabilities")
            .context("Missing capabilities")?,
    )?;
    ensure!(
        CAPS.iter().all(|c| caps.iter().any(|v| v == c)),
        "Unsupported GnomeKit capabilities"
    );
    let mut changed = permissions.receive_signal("Changed").await?;
    let status: Status = permissions.call("GetStatus", &(CAPS,)).await?;
    ensure!(
        CAPS.iter().all(|c| matches!(
            status.get(*c).map(String::as_str),
            Some("allowed" | "undecided")
        )),
        "Permission denied"
    );
    if status.values().any(|v| v == "undecided") {
        let mut answers = permissions.receive_signal("RequestFinished").await?;
        let _: () = permissions
            .call("Request", &("kitt", CAPS, Options::new()))
            .await?;
        let answer = tokio::time::timeout(Duration::from_secs(90), answers.next())
            .await?
            .context("Consent interrupted")?;
        let (token, _, status): (String, String, Status) = answer.body().deserialize()?;
        ensure!(
            token == "kitt"
                && CAPS
                    .iter()
                    .all(|c| status.get(*c).is_some_and(|v| v == "allowed")),
            "Consent not granted"
        );
    }
    super::tray::install_symbolic().await?;
    let mut finished = windows.receive_signal("PlacementFinished").await?;
    let mut clicks = panel.receive_signal("Clicked").await?;
    let mut handles = Vec::new();
    for (name, icon, label) in [
        ("reader", "kitt-symbolic", "Kitt"),
        (
            "dictation",
            "audio-input-microphone-symbolic",
            "Kitt Dictation",
        ),
    ] {
        let props = Options::from([
            ("icon-name", Value::from(icon)),
            ("accessible-name", Value::from(label)),
        ]);
        let handle: String = panel.call("Register", &(name, props)).await?;
        handles.push(handle);
    }
    tracing::info!("GnomeKit indicators registered");
    loop {
        tokio::select! {
            msg = finished.next() => {
                let (_, outcome, _): (String, String, String) =
                    msg.context("Placement stream disconnected")?.body().deserialize()?;
                match outcome.as_str() {
                    "placed" | "adjusted" => tracing::debug!(%outcome, "GnomeKit placement"),
                    "timeout" => bail!("GnomeKit placement timed out. Check window ownership and bus pidfd support"),
                    _ => tracing::warn!(%outcome, "GnomeKit could not place the widget"),
                }
            }
            msg = changed.next() => {
                let status: Status = msg.context("Permissions disconnected")?.body().deserialize()?;
                ensure!(!CAPS.iter().any(|c|status.get(*c).is_some_and(|s| s!="allowed")), "Permission revoked");
            }
            msg = clicks.next() => {
                let (handle,button,interaction): (String,u32,String) = msg.context("Panel disconnected")?.body().deserialize()?;
                if button==1 && handles.contains(&handle) {
                    open(&ui,&windows,handle==handles[1],interaction).await?;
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
) -> Result<()> {
    let (request, ready) = oneshot::channel();
    ui.send(UiEvent::PanelClick(dictation, request));
    let Ok(Ok(proceed)) = tokio::time::timeout(Duration::from_secs(1), ready).await else {
        return Ok(());
    };
    let placement: String = windows
        .call("PrepareBelowIndicator", &(interaction, Options::new()))
        .await?;
    let (ack, opened) = oneshot::channel();
    if proceed.send(ack).is_err()
        || !matches!(
            tokio::time::timeout(Duration::from_secs(2), opened).await,
            Ok(Ok(true))
        )
    {
        let _: () = windows.call("CancelPlacement", &(placement,)).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let denied =
            tokio::time::timeout(Duration::from_secs(3), run(UiHandle::channel().0)).await?;
        assert_eq!(denied.unwrap_err().to_string(), "Consent not granted");
        let _: () = mock.call("SetConsentAnswer", &("allow",)).await?;
        let (ui, events) = UiHandle::channel();
        let client = Connection::session().await?;
        let sender = client.unique_name().unwrap().to_string();
        let task = tokio::spawn(monitor(client, ui));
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
            ack.send(true).unwrap();
            let (_, y, held): (i32, i32, bool) = mock.call("GetWindow", &(id,)).await?;
            assert!(!held && y > 0);
        }
        let _: () = mock.call("Revoke", &(sender, "windows.own")).await?;
        let revoked = tokio::time::timeout(Duration::from_secs(3), task).await??;
        assert_eq!(revoked.unwrap_err().to_string(), "Permission revoked");
        Ok(())
    }
}
