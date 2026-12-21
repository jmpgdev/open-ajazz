//! Lógica de la aplicación: escena y página actuales, carpetas, estado de
//! cada tecla, ejecución de acciones y redibujado incremental. No conoce el
//! transporte: habla con el dispositivo a través de [`Sink`], así que se
//! prueba sin hardware.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use ajazz_proto::{Command, KeyIndex, Model, Position, KEEPALIVE_INTERVAL_SECS};
use anyhow::Result;

use crate::config::{Action, BrightnessMode, Config, KeySpec, Look, StripSpec, Widget};
use crate::render::{parse_color, Renderer, Visual};
use crate::system::System;
use crate::widgets::{self, Stopwatch};

/// Lo que la app necesita del dispositivo.
pub trait Sink {
    fn command(&mut self, c: &Command) -> Result<()>;
    fn image(&mut self, key: KeyIndex, jpeg: &[u8]) -> Result<()>;
}

#[derive(Default)]
struct KeyState {
    toggled: bool,
    cycle: usize,
    stopwatch: Stopwatch,
}

/// Qué ocupa una celda ahora mismo.
enum Cell<'a> {
    Key(&'a KeySpec),
    Strip(&'a StripSpec),
    Back,
    Empty,
}

pub struct App {
    cfg: &'static Config,
    model: Model,
    renderer: Renderer,
    system: System,
    scene: usize,
    page: usize,
    /// Carpetas abiertas (la última es la visible).
    folders: Vec<&'static [KeySpec]>,
    states: HashMap<usize, KeyState>,
    /// Hash del último JPEG enviado a cada celda.
    sent: HashMap<KeyIndex, u64>,
    refresh: HashMap<KeyIndex, Instant>,
    next_keepalive: Instant,
    brightness: u8,
    asleep: bool,
}

const BACK_POS: (u8, u8) = (0, 0);

impl App {
    /// `cfg` se filtra a `'static`: vive lo mismo que el proceso y así las
    /// referencias a teclas son estables.
    pub fn new(cfg: Config, model: Model) -> App {
        let cfg: &'static Config = Box::leak(Box::new(cfg));
        let font = cfg.device.font.as_deref().map(|p| cfg.resolve(p));
        App {
            renderer: Renderer::new(font.as_deref(), cfg.device.jpeg_quality),
            system: System::new(),
            model,
            scene: 0,
            page: 0,
            folders: Vec::new(),
            states: HashMap::new(),
            sent: HashMap::new(),
            refresh: HashMap::new(),
            next_keepalive: Instant::now(),
            brightness: cfg.device.brightness.min(100),
            asleep: false,
            cfg,
        }
    }

    /// Secuencia de arranque (la de la app oficial) y primer dibujado.
    pub fn start(&mut self, sink: &mut dyn Sink) -> Result<()> {
        for c in ajazz_proto::startup_commands(self.brightness) {
            sink.command(&c)?;
        }
        self.sent.clear();
        self.asleep = false;
        self.redraw(sink, true)?;
        self.next_keepalive = Instant::now() + Duration::from_secs(KEEPALIVE_INTERVAL_SECS);
        Ok(())
    }

    /// Al salir: deja el dispositivo en blanco.
    pub fn stop(&mut self, sink: &mut dyn Sink) -> Result<()> {
        self.system.stop_audio();
        sink.command(&Command::ClearAll)?;
        sink.command(&Command::Flush)
    }

    /// Próximo instante en que hay que hacer algo sin que llegue un evento.
    pub fn deadline(&self) -> Instant {
        self.refresh
            .values()
            .copied()
            .chain(std::iter::once(self.next_keepalive))
            .min()
            .unwrap_or(self.next_keepalive)
    }

    /// Trabajo periódico: keep-alive y widgets que han cambiado.
    pub fn tick(&mut self, sink: &mut dyn Sink) -> Result<()> {
        let now = Instant::now();
        if now >= self.next_keepalive {
            sink.command(&Command::KeepAlive)?;
            self.next_keepalive = now + Duration::from_secs(KEEPALIVE_INTERVAL_SECS);
        }
        if !self.asleep && self.refresh.values().any(|&t| t <= now) {
            self.redraw(sink, false)?;
        }
        Ok(())
    }

    pub fn key(&mut self, sink: &mut dyn Sink, index: KeyIndex, pressed: bool) -> Result<()> {
        if self.asleep {
            // Como la app oficial: la pulsación solo despierta.
            if pressed {
                self.asleep = false;
                sink.command(&Command::WakeScreen)?;
                sink.command(&Command::Brightness(self.brightness))?;
                self.sent.clear();
                self.redraw(sink, true)?;
            }
            return Ok(());
        }
        if !pressed {
            return Ok(());
        }
        let Some(Position::Key { row, col }) = Position::from_index(index, &self.model) else {
            return Ok(());
        };
        match self.cell_at(row, col) {
            Cell::Back => {
                self.folders.pop();
            }
            Cell::Key(k) => {
                let id = k as *const KeySpec as usize;
                match (&k.action, &k.widget) {
                    (Some(a), _) => {
                        let a = self.resolve_stateful(id, a);
                        if let Err(e) = self.run(sink, a) {
                            log::warn!("acción en ({row}, {col}): {e:#}");
                        }
                    }
                    (None, Some(Widget::Timer)) => {
                        self.states.entry(id).or_default().stopwatch.toggle();
                    }
                    (None, Some(Widget::Countdown { seconds })) => {
                        let sw = &mut self.states.entry(id).or_default().stopwatch;
                        if sw.elapsed().as_secs() >= *seconds {
                            sw.reset();
                        } else {
                            sw.toggle();
                        }
                    }
                    _ => {}
                }
            }
            Cell::Strip(_) | Cell::Empty => {}
        }
        if !self.asleep {
            self.redraw(sink, false)?;
        }
        Ok(())
    }

    /// Para Toggle y Cycle: elige la acción que toca y avanza el estado.
    fn resolve_stateful(&mut self, id: usize, a: &'static Action) -> &'static Action {
        match a {
            Action::Toggle { a, b } => {
                let st = self.states.entry(id).or_default();
                let pick: &'static Action = if st.toggled { b } else { a };
                st.toggled = !st.toggled;
                pick
            }
            Action::Cycle { actions } if !actions.is_empty() => {
                let st = self.states.entry(id).or_default();
                let pick = &actions[st.cycle % actions.len()];
                st.cycle = (st.cycle + 1) % actions.len();
                pick
            }
            other => other,
        }
    }

    fn run(&mut self, sink: &mut dyn Sink, a: &'static Action) -> Result<()> {
        log::debug!("acción {a:?}");
        let pages = self.cfg.scenes[self.scene].pages.len();
        match a {
            Action::Hotkey { keys } => self.system.hotkey(keys)?,
            Action::Hotkeys { keys, delay_ms } => {
                for (i, k) in keys.iter().enumerate() {
                    if i > 0 {
                        System::pause(Duration::from_millis(*delay_ms));
                    }
                    self.system.hotkey(k)?;
                }
            }
            Action::Text { text } => self.system.text(text)?,
            Action::Multimedia { key } => self.system.media(*key)?,
            Action::Website { url } => self.system.open(url)?,
            Action::Open { path } => {
                let p = self.cfg.resolve(path);
                self.system.open(&p.to_string_lossy())?
            }
            Action::OpenApp { app } => self.system.open_app(app)?,
            Action::Close { app } => self.system.close_app(app)?,
            Action::NextPage => {
                self.folders.clear();
                self.page = (self.page + 1) % pages;
            }
            Action::PreviousPage => {
                self.folders.clear();
                self.page = (self.page + pages - 1) % pages;
            }
            Action::GoToPage { page } => {
                self.folders.clear();
                self.page = page.saturating_sub(1).min(pages - 1);
            }
            Action::SceneShift { scene } => {
                if let Some(i) = self.cfg.scenes.iter().position(|s| &s.name == scene) {
                    self.set_scene(i);
                }
            }
            Action::Folder { keys } => self.folders.push(keys),
            Action::Back => {
                self.folders.pop();
            }
            Action::Brightness { mode, value } => {
                let step = self.cfg.device.brightness_step;
                self.brightness = match mode {
                    BrightnessMode::Up => self.brightness.saturating_add(step).min(100),
                    BrightnessMode::Down => self.brightness.saturating_sub(step),
                    BrightnessMode::Set => (*value).min(100),
                };
                sink.command(&Command::Brightness(self.brightness))?;
            }
            Action::Sleep => {
                sink.command(&Command::ScreenOff)?;
                self.asleep = true;
            }
            Action::Sequence { actions, delay_ms } => {
                for (i, x) in actions.iter().enumerate() {
                    if i > 0 {
                        System::pause(Duration::from_millis(*delay_ms));
                    }
                    self.run(sink, x)?;
                }
            }
            // Anidados (sin estado propio): se ejecuta la primera alternativa.
            Action::Cycle { actions } => {
                if let Some(x) = actions.first() {
                    self.run(sink, x)?;
                }
            }
            Action::Toggle { a, .. } => self.run(sink, a)?,
            Action::PlayAudio { path } => {
                let p = self.cfg.resolve(path);
                self.system.play_audio(&p)?
            }
            Action::StopAudio => self.system.stop_audio(),
        }
        Ok(())
    }

    pub fn set_scene(&mut self, i: usize) {
        if i < self.cfg.scenes.len() && i != self.scene {
            self.scene = i;
            self.page = 0;
            self.folders.clear();
        }
    }

    fn cell_at(&self, row: u8, col: u8) -> Cell<'static> {
        if let Some(keys) = self.folders.last() {
            if let Some(k) = keys.iter().find(|k| k.row == row && k.col == col) {
                return Cell::Key(k);
            }
            if (row, col) == BACK_POS {
                return Cell::Back;
            }
            return Cell::Empty;
        }
        let page = &self.cfg.scenes[self.scene].pages[self.page];
        page.keys
            .iter()
            .find(|k| k.row == row && k.col == col)
            .map_or(Cell::Empty, Cell::Key)
    }

    fn cell(&self, index: KeyIndex) -> Cell<'static> {
        match Position::from_index(index, &self.model) {
            Some(Position::Key { row, col }) => self.cell_at(row, col),
            Some(Position::Strip(i)) => self.cfg.scenes[self.scene].pages[self.page]
                .strip
                .iter()
                .find(|s| s.cell == i)
                .map_or(Cell::Empty, Cell::Strip),
            None => Cell::Empty,
        }
    }

    fn visual(&self, cell: &Cell<'static>) -> (Visual, Option<Instant>) {
        let pages = self.cfg.scenes[self.scene].pages.len();
        let page = (self.page, pages);
        let from_look = |look: &Look| Visual {
            bg: look
                .bg
                .as_deref()
                .and_then(parse_color)
                .unwrap_or([0, 0, 0]),
            fg: look
                .fg
                .as_deref()
                .and_then(parse_color)
                .unwrap_or([255, 255, 255]),
            icon: look.icon.as_ref().map(|p| self.cfg.resolve(p)),
            title: look.title.clone(),
            big: None,
        };
        let with_widget = |mut v: Visual, w: Option<&Widget>, id: usize| {
            let mut next = None;
            if let Some(w) = w {
                let sw = self.states.get(&id).map(|s| &s.stopwatch);
                let r = widgets::render(w, sw, page);
                v.big = Some(r.big);
                next = r.next;
            }
            (v, next)
        };
        match cell {
            Cell::Empty => (Visual::default(), None),
            Cell::Back => (
                Visual {
                    bg: [40, 40, 40],
                    fg: [255, 255, 255],
                    big: Some("←".into()),
                    ..Visual::default()
                },
                None,
            ),
            Cell::Key(k) => {
                let id = *k as *const KeySpec as usize;
                let toggled = self.states.get(&id).is_some_and(|s| s.toggled);
                let look = match (&k.alt, toggled) {
                    (Some(alt), true) => alt,
                    _ => &k.look,
                };
                with_widget(from_look(look), k.widget.as_ref(), id)
            }
            Cell::Strip(s) => {
                let id = *s as *const StripSpec as usize;
                with_widget(from_look(&s.look), s.widget.as_ref(), id)
            }
        }
    }

    /// Redibuja las celdas cuyo JPEG ha cambiado. `force` reenvía todo.
    fn redraw(&mut self, sink: &mut dyn Sink, force: bool) -> Result<()> {
        let mut changed = false;
        self.refresh.clear();
        for index in reading_order(&self.model) {
            let cell = self.cell(index);
            let (visual, next) = self.visual(&cell);
            if let Some(t) = next {
                self.refresh.insert(index, t);
            }
            let spec = if index > self.model.keys {
                self.model.strip_image
            } else {
                self.model.key_image
            };
            let jpeg = self.renderer.jpeg(&visual, &spec)?;
            let h = hash(&jpeg);
            if force || self.sent.get(&index) != Some(&h) {
                sink.image(index, &jpeg)?;
                self.sent.insert(index, h);
                changed = true;
            }
        }
        if changed {
            sink.command(&Command::Flush)?;
        }
        Ok(())
    }

    pub fn scene_name(&self) -> &str {
        &self.cfg.scenes[self.scene].name
    }
}

/// Índices en orden de lectura (filas de izquierda a derecha y luego la
/// franja), el mismo orden en que la app oficial envía las imágenes.
fn reading_order(m: &Model) -> Vec<KeyIndex> {
    let keys = (0..m.rows).flat_map(|row| (0..m.cols).map(move |col| Position::Key { row, col }));
    let strip = (0..m.strip_cells).map(Position::Strip);
    keys.chain(strip).filter_map(|p| p.index(m)).collect()
}

fn hash(b: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    b.hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ajazz_proto::AKP153E_V3;

    #[derive(Default)]
    struct Recorder {
        cmds: Vec<Command>,
        images: Vec<KeyIndex>,
    }
    impl Sink for Recorder {
        fn command(&mut self, c: &Command) -> Result<()> {
            self.cmds.push(c.clone());
            Ok(())
        }
        fn image(&mut self, key: KeyIndex, _jpeg: &[u8]) -> Result<()> {
            self.images.push(key);
            Ok(())
        }
    }

    fn app(toml_src: &str) -> App {
        let mut cfg: Config = toml::from_str(toml_src).unwrap();
        cfg.base_dir = ".".into();
        App::new(cfg, AKP153E_V3)
    }

    const TWO_PAGES: &str = r##"
        [device]
        brightness = 30
        [[scene]]
        name = "A"
        [[scene.page]]
        [[scene.page.key]]
        row = 0
        col = 4
        title = "Next"
        action = { type = "next_page" }
        [[scene.page.key]]
        row = 2
        col = 4
        action = { type = "brightness", mode = "up" }
        [[scene.page]]
        [[scene.page.key]]
        row = 0
        col = 0
        title = "Two"
        bg = "#ff0000"
        [[scene]]
        name = "B"
        [[scene.page]]
    "##;

    #[test]
    fn startup_sends_official_sequence_then_all_images_once() {
        let mut a = app(TWO_PAGES);
        let mut r = Recorder::default();
        a.start(&mut r).unwrap();
        assert_eq!(&r.cmds[..5], &ajazz_proto::startup_commands(30)[..]);
        assert_eq!(r.cmds.last(), Some(&Command::Flush));
        assert_eq!(r.images.len(), 18);
        // Mismo orden que la app oficial.
        assert_eq!(
            r.images,
            vec![13, 10, 7, 4, 1, 14, 11, 8, 5, 2, 15, 12, 9, 6, 3, 16, 17, 18]
        );
    }

    #[test]
    fn page_change_only_resends_changed_cells() {
        let mut a = app(TWO_PAGES);
        let mut r = Recorder::default();
        a.start(&mut r).unwrap();
        r.images.clear();
        // (0,4) es el índice 1 → siguiente página.
        a.key(&mut r, 1, true).unwrap();
        // Cambian: (0,4) Next→vacía (1), (2,4) brillo→vacía (3) [mismo aspecto: vacía, no cambia],
        // (0,0) vacía→"Two" (13).
        assert!(r.images.contains(&13));
        assert!(r.images.contains(&1));
        assert!(!r.images.contains(&7));
        assert_eq!(r.cmds.last(), Some(&Command::Flush));
    }

    #[test]
    fn release_does_nothing_and_brightness_steps() {
        let mut a = app(TWO_PAGES);
        let mut r = Recorder::default();
        a.start(&mut r).unwrap();
        r.cmds.clear();
        a.key(&mut r, 3, false).unwrap();
        assert!(r.cmds.is_empty());
        a.key(&mut r, 3, true).unwrap();
        assert_eq!(r.cmds, vec![Command::Brightness(40)]);
    }

    #[test]
    fn sleep_swallows_first_press() {
        let src = r##"
            [[scene]]
            name = "A"
            [[scene.page]]
            [[scene.page.key]]
            row = 0
            col = 4
            action = { type = "sleep" }
            [[scene.page.key]]
            row = 1
            col = 4
            action = { type = "brightness", mode = "set", value = 80 }
        "##;
        let mut a = app(src);
        let mut r = Recorder::default();
        a.start(&mut r).unwrap();
        r.cmds.clear();
        a.key(&mut r, 1, true).unwrap();
        assert_eq!(r.cmds, vec![Command::ScreenOff]);
        r.cmds.clear();
        a.key(&mut r, 2, true).unwrap();
        assert_eq!(
            &r.cmds[..2],
            &[Command::WakeScreen, Command::Brightness(25)]
        );
        assert!(!r.cmds.contains(&Command::Brightness(80)));
    }

    #[test]
    fn folder_and_back() {
        let src = r##"
            [[scene]]
            name = "A"
            [[scene.page]]
            [[scene.page.key]]
            row = 1
            col = 2
            title = "Folder"
            [scene.page.key.action]
            type = "folder"
            [[scene.page.key.action.key]]
            row = 2
            col = 2
            title = "Inner"
        "##;
        let mut a = app(src);
        let mut r = Recorder::default();
        a.start(&mut r).unwrap();
        a.key(&mut r, 8, true).unwrap(); // (1,2) → índice 8
        assert_eq!(a.folders.len(), 1);
        a.key(&mut r, 13, true).unwrap(); // (0,0) → atrás
        assert!(a.folders.is_empty());
    }

    #[test]
    fn deadline_includes_keepalive() {
        let mut a = app(TWO_PAGES);
        let mut r = Recorder::default();
        a.start(&mut r).unwrap();
        assert!(a.deadline() <= Instant::now() + Duration::from_secs(KEEPALIVE_INTERVAL_SECS));
    }
}
