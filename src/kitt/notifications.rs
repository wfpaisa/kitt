use std::sync::atomic::{AtomicU32, Ordering};
static ID: AtomicU32 = AtomicU32::new(0);
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static SEQUENCE: AtomicU32 = AtomicU32::new(0);
pub fn voice(name: String, language: crate::kitt::i18n::Language) {
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed) + 1;
    tokio::spawn(async move {
        let _serial = SERIAL.lock().await;
        let result: anyhow::Result<()> = async {
            let connection = zbus::Connection::session().await?;
            let proxy = zbus::Proxy::new(
                &connection,
                "org.freedesktop.Notifications",
                "/org/freedesktop/Notifications",
                "org.freedesktop.Notifications",
            )
            .await?;
            if sequence != SEQUENCE.load(Ordering::Relaxed) {
                return Ok(());
            }
            let id: u32 = proxy
                .call(
                    "Notify",
                    &(
                        "Kitt",
                        ID.load(Ordering::Relaxed),
                        "",
                        format!("{}: {name}", crate::kitt::i18n::tr(language, "Voz")),
                        "",
                        Vec::<String>::new(),
                        std::collections::HashMap::<String, zbus::zvariant::Value<'_>>::new(),
                        2000i32,
                    ),
                )
                .await?;
            ID.store(id, Ordering::Relaxed);
            Ok(())
        }
        .await;
        if let Err(error) = result {
            tracing::warn!(%error, "No se pudo mostrar el nombre de la voz");
        }
    });
}
