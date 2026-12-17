//! Consulta puntual del foco. Solo se acepta la respuesta del dueño de org.kde.KWin.
use std::{io::Write, time::Duration};
use tokio::{sync::oneshot, time::timeout};
use zbus::{Connection, Proxy};

struct Reply {
    owner: String,
    send: Option<oneshot::Sender<String>>,
}
#[zbus::interface(name = "dev.kitt.Focus")]
impl Reply {
    fn report(&mut self, id: String, #[zbus(header)] header: zbus::message::Header<'_>) {
        if header.sender().is_some_and(|s| s.as_str() == self.owner)
            && let Some(send) = self.send.take()
        {
            let _ = send.send(id);
        }
    }
}
pub async fn active() -> Option<String> {
    timeout(Duration::from_secs(2), query())
        .await
        .ok()?
        .ok()
        .filter(|id| !id.is_empty())
}
async fn query() -> anyhow::Result<String> {
    let bus = Connection::session().await?;
    let owner = zbus::fdo::DBusProxy::new(&bus)
        .await?
        .get_name_owner("org.kde.KWin".try_into()?)
        .await?
        .to_string();
    let (send, recv) = oneshot::channel();
    bus.object_server()
        .at(
            "/dev/kitt/Focus",
            Reply {
                owner: owner.clone(),
                send: Some(send),
            },
        )
        .await?;
    let mut file = tempfile::Builder::new()
        .prefix("kitt-focus-")
        .suffix(".js")
        .tempfile()?;
    let dest = bus
        .unique_name()
        .ok_or_else(|| anyhow::anyhow!("Sin nombre D-Bus"))?;
    writeln!(
        file,
        r#"const win = workspace.activeWindow;
callDBus("{dest}", "/dev/kitt/Focus", "dev.kitt.Focus", "Report", win && win.internalId ? String(win.internalId) : "");"#
    )?;
    let name = file.path().to_string_lossy().into_owned();
    let scripting =
        Proxy::new(&bus, owner.as_str(), "/Scripting", "org.kde.kwin.Scripting").await?;
    let id: i32 = scripting.call("loadScript", &(&name, &name)).await?;
    anyhow::ensure!(id >= 0, "KWin rechazó el script");
    let result = timeout(Duration::from_millis(650), async {
        let script = Proxy::new(
            &bus,
            owner.as_str(),
            format!("/Scripting/Script{id}"),
            "org.kde.kwin.Script",
        )
        .await?;
        let (): () = script.call("run", &()).await?;
        Ok::<_, anyhow::Error>(recv.await?)
    })
    .await;
    let _: zbus::Result<bool> = scripting.call("unloadScript", &(&name,)).await;
    result?
}
