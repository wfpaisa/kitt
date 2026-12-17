//! Portapapeles y selección primaria por X11 (Xwayland). GNOME sincroniza ambas con Wayland, y
//! por aquí no hace falta robar el foco: wl-paste y wl-copy sí lo roban y la ventana parpadea.
use std::{
    collections::HashMap,
    sync::mpsc,
    time::{Duration, Instant},
};
use x11rb::{
    connection::Connection,
    protocol::{
        Event,
        xproto::{
            Atom, AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, CreateWindowAux,
            EventMask, PropMode, Property, SELECTION_NOTIFY_EVENT, SelectionNotifyEvent, Window,
            WindowClass,
        },
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

pub type Snapshot = Vec<(String, Vec<u8>)>;
const CHUNK: usize = 256 * 1024;
const SNAPSHOT_LIMIT: usize = 64 * 1024 * 1024;
// Destinos que describen la selección en vez de contenerla.
const META: &[&str] = &["TARGETS", "TIMESTAMP", "MULTIPLE", "SAVE_TARGETS", "DELETE"];

pub struct Clip {
    conn: RustConnection,
    window: Window,
    selection: Atom,
    property: Atom,
    incr: Atom,
    targets: Atom,
}

impl Clip {
    pub fn connect(selection: &str) -> Option<Self> {
        let (conn, screen) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(screen)?.root;
        let window = conn.generate_id().ok()?;
        conn.create_window(
            0,
            window,
            root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            0,
            &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
        )
        .ok()?;
        let clip = Self {
            selection: atom(&conn, selection)?,
            property: atom(&conn, "KITT_SELECCION")?,
            incr: atom(&conn, "INCR")?,
            targets: atom(&conn, "TARGETS")?,
            conn,
            window,
        };
        Some(clip)
    }

    fn name(&self, atom: Atom) -> Option<String> {
        let reply = self.conn.get_atom_name(atom).ok()?.reply().ok()?;
        String::from_utf8(reply.name).ok()
    }

    pub fn atom(&self, name: &str) -> Option<Atom> {
        atom(&self.conn, name)
    }

    /// Formatos que ofrece la selección ahora mismo.
    pub fn targets(&self) -> Vec<String> {
        let Some(bytes) = self.get_atom(self.targets, Duration::from_millis(300)) else {
            return Vec::new();
        };
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .filter_map(|c| self.name(u32::from_ne_bytes(*c)))
            .collect()
    }

    pub fn get(&self, target: &str, limit: Duration) -> Option<Vec<u8>> {
        self.get_atom(self.atom(target)?, limit)
    }

    fn get_atom(&self, target: Atom, limit: Duration) -> Option<Vec<u8>> {
        self.conn
            .convert_selection(
                self.window,
                self.selection,
                target,
                self.property,
                x11rb::CURRENT_TIME,
            )
            .ok()?;
        self.conn.flush().ok()?;
        let deadline = Instant::now() + limit;
        loop {
            match self.next_event(deadline)? {
                Event::SelectionNotify(e) if e.requestor == self.window => {
                    if e.property == x11rb::NONE {
                        return None;
                    }
                    break;
                }
                _ => {}
            }
        }
        let reply = self
            .conn
            .get_property(
                true,
                self.window,
                self.property,
                AtomEnum::ANY,
                0,
                u32::MAX / 4,
            )
            .ok()?
            .reply()
            .ok()?;
        self.conn.flush().ok()?;
        if reply.type_ != self.incr {
            return Some(reply.value);
        }
        // Datos grandes: llegan por partes; cada parte se lee y se borra hasta una vacía.
        let mut data = Vec::new();
        loop {
            match self.next_event(deadline)? {
                Event::PropertyNotify(e)
                    if e.window == self.window
                        && e.atom == self.property
                        && e.state == Property::NEW_VALUE =>
                {
                    let part = self
                        .conn
                        .get_property(
                            true,
                            self.window,
                            self.property,
                            AtomEnum::ANY,
                            0,
                            u32::MAX / 4,
                        )
                        .ok()?
                        .reply()
                        .ok()?;
                    self.conn.flush().ok()?;
                    if part.value.is_empty() {
                        return Some(data);
                    }
                    data.extend_from_slice(&part.value);
                    if data.len() > SNAPSHOT_LIMIT {
                        return None;
                    }
                }
                _ => {}
            }
        }
    }

    fn next_event(&self, deadline: Instant) -> Option<Event> {
        loop {
            if let Some(event) = self.conn.poll_for_event().ok()? {
                return Some(event);
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Copia de todos los formatos de la selección (hasta 64 MB en total).
    pub fn snapshot(&self) -> Snapshot {
        let mut total = 0;
        let mut saved = Vec::new();
        for target in self.targets() {
            if META.contains(&target.as_str()) || saved.iter().any(|(t, _)| *t == target) {
                continue;
            }
            if let Some(data) = self.get(&target, Duration::from_millis(500)) {
                total += data.len();
                if total > SNAPSHOT_LIMIT {
                    break;
                }
                saved.push((target, data));
            }
        }
        saved
    }
}

fn atom(conn: &RustConnection, name: &str) -> Option<Atom> {
    Some(
        conn.intern_atom(false, name.as_bytes())
            .ok()?
            .reply()
            .ok()?
            .atom,
    )
}

/// Se adueña del portapapeles y sirve `data` desde un hilo hasta que otro programa copie.
/// Devuelve un canal que avisa cuando eso pasa.
pub fn own(data: Snapshot) -> Option<mpsc::Receiver<()>> {
    if super::data_control::enabled() {
        return super::data_control::own(data);
    }
    let clip = Clip::connect("CLIPBOARD")?;
    let offered: Vec<(Atom, Vec<u8>)> = data
        .into_iter()
        .filter_map(|(name, bytes)| Some((clip.atom(&name)?, bytes)))
        .collect();
    clip.conn
        .set_selection_owner(clip.window, clip.selection, x11rb::CURRENT_TIME)
        .ok()?;
    let owner = clip
        .conn
        .get_selection_owner(clip.selection)
        .ok()?
        .reply()
        .ok()?
        .owner;
    if owner != clip.window {
        return None;
    }
    let (lost, signal) = mpsc::channel();
    std::thread::spawn(move || serve(clip, offered, lost));
    Some(signal)
}

struct Transfer {
    data: usize,
    sent: usize,
    kind: Atom,
}

fn serve(clip: Clip, offered: Vec<(Atom, Vec<u8>)>, lost: mpsc::Sender<()>) {
    let conn = &clip.conn;
    let mut transfers: HashMap<(Window, Atom), Transfer> = HashMap::new();
    while let Ok(event) = conn.wait_for_event() {
        match event {
            Event::SelectionClear(e) if e.selection == clip.selection => {
                let _ = lost.send(());
                return;
            }
            Event::SelectionRequest(e) => {
                let property = if e.property == x11rb::NONE {
                    e.target
                } else {
                    e.property
                };
                let answered = if e.target == clip.targets {
                    let mut atoms = vec![clip.targets];
                    atoms.extend(offered.iter().map(|(a, _)| *a));
                    conn.change_property32(
                        PropMode::REPLACE,
                        e.requestor,
                        property,
                        AtomEnum::ATOM,
                        &atoms,
                    )
                    .is_ok()
                } else if let Some(index) = offered.iter().position(|(a, _)| *a == e.target) {
                    let bytes = &offered[index].1;
                    if bytes.len() <= CHUNK {
                        conn.change_property8(
                            PropMode::REPLACE,
                            e.requestor,
                            property,
                            e.target,
                            bytes,
                        )
                        .is_ok()
                    } else {
                        // Por partes: se manda cada una cuando el otro borra la anterior.
                        let _ = conn.change_window_attributes(
                            e.requestor,
                            &ChangeWindowAttributesAux::new()
                                .event_mask(EventMask::PROPERTY_CHANGE),
                        );
                        transfers.insert(
                            (e.requestor, property),
                            Transfer {
                                data: index,
                                sent: 0,
                                kind: e.target,
                            },
                        );
                        conn.change_property32(
                            PropMode::REPLACE,
                            e.requestor,
                            property,
                            clip.incr,
                            &[bytes.len() as u32],
                        )
                        .is_ok()
                    }
                } else {
                    false
                };
                let _ = conn.send_event(
                    false,
                    e.requestor,
                    EventMask::NO_EVENT,
                    SelectionNotifyEvent {
                        response_type: SELECTION_NOTIFY_EVENT,
                        sequence: 0,
                        time: e.time,
                        requestor: e.requestor,
                        selection: e.selection,
                        target: e.target,
                        property: if answered { property } else { x11rb::NONE },
                    },
                );
                let _ = conn.flush();
            }
            Event::PropertyNotify(e) if e.state == Property::DELETE => {
                if let Some(transfer) = transfers.get_mut(&(e.window, e.atom)) {
                    let bytes = &offered[transfer.data].1;
                    let end = (transfer.sent + CHUNK).min(bytes.len());
                    let part = &bytes[transfer.sent..end];
                    let _ = conn.change_property8(
                        PropMode::REPLACE,
                        e.window,
                        e.atom,
                        transfer.kind,
                        part,
                    );
                    transfer.sent = end;
                    if part.is_empty() {
                        transfers.remove(&(e.window, e.atom));
                    }
                    let _ = conn.flush();
                }
            }
            _ => {}
        }
    }
}

pub fn own_text(value: &str) -> Option<mpsc::Receiver<()>> {
    own(["UTF8_STRING", "text/plain;charset=utf-8", "text/plain"]
        .into_iter()
        .map(|name| (name.to_owned(), value.as_bytes().to_vec()))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Usar solo con Xvfb aislado"]
    fn dictation_clipboard() {
        let value = "Una prueba. Sí, sí.";
        drop(own_text(value).unwrap());
        let reader = Clip::connect("CLIPBOARD").unwrap();
        for format in ["UTF8_STRING", "text/plain;charset=utf-8", "text/plain"] {
            assert_eq!(
                reader.get(format, Duration::from_secs(1)).unwrap(),
                value.as_bytes()
            );
        }
    }
}
