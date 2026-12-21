//! Acciones que actúan sobre el sistema: teclado, multimedia, abrir/cerrar,
//! audio. No tocan el dispositivo.

use std::process::{Child, Command};
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use enigo::{Direction, Enigo, Key, Keyboard, Settings};

use crate::config::MediaKey;

pub struct System {
    enigo: Option<Enigo>,
    audio: Option<Child>,
}

impl System {
    pub fn new() -> System {
        // En macOS requiere permiso de Accesibilidad; si falla, el resto sigue.
        let enigo = match Enigo::new(&Settings::default()) {
            Ok(e) => Some(e),
            Err(e) => {
                log::warn!("sin inyección de teclado ({e}); en macOS, da permiso de Accesibilidad");
                None
            }
        };
        System { enigo, audio: None }
    }

    fn enigo(&mut self) -> Result<&mut Enigo> {
        self.enigo
            .as_mut()
            .ok_or_else(|| anyhow!("inyección de teclado no disponible"))
    }

    /// `"ctrl+shift+t"`: pulsa los modificadores, la tecla y suelta en orden inverso.
    pub fn hotkey(&mut self, combo: &str) -> Result<()> {
        let keys = parse_combo(combo)?;
        let e = self.enigo()?;
        for k in &keys {
            e.key(*k, Direction::Press)?;
        }
        for k in keys.iter().rev() {
            e.key(*k, Direction::Release)?;
        }
        Ok(())
    }

    pub fn text(&mut self, text: &str) -> Result<()> {
        self.enigo()?.text(text)?;
        Ok(())
    }

    pub fn media(&mut self, key: MediaKey) -> Result<()> {
        let k = match key {
            MediaKey::PlayPause => Key::MediaPlayPause,
            MediaKey::Next => Key::MediaNextTrack,
            MediaKey::Previous => Key::MediaPrevTrack,
            MediaKey::Stop => {
                #[cfg(target_os = "macos")]
                {
                    // macOS no tiene tecla Stop: equivale a pausa.
                    Key::MediaPlayPause
                }
                #[cfg(not(target_os = "macos"))]
                {
                    Key::MediaStop
                }
            }
            MediaKey::VolumeUp => Key::VolumeUp,
            MediaKey::VolumeDown => Key::VolumeDown,
            MediaKey::Mute => Key::VolumeMute,
        };
        self.enigo()?.key(k, Direction::Click)?;
        Ok(())
    }

    pub fn open(&self, target: &str) -> Result<()> {
        open::that_detached(target).with_context(|| format!("abrir {target}"))
    }

    pub fn open_app(&self, app: &str) -> Result<()> {
        #[cfg(target_os = "macos")]
        {
            spawn(Command::new("open").args(["-a", app]))
        }
        #[cfg(not(target_os = "macos"))]
        {
            spawn(&mut Command::new(app))
        }
    }

    pub fn close_app(&self, app: &str) -> Result<()> {
        #[cfg(target_os = "macos")]
        {
            let script = format!("quit app \"{}\"", app.replace('"', "\\\""));
            spawn(Command::new("osascript").args(["-e", &script]))
        }
        #[cfg(not(target_os = "macos"))]
        {
            spawn(Command::new("pkill").args(["-x", app]))
        }
    }

    pub fn play_audio(&mut self, path: &std::path::Path) -> Result<()> {
        self.stop_audio();
        #[cfg(target_os = "macos")]
        let mut cmd = Command::new("afplay");
        #[cfg(not(target_os = "macos"))]
        let mut cmd = Command::new("paplay");
        let child = cmd
            .arg(path)
            .spawn()
            .with_context(|| format!("reproducir {}", path.display()))?;
        self.audio = Some(child);
        Ok(())
    }

    pub fn stop_audio(&mut self) {
        if let Some(mut c) = self.audio.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    pub fn pause(d: Duration) {
        std::thread::sleep(d);
    }
}

fn spawn(cmd: &mut Command) -> Result<()> {
    let mut child = cmd.spawn().with_context(|| format!("{cmd:?}"))?;
    // Recoger el proceso en segundo plano para no dejar zombis.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn parse_combo(combo: &str) -> Result<Vec<Key>> {
    let mut out = Vec::new();
    for part in combo.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        out.push(parse_key(part).with_context(|| format!("en «{combo}»"))?);
    }
    if out.is_empty() {
        bail!("combinación vacía");
    }
    Ok(out)
}

fn parse_key(s: &str) -> Result<Key> {
    let l = s.to_lowercase();
    let k = match l.as_str() {
        "ctrl" | "control" => Key::Control,
        "shift" => Key::Shift,
        "alt" | "option" | "opt" => Key::Alt,
        "cmd" | "command" | "meta" | "super" | "win" => Key::Meta,
        "enter" | "return" => Key::Return,
        "tab" => Key::Tab,
        "esc" | "escape" => Key::Escape,
        "space" => Key::Space,
        "backspace" => Key::Backspace,
        "delete" | "del" => Key::Delete,
        "up" => Key::UpArrow,
        "down" => Key::DownArrow,
        "left" => Key::LeftArrow,
        "right" => Key::RightArrow,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "f1" => Key::F1,
        "f2" => Key::F2,
        "f3" => Key::F3,
        "f4" => Key::F4,
        "f5" => Key::F5,
        "f6" => Key::F6,
        "f7" => Key::F7,
        "f8" => Key::F8,
        "f9" => Key::F9,
        "f10" => Key::F10,
        "f11" => Key::F11,
        "f12" => Key::F12,
        _ => {
            let mut chars = s.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Key::Unicode(c.to_ascii_lowercase()),
                _ => bail!("tecla desconocida «{s}»"),
            }
        }
    };
    Ok(k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combos() {
        assert_eq!(
            parse_combo("Ctrl+Shift+T").unwrap(),
            vec![Key::Control, Key::Shift, Key::Unicode('t')]
        );
        assert_eq!(
            parse_combo("cmd + space").unwrap(),
            vec![Key::Meta, Key::Space]
        );
        assert_eq!(parse_combo("f5").unwrap(), vec![Key::F5]);
        assert!(parse_combo("ctrl+nope").is_err());
        assert!(parse_combo("").is_err());
    }
}
