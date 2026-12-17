//! Una conexión independiente por consulta o fuente. Nunca despacha eventos de GPUI.
use super::clipboard::Snapshot;
use std::{
    io::{Read, Write},
    os::fd::{AsFd, AsRawFd},
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry, wl_seat::WlSeat},
};
use wayland_protocols::ext::data_control::v1::client::{
    ext_data_control_device_v1::{self as device, ExtDataControlDeviceV1 as Device},
    ext_data_control_manager_v1::ExtDataControlManagerV1 as Manager,
    ext_data_control_offer_v1::{self as offer, ExtDataControlOfferV1 as Offer},
    ext_data_control_source_v1::{self as source, ExtDataControlSourceV1 as Source},
};

static INTEGRATED: AtomicBool = AtomicBool::new(true);
pub fn set_integrated(value: bool) {
    INTEGRATED.store(value, Ordering::Release)
}
pub fn integrated() -> bool {
    INTEGRATED.load(Ordering::Acquire)
}
pub fn layer_shell() -> bool {
    static CACHE: OnceLock<bool> = OnceLock::new();
    !integrated()
        && *CACHE.get_or_init(|| {
            std::env::var_os("WAYLAND_DISPLAY").is_some()
                && Connection::connect_to_env()
                    .ok()
                    .and_then(|c| registry_queue_init::<State>(&c).ok())
                    .is_some_and(|(globals, _)| {
                        globals
                            .contents()
                            .clone_list()
                            .iter()
                            .any(|g| g.interface == "zwlr_layer_shell_v1")
                    })
        })
}
pub fn enabled() -> bool {
    !integrated() && available()
}
pub fn available() -> bool {
    static CACHE: OnceLock<bool> = OnceLock::new();
    *CACHE.get_or_init(|| std::env::var_os("WAYLAND_DISPLAY").is_some() && registry().is_some())
}
fn registry() -> Option<(
    Connection,
    EventQueue<State>,
    Manager,
    wayland_client::globals::GlobalList,
)> {
    let conn = Connection::connect_to_env().ok()?;
    let (globals, queue) = registry_queue_init::<State>(&conn).ok()?;
    let manager = globals.bind(&queue.handle(), 1..=1, ()).ok()?;
    Some((conn, queue, manager, globals))
}
#[derive(Default)]
struct State {
    pending: Vec<String>,
    primary: Option<(Offer, Vec<String>)>,
    clipboard: Option<(Offer, Vec<String>)>,
    data: Snapshot,
    done: bool,
}
wayland_client::delegate_noop!(State: ignore WlSeat);
wayland_client::delegate_noop!(State: ignore Manager);
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<Offer, ()> for State {
    fn event(
        s: &mut Self,
        _: &Offer,
        event: offer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let offer::Event::Offer { mime_type } = event
            && !s.pending.contains(&mime_type)
        {
            s.pending.push(mime_type)
        }
    }
}
impl Dispatch<Device, ()> for State {
    wayland_client::event_created_child!(State,Device,[device::EVT_DATA_OFFER_OPCODE=>(Offer,())]);
    fn event(
        s: &mut Self,
        _: &Device,
        event: device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let (slot, id) = match event {
            device::Event::Selection { id } => (&mut s.clipboard, id),
            device::Event::PrimarySelection { id } => (&mut s.primary, id),
            device::Event::Finished => {
                s.done = true;
                return;
            }
            _ => return,
        };
        if let Some((old, _)) = slot.take() {
            old.destroy()
        }
        *slot = id.map(|o| (o, std::mem::take(&mut s.pending)));
    }
}
impl Dispatch<Source, ()> for State {
    fn event(
        s: &mut Self,
        _: &Source,
        event: source::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            source::Event::Cancelled => s.done = true,
            source::Event::Send { mime_type, fd } => {
                if let Some((_, bytes)) = s.data.iter().find(|(t, _)| *t == mime_type) {
                    let bytes = bytes.clone();
                    std::thread::spawn(move || {
                        let _ = std::fs::File::from(fd).write_all(&bytes);
                    });
                }
            }
            _ => {}
        }
    }
}
pub struct Clip {
    conn: Connection,
    queue: EventQueue<State>,
    state: State,
    manager: Manager,
    device: Device,
    primary: bool,
}
impl Clip {
    pub fn connect(primary: bool) -> Option<Self> {
        let (conn, mut queue, manager, globals) = registry()?;
        let q = queue.handle();
        let seat: WlSeat = globals.bind(&q, 1..=1, ()).ok()?;
        let device = manager.get_data_device(&seat, &q, ());
        let mut state = State::default();
        queue.roundtrip(&mut state).ok()?;
        (!state.done).then_some(Self {
            conn,
            queue,
            state,
            manager,
            device,
            primary,
        })
    }
    fn current(&self) -> Option<&(Offer, Vec<String>)> {
        if self.primary {
            self.state.primary.as_ref()
        } else {
            self.state.clipboard.as_ref()
        }
    }
    pub fn targets(&self) -> Vec<String> {
        self.current().map(|o| o.1.clone()).unwrap_or_default()
    }
    pub fn get(&self, kind: &str) -> Option<Vec<u8>> {
        let (reader, writer) = std::io::pipe().ok()?;
        self.current()?.0.receive(kind.into(), writer.as_fd());
        drop(writer);
        self.conn.flush().ok()?;
        read_pipe(reader, Duration::from_secs(1), 4 * 1024 * 1024)
    }
    pub fn snapshot(&self) -> Snapshot {
        let mut remaining = 64 * 1024 * 1024;
        let mut saved = vec![];
        for kind in self.targets() {
            if let Some(bytes) = self.get(&kind) {
                if bytes.len() > remaining {
                    break;
                }
                remaining -= bytes.len();
                saved.push((kind, bytes));
            }
        }
        saved
    }
}
fn read_pipe(mut reader: std::io::PipeReader, limit: Duration, max: usize) -> Option<Vec<u8>> {
    let end = Instant::now() + limit;
    let mut bytes = vec![];
    let mut buffer = [0; 16384];
    let mut fd = libc::pollfd {
        fd: reader.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    loop {
        let wait = end.checked_duration_since(Instant::now())?.as_millis() as i32;
        // El descriptor sigue abierto y poll recibe un único elemento válido.
        if unsafe { libc::poll(&mut fd, 1, wait) } <= 0 {
            return None;
        }
        let n = reader.read(&mut buffer).ok()?;
        if n == 0 {
            return Some(bytes);
        }
        if bytes.len() + n > max {
            return None;
        }
        bytes.extend_from_slice(&buffer[..n]);
    }
}
pub fn own(data: Snapshot) -> Option<mpsc::Receiver<()>> {
    let mut clip = Clip::connect(false)?;
    let source = clip.manager.create_data_source(&clip.queue.handle(), ());
    for (kind, _) in &data {
        source.offer(kind.clone())
    }
    clip.state.data = data;
    clip.device.set_selection(Some(&source));
    clip.queue.roundtrip(&mut clip.state).ok()?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        while !clip.state.done {
            if clip.queue.blocking_dispatch(&mut clip.state).is_err() {
                return;
            }
        }
        let _ = tx.send(());
    });
    Some(rx)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limites() {
        for max in [2, 3] {
            let (r, mut w) = std::io::pipe().unwrap();
            w.write_all(b"abc").unwrap();
            drop(w);
            assert_eq!(
                read_pipe(r, Duration::from_secs(1), max).is_some(),
                max == 3
            );
        }
        let (r, _w) = std::io::pipe().unwrap();
        assert!(read_pipe(r, Duration::from_millis(10), 3).is_none());
    }
    #[test]
    #[ignore = "Requiere un compositor Wayland aislado con data-control"]
    fn transferencia() {
        let data = vec![("text/plain".into(), b"Kitt".to_vec())];
        let lost = own(data.clone()).unwrap();
        assert_eq!(Clip::connect(false).unwrap().snapshot(), data);
        let _next = own(data).unwrap();
        lost.recv_timeout(Duration::from_secs(1)).unwrap();
    }
}
