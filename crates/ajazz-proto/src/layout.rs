//! Correspondencia entre posición física e índice del protocolo.
//!
//! Captura (protocol.md §3): los índices van por columnas, de derecha a
//! izquierda y de arriba abajo; la franja vertical son las celdas 16–18.
//!
//! ```text
//! 13 10  7  4  1 | 16
//! 14 11  8  5  2 | 17
//! 15 12  9  6  3 | 18
//! ```

use crate::Model;

/// Índice de celda tal como lo usa el protocolo (1-based).
pub type KeyIndex = u8;

/// Posición visual de una celda.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Position {
    /// Tecla con botón: fila y columna desde arriba a la izquierda (0-based).
    Key { row: u8, col: u8 },
    /// Celda de la franja sin botón, de arriba abajo (0-based).
    Strip(u8),
}

impl Position {
    pub fn index(self, m: &Model) -> Option<KeyIndex> {
        match self {
            Position::Key { row, col } if row < m.rows && col < m.cols => {
                Some((m.cols - 1 - col) * m.rows + row + 1)
            }
            Position::Strip(i) if i < m.strip_cells => Some(m.keys + 1 + i),
            _ => None,
        }
    }

    pub fn from_index(idx: KeyIndex, m: &Model) -> Option<Position> {
        if (1..=m.keys).contains(&idx) {
            let z = idx - 1;
            Some(Position::Key {
                row: z % m.rows,
                col: m.cols - 1 - z / m.rows,
            })
        } else if idx > m.keys && idx <= m.cells() {
            Some(Position::Strip(idx - m.keys - 1))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AKP153E_V3 as M;

    #[test]
    fn matches_captured_map() {
        let expected = [[13, 10, 7, 4, 1], [14, 11, 8, 5, 2], [15, 12, 9, 6, 3]];
        for (row, line) in expected.iter().enumerate() {
            for (col, &idx) in line.iter().enumerate() {
                let p = Position::Key {
                    row: row as u8,
                    col: col as u8,
                };
                assert_eq!(p.index(&M), Some(idx));
                assert_eq!(Position::from_index(idx, &M), Some(p));
            }
        }
        for i in 0..3 {
            assert_eq!(Position::Strip(i).index(&M), Some(16 + i));
            assert_eq!(Position::from_index(16 + i, &M), Some(Position::Strip(i)));
        }
    }

    #[test]
    fn startup_order_is_reading_columns_right_to_left() {
        // Orden de los 18 BAT en la captura de arranque.
        let order = [
            13, 10, 7, 4, 1, 14, 11, 8, 5, 2, 15, 12, 9, 6, 3, 16, 17, 18,
        ];
        let mut ours = Vec::new();
        for row in 0..3 {
            for col in 0..5 {
                ours.push(Position::Key { row, col }.index(&M).unwrap());
            }
        }
        ours.extend((0..3).map(|i| Position::Strip(i).index(&M).unwrap()));
        assert_eq!(ours, order);
    }

    #[test]
    fn out_of_range() {
        assert_eq!(Position::from_index(0, &M), None);
        assert_eq!(Position::from_index(19, &M), None);
        assert_eq!(Position::Key { row: 3, col: 0 }.index(&M), None);
    }
}
