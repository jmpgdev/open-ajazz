//! Widgets informativos. Cada uno dice qué mostrar y cuándo vuelve a cambiar,
//! para redibujar solo entonces (nada de refrescos a ciegas).

use std::time::{Duration, Instant};

use chrono::{Local, Timelike, Utc};

use crate::config::Widget;

/// Estado de cronómetros y cuentas atrás.
#[derive(Debug, Clone, Default)]
pub struct Stopwatch {
    started: Option<Instant>,
    accumulated: Duration,
}

impl Stopwatch {
    pub fn elapsed(&self) -> Duration {
        self.accumulated + self.started.map_or(Duration::ZERO, |s| s.elapsed())
    }
    pub fn running(&self) -> bool {
        self.started.is_some()
    }
    pub fn toggle(&mut self) {
        match self.started.take() {
            Some(s) => self.accumulated += s.elapsed(),
            None => self.started = Some(Instant::now()),
        }
    }
    pub fn reset(&mut self) {
        *self = Stopwatch::default();
    }
}

pub struct Rendered {
    pub big: String,
    /// Cuándo hay que volver a dibujarlo (`None`: no cambia solo).
    pub next: Option<Instant>,
}

/// Hasta el próximo cambio de minuto (o de segundo si `seconds`).
fn until_next_tick(seconds: bool) -> Duration {
    let now = Local::now();
    let ns = u64::from(now.nanosecond().min(999_999_999));
    let into_sec = Duration::from_nanos(ns);
    if seconds {
        Duration::from_secs(1).saturating_sub(into_sec)
    } else {
        Duration::from_secs(60 - u64::from(now.second())).saturating_sub(into_sec)
    }
}

pub fn render(w: &Widget, sw: Option<&Stopwatch>, page: (usize, usize)) -> Rendered {
    let now = Instant::now();
    match w {
        Widget::Clock { tz, label, seconds } => {
            let fmt = if *seconds { "%H:%M:%S" } else { "%H:%M" };
            let time = match tz.as_deref().and_then(|t| t.parse::<chrono_tz::Tz>().ok()) {
                Some(tz) => Utc::now().with_timezone(&tz).format(fmt).to_string(),
                None => {
                    if tz.is_some() {
                        log::warn!("zona horaria desconocida: {tz:?}");
                    }
                    Local::now().format(fmt).to_string()
                }
            };
            let big = match label {
                Some(l) => format!("{time}\n{l}"),
                None => time,
            };
            Rendered {
                big,
                next: Some(now + until_next_tick(*seconds)),
            }
        }
        Widget::Date => {
            let d = Local::now();
            // Cambia a medianoche; revisar cada minuto es barato y robusto.
            Rendered {
                big: d.format("%b\n%d").to_string(),
                next: Some(now + until_next_tick(false)),
            }
        }
        Widget::Timer => {
            let sw = sw.cloned().unwrap_or_default();
            let e = sw.elapsed().as_secs();
            Rendered {
                big: format!("{:02}:{:02}", e / 60, e % 60),
                next: sw.running().then(|| now + Duration::from_secs(1)),
            }
        }
        Widget::Countdown { seconds } => {
            let sw = sw.cloned().unwrap_or_default();
            let left = seconds.saturating_sub(sw.elapsed().as_secs());
            Rendered {
                big: format!("{:02}:{:02}", left / 60, left % 60),
                next: (sw.running() && left > 0).then(|| now + Duration::from_secs(1)),
            }
        }
        Widget::Note { text } => Rendered {
            big: text.clone(),
            next: None,
        },
        Widget::PageIndicator => Rendered {
            big: format!("{}/{}", page.0 + 1, page.1),
            next: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_and_timer_format() {
        let r = render(&Widget::Countdown { seconds: 61 }, None, (0, 1));
        assert_eq!(r.big, "01:01");
        assert!(r.next.is_none());
        let r = render(&Widget::Timer, None, (0, 1));
        assert_eq!(r.big, "00:00");
    }

    #[test]
    fn clock_refreshes_within_a_minute() {
        let r = render(
            &Widget::Clock {
                tz: Some("Europe/London".into()),
                label: Some("London".into()),
                seconds: false,
            },
            None,
            (0, 1),
        );
        assert!(r.big.ends_with("\nLondon"));
        let next = r.next.unwrap();
        assert!(next <= Instant::now() + Duration::from_secs(60));
    }

    #[test]
    fn page_indicator() {
        assert_eq!(render(&Widget::PageIndicator, None, (1, 6)).big, "2/6");
    }
}
