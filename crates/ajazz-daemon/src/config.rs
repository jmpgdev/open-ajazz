//! Configuración en TOML. Reproduce el modelo de la app oficial:
//! escenas (perfiles) → páginas → teclas (con acción) y celdas de franja
//! (solo widget). Ver `examples/config.toml`.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub device: DeviceSettings,
    #[serde(rename = "scene")]
    pub scenes: Vec<Scene>,
    /// Directorio base para rutas relativas (el del propio fichero).
    #[serde(skip)]
    pub base_dir: PathBuf,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct DeviceSettings {
    /// Brillo inicial 0–100 (la app oficial arranca en 25).
    pub brightness: u8,
    /// Paso de las acciones de brillo +/−.
    pub brightness_step: u8,
    /// Fuente TTF/OTF/TTC para títulos y widgets. Si falta, se busca una del sistema.
    pub font: Option<PathBuf>,
    /// Sobrescribe el formato de imagen de las teclas (calibración).
    pub key_image: Option<ImageOverride>,
    /// Sobrescribe el formato de imagen de la franja.
    pub strip_image: Option<ImageOverride>,
    /// Calidad JPEG (1–100).
    pub jpeg_quality: u8,
}

impl Default for DeviceSettings {
    fn default() -> Self {
        DeviceSettings {
            brightness: 25,
            brightness_step: 10,
            font: None,
            key_image: None,
            strip_image: None,
            jpeg_quality: 90,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageOverride {
    pub width: u32,
    pub height: u32,
    /// Grados en sentido horario: 0, 90, 180 o 270.
    #[serde(default)]
    pub rotate: u16,
    #[serde(default)]
    pub mirror: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub name: String,
    /// Cambio automático a esta escena cuando una de estas apps está en
    /// primer plano (pendiente de implementar; se acepta ya en la config).
    #[serde(default)]
    #[allow(dead_code)] // se usará en el cambio automático de escena
    pub apps: Vec<String>,
    #[serde(rename = "page", default)]
    pub pages: Vec<Page>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    #[serde(rename = "key", default)]
    pub keys: Vec<KeySpec>,
    #[serde(rename = "strip", default)]
    pub strip: Vec<StripSpec>,
}

#[derive(Debug, Clone, Default, Deserialize)]
// Sin deny_unknown_fields: serde no lo admite junto a `flatten`.
pub struct Look {
    pub title: Option<String>,
    pub icon: Option<PathBuf>,
    /// Color de fondo `#rrggbb`.
    pub bg: Option<String>,
    /// Color del texto `#rrggbb`.
    pub fg: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
// Sin deny_unknown_fields: serde no lo admite junto a `flatten`.
pub struct KeySpec {
    /// Fila desde arriba (0–2).
    pub row: u8,
    /// Columna desde la izquierda (0–4).
    pub col: u8,
    #[serde(flatten)]
    pub look: Look,
    /// Aspecto alternativo para acciones con estado (toggle).
    pub alt: Option<Look>,
    pub action: Option<Action>,
    pub widget: Option<Widget>,
}

#[derive(Debug, Clone, Deserialize)]
// Sin deny_unknown_fields: serde no lo admite junto a `flatten`.
pub struct StripSpec {
    /// Celda de la franja desde arriba (0–2).
    pub cell: u8,
    #[serde(flatten)]
    pub look: Look,
    pub widget: Option<Widget>,
}

/// Acciones de la app oficial (Toolbox, Stream Dock AJAZZ, Operation Flow,
/// Audio Player).
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    // --- Toolbox ---
    /// Combinación de teclas: `"cmd+shift+4"`, `"ctrl+alt+t"`, `"f5"`.
    Hotkey {
        keys: String,
    },
    /// Varias combinaciones seguidas ("Super Hotkeys").
    Hotkeys {
        keys: Vec<String>,
        #[serde(default = "default_delay")]
        delay_ms: u64,
    },
    Text {
        text: String,
    },
    Multimedia {
        key: MediaKey,
    },
    Website {
        url: String,
    },
    Open {
        path: PathBuf,
    },
    OpenApp {
        app: String,
    },
    Close {
        app: String,
    },
    // --- Stream Dock AJAZZ ---
    NextPage,
    PreviousPage,
    GoToPage {
        page: usize,
    },
    SceneShift {
        scene: String,
    },
    Folder {
        #[serde(rename = "key", default)]
        keys: Vec<KeySpec>,
    },
    /// Vuelve de una carpeta.
    Back,
    Brightness {
        mode: BrightnessMode,
        #[serde(default)]
        value: u8,
    },
    /// "devsleep": apaga la pantalla; cualquier tecla la despierta.
    Sleep,
    // --- Operation Flow ---
    /// "Action flow": varias acciones en orden.
    Sequence {
        actions: Vec<Action>,
        #[serde(default = "default_delay")]
        delay_ms: u64,
    },
    /// "Carousel": cada pulsación ejecuta la siguiente.
    Cycle {
        actions: Vec<Action>,
    },
    /// "Action Toggle" / "HotkeySwitch": alterna A y B (usa `alt` como aspecto de B).
    Toggle {
        a: Box<Action>,
        b: Box<Action>,
    },
    // --- Audio Player ---
    PlayAudio {
        path: PathBuf,
    },
    StopAudio,
}

fn default_delay() -> u64 {
    100
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKey {
    PlayPause,
    Next,
    Previous,
    Stop,
    VolumeUp,
    VolumeDown,
    Mute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrightnessMode {
    Up,
    Down,
    Set,
}

/// Widgets informativos ("Info board"): valen en teclas y en la franja.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Widget {
    /// Reloj ("World Time" si lleva `tz`, p. ej. `"Asia/Hong_Kong"`).
    Clock {
        tz: Option<String>,
        label: Option<String>,
        #[serde(default)]
        seconds: bool,
    },
    /// Fecha ("calendar").
    Date,
    /// Cronómetro: pulsar = iniciar/pausar.
    Timer,
    /// Cuenta atrás: pulsar = iniciar/pausar/reiniciar al acabar.
    Countdown { seconds: u64 },
    /// "Useful notes": texto fijo.
    Note { text: String },
    /// "Page Indicator": página actual / total.
    PageIndicator,
}

impl Config {
    pub fn load(path: &Path) -> Result<Config> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("no se pudo leer {}", path.display()))?;
        let mut cfg: Config =
            toml::from_str(&text).with_context(|| format!("error en {}", path.display()))?;
        cfg.base_dir = path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        cfg.validate()?;
        Ok(cfg)
    }

    fn validate(&self) -> Result<()> {
        if self.scenes.is_empty() {
            bail!("la configuración necesita al menos una [[scene]]");
        }
        for s in &self.scenes {
            if s.pages.is_empty() {
                bail!("la escena «{}» no tiene páginas", s.name);
            }
            for (pi, p) in s.pages.iter().enumerate() {
                validate_keys(&p.keys, &format!("«{}» página {}", s.name, pi + 1))?;
                for c in &p.strip {
                    if c.cell > 2 {
                        bail!(
                            "«{}» página {}: celda de franja {} fuera de 0–2",
                            s.name,
                            pi + 1,
                            c.cell
                        );
                    }
                }
            }
        }
        for s in &self.scenes {
            for p in &s.pages {
                for k in &p.keys {
                    check_scene_refs(self, k.action.as_ref())?;
                }
            }
        }
        Ok(())
    }

    pub fn resolve(&self, p: &Path) -> PathBuf {
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            self.base_dir.join(p)
        }
    }
}

fn validate_keys(keys: &[KeySpec], ctx: &str) -> Result<()> {
    let mut seen = std::collections::HashSet::new();
    for k in keys {
        if k.row > 2 || k.col > 4 {
            bail!(
                "{ctx}: tecla ({}, {}) fuera de la rejilla 3×5",
                k.row,
                k.col
            );
        }
        if !seen.insert((k.row, k.col)) {
            bail!("{ctx}: tecla ({}, {}) repetida", k.row, k.col);
        }
        if let Some(Action::Folder { keys }) = &k.action {
            validate_keys(keys, &format!("{ctx} › carpeta ({}, {})", k.row, k.col))?;
        }
    }
    Ok(())
}

fn check_scene_refs(cfg: &Config, a: Option<&Action>) -> Result<()> {
    match a {
        Some(Action::SceneShift { scene }) if !cfg.scenes.iter().any(|s| &s.name == scene) => {
            bail!("SceneShift a una escena que no existe: «{scene}»")
        }
        Some(Action::Sequence { actions, .. }) | Some(Action::Cycle { actions }) => actions
            .iter()
            .try_for_each(|x| check_scene_refs(cfg, Some(x))),
        Some(Action::Toggle { a, b }) => {
            check_scene_refs(cfg, Some(a))?;
            check_scene_refs(cfg, Some(b))
        }
        Some(Action::Folder { keys }) => keys
            .iter()
            .try_for_each(|k| check_scene_refs(cfg, k.action.as_ref())),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_config_parses() {
        for name in ["config.toml", "config-windows.toml"] {
            let path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("examples")
                .join(name);
            let cfg = Config::load(&path).unwrap();
            assert!(cfg.scenes.len() >= 2, "{name}");
        }
    }

    #[test]
    fn rejects_bad_position() {
        let t = r#"
            [[scene]]
            name = "A"
            [[scene.page]]
            [[scene.page.key]]
            row = 3
            col = 0
        "#;
        let mut cfg: Config = toml::from_str(t).unwrap();
        cfg.base_dir = ".".into();
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn rejects_unknown_scene() {
        let t = r#"
            [[scene]]
            name = "A"
            [[scene.page]]
            [[scene.page.key]]
            row = 0
            col = 0
            action = { type = "scene_shift", scene = "Nope" }
        "#;
        let cfg: Config = toml::from_str(t).unwrap();
        assert!(cfg.validate().is_err());
    }
}
