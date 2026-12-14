//! Ícono en la bandeja del sistema (StatusNotifierItem) con «Abrir» y «Salir».
//!
//! `ksni` atiende D-Bus en su propio hilo; las órdenes del menú llegan al hilo
//! de GPUI por un canal. En GNOME la bandeja la dibuja la extensión
//! AppIndicator; sin ella, o en un escritorio sin bandeja, no se ve nada y la
//! app sigue igual.
use super::assets::TRAY_ICON_BYTES;
use crate::{
    i18n::t,
    identity::{APP_ID, APP_NAME},
};
use async_channel::Sender;
use gpui::App;
use ksni::{MenuItem, blocking::TrayMethods, menu::StandardItem};
use std::{env, fs, io, path::PathBuf};

#[derive(Clone, Copy)]
enum Order {
    Open,
    Quit,
}

struct Tray {
    orders: Sender<Order>,
    /// Carpeta donde se escribe el ícono, para buscarlo por nombre.
    icons: PathBuf,
}

impl Tray {
    fn item(&self, label: &'static str, order: Order) -> MenuItem<Self> {
        StandardItem {
            label: t(label).into(),
            activate: Box::new(move |tray: &mut Self| {
                let _ = tray.orders.try_send(order);
            }),
            ..Default::default()
        }
        .into()
    }
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        APP_ID.into()
    }
    fn title(&self) -> String {
        APP_NAME.into()
    }
    fn icon_theme_path(&self) -> String {
        self.icons.to_string_lossy().into_owned()
    }
    fn icon_name(&self) -> String {
        format!("{APP_ID}-symbolic")
    }
    // Clic en el ícono: trae la ventana al frente.
    fn activate(&mut self, _: i32, _: i32) {
        let _ = self.orders.try_send(Order::Open);
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            self.item("tray.open", Order::Open),
            MenuItem::Separator,
            self.item("tray.quit", Order::Quit),
        ]
    }
}

/// Escribe el ícono en una carpeta propia del usuario y devuelve la carpeta.
/// El sufijo `-symbolic` le pide al escritorio que lo pinte como la barra.
fn write_icon() -> io::Result<PathBuf> {
    let dir = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(env::temp_dir)
        .join(APP_ID)
        .join("tray");
    fs::create_dir_all(&dir)?;
    fs::write(dir.join(format!("{APP_ID}-symbolic.svg")), TRAY_ICON_BYTES)?;
    Ok(dir)
}

/// Publica el ícono y atiende sus órdenes mientras viva la app.
pub fn start(cx: &mut App) {
    let icons = match write_icon() {
        Ok(dir) => dir,
        Err(error) => {
            eprintln!("bandeja sin ícono: {error}");
            return;
        }
    };
    let (orders, received) = async_channel::unbounded();
    // AppIndicator suele cargar después que las apps del inicio de sesión:
    // se registra igual y aparece cuando la bandeja esté lista.
    let tray = Tray { orders, icons }.assume_sni_available(true).spawn();
    let handle = match tray {
        Ok(handle) => handle,
        Err(error) => {
            eprintln!("bandeja no disponible: {error}");
            return;
        }
    };
    cx.spawn(async move |cx| {
        // El ícono vive mientras viva esta tarea.
        let _handle = handle;
        while let Ok(order) = received.recv().await {
            cx.update(|cx| match order {
                Order::Open => {
                    if let Some(window) = cx.windows().first() {
                        let _ = window.update(cx, |_, window, _| window.activate_window());
                    }
                }
                Order::Quit => cx.quit(),
            });
        }
    })
    .detach();
}
