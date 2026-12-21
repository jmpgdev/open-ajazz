//! Parámetros de cada modelo.

/// Rotación que hay que aplicar a la imagen antes de codificarla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rotation {
    None,
    Cw90,
    Rot180,
    Ccw90,
}

/// Formato de imagen que acepta una celda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageSpec {
    pub width: u32,
    pub height: u32,
    pub rotation: Rotation,
    /// Volteo horizontal tras rotar (algunos Mirabox lo necesitan).
    pub mirror: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    pub name: &'static str,
    pub vid: u16,
    pub pid: u16,
    /// Bytes útiles de cada escritura (sin report ID).
    pub packet_size: usize,
    /// Bytes de cada informe de entrada.
    pub input_size: usize,
    pub report_id: u8,
    /// Teclas físicas con pantalla (índices 1..=keys).
    pub keys: u8,
    /// Celdas de la franja sin botón (índices keys+1..=keys+strip_cells).
    pub strip_cells: u8,
    pub rows: u8,
    pub cols: u8,
    pub key_image: ImageSpec,
    pub strip_image: ImageSpec,
}

/// AKP153E con firmware V3 (`V3.AKP153E.01.002`), la unidad de referencia.
///
/// VID/PID, tamaños de paquete, nº de teclas y franja: **captura**.
/// Tamaño y orientación de las imágenes: **hipótesis** (pendiente de calibrar
/// con una imagen de prueba; se pueden sobrescribir en la configuración).
pub const AKP153E_V3: Model = Model {
    name: "AKP153E (V3)",
    vid: 0x0300,
    pid: 0x3010,
    packet_size: 1024,
    input_size: 512,
    report_id: 0x00,
    keys: 15,
    strip_cells: 3,
    rows: 3,
    cols: 5,
    key_image: ImageSpec {
        width: 96,
        height: 96,
        rotation: Rotation::Cw90,
        mirror: false,
    },
    strip_image: ImageSpec {
        width: 96,
        height: 96,
        rotation: Rotation::Cw90,
        mirror: false,
    },
};

impl Model {
    /// Número total de celdas con imagen (teclas + franja).
    pub fn cells(&self) -> u8 {
        self.keys + self.strip_cells
    }

    pub fn by_vid_pid(vid: u16, pid: u16) -> Option<Model> {
        [AKP153E_V3]
            .into_iter()
            .find(|m| m.vid == vid && m.pid == pid)
    }
}
