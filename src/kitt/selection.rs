use crate::kitt::clipboard::{self, Clip};
use std::{
    process::Stdio,
    time::{Duration, Instant},
};
use tokio::io::AsyncReadExt;

const TEXT_LIMIT: u64 = 4 * 1024 * 1024;
const TEXT_TYPES: &[&str] = &[
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
    "STRING",
];

/// Lee la selección. Con `copy`, simula Ctrl+Insert para leer el portapapeles (trae los números
/// de las listas y el formato); si falla, vuelve a la selección primaria.
pub async fn read(copy: bool) -> Option<String> {
    if copy {
        match tokio::task::spawn_blocking(copied).await.ok().flatten() {
            Some(text) => return Some(text),
            None => {
                tracing::info!("La copia simulada no trajo texto; se usa la selección primaria")
            }
        }
    }
    primary().await
}

/// Selección primaria: primero por X11 (no roba el foco), si no hay Xwayland con wl-paste.
pub async fn primary() -> Option<String> {
    if let Ok(Some(found)) = tokio::task::spawn_blocking(|| {
        let clip = Clip::connect("PRIMARY")?;
        let offered = clip.targets();
        plain_text(&clip, &offered)
    })
    .await
    {
        return Some(found);
    }
    wl_primary().await
}

fn clean(text: String) -> Option<String> {
    let text = text.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

fn plain_text(clip: &Clip, offered: &[String]) -> Option<String> {
    let kind = TEXT_TYPES
        .iter()
        .find(|t| offered.iter().any(|o| o == *t))?;
    let bytes = clip.get(kind, Duration::from_secs(1))?;
    clean(String::from_utf8_lossy(&bytes).into_owned())
}

fn copied() -> Option<String> {
    let started = Instant::now();
    crate::kitt::keyboard::wait_release(Duration::from_secs(2));
    let t_release = started.elapsed().as_secs_f64();
    let clip = Clip::connect("CLIPBOARD")?;
    let saved = clip.snapshot();
    let t_backup = started.elapsed().as_secs_f64();
    // Kitt se adueña del portapapeles con la copia de lo que había: si la app copia, Kitt lo nota
    // al perderlo; si no copia, el portapapeles ya queda como estaba.
    let lost = clipboard::own(saved.clone())?;
    if let Err(error) = crate::kitt::keyboard::copy() {
        tracing::warn!(%error, "No se pudo simular Ctrl+Insert");
        return None;
    }
    if lost.recv_timeout(Duration::from_millis(700)).is_err() {
        tracing::info!("La app no copió nada en 0,7 s");
        return None;
    }
    let t_copy = started.elapsed().as_secs_f64();
    let offered = clip.targets();
    let text = text_from(&clip, &offered);
    let t_read = started.elapsed().as_secs_f64();
    if clipboard::own(saved).is_none() {
        tracing::warn!("No se pudo devolver el portapapeles");
    }
    tracing::info!(
        "copia simulada: soltar {t_release:.3} s, respaldo {t_backup:.3} s, copia {t_copy:.3} s, lectura {t_read:.3} s, total {:.3} s, formatos {:?}",
        started.elapsed().as_secs_f64(),
        offered
    );
    text
}

fn text_from(clip: &Clip, offered: &[String]) -> Option<String> {
    let has = |t: &str| offered.iter().any(|o| o == t);
    let get = |t: &str| {
        clip.get(t, Duration::from_secs(1))
            .map(|b| String::from_utf8_lossy(&b).into_owned())
    };
    if let Some(kind) = ["text/markdown", "text/x-markdown"]
        .into_iter()
        .find(|t| has(t))
        && let Some(text) = get(kind).and_then(clean)
    {
        return Some(text);
    }
    // El HTML solo se usa si trae listas: ahí están los números que el texto plano pierde.
    if has("text/html")
        && let Some(text) = get("text/html")
            .filter(|h| crate::kitt::html::has_list(h))
            .and_then(|h| clean(crate::kitt::html::to_text(&h)))
    {
        return Some(text);
    }
    plain_text(clip, offered)
}

async fn wl_primary() -> Option<String> {
    let mut child = match tokio::process::Command::new("wl-paste")
        .args(["--primary", "--no-newline"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            tracing::warn!(%error, "No se pudo ejecutar wl-paste");
            return None;
        }
    };
    let result = tokio::time::timeout(Duration::from_secs(1), async {
        let mut bytes = Vec::new();
        child
            .stdout
            .take()?
            .take(TEXT_LIMIT)
            .read_to_end(&mut bytes)
            .await
            .ok()?;
        child.wait().await.ok()?.success().then_some(bytes)
    })
    .await;
    if result.is_err() {
        let _ = child.kill().await;
        tracing::warn!("La selección tardó más de un segundo");
    }
    clean(String::from_utf8(result.ok().flatten()?).ok()?)
}
