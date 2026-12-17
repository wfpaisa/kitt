//! Teclado virtual (uinput) para simular Ctrl+Insert, y espera a que se suelte el atajo.
//! Se usa Ctrl+Insert y no Ctrl+C porque en una terminal Ctrl+C detiene el programa.
use std::{
    fs::{File, OpenOptions},
    io::Write,
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    sync::Mutex,
    time::{Duration, Instant},
};

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const KEY_LEFTSHIFT: u16 = 42;
const KEY_LEFTCTRL: u16 = 29;
const KEY_INSERT: u16 = 110;
// _IOW('U', 100/101, int), _IOW('U', 3, struct uinput_setup), _IO('U', 1).
const UI_SET_EVBIT: libc::c_ulong = 0x4004_5564;
const UI_SET_KEYBIT: libc::c_ulong = 0x4004_5565;
const UI_DEV_SETUP: libc::c_ulong = 0x405c_5503;
const UI_DEV_CREATE: libc::c_ulong = 0x5501;
// _IOC(_IOC_READ, 'E', 0x18, 96): estado de las teclas (KEY_MAX = 0x2ff).
const EVIOCGKEY: libc::c_ulong = (2 << 30) | (96 << 16) | (0x45 << 8) | 0x18;

#[repr(C)]
struct Setup {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
    name: [u8; 80],
    ff_effects_max: u32,
}

static DEVICE: Mutex<Option<File>> = Mutex::new(None);

fn create() -> std::io::Result<File> {
    let file = OpenOptions::new()
        .write(true)
        .custom_flags(libc::O_NONBLOCK)
        .open("/dev/uinput")?;
    let fd = file.as_raw_fd();
    let mut name = [0u8; 80];
    name[..15].copy_from_slice(b"Kitt (copiar)\0\0");
    let setup = Setup {
        bustype: 0x06, // BUS_VIRTUAL
        vendor: 0x4b49,
        product: 0x0001,
        version: 1,
        name,
        ff_effects_max: 0,
    };
    // SAFETY: ioctl sobre un descriptor de uinput abierto, con argumentos del tamaño que espera el núcleo.
    let ok = unsafe {
        libc::ioctl(fd, UI_SET_EVBIT, libc::c_int::from(EV_KEY)) >= 0
            && libc::ioctl(fd, UI_SET_KEYBIT, libc::c_int::from(KEY_LEFTCTRL)) >= 0
            && libc::ioctl(fd, UI_SET_KEYBIT, libc::c_int::from(KEY_LEFTSHIFT)) >= 0
            && libc::ioctl(fd, UI_SET_KEYBIT, libc::c_int::from(KEY_INSERT)) >= 0
            && libc::ioctl(fd, UI_DEV_SETUP, &setup as *const Setup) >= 0
            && libc::ioctl(fd, UI_DEV_CREATE) >= 0
    };
    if !ok {
        return Err(std::io::Error::last_os_error());
    }
    // GNOME tarda un momento en reconocer el teclado nuevo; antes de eso ignora sus teclas.
    std::thread::sleep(Duration::from_millis(800));
    Ok(file)
}

/// Crea el teclado virtual por adelantado para que la primera lectura no espere.
pub fn warm_up() {
    std::thread::spawn(|| {
        if let Err(error) = prepare() {
            tracing::warn!(%error,"No se pudo crear el teclado virtual");
        }
    });
}

pub fn prepare() -> std::io::Result<()> {
    let mut device = DEVICE.lock().unwrap_or_else(|e| e.into_inner());
    if device.is_none() {
        *device = Some(create()?);
    }
    Ok(())
}

fn event(kind: u16, code: u16, value: i32) -> [u8; 24] {
    let mut bytes = [0u8; 24];
    bytes[16..18].copy_from_slice(&kind.to_ne_bytes());
    bytes[18..20].copy_from_slice(&code.to_ne_bytes());
    bytes[20..24].copy_from_slice(&value.to_ne_bytes());
    bytes
}

/// Pulsa Ctrl+Insert con el teclado virtual.
pub fn copy() -> std::io::Result<()> {
    prepare()?;
    insert(KEY_LEFTCTRL)
}
pub fn paste() -> std::io::Result<()> {
    insert(KEY_LEFTSHIFT)
}
fn insert(modifier: u16) -> std::io::Result<()> {
    let mut device = DEVICE.lock().unwrap_or_else(|e| e.into_inner());
    let file = device
        .as_mut()
        .ok_or_else(|| std::io::Error::other("Teclado virtual no disponible"))?;
    for (code, value) in [
        (modifier, 1),
        (KEY_INSERT, 1),
        (KEY_INSERT, 0),
        (modifier, 0),
    ] {
        file.write_all(&event(EV_KEY, code, value))?;
        file.write_all(&event(EV_SYN, 0, 0))?;
        std::thread::sleep(Duration::from_millis(8));
    }
    Ok(())
}

/// Espera a que no haya teclas pulsadas en ningún teclado (hasta `limit`). Si el atajo sigue
/// pulsado, Ctrl+Insert llegaría como Ctrl+Alt+Insert y la app no copiaría.
pub fn wait_release(limit: Duration) -> bool {
    let devices: Vec<File> = std::fs::read_dir("/dev/input")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("event"))
        .filter_map(|e| {
            OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(e.path())
                .ok()
        })
        .collect();
    if devices.is_empty() {
        std::thread::sleep(Duration::from_millis(150));
        return true;
    }
    let started = Instant::now();
    while started.elapsed() < limit {
        let pressed = devices.iter().any(|file| {
            let mut keys = [0u8; 96];
            // SAFETY: EVIOCGKEY escribe como mucho 96 bytes en el búfer.
            let read = unsafe { libc::ioctl(file.as_raw_fd(), EVIOCGKEY, keys.as_mut_ptr()) };
            // Solo teclas de teclado (códigos < 0x100); los botones del ratón van aparte.
            read >= 0 && keys[..32].iter().any(|b| *b != 0)
        });
        if !pressed {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    tracing::info!("El atajo seguía pulsado");
    false
}
