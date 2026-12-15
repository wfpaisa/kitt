use super::bridge::{UiEvent, UiHandle};
// Basado en Hex (https://github.com/anomalyco/hex, licencia MIT).
pub use crate::identity::APP_ID;
use anyhow::{Context, Result, bail};
use futures_util::StreamExt;
use std::{collections::HashMap, time::Duration};
use zbus::{
    Connection, MatchRule, MessageStream, message,
    zvariant::{OwnedObjectPath, OwnedValue, Value},
};
const DEST: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const IFACE: &str = "org.freedesktop.portal.GlobalShortcuts";
type Results = HashMap<String, OwnedValue>;

pub async fn run(
    shared: crate::kitt::settings::Shared,
    tx: tokio::sync::mpsc::Sender<crate::kitt::service::Command>,
    handle: UiHandle,
) {
    let mut changes = shared.subscribe();
    let mut recording = shared.recording.subscribe();
    let mut previous = None;
    loop {
        {
            let mut state = shared.portal.lock().unwrap_or_else(|e| e.into_inner());
            if state.granted.is_some() {
                previous = state.granted.take();
            }
            state.retained = false;
            state.next_granted = None;
            state.error = None;
        }
        handle.send(UiEvent::Refresh);
        // Mientras se graba no hay sesión: GNOME no captura las teclas y llegan a la ventana.
        while *recording.borrow_and_update() {
            tokio::select! {
                result = recording.changed() => if result.is_err() { return; },
                // Si la ventana se cierra a medias, los atajos no quedan sueltos para siempre.
                () = tokio::time::sleep(Duration::from_secs(60)) => break,
            }
        }
        let mut trigger = shared.get().shortcut;
        let mut next_trigger = shared.get().next_voice_shortcut;
        let dictation = shared.get().dictation_shortcut;
        if let Err(error) =
            store_in_gnome(&trigger, &next_trigger, &dictation, shared.get().language)
        {
            tracing::warn!(%error, "No se pudieron guardar los atajos en GNOME");
            handle.send(UiEvent::ShortcutError(error.to_string()));
        }
        let binding = bind(
            trigger.clone(),
            tx.clone(),
            &shared,
            &handle,
            previous.clone(),
        );
        tokio::pin!(binding);
        let result = loop {
            tokio::select! {
                result = &mut binding => break Some(result),
                result = recording.changed() => {
                    if result.is_err() { return; }
                    if *recording.borrow_and_update() { break None; }
                }
                result = changes.changed() => {
                    if result.is_err() { return; }
                    let changed = { let s = changes.borrow_and_update(); s.shortcut != trigger || s.next_voice_shortcut != next_trigger || s.dictation_shortcut != dictation };
                    if changed {
                        let settings = shared.get();
                        let portal = shared.portal.lock().unwrap_or_else(|e| e.into_inner()).clone();
                        // Guardar la respuesta del portal no debe volver a registrar la sesión.
                        let matches = settings.dictation_shortcut == dictation && portal.granted.as_deref().is_some_and(|g| normalize_trigger(g) == settings.shortcut)
                            && portal.next_granted.as_deref().is_none_or(|g| normalize_trigger(g) == settings.next_voice_shortcut);
                        if matches { trigger = settings.shortcut; next_trigger = settings.next_voice_shortcut; }
                        else { break None; }
                    }
                }
            }
        };
        if let Some(result) = result {
            if let Err(error) = result {
                let mut state = shared.portal.lock().unwrap_or_else(|e| e.into_inner());
                previous = state.granted.take().or(previous);
                state.retained = false;
                drop(state);
                tracing::warn!(error = %format!("{error:#}"), "Sin atajo global; asigna `kitt leer` a un atajo de GNOME");
                shared
                    .portal
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .error = Some(format!("{error:#}"));
                handle.send(UiEvent::ShortcutError(format!("{error:#}")));
                handle.send(UiEvent::Refresh);
            }
            loop {
                if changes.changed().await.is_err() {
                    return;
                }
                let changed = {
                    let s = changes.borrow_and_update();
                    s.shortcut != trigger
                        || s.next_voice_shortcut != next_trigger
                        || s.dictation_shortcut != dictation
                };
                if changed {
                    break;
                }
            }
        }
    }
}

// Cerrar también al cancelar BindShortcuts evita acumular sesiones y activaciones duplicadas.
struct Session {
    connection: Connection,
    path: OwnedObjectPath,
}
impl Drop for Session {
    fn drop(&mut self) {
        let connection = self.connection.clone();
        let path = self.path.clone();
        tokio::spawn(async move {
            let close = async {
                let proxy =
                    zbus::Proxy::new(&connection, DEST, path, "org.freedesktop.portal.Session")
                        .await?;
                proxy.call::<_, _, ()>("Close", &()).await
            };
            let _ = tokio::time::timeout(Duration::from_millis(500), close).await;
        });
    }
}
fn publish(
    shared: &crate::kitt::settings::Shared,
    description: String,
    retained: bool,
    handle: &UiHandle,
) {
    let mut state = shared.portal.lock().unwrap_or_else(|e| e.into_inner());
    state.retained = retained;
    state.granted = Some(description);
    state.error = None;
    drop(state);
    if let Err(error) = sync_granted(shared) {
        tracing::warn!(%error, "No se pudieron guardar los atajos concedidos por el escritorio");
        handle.send(UiEvent::SaveError(error.to_string()));
    }
    handle.send(UiEvent::Refresh);
}
/// Convierte la descripción del escritorio al formato que se guarda y solicita al portal.
pub fn normalize_trigger(description: &str) -> String {
    let description = description.trim().trim_start_matches("Press ").trim();
    let parts = description.replace('<', "").replace('>', "+");
    let mut trigger = String::new();
    for part in parts.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part {
            "Ctrl" | "Control" => trigger.push_str("<Control>"),
            "Alt" => trigger.push_str("<Alt>"),
            "Shift" => trigger.push_str("<Shift>"),
            "Super" => trigger.push_str("<Super>"),
            "Space" => trigger.push_str("space"),
            "Enter" => trigger.push_str("Return"),
            part if part.chars().count() == 1 => trigger.push_str(&part.to_lowercase()),
            part => trigger.push_str(part),
        }
    }
    trigger
}
fn sync_granted(shared: &crate::kitt::settings::Shared) -> Result<()> {
    let portal = shared
        .portal
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let current = shared.get();
    let shortcut = portal
        .granted
        .as_deref()
        .map(normalize_trigger)
        .unwrap_or(current.shortcut.clone());
    let next = portal
        .next_granted
        .as_deref()
        .map(normalize_trigger)
        .unwrap_or(current.next_voice_shortcut.clone());
    if (shortcut.as_str(), next.as_str())
        != (
            current.shortcut.as_str(),
            current.next_voice_shortcut.as_str(),
        )
    {
        shared.update(|s| {
            s.shortcut = shortcut;
            s.next_voice_shortcut = next;
        })?;
    }
    Ok(())
}
fn granted(result: &mut Results) -> Result<String> {
    let shortcuts = Vec::<(String, Results)>::try_from(
        result
            .remove("shortcuts")
            .context("El portal no devolvió los atajos concedidos")?,
    )?;
    Ok(shortcuts
        .iter()
        .find(|(id, _)| id == "leer")
        .and_then(|(_, props)| props.get("trigger_description"))
        .and_then(|v| <&str>::try_from(v).ok())
        .map(str::to_owned)
        .unwrap_or_default())
}
async fn response(stream: &mut MessageStream, path: &OwnedObjectPath) -> Result<Results> {
    tokio::time::timeout(Duration::from_secs(30 * 60), async {
        while let Some(message) = stream.next().await {
            let message = message?;
            if message.header().path() == Some(path) {
                let (code, results): (u32, Results) = message.body().deserialize()?;
                if code != 0 {
                    bail!("El portal rechazó la solicitud (código {code})");
                }
                return Ok(results);
            }
        }
        bail!("Se cerró la conexión con el portal")
    })
    .await
    .context("El portal no respondió")?
}
async fn bind(
    trigger: String,
    tx: tokio::sync::mpsc::Sender<crate::kitt::service::Command>,
    shared: &crate::kitt::settings::Shared,
    handle: &UiHandle,
    previous: Option<String>,
) -> Result<()> {
    let connection = Connection::session()
        .await
        .context("No se pudo conectar con D-Bus")?;
    let proxy = zbus::Proxy::new(&connection, DEST, PATH, IFACE).await?;
    // Se suscribe antes de las llamadas para no perder respuestas inmediatas.
    let rule = MatchRule::builder()
        .msg_type(message::Type::Signal)
        .sender(DEST)?
        .interface("org.freedesktop.portal.Request")?
        .member("Response")?
        .build();
    let mut responses = MessageStream::for_match_rule(rule, &connection, Some(8)).await?;
    let created = ensure_identity()?;
    let registry = zbus::Proxy::new(
        &connection,
        DEST,
        PATH,
        "org.freedesktop.host.portal.Registry",
    )
    .await?;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    loop {
        let registered: zbus::Result<()> = registry
            .call("Register", &(APP_ID, HashMap::<&str, Value<'_>>::new()))
            .await;
        match registered {
            Ok(()) => break,
            Err(zbus::Error::MethodError(name, _, _))
                if name
                    .as_str()
                    .starts_with("org.freedesktop.DBus.Error.Unknown") =>
            {
                tracing::debug!("El portal no ofrece registro de aplicaciones");
                break;
            }
            Err(error) if created && tokio::time::Instant::now() < deadline => {
                tracing::debug!(%error, "Esperando a que GNOME vea la entrada de escritorio");
                tokio::time::sleep_until(
                    (tokio::time::Instant::now() + Duration::from_millis(250)).min(deadline),
                )
                .await;
            }
            Err(error) => return Err(error).context("El portal no pudo identificar kitt"),
        }
    }
    tracing::info!(
        app_id = APP_ID,
        "Identidad del portal actualizada; GNOME puede pedir conceder los atajos otra vez"
    );
    let options = HashMap::from([
        ("handle_token", Value::from("kitt_create")),
        ("session_handle_token", Value::from("kitt")),
    ]);
    let request: OwnedObjectPath = proxy.call("CreateSession", &(options,)).await?;
    let mut result = response(&mut responses, &request).await?;
    let session_value = result
        .remove("session_handle")
        .context("El portal no devolvió una sesión")?;
    let session = if let Ok(path) = <&str>::try_from(&session_value) {
        OwnedObjectPath::try_from(path.to_owned())?
    } else {
        OwnedObjectPath::try_from(session_value)?
    };
    let _session_guard = Session {
        connection: connection.clone(),
        path: session.clone(),
    };
    let mut activated = proxy.receive_signal("Activated").await?;
    let mut changed = proxy.receive_signal("ShortcutsChanged").await?;
    let options = HashMap::from([
        (
            "description",
            Value::from(crate::kitt::i18n::tr(
                shared.get().language,
                "Leer la selección en voz alta",
            )),
        ),
        ("preferred_trigger", Value::from(trigger.as_str())),
    ]);
    let request: OwnedObjectPath = proxy
        .call(
            "BindShortcuts",
            &(
                &session,
                vec![
                    ("leer", options),
                    ("dictar", {
                        let mut options = HashMap::from([(
                            "description",
                            Value::from("Iniciar o detener dictado"),
                        )]);
                        let trigger = shared.get().dictation_shortcut;
                        if !trigger.is_empty() {
                            options.insert("preferred_trigger", Value::from(trigger));
                        }
                        options
                    }),
                    ("siguiente-voz", {
                        let next = shared.get().next_voice_shortcut;
                        let mut options = HashMap::from([(
                            "description",
                            Value::from(crate::kitt::i18n::tr(
                                shared.get().language,
                                "Pasar a la siguiente voz favorita",
                            )),
                        )]);
                        if !next.is_empty() {
                            options.insert("preferred_trigger", Value::from(next));
                        }
                        options
                    }),
                ],
                "",
                HashMap::from([("handle_token", Value::from("kitt_bind"))]),
            ),
        )
        .await?;
    let mut result = response(&mut responses, &request).await?;
    publish_next(shared, &result);
    let description = granted(&mut result)?;
    tracing::info!(atajo = description, "Atajo global concedido");
    let retained = previous.as_deref() == Some(description.as_str());
    publish(shared, description, retained, handle);
    loop {
        tokio::select! {
            message = activated.next() => {
                let Some(message) = message else { break; };
                let (path, id, _, _): (OwnedObjectPath, String, u64, Results) = message.body().deserialize()?;
                if path == session && let Some(command) = crate::kitt::service::Command::parse(&id) && tx.send(command).await.is_err() { break; }
            }
            message = changed.next() => {
                let Some(message) = message else { break; };
                let (path, shortcuts): (OwnedObjectPath, Vec<(String, Results)>) = message.body().deserialize()?;
                if path == session {
                    let value = OwnedValue::try_from(Value::from(shortcuts))?;
                    let mut result = Results::from([("shortcuts".into(), value)]);
                    publish_next(shared, &result);
                    publish(shared, granted(&mut result)?, false, handle);
                }
            }
        }
    }
    Ok(())
}

/// GNOME ignora `preferred_trigger` una vez guardado el atajo y solo deja cambiarlo en su diálogo.
/// Para que la grabadora de la app funcione se escribe la configuración guardada de esta app
/// y la siguiente sesión del portal la toma.
fn store_in_gnome(
    trigger: &str,
    next: &str,
    dictation: &str,
    language: crate::kitt::i18n::Language,
) -> Result<()> {
    let gnome = std::env::var("XDG_CURRENT_DESKTOP")
        .is_ok_and(|desktop| desktop.split(':').any(|d| d.eq_ignore_ascii_case("GNOME")));
    if !gnome {
        return Ok(());
    }
    let value = gnome_value(
        trigger,
        next,
        dictation,
        crate::kitt::i18n::tr(language, "Pasar a la siguiente voz favorita"),
        crate::kitt::i18n::tr(language, "Leer la selección en voz alta"),
    );
    let key = format!("/org/gnome/settings-daemon/global-shortcuts/{APP_ID}/shortcuts");
    let out = std::process::Command::new("dconf")
        .args(["write", &key, &value])
        .stdin(std::process::Stdio::null())
        .output()?;
    if !out.status.success() {
        bail!(
            "dconf ({}): {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}
fn gnome_value(
    trigger: &str,
    next: &str,
    dictation: &str,
    next_description: &str,
    read_description: &str,
) -> String {
    let quote = |text: &str| format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"));
    let entry = |id: &str, keys: &str, description: &str| {
        let keys = if keys.is_empty() {
            String::new()
        } else {
            format!("'shortcuts': <[{}]>, ", quote(keys))
        };
        format!(
            "({}, {{{keys}'description': <{}>}})",
            quote(id),
            quote(description)
        )
    };
    format!(
        "[{}, {}, {}]",
        entry("leer", trigger, read_description),
        entry("siguiente-voz", next, next_description),
        entry("dictar", dictation, "Iniciar o detener dictado")
    )
}

fn ensure_identity() -> Result<bool> {
    // Register exige una entrada de escritorio incluso para un binario sin instalar.
    let paths = crate::kitt::paths::Paths::discover()?;
    let data_home = paths
        .data
        .parent()
        .context("No se encontró la carpeta de datos")?;
    ensure_identity_at(data_home, &crate::kitt::paths::executable()?)
}

fn ensure_identity_at(data_home: &std::path::Path, executable: &std::path::Path) -> Result<bool> {
    let applications = data_home.join("applications");
    let own = applications.join(format!("{APP_ID}.desktop"));
    // La entrada instalada conserva la identidad concedida por el portal y queda visible.
    if std::fs::read_to_string(&own)
        .is_ok_and(|entry| entry.lines().any(|line| line == "X-Kitt-Installed=true"))
    {
        return Ok(false);
    }
    let legacy = applications.join("kitt.desktop");
    if std::fs::read_to_string(&legacy).is_ok_and(|entry| is_legacy_identity(&entry)) {
        std::fs::remove_file(&legacy)
            .context("No se pudo retirar la identidad antigua del portal")?;
        tracing::info!(
            "Retirada la identidad antigua del portal; GNOME pedirá conceder los atajos de nuevo"
        );
    }
    let executable = executable
        .to_str()
        .context("La ruta del ejecutable no es UTF-8")?;
    let mut argument = String::from("\"");
    for ch in executable.chars() {
        match ch {
            '"' | '`' | '$' => {
                argument.push_str("\\\\");
                argument.push(ch);
            }
            '\\' => argument.push_str("\\\\\\\\"),
            '%' => argument.push_str("%%"),
            '\n' | '\r' => bail!("La ruta del ejecutable contiene un salto de línea"),
            _ => argument.push(ch),
        }
    }
    argument.push('"');
    // Ruta absoluta: GNOME Shell no ve iconos del tema instalados después de iniciar sesión.
    let icon = data_home.join(format!("icons/hicolor/512x512/apps/{APP_ID}.png"));
    let icon = match icon.to_str() {
        Some(path) if !path.contains(['\n', '\r']) => path.to_string(),
        _ => APP_ID.to_string(),
    };
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=Kitt\nComment=Lee en voz alta el texto seleccionado\nExec={argument} app\nIcon={icon}\nTerminal=false\nNoDisplay=true\nStartupWMClass={APP_ID}\nX-Kitt-Identity=true\n"
    );
    // Una entrada nuestra de una versión anterior (sin icono o con otra ruta) se actualiza.
    let own = applications.join(format!("{APP_ID}.desktop"));
    if let Ok(current) = std::fs::read_to_string(&own) {
        if current != entry && is_own_identity(&current) {
            crate::kitt::settings::write_atomic(&own, entry.as_bytes())
                .context("No se pudo actualizar la identidad del portal")?;
            tracing::info!("Actualizada la entrada de escritorio de Kitt");
        }
        return Ok(false);
    }
    let mut roots = vec![data_home.to_path_buf()];
    roots.extend(std::env::split_paths(
        &std::env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into()),
    ));
    if roots.iter().any(|root| {
        root.join(format!("applications/{APP_ID}.desktop"))
            .is_file()
    }) {
        return Ok(false);
    }
    std::fs::create_dir_all(&applications)
        .context("No se pudo preparar la identidad del portal")?;
    use std::io::Write;
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(applications.join(format!("{APP_ID}.desktop")))
    {
        Ok(mut file) => {
            file.write_all(entry.as_bytes())
                .context("No se pudo guardar la identidad del portal")?;
            Ok(true)
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(error) => Err(error).context("No se pudo crear la identidad del portal"),
    }
}

fn publish_next(shared: &crate::kitt::settings::Shared, result: &Results) {
    let description = result
        .get("shortcuts")
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| Vec::<(String, Results)>::try_from(v).ok())
        .map(|shortcuts| {
            // Una lista válida sin esta acción indica que el escritorio la desactivó.
            shortcuts
                .iter()
                .find(|(id, _)| id == "siguiente-voz")
                .and_then(|(_, props)| props.get("trigger_description"))
                .and_then(|v| <&str>::try_from(v).ok())
                .unwrap_or_default()
                .to_owned()
        });
    shared
        .portal
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .next_granted = description;
}

// Solo se retira el formato exacto que generaban las versiones anteriores.
/// Entrada creada por Kitt (cualquier versión): la podemos reescribir sin pisar una del usuario.
fn is_own_identity(entry: &str) -> bool {
    let entry = entry
        .strip_suffix("X-Kitt-Identity=true\n")
        .unwrap_or(entry);
    entry.starts_with("[Desktop Entry]\nType=Application\nName=Kitt\nComment=Lee en voz alta el texto seleccionado\nExec=\"")
        && entry.ends_with(&format!("Terminal=false\nNoDisplay=true\nStartupWMClass={APP_ID}\n"))
        && entry.lines().count() <= 9
}
fn is_legacy_identity(entry: &str) -> bool {
    let Some(exec) = entry.strip_prefix("[Desktop Entry]\nType=Application\nName=Kitt\nComment=Lee en voz alta el texto seleccionado\nExec=") else { return false; };
    let Some(argument) = exec.strip_suffix(" app\nTerminal=false\nNoDisplay=true\n") else {
        return false;
    };
    argument.starts_with('"')
        && argument.ends_with('"')
        && argument.len() > 2
        && !argument.contains(['\n', '\r'])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conserva_la_entrada_instalada_sin_crear_otra() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let apps = dir.path().join("applications");
        std::fs::create_dir_all(&apps)?;
        let path = apps.join(format!("{APP_ID}.desktop"));
        let installed = "[Desktop Entry]\nExec=/instalada/kitt app\nX-Kitt-Installed=true\n";
        std::fs::write(&path, installed)?;
        assert!(!ensure_identity_at(
            dir.path(),
            std::path::Path::new("/desarrollo/kitt")
        )?);
        assert_eq!(std::fs::read_to_string(path)?, installed);
        assert_eq!(std::fs::read_dir(apps)?.count(), 1);
        Ok(())
    }
    #[test]
    fn valor_para_gnome_con_y_sin_teclas() {
        assert_eq!(
            gnome_value(
                "<Control><Alt>l",
                "",
                "<Super><Alt>d",
                "Siguiente",
                "Leer la selección en voz alta"
            ),
            "[('leer', {'shortcuts': <['<Control><Alt>l']>, 'description': <'Leer la selección en voz alta'>}), ('siguiente-voz', {'description': <'Siguiente'>}), ('dictar', {'shortcuts': <['<Super><Alt>d']>, 'description': <'Iniciar o detener dictado'>})]"
        );
        assert!(
            gnome_value("a", "<Super>k", "", "l'x", "Leer")
                .contains("<['<Super>k']>, 'description': <'l\\'x'>")
        );
    }
    #[test]
    fn respuesta_del_portal_normaliza_y_guarda_ambos_atajos() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.json");
        let shared = crate::kitt::settings::Shared::new(Default::default(), path.clone());
        {
            let mut portal = shared.portal.lock().unwrap();
            portal.granted = Some("Press <Control><Alt>k".into());
            portal.next_granted = Some("Ctrl+Alt+H".into());
        }
        sync_granted(&shared)?;
        assert_eq!(shared.get().shortcut, "<Control><Alt>k");
        assert_eq!(shared.get().next_voice_shortcut, "<Control><Alt>h");
        assert_eq!(
            crate::kitt::settings::Settings::load(&path).next_voice_shortcut,
            "<Control><Alt>h"
        );
        shared.portal.lock().unwrap().next_granted = Some(String::new());
        sync_granted(&shared)?;
        assert!(shared.get().next_voice_shortcut.is_empty());
        assert_eq!(normalize_trigger("Press <Super>space"), "<Super>space");
        Ok(())
    }
    #[test]
    fn respuesta_sin_asignacion_borra_el_valor_guardado() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let shared = crate::kitt::settings::Shared::new(
            Default::default(),
            dir.path().join("settings.json"),
        );
        shared.update(|s| s.next_voice_shortcut = "<Control><Alt>k".into())?;
        let value = OwnedValue::try_from(Value::from(Vec::<(String, Results)>::new()))?;
        let mut result = Results::from([("shortcuts".into(), value)]);
        publish_next(&shared, &result);
        let description = granted(&mut result)?;
        assert!(description.is_empty());
        shared.portal.lock().unwrap().granted = Some(description);
        sync_granted(&shared)?;
        assert!(shared.get().shortcut.is_empty());
        assert!(shared.get().next_voice_shortcut.is_empty());
        Ok(())
    }
    #[test]
    fn reverse_domain_identity() {
        let parts: Vec<_> = APP_ID.split('.').collect();
        assert!(parts.len() >= 3);
        assert!(parts.iter().all(|part| !part.is_empty()
            && part.as_bytes()[0].is_ascii_alphabetic()
            && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')));
    }
    #[test]
    fn reconoce_la_entrada_propia_para_actualizarla() {
        let old = format!(
            "[Desktop Entry]\nType=Application\nName=Kitt\nComment=Lee en voz alta el texto seleccionado\nExec=\"/opt/pv\" app\nTerminal=false\nNoDisplay=true\nStartupWMClass={APP_ID}\n"
        );
        assert!(is_own_identity(&old));
        let new = old.replace(" app\n", &format!(" app\nIcon={APP_ID}\n"));
        assert!(is_own_identity(&new));
        assert!(!is_own_identity(
            &old.replace("NoDisplay=true", "NoDisplay=false")
        ));
        assert!(!is_own_identity(&format!("{old}X-Usuario=1\n")));
    }
    #[test]
    fn only_remove_our_legacy_entry() {
        let ours = "[Desktop Entry]\nType=Application\nName=Kitt\nComment=Lee en voz alta el texto seleccionado\nExec=\"/opt/mi kitt\" app\nTerminal=false\nNoDisplay=true\n";
        assert!(is_legacy_identity(ours));
        for foreign in [
            ours.replace("NoDisplay=true", "NoDisplay=false"),
            ours.replace("Name=Kitt", "Name=Otra"),
            ours.replace(" app\n", " leer\n"),
            format!("{ours}Icon=otro\n"),
        ] {
            assert!(!is_legacy_identity(&foreign));
        }
    }
}
