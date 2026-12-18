mod app;
mod i18n;
mod identity;
mod input;
mod pages;
mod theme;
mod ui;
mod window;

pub mod hud;
pub mod kitt;
mod widget;
use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use kitt::{
    autostart,
    bridge::{UiEvent, UiHandle},
    gpu, history, normalize, paths, service, settings, translate,
};
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Parser)]
#[command(
    version,
    about = "Lee en voz alta el texto seleccionado",
    disable_help_flag = true,
    disable_version_flag = true,
    disable_help_subcommand = true,
    subcommand_value_name = "ORDEN",
    help_template = "{about-with-newline}\nUso: {usage}\n\nÓrdenes:\n{subcommands}\nOpciones:\n{options}"
)]
struct Cli {
    #[arg(short = 'h', long = "help", action = clap::ArgAction::Help, global = true, help = "Muestra la ayuda")]
    help: Option<bool>,
    #[arg(short = 'V', long = "version", action = clap::ArgAction::Version, help = "Muestra la versión")]
    version: Option<bool>,
    #[command(subcommand)]
    command: Option<Command>,
}
#[derive(Subcommand)]
enum Command {
    /// Traduce texto con los modelos locales, sin iniciar la app.
    Traducir {
        texto: String,
        #[arg(long, default_value = "es", help = "Idioma de salida")]
        a: String,
    },
    /// Normaliza texto sin cargar el modelo; sin texto, lee stdin.
    #[command(
        help_template = "{about-with-newline}\nUso: {usage}\n\nArgumentos:\n{positionals}\nOpciones:\n{options}"
    )]
    Normalizar {
        #[arg(allow_hyphen_values = true, help = "Texto que se va a normalizar")]
        texto: Option<String>,
        #[arg(
            long,
            value_enum,
            value_name = "NORMALIZADOR",
            help = "Elige el normalizador para esta orden"
        )]
        con: Option<normalize::Normalizer>,
    },
    /// Inicia Kitt y carga el modelo.
    #[command(help_template = "{about-with-newline}\nUso: {usage}\n\nOpciones:\n{options}")]
    App,
    /// Abre la configuración.
    Abrir,
    /// Lee la selección o detiene la lectura actual.
    #[command(help_template = "{about-with-newline}\nUso: {usage}\n\nOpciones:\n{options}")]
    Leer,
    /// Inicia o detiene el dictado local.
    Dictar,
    /// Detiene la lectura.
    #[command(help_template = "{about-with-newline}\nUso: {usage}\n\nOpciones:\n{options}")]
    Parar,
    /// Pausa o reanuda la lectura.
    #[command(help_template = "{about-with-newline}\nUso: {usage}\n\nOpciones:\n{options}")]
    Pausa,
    /// Reproduce la última lectura guardada.
    #[command(help_template = "{about-with-newline}\nUso: {usage}\n\nOpciones:\n{options}")]
    Ultima,
    /// Reproduce una lectura guardada por su identificador.
    Reproducir { id: String },
    /// Muestra el estado del motor.
    #[command(help_template = "{about-with-newline}\nUso: {usage}\n\nOpciones:\n{options}")]
    Estado,
    /// Pasa a la siguiente voz favorita.
    SiguienteVoz,
    /// Abre o cierra el widget de la barra.
    #[command(hide = true)]
    Widget,
    #[command(hide = true)]
    Indicador,
    /// Cierra Kitt.
    #[command(help_template = "{about-with-newline}\nUso: {usage}\n\nOpciones:\n{options}")]
    Salir,
}
fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error:#}");
            std::process::ExitCode::FAILURE
        }
    }
}
fn run() -> Result<()> {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error)
            if matches!(
                error.kind(),
                clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion
            ) =>
        {
            error.print().context("No se pudo mostrar la ayuda")?;
            return Ok(());
        }
        Err(_) => anyhow::bail!(
            "Argumentos inválidos. Ejecuta `kitt --help` para ver las órdenes disponibles"
        ),
    };
    let paths = paths::Paths::discover()?;
    match cli.command.unwrap_or(Command::App) {
        Command::Traducir { texto, a } => {
            anyhow::ensure!(
                translate::valid_target(&a),
                "Idioma de salida desconocido: {a}"
            );
            let translator = translate::Translator::new(paths.data.join("traductor"));
            let started = std::time::Instant::now();
            let source = translate::detect(&texto, &a);
            println!(
                "Idioma detectado: {}",
                source.as_deref().unwrap_or("sin traducción")
            );
            let output = match source {
                Some(src) => translator.translate(&src, &a, &texto)?,
                None => texto,
            };
            println!("{output}");
            println!(
                "Milisegundos: {:.2}",
                started.elapsed().as_secs_f64() * 1000.0
            );
            Ok(())
        }
        Command::Normalizar { texto, con } => {
            use std::io::Read;
            let mut settings = settings::Settings::load(&paths.data.join("settings.json"));
            if let Some(con) = con {
                settings.normalizer = con;
            }
            let texto = match texto {
                Some(t) => t,
                None => {
                    let mut t = String::new();
                    std::io::stdin()
                        .read_to_string(&mut t)
                        .context("No se pudo leer stdin")?;
                    t
                }
            };
            println!("{}", normalize::configured(&texto, &settings));
            Ok(())
        }
        Command::App => {
            std::fs::create_dir_all(&paths.logs).context("No se pudo crear la carpeta de logs")?;
            let file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(paths.logs.join("kitt.log"))
                .context("No se pudo abrir el log")?;
            tracing_subscriber::registry()
                .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
                .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr))
                .with(
                    tracing_subscriber::fmt::layer()
                        .with_ansi(false)
                        .with_writer(file),
                )
                .init();
            let settings = settings::Settings::load(&paths.data.join("settings.json"));
            gpu::configure(&settings.vulkan_icd);
            // xn modifica RAYON_NUM_THREADS: debe hacerse antes de crear otros hilos.
            if settings.threads > 0 {
                xn::set_num_threads(settings.threads);
            }
            desktop(paths, settings)
        }
        command => {
            let command = match command {
                Command::Abrir => service::Command::Abrir,
                Command::Dictar => service::Command::Dictar,
                Command::Leer => service::Command::Leer,
                Command::Parar => service::Command::Parar,
                Command::Pausa => service::Command::Pausa,
                Command::Ultima => service::Command::Ultima,
                Command::Reproducir { id } => {
                    anyhow::ensure!(history::valid_id(&id), "Identificador de lectura inválido");
                    service::Command::Reproducir(id)
                }
                Command::SiguienteVoz => service::Command::SiguienteVoz,
                Command::Indicador => service::Command::Indicador,
                Command::Widget => service::Command::Widget,
                Command::Estado => service::Command::Estado,
                Command::Salir => service::Command::Salir,
                Command::App | Command::Normalizar { .. } | Command::Traducir { .. } => {
                    unreachable!()
                }
            };
            println!("{}", runtime()?.block_on(service::client(&paths, command))?);
            Ok(())
        }
    }
}
fn runtime() -> Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("No se pudo iniciar el control de Kitt")
}

fn desktop(paths: paths::Paths, settings: settings::Settings) -> Result<()> {
    // Si ya hay servicio, no hace falta conectar otra vez con el escritorio.
    // El candado del servicio sigue resolviendo los arranques simultáneos.
    if paths.socket.exists()
        && runtime()?
            .block_on(service::client(&paths, service::Command::Abrir))
            .is_ok()
    {
        return Ok(());
    }
    let mut settings = settings;
    if let Ok(path) = autostart::path()
        && let Err(error) = paths::executable().and_then(|exe| autostart::reconcile(&path, &exe))
    {
        tracing::warn!(%error, "No se pudo actualizar el autoarranque");
    }
    settings.launch_at_login = autostart::path().is_ok_and(|p| autostart::enabled(&p));
    let shared = settings::Shared::new(settings.clone(), paths.data.join("settings.json"));
    let ui_shared = shared.clone();
    let (tray_tx, tray_rx) = tokio::sync::mpsc::channel(16);
    let ui_tray = tray_tx.clone();
    let (handle, ui_rx) = UiHandle::channel();
    let (hud_tx, hud_rx) = tokio::sync::mpsc::channel(16);
    let hud = hud::HudSender::new(handle.clone());
    hud.configure(&settings);
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let service_stop = stop.clone();
    let rt = runtime()?;
    let runtime_handle = rt.handle().clone();
    let service = std::thread::Builder::new()
        .name("servicio-kitt".into())
        .spawn(move || {
            let result = {
                rt.block_on(service::app(
                    &paths,
                    shared,
                    Some(hud.clone()),
                    service_stop,
                    handle.clone(),
                    hud_rx,
                    (tray_tx, tray_rx),
                ))
            };
            hud.send(hud::HudEvent::Reset);
            handle.send(UiEvent::Quit);
            result
        })
        .context("No se pudo iniciar el hilo del servicio")?;
    let started = std::time::Instant::now();
    app::run_kitt(ui_rx, ui_shared, ui_tray, hud_tx, runtime_handle);
    if started.elapsed() > std::time::Duration::from_secs(5) && !service.is_finished() {
        tracing::info!("Terminó la sesión gráfica; Kitt se cierra");
    }
    stop.store(true, std::sync::atomic::Ordering::Release);
    service
        .join()
        .map_err(|_| anyhow::anyhow!("El hilo del servicio terminó inesperadamente"))?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_de_cargo() {
        let error = Cli::try_parse_from(["kitt", "--version"])
            .err()
            .expect("Versión");
        assert_eq!(error.kind(), clap::error::ErrorKind::DisplayVersion);
        assert!(error.to_string().contains(env!("CARGO_PKG_VERSION")));
    }
    #[test]
    fn cli_traducir() {
        assert!(
            matches!(Cli::try_parse_from(["kitt", "traducir", "Hello world", "--a", "es"]).unwrap().command,
            Some(Command::Traducir { texto, a }) if texto == "Hello world" && a == "es")
        );
    }
    #[test]
    fn cli_abrir() {
        assert!(matches!(
            Cli::try_parse_from(["kitt", "abrir"]).unwrap().command,
            Some(Command::Abrir)
        ));
    }
    #[test]
    fn cli_accepts_commands() {
        assert!(Cli::try_parse_from(["kitt"]).unwrap().command.is_none());
        assert!(matches!(
            Cli::try_parse_from(["kitt", "estado"]).unwrap().command,
            Some(Command::Estado)
        ));
        assert!(matches!(
            Cli::try_parse_from(["kitt", "app"]).unwrap().command,
            Some(Command::App)
        ));
        assert!(matches!(
            Cli::try_parse_from(["kitt", "pausa"]).unwrap().command,
            Some(Command::Pausa)
        ));
        assert!(matches!(
            Cli::try_parse_from(["kitt", "ultima"]).unwrap().command,
            Some(Command::Ultima)
        ));
        assert!(matches!(
            Cli::try_parse_from(["kitt", "siguiente-voz"])
                .unwrap()
                .command,
            Some(Command::SiguienteVoz)
        ));
        assert!(Cli::try_parse_from(["kitt", "app", "--", "--snap"]).is_err());
        assert!(Cli::try_parse_from(["kitt", "desconocido"]).is_err());
    }
}
