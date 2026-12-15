// El supervisor conserva el audio y el estado del dictado. Solo la inferencia
// vive en el subproceso: si falla el controlador, repetir el tramo una vez en CPU.
use crate::{
    FRAME, LIMIT,
    backend::{Backend, Prediction},
};
use anyhow::{Context, Result, ensure};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    os::{fd::OwnedFd, unix::net::UnixStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::Duration,
};

struct Worker {
    child: Child,
    socket: BufReader<UnixStream>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Worker {
    fn open(path: &Path, cpu: bool) -> Result<Self> {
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
            child,
            socket: BufReader::new(parent),
        };
        let mut ready = String::new();
        worker.socket.read_line(&mut ready)?;
        ensure!(ready == "ready\n", "No se inició el motor de dictado");
        Ok(worker)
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
        let worker = Worker::open(path, false).or_else(|err| {
            eprintln!("{err}: reintentando el inicio en CPU");
            recovered = true;
            Worker::open(path, true)
        })?;
        Ok(Self {
            path: path.to_owned(),
            worker: Some(worker),
            recovered,
            packet: Vec::with_capacity(261 + 4 * (LIMIT + FRAME)),
        })
    }

    pub fn predict(&mut self, samples: &[f32], lang: &str, align: bool) -> Result<Prediction> {
        self.packet.clear();
        self.packet
            .extend_from_slice(&(samples.len() as u32).to_le_bytes());
        self.packet.push(align.into());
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
            let worker = self.worker.insert(Worker::open(&self.path, true)?);
            return worker.request(&self.packet);
        }
        result
    }
}

pub fn run(path: &Path) -> Result<()> {
    let mut model = Backend::load(path)?;
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    writeln!(output, "ready")?;
    output.flush()?;
    let mut bytes = vec![0; (LIMIT + FRAME) * 4];
    let mut samples = Vec::with_capacity(LIMIT + FRAME);
    let mut lang = [0; 255];
    let mut header = [0; 6];
    while input.read_exact(&mut header).is_ok() {
        let count = u32::from_le_bytes(header[..4].try_into()?) as usize;
        ensure!(count <= LIMIT + FRAME, "Tramo demasiado largo");
        let language = &mut lang[..header[5] as usize];
        input.read_exact(language)?;
        let pcm = &mut bytes[..count * 4];
        input.read_exact(pcm)?;
        samples.clear();
        samples.extend(
            pcm.chunks_exact(4)
                .map(|v| f32::from_le_bytes(v.try_into().unwrap())),
        );
        let result = model.predict(&samples, std::str::from_utf8(language)?, header[4] != 0)?;
        serde_json::to_writer(&mut output, &result)?;
        writeln!(output)?;
        output.flush()?;
    }
    Ok(())
}
