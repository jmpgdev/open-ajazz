//! `ajazzd`: daemon ligero para AJAZZ Stream Dock.
//!
//! ```text
//! ajazzd [CONFIG]          arranca (por defecto ~/.config/ajazz/config.toml)
//! ajazzd --check [CONFIG]  valida la configuración y sale
//! ajazzd --list            lista los dispositivos compatibles
//! ajazzd --calibrate       pinta el índice en cada celda para calibrar
//! ```

mod app;
mod config;
mod render;
mod system;
mod widgets;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ajazz_hid::{Device, Reader};
use ajazz_proto::{Command, Event, ImageSpec, KeyIndex, Model, Rotation};
use anyhow::{bail, Context, Result};
use hidapi::HidApi;

use crate::app::{App, Sink};
use crate::config::{Config, ImageOverride};

enum Msg {
    Key(KeyIndex, bool),
    Disconnected,
    Quit,
}

struct HidSink(Arc<Device>);

impl Sink for HidSink {
    fn command(&mut self, c: &Command) -> Result<()> {
        Ok(self.0.send(c)?)
    }
    fn image(&mut self, key: KeyIndex, jpeg: &[u8]) -> Result<()> {
        Ok(self.0.send_image(key, jpeg)?)
    }
}

fn default_config() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    base.unwrap_or_else(|| PathBuf::from("."))
        .join("ajazz")
        .join("config.toml")
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |f: &str| args.iter().any(|a| a == f);
    let path = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .map(PathBuf::from)
        .unwrap_or_else(default_config);

    if flag("--help") || flag("-h") {
        println!("{}", include_str!("usage.txt"));
        return Ok(());
    }
    if flag("--list") {
        return list();
    }
    if flag("--calibrate") {
        let cfg = Config::load(&path).ok();
        return calibrate(cfg.as_ref());
    }
    let cfg = Config::load(&path)?;
    if flag("--check") {
        println!(
            "{}: correcto ({} escenas)",
            path.display(),
            cfg.scenes.len()
        );
        return Ok(());
    }
    run(cfg)
}

fn list() -> Result<()> {
    let api = HidApi::new()?;
    let found = ajazz_hid::list(&api);
    if found.is_empty() {
        println!("No hay dispositivos compatibles conectados.");
    }
    for f in found {
        println!(
            "{} — producto {:?}, serie {:?}",
            f.model.name,
            f.product.as_deref().unwrap_or("?"),
            f.serial
                .as_deref()
                .map(|s| &s[s.len().saturating_sub(4)..])
                .unwrap_or("?"),
        );
    }
    Ok(())
}

fn apply(spec: &mut ImageSpec, o: Option<ImageOverride>) -> Result<()> {
    if let Some(o) = o {
        spec.width = o.width;
        spec.height = o.height;
        spec.mirror = o.mirror;
        spec.rotation = match o.rotate {
            0 => Rotation::None,
            90 => Rotation::Cw90,
            180 => Rotation::Rot180,
            270 => Rotation::Ccw90,
            r => bail!("rotate debe ser 0, 90, 180 o 270 (no {r})"),
        };
    }
    Ok(())
}

fn model_for(dev: &Device, cfg: Option<&Config>) -> Result<Model> {
    let mut m = *dev.model();
    if let Some(cfg) = cfg {
        apply(&mut m.key_image, cfg.device.key_image)?;
        apply(&mut m.strip_image, cfg.device.strip_image)?;
    }
    Ok(m)
}

fn calibrate(cfg: Option<&Config>) -> Result<()> {
    let api = HidApi::new()?;
    let dev = Device::open_first(&api)?;
    let model = model_for(&dev, cfg)?;
    let font = cfg.and_then(|c| c.device.font.as_deref().map(|p| c.resolve(p)));
    let mut r = render::Renderer::new(font.as_deref(), 90);
    for c in ajazz_proto::startup_commands(cfg.map_or(25, |c| c.device.brightness)) {
        dev.send(&c)?;
    }
    for i in 1..=model.cells() {
        let spec = if i > model.keys {
            model.strip_image
        } else {
            model.key_image
        };
        dev.send_image(i, &r.calibration_jpeg(i, &spec)?)?;
    }
    dev.flush()?;
    println!(
        "Imagen de prueba enviada (teclas {}×{}, franja {}×{}).\n\
         Cada celda debe mostrar su número derecho, con el triángulo rojo arriba a la izquierda.\n\
         Si no, ajusta [device.key_image] / [device.strip_image] (width, height, rotate, mirror).\n\
         Pulsa Ctrl+C para salir.",
        model.key_image.width,
        model.key_image.height,
        model.strip_image.width,
        model.strip_image.height
    );
    let quit = Arc::new(AtomicBool::new(false));
    let q = quit.clone();
    ctrlc::set_handler(move || q.store(true, Ordering::SeqCst))?;
    let mut last = Instant::now();
    while !quit.load(Ordering::SeqCst) {
        if let Ok(Some(Event::Key {
            index,
            pressed: true,
        })) = dev.read(Duration::from_millis(500))
        {
            println!("tecla {index}");
        }
        if last.elapsed() >= Duration::from_secs(ajazz_proto::KEEPALIVE_INTERVAL_SECS) {
            dev.send(&Command::KeepAlive)?;
            last = Instant::now();
        }
    }
    dev.send(&Command::ClearAll)?;
    dev.flush()?;
    Ok(())
}

fn run(cfg: Config) -> Result<()> {
    let (tx, rx) = mpsc::channel::<Msg>();
    let quit_tx = tx.clone();
    ctrlc::set_handler(move || {
        let _ = quit_tx.send(Msg::Quit);
    })
    .context("no se pudo instalar el manejador de Ctrl+C")?;

    let mut api = HidApi::new()?;
    let mut app: Option<App> = None;
    let mut cfg = Some(cfg);
    let mut waiting_logged = false;

    loop {
        api.refresh_devices()?;
        let dev = match Device::open_first(&api) {
            Ok(d) => Arc::new(d),
            Err(e) => {
                if !waiting_logged {
                    log::info!("esperando dispositivo ({e})…");
                    waiting_logged = true;
                }
                match rx.recv_timeout(Duration::from_secs(2)) {
                    Ok(Msg::Quit) => return Ok(()),
                    _ => continue,
                }
            }
        };
        waiting_logged = false;
        log::info!("conectado: {}", dev.model().name);

        let app = match app.as_mut() {
            Some(a) => a,
            None => {
                let c = cfg.take().expect("config");
                let model = model_for(&dev, Some(&c))?;
                app.insert(App::new(c, model))
            }
        };

        let rd = match dev.reader(&api) {
            Ok(r) => r,
            Err(e) => {
                log::warn!("no se pudo abrir el lector: {e}");
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
        };
        let stop = Arc::new(AtomicBool::new(false));
        let reader = spawn_reader(rd, tx.clone(), stop.clone());
        let mut sink = HidSink(dev.clone());

        let result = session(app, &mut sink, &rx);
        stop.store(true, Ordering::SeqCst);
        let _ = reader.join();
        match result {
            Ok(true) => {
                if let Err(e) = app.stop(&mut sink) {
                    log::warn!("al cerrar: {e:#}");
                }
                log::info!("adiós");
                return Ok(());
            }
            Ok(false) => log::warn!("dispositivo desconectado; reintentando…"),
            Err(e) => log::warn!("error de comunicación: {e:#}; reintentando…"),
        }
        // Vaciar eventos antiguos antes de reconectar.
        while let Ok(m) = rx.try_recv() {
            if matches!(m, Msg::Quit) {
                return Ok(());
            }
        }
    }
}

/// Bucle de una conexión. `Ok(true)` = salir; `Ok(false)` = desconectado.
fn session(app: &mut App, sink: &mut HidSink, rx: &mpsc::Receiver<Msg>) -> Result<bool> {
    app.start(sink)?;
    log::info!("escena «{}»", app.scene_name());
    loop {
        let wait = app.deadline().saturating_duration_since(Instant::now());
        match rx.recv_timeout(wait) {
            Ok(Msg::Key(i, p)) => app.key(sink, i, p)?,
            Ok(Msg::Disconnected) => return Ok(false),
            Ok(Msg::Quit) => return Ok(true),
            Err(RecvTimeoutError::Timeout) => app.tick(sink)?,
            Err(RecvTimeoutError::Disconnected) => return Ok(true),
        }
    }
}

/// Hilo lector: lecturas bloqueantes (con timeout para poder parar). Tolera
/// errores sueltos, como la app oficial; varios seguidos = desconexión.
fn spawn_reader(
    dev: Reader,
    tx: mpsc::Sender<Msg>,
    stop: Arc<AtomicBool>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut errors = 0;
        while !stop.load(Ordering::SeqCst) {
            match dev.read(Duration::from_secs(2)) {
                Ok(Some(Event::Key { index, pressed })) => {
                    errors = 0;
                    if tx.send(Msg::Key(index, pressed)).is_err() {
                        break;
                    }
                }
                Ok(Some(other)) => {
                    errors = 0;
                    log::trace!("← {other:?}");
                }
                Ok(None) => errors = 0,
                Err(e) => {
                    errors += 1;
                    log::debug!("lectura: {e}");
                    if errors >= 5 {
                        let _ = tx.send(Msg::Disconnected);
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
            }
        }
    })
}
