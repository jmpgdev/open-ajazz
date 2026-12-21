//! Comandos host → dispositivo (protocol.md §2). Offsets sin report ID.

use crate::{KeyIndex, Model, CRT};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// `CRT..DIS`: despertar pantalla. Estado: captura.
    WakeScreen,
    /// `CRT..HAN`: apagar pantalla. Estado: estático (pendiente de captura).
    ScreenOff,
    /// `CRT..CONNECT`: keep-alive cada 10 s. Estado: captura.
    KeepAlive,
    /// `CRT..LIG`, byte 10 = 0..=100. Estado: captura.
    Brightness(u8),
    /// `CRT..CLE`, byte 11 = índice. Estado: estático.
    ClearKey(KeyIndex),
    /// `CRT..CLE`, byte 11 = `FF`. Estado: captura.
    ClearAll,
    /// `CRT..BAT`, 10–11 = tamaño u16 BE, 12 = índice. Tras él van los bytes
    /// del JPEG troceados. Estado: captura.
    ImageHeader { len: usize, key: KeyIndex },
    /// `CRT..STP`: aplica las imágenes enviadas. Estado: captura.
    Flush,
    /// `CRT..QUCMD` + parámetros en 10.. . Significado desconocido; solo se
    /// usa con [`crate::QUCMD_STARTUP`]. Estado: captura.
    QuCmd([u8; 6]),
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum EncodeError {
    #[error("imagen de {0} bytes: el máximo es 65535")]
    ImageTooLarge(usize),
    #[error("índice de tecla {0} fuera de rango")]
    BadKey(KeyIndex),
}

impl Command {
    /// Codifica el comando en un payload de `model.packet_size` bytes.
    pub fn encode(&self, model: &Model) -> Result<Vec<u8>, EncodeError> {
        let mut b = vec![0u8; model.packet_size];
        b[..5].copy_from_slice(&CRT);
        let verb: &[u8] = match self {
            Command::WakeScreen => b"DIS",
            Command::ScreenOff => b"HAN",
            Command::KeepAlive => b"CONNECT",
            Command::Brightness(_) => b"LIG",
            Command::ClearKey(_) | Command::ClearAll => b"CLE",
            Command::ImageHeader { .. } => b"BAT",
            Command::Flush => b"STP",
            Command::QuCmd(_) => b"QUCMD",
        };
        b[5..5 + verb.len()].copy_from_slice(verb);

        match *self {
            Command::Brightness(v) => b[10] = v.min(100),
            Command::ClearKey(k) => {
                check_key(model, k)?;
                b[11] = k;
            }
            Command::ClearAll => b[11] = 0xFF,
            Command::ImageHeader { len, key } => {
                check_key(model, key)?;
                let len = u16::try_from(len).map_err(|_| EncodeError::ImageTooLarge(len))?;
                b[10..12].copy_from_slice(&len.to_be_bytes());
                b[12] = key;
            }
            Command::QuCmd(p) => b[10..16].copy_from_slice(&p),
            _ => {}
        }
        Ok(b)
    }
}

fn check_key(model: &Model, k: KeyIndex) -> Result<(), EncodeError> {
    if (1..=model.cells()).contains(&k) {
        Ok(())
    } else {
        Err(EncodeError::BadKey(k))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{frame, AKP153E_V3 as M, QUCMD_STARTUP};

    fn hex(s: &str) -> Vec<u8> {
        let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    /// Prefijo del paquete real en el cable (con report ID).
    fn wire_starts_with(cmd: Command, expected_hex: &str) {
        let payload = cmd.encode(&M).unwrap();
        let frames = frame(&M, &payload);
        assert_eq!(frames.len(), 1);
        let exp = hex(expected_hex);
        assert_eq!(&frames[0][..exp.len()], &exp[..], "{cmd:?}");
        assert!(frames[0][exp.len()..].iter().all(|&b| b == 0), "{cmd:?}");
    }

    #[test]
    fn image_header_matches_capture() {
        // Captura de arranque: 00 435254 0000 424154 0000 0b30 0a
        wire_starts_with(
            Command::ImageHeader {
                len: 0x0b30,
                key: 10,
            },
            "00 435254 0000 424154 0000 0b30 0a",
        );
    }

    #[test]
    fn qucmd_matches_capture() {
        wire_starts_with(
            Command::QuCmd(QUCMD_STARTUP),
            "0043525400005155434d44111100110011",
        );
    }

    #[test]
    fn brightness_25_matches_capture() {
        wire_starts_with(Command::Brightness(25), "00 435254 0000 4c4947 0000 19");
    }

    #[test]
    fn brightness_is_clamped() {
        let b = Command::Brightness(250).encode(&M).unwrap();
        assert_eq!(b[10], 100);
    }

    #[test]
    fn clear_all_and_simple_verbs() {
        wire_starts_with(Command::ClearAll, "00 435254 0000 434c45 000000 ff");
        wire_starts_with(Command::WakeScreen, "00 435254 0000 444953");
        wire_starts_with(Command::Flush, "00 435254 0000 535450");
        wire_starts_with(Command::KeepAlive, "00 435254 0000 434f4e4e454354");
    }

    #[test]
    fn errors() {
        assert_eq!(
            Command::ImageHeader {
                len: 70_000,
                key: 1
            }
            .encode(&M),
            Err(EncodeError::ImageTooLarge(70_000))
        );
        assert_eq!(Command::ClearKey(0).encode(&M), Err(EncodeError::BadKey(0)));
        assert_eq!(
            Command::ClearKey(19).encode(&M),
            Err(EncodeError::BadKey(19))
        );
    }
}
