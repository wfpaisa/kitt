//! Historial de Voz a texto: un JSON por dictado en `~/.local/share/kitt/dictados`.
//! Guarda el texto y, si hay tiempos por palabra, sus subtítulos SRT.

use super::history::HistoryRetention;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Entry {
    pub id: String,
    /// Segundos desde la época Unix.
    pub created: i64,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub srt: Option<String>,
}
impl Entry {
    pub fn new(text: String, srt: Option<String>, now: chrono::DateTime<chrono::Local>) -> Self {
        Self {
            id: now.timestamp_millis().to_string(),
            created: now.timestamp(),
            text,
            srt,
        }
    }
    pub fn created(&self) -> chrono::DateTime<chrono::Local> {
        chrono::DateTime::from_timestamp(self.created, 0)
            .unwrap_or_default()
            .with_timezone(&chrono::Local)
    }
    /// Duración en segundos según el final del último subtítulo.
    pub fn duration_s(&self) -> Option<f64> {
        let srt = self.srt.as_deref()?;
        let end = srt.rsplit(" --> ").next()?.lines().next()?.trim();
        let (clock, ms) = end.split_once(',')?;
        let mut parts = clock.split(':').map(|p| p.parse::<u64>().ok());
        let (h, m, s) = (parts.next()??, parts.next()??, parts.next()??);
        Some((h * 3600 + m * 60 + s) as f64 + ms.parse::<f64>().ok()? / 1000.)
    }
}

pub fn directory(data: &Path) -> PathBuf {
    data.join("dictados")
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())
}

pub fn save(directory: &Path, entry: &Entry) -> Result<()> {
    anyhow::ensure!(valid_id(&entry.id), "Identificador de dictado no válido");
    std::fs::create_dir_all(directory)
        .with_context(|| format!("No se pudo crear {}", directory.display()))?;
    let path = directory.join(format!("{}.json", entry.id));
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, serde_json::to_vec(entry)?)?;
    std::fs::rename(&temporary, &path)?;
    Ok(())
}

/// Dictados del más reciente al más antiguo. Ignora los archivos dañados.
pub fn list(directory: &Path) -> Vec<Entry> {
    let mut entries: Vec<Entry> = std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok())
        .filter(|e: &Entry| valid_id(&e.id))
        .collect();
    entries.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| b.id.cmp(&a.id)));
    entries
}

pub fn delete(directory: &Path, id: &str) -> Result<()> {
    anyhow::ensure!(valid_id(id), "Identificador de dictado no válido");
    match std::fs::remove_file(directory.join(format!("{id}.json"))) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

pub fn delete_all(directory: &Path) -> Result<()> {
    for entry in list(directory) {
        delete(directory, &entry.id)?;
    }
    Ok(())
}

/// Borra los dictados más antiguos que el plazo elegido. Con «No guardar» borra todos.
pub fn prune(directory: &Path, retention: HistoryRetention, now: i64) -> Result<usize> {
    let mut removed = 0;
    for entry in list(directory) {
        let expired = match retention {
            HistoryRetention::Off => true,
            other => other
                .days()
                .is_some_and(|days| entry.created < now.saturating_sub(days * 86_400)),
        };
        if expired {
            delete(directory, &entry.id)?;
            removed += 1;
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guarda_lista_y_poda() {
        let dir = tempfile::tempdir().unwrap();
        let now = chrono::Local::now();
        let old = Entry {
            id: "1".into(),
            created: now.timestamp() - 2 * 86_400,
            text: "Antiguo".into(),
            srt: None,
        };
        let new = Entry::new(
            "Hola mundo".into(),
            Some("1\n00:00:00,000 --> 00:00:02,500\nHola mundo\n".into()),
            now,
        );
        save(dir.path(), &old).unwrap();
        save(dir.path(), &new).unwrap();
        std::fs::write(dir.path().join("roto.json"), "{").unwrap();
        assert_eq!(list(dir.path()), [new.clone(), old.clone()]);
        assert_eq!(new.duration_s(), Some(2.5));
        assert_eq!(old.duration_s(), None);
        assert_eq!(
            prune(dir.path(), HistoryRetention::Day, now.timestamp()).unwrap(),
            1
        );
        assert_eq!(list(dir.path()), std::slice::from_ref(&new));
        assert!(delete(dir.path(), "../x").is_err());
        assert_eq!(
            prune(dir.path(), HistoryRetention::Off, now.timestamp()).unwrap(),
            1
        );
        assert!(list(dir.path()).is_empty());
    }
}
