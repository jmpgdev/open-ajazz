//! Protocolo HID de los AJAZZ / Mirabox Stream Dock, implementado a partir de
//! `docs/protocol.md` (clean-room). Este crate no hace E/S: solo construye y
//! analiza bytes, así que se prueba entero con paquetes reales capturados.
//!
//! Convención: los *payloads* no incluyen el report ID. [`frame`] lo antepone
//! y trocea en paquetes del tamaño del modelo.

mod command;
mod input;
mod layout;
mod model;

pub use command::{Command, EncodeError};
pub use input::Event;
pub use layout::{KeyIndex, Position};
pub use model::{ImageSpec, Model, Rotation, AKP153E_V3};

/// Prefijo común de todos los comandos: `CRT\0\0`.
pub const CRT: [u8; 5] = *b"CRT\0\0";

/// Trocea `payload` en escrituras HID de `model.packet_size` bytes, cada una
/// precedida del report ID. El último trozo se rellena con ceros.
///
/// Estado: estático (`SDDevice::writeDataToHidDevice`) + captura.
pub fn frame(model: &Model, payload: &[u8]) -> Vec<Vec<u8>> {
    let size = model.packet_size;
    if payload.is_empty() {
        return Vec::new();
    }
    payload
        .chunks(size)
        .map(|chunk| {
            let mut out = Vec::with_capacity(size + 1);
            out.push(model.report_id);
            out.extend_from_slice(chunk);
            out.resize(size + 1, 0);
            out
        })
        .collect()
}

/// Comandos que el software oficial envía al abrir el dispositivo, en orden
/// (captura, §2 "Secuencia de arranque"). Tras ellos van las imágenes y un
/// único [`Command::Flush`].
pub fn startup_commands(brightness: u8) -> Vec<Command> {
    vec![
        Command::WakeScreen,
        Command::Brightness(brightness),
        Command::QuCmd(QUCMD_STARTUP),
        Command::Brightness(brightness),
        Command::ClearAll,
    ]
}

/// Parámetros de `QUCMD` observados en el arranque. Significado desconocido:
/// se repiten tal cual (protocol.md §2.1).
pub const QUCMD_STARTUP: [u8; 6] = [0x11, 0x11, 0x00, 0x11, 0x00, 0x11];

/// Intervalo del keep-alive `CRT..CONNECT` observado (captura).
pub const KEEPALIVE_INTERVAL_SECS: u64 = 10;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_pads_and_prefixes_report_id() {
        let m = AKP153E_V3;
        let payload = vec![0xAB; m.packet_size + 3];
        let frames = frame(&m, &payload);
        assert_eq!(frames.len(), 2);
        assert!(frames.iter().all(|f| f.len() == m.packet_size + 1));
        assert_eq!(frames[0][0], 0x00);
        assert_eq!(frames[0][1], 0xAB);
        assert_eq!(&frames[1][1..4], &[0xAB; 3]);
        assert!(frames[1][4..].iter().all(|&b| b == 0));
    }

    #[test]
    fn frame_empty_payload_is_nothing() {
        assert!(frame(&AKP153E_V3, &[]).is_empty());
    }
}
