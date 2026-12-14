// Basado en Hex (https://github.com/anomalyco/hex, licencia MIT).
use anyhow::Result;
use std::time::Duration;
const TIMEOUT: Duration = Duration::from_millis(250);
const PATH: &str = "/org/mpris/MediaPlayer2";
const IFACE: &str = "org.mpris.MediaPlayer2.Player";

trait Client {
    async fn players(&self) -> Result<Vec<String>>;
    async fn status(&self, name: &str) -> Result<String>;
    async fn call(&self, name: &str, method: &str) -> Result<()>;
}
struct Bus(zbus::Connection);
impl Client for Bus {
    async fn players(&self) -> Result<Vec<String>> {
        let p = zbus::fdo::DBusProxy::new(&self.0).await?;
        Ok(tokio::time::timeout(TIMEOUT, p.list_names())
            .await??
            .into_iter()
            .map(|n| n.to_string())
            .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
            .collect())
    }
    async fn status(&self, name: &str) -> Result<String> {
        Ok(tokio::time::timeout(TIMEOUT, async {
            zbus::Proxy::new(&self.0, name, PATH, IFACE)
                .await?
                .get_property::<String>("PlaybackStatus")
                .await
        })
        .await??)
    }
    async fn call(&self, name: &str, method: &str) -> Result<()> {
        tokio::time::timeout(TIMEOUT, async {
            zbus::Proxy::new(&self.0, name, PATH, IFACE)
                .await?
                .call::<_, _, ()>(method, &())
                .await
        })
        .await??;
        Ok(())
    }
}
async fn pause(client: &impl Client) -> Vec<String> {
    let mut paused = Vec::new();
    match client.players().await {
        Ok(players) => {
            for name in players {
                if client.status(&name).await.is_ok_and(|s| s == "Playing") {
                    match client.call(&name, "Pause").await {
                        Ok(()) => paused.push(name),
                        Err(error) => tracing::debug!(%error, "No se pudo pausar un reproductor"),
                    }
                }
            }
        }
        Err(error) => tracing::debug!(%error, "No se pudieron consultar los reproductores"),
    }
    paused
}
async fn resume(client: &impl Client, paused: &mut Vec<String>) {
    for name in paused.drain(..) {
        // Si el usuario lo arrancó o detuvo por su cuenta, no cambiamos ese estado.
        if client.status(&name).await.is_ok_and(|s| s == "Paused")
            && let Err(error) = client.call(&name, "Play").await
        {
            tracing::debug!(%error, "No se pudo reanudar un reproductor");
        }
    }
}

async fn serve(client: &impl Client, mut changes: tokio::sync::watch::Receiver<bool>) {
    let mut held = false;
    let mut paused = Vec::new();
    loop {
        let active = *changes.borrow_and_update();
        if active && !held {
            paused = pause(client).await;
            held = true;
        }
        if !active && held {
            // Una lectura que sustituye a otra cancela la restauración pendiente.
            tokio::select! {
                changed = changes.changed() => {
                    if changed.is_err() { break; }
                    continue;
                }
                _ = tokio::time::sleep(Duration::from_millis(300)) => {}
            }
            if !*changes.borrow() {
                resume(client, &mut paused).await;
                held = false;
            }
        }
        if changes.changed().await.is_err() {
            break;
        }
    }
    resume(client, &mut paused).await;
}

pub struct Media {
    sender: tokio::sync::watch::Sender<bool>,
    worker: Option<std::thread::JoinHandle<()>>,
}
impl Media {
    pub fn start() -> Result<Self> {
        let (sender, changes) = tokio::sync::watch::channel(false);
        let worker = std::thread::Builder::new()
            .name("medios-kitt".into())
            .spawn(move || {
                let result: Result<()> = (|| {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()?;
                    rt.block_on(async {
                        let bus =
                            Bus(tokio::time::timeout(TIMEOUT, zbus::Connection::session())
                                .await??);
                        serve(&bus, changes).await;
                        Ok(())
                    })
                })();
                if let Err(error) = result {
                    tracing::warn!(%error, "No se pudo controlar la reproducción de medios");
                }
            })?;
        Ok(Self {
            sender,
            worker: Some(worker),
        })
    }
    pub fn set(&self, active: bool) {
        self.sender.send_if_modified(|old| {
            let changed = *old != active;
            *old = active;
            changed
        });
    }
    pub fn shutdown(mut self) {
        drop(self.sender);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    struct Fake {
        states: RefCell<Vec<(&'static str, String)>>,
        calls: RefCell<Vec<(String, String)>>,
    }
    impl Client for Fake {
        async fn players(&self) -> Result<Vec<String>> {
            Ok(self
                .states
                .borrow()
                .iter()
                .map(|(n, _)| n.to_string())
                .collect())
        }
        async fn status(&self, name: &str) -> Result<String> {
            Ok(self
                .states
                .borrow()
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, s)| s.clone())
                .unwrap_or_default())
        }
        async fn call(&self, name: &str, method: &str) -> Result<()> {
            if name == "fallo" {
                anyhow::bail!("Reproductor desconectado");
            }
            self.calls.borrow_mut().push((name.into(), method.into()));
            for (n, s) in self.states.borrow_mut().iter_mut() {
                if *n == name {
                    *s = if method == "Pause" {
                        "Paused"
                    } else {
                        "Playing"
                    }
                    .into();
                }
            }
            Ok(())
        }
    }
    #[tokio::test]
    async fn sustitucion_y_pausa_no_reanudan_en_medio() {
        let fake = Fake {
            states: RefCell::new(vec![("suena", "Playing".into())]),
            calls: RefCell::default(),
        };
        let (sender, changes) = tokio::sync::watch::channel(true);
        let control = async {
            tokio::time::sleep(Duration::from_millis(10)).await;
            assert_eq!(fake.calls.borrow().len(), 1);
            // Se solicita restaurar y otra lectura empieza antes de la espera de cortesía.
            sender.send(false).unwrap();
            tokio::time::sleep(Duration::from_millis(30)).await;
            sender.send(true).unwrap();
            tokio::time::sleep(Duration::from_millis(350)).await;
            assert_eq!(fake.calls.borrow().len(), 1);
            // Seguir activo también representa una pausa de Kitt.
            sender.send(true).unwrap();
            assert_eq!(fake.calls.borrow().len(), 1);
            sender.send(false).unwrap();
            tokio::time::sleep(Duration::from_millis(350)).await;
            assert_eq!(fake.calls.borrow().len(), 2);
            drop(sender);
        };
        tokio::join!(serve(&fake, changes), control);
        assert_eq!(
            *fake.calls.borrow(),
            [
                ("suena".into(), "Pause".into()),
                ("suena".into(), "Play".into())
            ]
        );
    }
    #[tokio::test]
    async fn pausa_solo_playing_y_reanuda_solo_los_suyos() {
        let fake = Fake {
            states: RefCell::new(vec![
                ("suena", "Playing".into()),
                ("parado", "Stopped".into()),
                ("pausado", "Paused".into()),
                ("fallo", "Playing".into()),
            ]),
            calls: RefCell::default(),
        };
        let mut paused = pause(&fake).await;
        assert_eq!(paused, ["suena"]);
        resume(&fake, &mut paused).await;
        resume(&fake, &mut paused).await;
        assert_eq!(
            *fake.calls.borrow(),
            [
                ("suena".into(), "Pause".into()),
                ("suena".into(), "Play".into())
            ]
        );
    }
}
