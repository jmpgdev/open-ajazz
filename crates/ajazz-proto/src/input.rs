//! Mensajes dispositivo → host (protocol.md §3).

use crate::KeyIndex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// `ACK\0\0OK\0\0` + 9 = tecla, 10 = estado (`01` pulsar, `00` soltar).
    /// Estado: captura.
    Key { index: KeyIndex, pressed: bool },
    /// `ACK\0\0OK` sin tecla (byte 9 = 0): confirmación.
    Ack,
    /// `CRT\0\0MOD`, byte 10 = modo. Estado: estático.
    Mode(u8),
    /// Cualquier otro mensaje; se conserva para depurar.
    Other(Vec<u8>),
}

impl Event {
    /// Analiza un informe de entrada tal como lo devuelve hidapi (sin report
    /// ID). Devuelve `None` si está vacío.
    pub fn parse(buf: &[u8]) -> Option<Event> {
        if buf.is_empty() {
            return None;
        }
        if buf.len() >= 11 && buf.starts_with(b"ACK\0\0OK") {
            return Some(match buf[9] {
                0 => Event::Ack,
                k => Event::Key {
                    index: k,
                    pressed: buf[10] != 0,
                },
            });
        }
        if buf.len() >= 11 && buf.starts_with(b"CRT\0\0MOD") {
            return Some(Event::Mode(buf[10]));
        }
        let end = buf.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
        Some(Event::Other(buf[..end].to_vec()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(prefix_hex: &str) -> Vec<u8> {
        let mut v: Vec<u8> = (0..prefix_hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&prefix_hex[i..i + 2], 16).unwrap())
            .collect();
        v.resize(512, 0);
        v
    }

    #[test]
    fn key_events_from_capture() {
        // Captura 04: tecla 13 pulsada, tecla 7 soltada.
        assert_eq!(
            Event::parse(&report("41434b00004f4b00000d01")),
            Some(Event::Key {
                index: 13,
                pressed: true
            })
        );
        assert_eq!(
            Event::parse(&report("41434b00004f4b00000700")),
            Some(Event::Key {
                index: 7,
                pressed: false
            })
        );
    }

    #[test]
    fn ack_and_other() {
        assert_eq!(
            Event::parse(&report("41434b00004f4b00000000")),
            Some(Event::Ack)
        );
        assert_eq!(
            Event::parse(&report("6572726f72")),
            Some(Event::Other(b"error".to_vec()))
        );
        assert_eq!(Event::parse(&[]), None);
    }
}
