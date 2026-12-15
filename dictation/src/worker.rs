// El supervisor conserva el audio y el estado del dictado. Solo la inferencia
// vive en otro proceso: si falla el controlador, repetir el tramo una vez en CPU.
//
// El motor compartido (`--serve`) deja el modelo cargado entre dictados en un
// socket de $XDG_RUNTIME_DIR y se cierra tras `IDLE` sin uso. Si no se puede
// usar, cada dictado abre su propio motor como antes.
use crate::{
    FRAME, LIMIT, RATE,
    backend::{Backend, Prediction},
};
use anyhow::{Context, Result, bail, ensure};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    os::{
        fd::OwnedFd,
        unix::{
            fs::MetadataExt,
            net::{UnixListener, UnixStream},
            process::CommandExt,
        },
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const IDLE: Duration = Duration::from_secs(15 * 60);
const ALIGN: u8 = 1;
const CLEAN: u8 = 2;

fn socket_path() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join("kitt-cohere.sock"))
}

// El motor compartido solo sirve a dictados con el mismo procesador.
fn processor() -> String {
    std::env::var("KITT_DICTATION_PROCESSOR").unwrap_or_default()
}

fn debug() -> bool {
    std::env::var("KITT_DICTATION_DEBUG").as_deref() == Ok("1")
}

struct Worker {
    // Solo el motor privado es hijo de este dictado.
    child: Option<Child>,
    socket: BufReader<UnixStream>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
impl Worker {
    fn private(path: &Path, cpu: bool) -> Result<Self> {
        let (parent, child) = UnixStream::pair()?;
        let timeout = Some(Duration::from_secs(30));
        parent.set_read_timeout(timeout)?;
        parent.set_write_timeout(timeout)?;
        let mut cmd = Command::new(std::env::current_exe()?);
        if cpu {
            cmd.env("KITT_DICTATION_PROCESSOR", "");
        }
        let child = cmd
            .arg("--worker")
            .arg(path)
            .stdin(Stdio::from(OwnedFd::from(child.try_clone()?)))
            .stdout(Stdio::from(OwnedFd::from(child)))
            .spawn()?;
        let mut worker = Self {
            child: Some(child),
            socket: BufReader::new(parent),
        };
        let mut ready = String::new();
        worker.socket.read_line(&mut ready)?;
        ensure!(ready == "ready\n", "No se inició el motor de dictado");
        Ok(worker)
    }

    fn connect(socket: &Path) -> Result<Self> {
        let stream = UnixStream::connect(socket)?;
        let timeout = Some(Duration::from_secs(30));
        stream.set_read_timeout(timeout)?;
        stream.set_write_timeout(timeout)?;
        let mut worker = Self {
            child: None,
            socket: BufReader::new(stream),
        };
        writeln!(worker.socket.get_mut(), "{}", processor())?;
        let mut reply = String::new();
        worker.socket.read_line(&mut reply)?;
        ensure!(
            reply == "ready\n",
            "El motor compartido usa otro procesador"
        );
        Ok(worker)
    }

    fn shared(path: &Path) -> Result<Self> {
        let socket = socket_path().context("Falta XDG_RUNTIME_DIR")?;
        if let Ok(worker) = Self::connect(&socket) {
            eprintln!("Motor de dictado ya cargado");
            return Ok(worker);
        }
        // Grupo propio: el motor sigue vivo cuando se cierra la barra.
        let mut child = Command::new(std::env::current_exe()?)
            .arg("--serve")
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(if debug() {
                Stdio::inherit()
            } else {
                Stdio::null()
            })
            .process_group(0)
            .spawn()?;
        let mut line = String::new();
        BufReader::new(child.stdout.take().context("Sin salida del motor")?)
            .read_line(&mut line)?;
        ensure!(line == "listening\n", "No se inició el motor compartido");
        Self::connect(&socket)
    }

    fn request(&mut self, packet: &[u8]) -> Result<Prediction> {
        self.socket.get_mut().write_all(packet)?;
        let mut result = String::new();
        ensure!(self.socket.read_line(&mut result)? > 0, "El motor se cerró");
        Ok(serde_json::from_str(&result)?)
    }
}

pub struct Engine {
    path: PathBuf,
    worker: Option<Worker>,
    packet: Vec<u8>,
    recovered: bool,
}
impl Engine {
    pub fn load(path: &Path) -> Result<Self> {
        let mut recovered = false;
        let shared = if std::env::var("KITT_DICTATION_SHARED").as_deref() == Ok("0") {
            Err(anyhow::anyhow!("desactivado"))
        } else {
            Worker::shared(path)
        };
        let worker = shared
            .or_else(|err| {
                eprintln!("Motor compartido no disponible ({err}); se abre uno propio");
                Worker::private(path, false)
            })
            .or_else(|err| {
                eprintln!("{err}: reintentando el inicio en CPU");
                recovered = true;
                Worker::private(path, true)
            })?;
        Ok(Self {
            path: path.to_owned(),
            worker: Some(worker),
            recovered,
            packet: Vec::with_capacity(261 + 4 * (LIMIT + FRAME)),
        })
    }

    pub fn predict(
        &mut self,
        samples: &[f32],
        lang: &str,
        align: bool,
        clean: bool,
    ) -> Result<Prediction> {
        self.packet.clear();
        self.packet
            .extend_from_slice(&(samples.len() as u32).to_le_bytes());
        self.packet
            .push(if align { ALIGN } else { 0 } | if clean { CLEAN } else { 0 });
        self.packet.push(u8::try_from(lang.len())?);
        self.packet.extend_from_slice(lang.as_bytes());
        self.packet
            .extend(samples.iter().flat_map(|v| v.to_le_bytes()));
        let result = self
            .worker
            .as_mut()
            .context("Sin motor")?
            .request(&self.packet);
        if let Err(err) = &result
            && !self.recovered
        {
            self.recovered = true;
            eprintln!("Falló la inferencia ({err}); recuperando el mismo audio en CPU");
            drop(self.worker.take());
            let worker = self.worker.insert(Worker::private(&self.path, true)?);
            return worker.request(&self.packet);
        }
        result
    }
}

enum End {
    // El cliente cerró o cortó la conexión.
    Closed,
    // Falló el modelo: no seguir sirviendo con él.
    Failed(anyhow::Error),
}

fn session(model: &mut Backend, input: &mut impl Read, output: &mut impl Write) -> End {
    let mut bytes = vec![0; (LIMIT + FRAME) * 4];
    let mut samples = Vec::with_capacity(LIMIT + FRAME);
    let mut lang = [0; 255];
    let mut header = [0; 6];
    loop {
        if input.read_exact(&mut header).is_err() {
            return End::Closed;
        }
        let count = u32::from_le_bytes(header[..4].try_into().unwrap()) as usize;
        if count > LIMIT + FRAME {
            return End::Closed;
        }
        let language = &mut lang[..header[5] as usize];
        let pcm = &mut bytes[..count * 4];
        if input.read_exact(language).is_err() || input.read_exact(pcm).is_err() {
            return End::Closed;
        }
        let Ok(language) = std::str::from_utf8(language) else {
            return End::Closed;
        };
        samples.clear();
        samples.extend(
            pcm.chunks_exact(4)
                .map(|v| f32::from_le_bytes(v.try_into().unwrap())),
        );
        let flags = header[4];
        let result = match model.predict(&samples, language, flags & ALIGN != 0, flags & CLEAN != 0)
        {
            Ok(result) => result,
            Err(err) => return End::Failed(err),
        };
        let sent = serde_json::to_writer(&mut *output, &result)
            .map_err(io::Error::from)
            .and_then(|_| writeln!(output))
            .and_then(|_| output.flush());
        if sent.is_err() {
            return End::Closed;
        }
    }
}

/// Motor privado de un solo dictado, por stdin y stdout.
pub fn run(path: &Path) -> Result<()> {
    let mut model = Backend::load(path)?;
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    writeln!(output, "ready")?;
    output.flush()?;
    match session(&mut model, &mut input, &mut output) {
        End::Closed => Ok(()),
        End::Failed(err) => Err(err),
    }
}

// Borra el socket solo si sigue siendo el de este proceso.
fn remove_own(socket: &Path, inode: u64) {
    if std::fs::metadata(socket).is_ok_and(|m| m.ino() == inode) {
        let _ = std::fs::remove_file(socket);
    }
}

/// Motor compartido: carga el modelo una vez y atiende un dictado a la vez.
pub fn serve(path: &Path) -> Result<()> {
    let socket = socket_path().context("Falta XDG_RUNTIME_DIR")?;
    let mut model = Backend::load(path)?;
    // Calentar CPU o Vulkan antes del primer dictado.
    let started = Instant::now();
    let _ = model.predict(&vec![0.; RATE / 2], "es", false, false);
    eprintln!("Motor calentado en {:?}", started.elapsed());
    let _ = std::fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket)?;
    let inode = std::fs::metadata(&socket)?.ino();
    println!("listening");
    io::stdout().flush()?;

    let busy = Arc::new(AtomicBool::new(false));
    let last = Arc::new(Mutex::new(Instant::now()));
    {
        let (busy, last, socket) = (busy.clone(), last.clone(), socket.clone());
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_secs(30));
                let idle = last.lock().unwrap_or_else(|e| e.into_inner()).elapsed();
                if !busy.load(Ordering::Acquire) && idle >= IDLE {
                    eprintln!("Motor sin uso durante {idle:?}; se libera la memoria");
                    remove_own(&socket, inode);
                    std::process::exit(0);
                }
            }
        });
    }

    let wanted = processor();
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        busy.store(true, Ordering::Release);
        let mut reader = BufReader::new(stream);
        let mut hello = String::new();
        let end = if reader.read_line(&mut hello).is_err() {
            End::Closed
        } else if hello.trim_end() != wanted {
            // Otro procesador: dejar paso a un motor nuevo antes de responder.
            remove_own(&socket, inode);
            let _ = reader.get_mut().write_all(b"stale\n");
            return Ok(());
        } else if reader.get_mut().write_all(b"ready\n").is_err() {
            End::Closed
        } else {
            let mut output = match reader.get_ref().try_clone() {
                Ok(output) => output,
                Err(_) => {
                    busy.store(false, Ordering::Release);
                    continue;
                }
            };
            session(&mut model, &mut reader, &mut output)
        };
        *last.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
        busy.store(false, Ordering::Release);
        if let End::Failed(err) = end {
            remove_own(&socket, inode);
            bail!("El motor compartido falló: {err}");
        }
    }
    Ok(())
}
