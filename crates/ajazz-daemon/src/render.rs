//! Composición de imágenes de tecla: fondo, icono, título y texto de widget.
//! El dispositivo solo recibe JPEG ya compuestos (como en la app oficial).

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use ab_glyph::{FontVec, PxScale};
use ajazz_proto::{ImageSpec, Rotation};
use anyhow::{Context, Result};
use image::{imageops, Rgb, RgbImage, Rgba, RgbaImage};

/// Lo que hay que dibujar en una celda.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Visual {
    pub bg: [u8; 3],
    pub fg: [u8; 3],
    pub icon: Option<PathBuf>,
    pub title: Option<String>,
    /// Texto grande centrado (widgets: hora, cuenta atrás…).
    pub big: Option<String>,
}

pub struct Renderer {
    font: Option<FontVec>,
    quality: u8,
    icons: HashMap<(PathBuf, u32, u32), Option<RgbaImage>>,
    jpegs: HashMap<u64, Vec<u8>>,
}

const FONT_CANDIDATES: &[&str] = &[
    "/System/Library/Fonts/Supplemental/Arial.ttf",
    "/System/Library/Fonts/Helvetica.ttc",
    "/Library/Fonts/Arial.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
    "C:\\Windows\\Fonts\\segoeui.ttf",
    "C:\\Windows\\Fonts\\arial.ttf",
];

fn load_font(path: &Path) -> Result<FontVec> {
    let bytes = std::fs::read(path).with_context(|| format!("fuente {}", path.display()))?;
    FontVec::try_from_vec_and_index(bytes, 0)
        .map_err(|e| anyhow::anyhow!("fuente {} no válida: {e}", path.display()))
}

impl Renderer {
    pub fn new(font: Option<&Path>, quality: u8) -> Renderer {
        let font = match font {
            Some(p) => match load_font(p) {
                Ok(f) => Some(f),
                Err(e) => {
                    log::warn!("{e:#}");
                    None
                }
            },
            None => FONT_CANDIDATES
                .iter()
                .map(Path::new)
                .filter(|p| p.exists())
                .find_map(|p| load_font(p).ok()),
        };
        if font.is_none() {
            log::warn!(
                "sin fuente: los títulos y widgets no mostrarán texto (configura device.font)"
            );
        }
        Renderer {
            font,
            quality: quality.clamp(1, 100),
            icons: HashMap::new(),
            jpegs: HashMap::new(),
        }
    }

    /// Devuelve el JPEG de `visual` para el formato `spec` (cacheado).
    pub fn jpeg(&mut self, visual: &Visual, spec: &ImageSpec) -> Result<Vec<u8>> {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        visual.hash(&mut h);
        (spec.width, spec.height, spec.rotation as u8, spec.mirror).hash(&mut h);
        let key = h.finish();
        if let Some(j) = self.jpegs.get(&key) {
            return Ok(j.clone());
        }
        let img = self.compose(visual, spec.width, spec.height);
        let img = orient(img, spec);
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, self.quality)
            .encode_image(&img)?;
        // Los widgets cambian cada minuto: limitar la caché para no crecer sin fin.
        if self.jpegs.len() > 512 {
            self.jpegs.clear();
        }
        self.jpegs.insert(key, out.clone());
        Ok(out)
    }

    fn icon(&mut self, path: &Path, w: u32, h: u32) -> Option<RgbaImage> {
        self.icons
            .entry((path.to_path_buf(), w, h))
            .or_insert_with(|| match image::open(path) {
                Ok(img) => Some(img.resize(w, h, imageops::FilterType::Triangle).to_rgba8()),
                Err(e) => {
                    log::warn!("icono {}: {e}", path.display());
                    None
                }
            })
            .clone()
    }

    fn compose(&mut self, v: &Visual, w: u32, h: u32) -> RgbImage {
        let [r, g, b] = v.bg;
        let mut canvas = RgbaImage::from_pixel(w, h, Rgba([r, g, b, 255]));
        let has_title = v.title.as_deref().is_some_and(|t| !t.is_empty());
        let title_h = if has_title { h / 5 } else { 0 };

        if let Some(path) = &v.icon {
            let area_h = h - title_h;
            if let Some(icon) = self.icon(path, w, area_h) {
                let x = (w - icon.width()) / 2;
                let y = (area_h - icon.height()) / 2;
                imageops::overlay(&mut canvas, &icon, i64::from(x), i64::from(y));
            }
        }

        let fg = Rgba([v.fg[0], v.fg[1], v.fg[2], 255]);
        if let Some(font) = &self.font {
            if let Some(big) = v.big.as_deref().filter(|s| !s.is_empty()) {
                let area_h = h - title_h;
                let lines: Vec<&str> = big.lines().collect();
                let n = lines.len().max(1) as f32;
                let size = fit_size(font, &lines, w as f32 * 0.9, area_h as f32 * 0.8 / n);
                let line_h = size * 1.1;
                let total = line_h * n;
                let mut y = (area_h as f32 - total) / 2.0;
                for line in lines {
                    let (tw, _) = imageproc::drawing::text_size(PxScale::from(size), font, line);
                    let x = (w as i32 - tw as i32) / 2;
                    imageproc::drawing::draw_text_mut(
                        &mut canvas,
                        fg,
                        x,
                        y as i32,
                        PxScale::from(size),
                        font,
                        line,
                    );
                    y += line_h;
                }
            }
            if let Some(title) = v.title.as_deref().filter(|s| !s.is_empty()) {
                let size = fit_size(font, &[title], w as f32 * 0.94, title_h as f32 * 0.9);
                let (tw, _) = imageproc::drawing::text_size(PxScale::from(size), font, title);
                let x = (w as i32 - tw as i32) / 2;
                let y = (h - title_h) as i32;
                imageproc::drawing::draw_text_mut(
                    &mut canvas,
                    fg,
                    x,
                    y,
                    PxScale::from(size),
                    font,
                    title,
                );
            }
        }

        image::DynamicImage::ImageRgba8(canvas).to_rgb8()
    }
}

/// Mayor tamaño de letra que hace caber todas las líneas en `max_w`×`max_h`.
fn fit_size(font: &FontVec, lines: &[&str], max_w: f32, max_h: f32) -> f32 {
    let mut size = max_h.max(6.0);
    while size > 6.0 {
        let widest = lines
            .iter()
            .map(|l| imageproc::drawing::text_size(PxScale::from(size), font, l).0)
            .max()
            .unwrap_or(0) as f32;
        if widest <= max_w {
            break;
        }
        size -= 1.0;
    }
    size
}

fn orient(img: RgbImage, spec: &ImageSpec) -> RgbImage {
    let img = match spec.rotation {
        Rotation::None => img,
        Rotation::Cw90 => imageops::rotate90(&img),
        Rotation::Rot180 => imageops::rotate180(&img),
        Rotation::Ccw90 => imageops::rotate270(&img),
    };
    if spec.mirror {
        imageops::flip_horizontal(&img)
    } else {
        img
    }
}

/// `#rrggbb` → RGB.
pub fn parse_color(s: &str) -> Option<[u8; 3]> {
    let s = s.strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// Imagen de prueba para calibrar tamaño y orientación: marca la esquina
/// superior izquierda y muestra el índice.
pub fn calibration_visual(index: u8) -> Visual {
    Visual {
        bg: [20, 20, 20],
        fg: [255, 255, 255],
        icon: None,
        title: Some("↖ arriba".into()),
        big: Some(index.to_string()),
    }
}

/// Marca en rojo la esquina superior izquierda (antes de orientar) para ver
/// cómo rota el dispositivo.
pub fn mark_corner(img: &mut RgbImage) {
    let n = (img.width().min(img.height()) / 5).max(4);
    for y in 0..n {
        for x in 0..(n - y) {
            img.put_pixel(x, y, Rgb([230, 30, 30]));
        }
    }
}

impl Renderer {
    /// Igual que [`Renderer::jpeg`], con la esquina marcada y sin caché.
    pub fn calibration_jpeg(&mut self, index: u8, spec: &ImageSpec) -> Result<Vec<u8>> {
        let mut img = self.compose(&calibration_visual(index), spec.width, spec.height);
        mark_corner(&mut img);
        let img = orient(img, spec);
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, self.quality)
            .encode_image(&img)?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors() {
        assert_eq!(parse_color("#ff8000"), Some([255, 128, 0]));
        assert_eq!(parse_color("ff8000"), None);
        assert_eq!(parse_color("#fff"), None);
    }

    #[test]
    fn produces_jpeg_of_right_size_and_caches() {
        let mut r = Renderer::new(None, 80);
        let spec = ImageSpec {
            width: 96,
            height: 72,
            rotation: Rotation::Cw90,
            mirror: false,
        };
        let v = Visual {
            bg: [10, 20, 30],
            big: Some("12:34".into()),
            ..Visual::default()
        };
        let a = r.jpeg(&v, &spec).unwrap();
        assert_eq!(&a[..2], &[0xFF, 0xD8]);
        let decoded = image::load_from_memory(&a).unwrap();
        // Rotado 90°: ancho y alto intercambiados.
        assert_eq!((decoded.width(), decoded.height()), (72, 96));
        assert_eq!(r.jpeg(&v, &spec).unwrap(), a);
    }
}
