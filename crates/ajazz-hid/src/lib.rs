//! Transporte: abre el dispositivo con hidapi y envía/recibe paquetes del
//! protocolo. Sin polling activo: las lecturas bloquean con timeout.

use std::ffi::CString;
use std::sync::Mutex;
use std::time::Duration;

use ajazz_proto::{frame, Command, EncodeError, Event, KeyIndex, Model};
use hidapi::{HidApi, HidDevice};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("hidapi: {0}")]
    Hid(#[from] hidapi::HidError),
    #[error(transparent)]
    Encode(#[from] EncodeError),
    #[error("no se encontró ningún dispositivo compatible")]
    NotFound,
    #[error("escritura incompleta: {written} de {expected} bytes")]
    ShortWrite { written: usize, expected: usize },
}

pub type Result<T> = std::result::Result<T, Error>;

/// Un dispositivo encontrado en el bus, aún sin abrir.
#[derive(Debug, Clone)]
pub struct Found {
    pub model: Model,
    pub path: CString,
    pub serial: Option<String>,
    pub product: Option<String>,
}

/// Lista los dispositivos compatibles conectados.
pub fn list(api: &HidApi) -> Vec<Found> {
    api.device_list()
        .filter_map(|d| {
            let model = Model::by_vid_pid(d.vendor_id(), d.product_id())?;
            // La interfaz 0 es la de control (MI_00 en Windows).
            if d.interface_number() > 0 {
                return None;
            }
            Some(Found {
                model,
                path: d.path().to_owned(),
                serial: d.serial_number().map(str::to_owned),
                product: d.product_string().map(str::to_owned),
            })
        })
        .collect()
}

/// Manejador de escritura. Se puede compartir entre hilos (`Arc<Device>`).
pub struct Device {
    dev: Mutex<HidDevice>,
    model: Model,
    path: CString,
}

/// Manejador de lectura independiente, para un hilo lector que bloquea sin
/// frenar las escrituras. Es un segundo `open` del mismo dispositivo
/// (en macOS requiere la apertura compartida de hidapi).
pub struct Reader {
    dev: HidDevice,
    model: Model,
}

fn read_event(dev: &HidDevice, model: &Model, timeout: Duration) -> Result<Option<Event>> {
    let mut buf = vec![0u8; model.input_size + 1];
    let ms = i32::try_from(timeout.as_millis()).unwrap_or(i32::MAX);
    let n = dev.read_timeout(&mut buf, ms)?;
    Ok(Event::parse(&buf[..n]))
}

impl Reader {
    /// Espera un mensaje del dispositivo. `Ok(None)` si vence el timeout.
    pub fn read(&self, timeout: Duration) -> Result<Option<Event>> {
        read_event(&self.dev, &self.model, timeout)
    }
}

impl Device {
    pub fn open(api: &HidApi, found: &Found) -> Result<Device> {
        let dev = api.open_path(&found.path)?;
        dev.set_blocking_mode(true)?;
        Ok(Device {
            dev: Mutex::new(dev),
            model: found.model,
            path: found.path.clone(),
        })
    }

    /// Abre un segundo manejador solo para leer.
    pub fn reader(&self, api: &HidApi) -> Result<Reader> {
        let dev = api.open_path(&self.path)?;
        dev.set_blocking_mode(true)?;
        Ok(Reader {
            dev,
            model: self.model,
        })
    }

    /// Abre el primer dispositivo compatible.
    pub fn open_first(api: &HidApi) -> Result<Device> {
        let found = list(api).into_iter().next().ok_or(Error::NotFound)?;
        Device::open(api, &found)
    }

    pub fn model(&self) -> &Model {
        &self.model
    }

    fn write_payload(&self, payload: &[u8]) -> Result<()> {
        let dev = self.dev.lock().unwrap_or_else(|e| e.into_inner());
        for pkt in frame(&self.model, payload) {
            let n = dev.write(&pkt)?;
            if n < pkt.len() {
                return Err(Error::ShortWrite {
                    written: n,
                    expected: pkt.len(),
                });
            }
        }
        Ok(())
    }

    pub fn send(&self, cmd: &Command) -> Result<()> {
        log::trace!("→ {cmd:?}");
        self.write_payload(&cmd.encode(&self.model)?)
    }

    /// Envía un JPEG ya preparado (tamaño y rotación del modelo) a una celda.
    /// No llama a `Flush`: agrupa varias imágenes y luego [`Device::flush`].
    pub fn send_image(&self, key: KeyIndex, jpeg: &[u8]) -> Result<()> {
        self.send(&Command::ImageHeader {
            len: jpeg.len(),
            key,
        })?;
        self.write_payload(jpeg)
    }

    pub fn flush(&self) -> Result<()> {
        self.send(&Command::Flush)
    }

    /// Lee por el manejador de escritura (útil en herramientas de un solo
    /// hilo; el daemon usa [`Device::reader`]). `Ok(None)` si vence el timeout.
    ///
    /// hidapi puede devolver errores puntuales de lectura (visto en Windows);
    /// quien llame decide si reintentar.
    pub fn read(&self, timeout: Duration) -> Result<Option<Event>> {
        let dev = self.dev.lock().unwrap_or_else(|e| e.into_inner());
        read_event(&dev, &self.model, timeout)
    }
}
