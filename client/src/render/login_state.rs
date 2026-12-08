use std::net::SocketAddr;
use std::time::{Duration, Instant};

pub const PROBE: u32 = 62408;
const WATCHDOG: Duration = Duration::from_secs(50);
// Game dialogs and CEF messages travel on separate connections. Chat-only errors have no dialog.
const DIALOG_GRACE: Duration = Duration::from_millis(240);
const FADE: Duration = Duration::from_millis(560);

pub fn is_public_server(addr: SocketAddr) -> bool {
    addr == SocketAddr::from(([142, 132, 164, 31], 7777))
}

pub fn is_login_probe(id: u32, generation: u32, url: &str, hidden: bool, focused: bool) -> bool {
    if id != PROBE || generation == 0 || !hidden || focused {
        return false;
    }
    let Some(hash) = url
        .strip_prefix("sampcef://assets/liberty-revival/")
        .and_then(|path| path.strip_suffix("/lr_commerce_ui/index.html"))
    else {
        return false;
    };
    hash.len() == 64
        && hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(Default)]
pub enum LoginScreen {
    #[default]
    Idle,
    Waiting {
        since: Instant,
        deadline: Instant,
        probe: Option<u32>,
    },
    Released {
        since: Instant,
        deadline: Instant,
    },
    Fading {
        since: Instant,
        start: Instant,
    },
    Finished,
}

pub struct Frame {
    pub seconds: f32,
    pub opacity: f32,
}

impl LoginScreen {
    pub fn begin(&mut self, now: Instant) -> bool {
        if matches!(self, Self::Idle) {
            *self = Self::Waiting {
                since: now,
                deadline: now + WATCHDOG,
                probe: None,
            };
            return true;
        }
        false
    }

    pub fn observe(&mut self, generation: u32, now: Instant) {
        self.begin(now);
        if let Self::Waiting {
            probe, deadline, ..
        } = self
        {
            if probe.is_none() {
                *deadline = now + WATCHDOG;
            }
            *probe = Some(generation);
        }
    }

    pub fn generation(&self) -> Option<u32> {
        match self {
            Self::Waiting { probe, .. } => *probe,
            _ => None,
        }
    }

    pub fn close(&mut self, generation: u32, now: Instant) {
        if let Self::Waiting {
            since,
            probe: Some(expected),
            ..
        } = *self
            && generation == expected
        {
            *self = Self::Released {
                since,
                deadline: now + DIALOG_GRACE,
            };
        }
    }

    pub fn frame(&mut self, now: Instant, dialog_visible: impl FnOnce() -> bool) -> Option<Frame> {
        if let Self::Released { since, deadline } = *self {
            if now < deadline && !dialog_visible() {
                return Some(Frame {
                    seconds: (now - since).as_secs_f32(),
                    opacity: 1.0,
                });
            }
            *self = Self::Fading {
                since,
                start: now.min(deadline),
            };
        }
        let (since, opacity) = match *self {
            Self::Waiting {
                since, deadline, ..
            } if now < deadline => (since, 1.0),
            Self::Fading { since, start } if now - start < FADE => {
                let t = (now - start).as_secs_f32() / FADE.as_secs_f32();
                (since, 1.0 - t * t * (3.0 - 2.0 * t))
            }
            Self::Idle | Self::Finished => return None,
            _ => {
                *self = Self::Finished;
                return None;
            }
        };
        Some(Frame {
            seconds: (now - since).as_secs_f32(),
            opacity,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_production_address_starts_early() {
        assert!(is_public_server(SocketAddr::from((
            [142, 132, 164, 31],
            7777
        ))));
        assert!(!is_public_server(SocketAddr::from((
            [142, 132, 164, 31],
            7779
        ))));
        assert!(!is_public_server(SocketAddr::from(([127, 0, 0, 1], 7777))));
    }
    #[test]
    fn probe_must_be_the_private_shipped_document() {
        let url = format!(
            "sampcef://assets/liberty-revival/{}/lr_commerce_ui/index.html",
            "a".repeat(64)
        );
        assert!(is_login_probe(PROBE, 4, &url, true, false));
        assert!(!is_login_probe(PROBE, 4, &url, false, false));
        assert!(!is_login_probe(PROBE, 4, &url, true, true));
        assert!(!is_login_probe(PROBE + 1, 4, &url, true, false));
        assert!(!is_login_probe(PROBE, 0, &url, true, false));
        assert!(!is_login_probe(
            PROBE,
            4,
            &url.replace("commerce", "house"),
            true,
            false
        ));
        assert!(!is_login_probe(
            PROBE,
            4,
            &url.replace(&"a".repeat(64), "invalid"),
            true,
            false
        ));
    }
    #[test]
    fn connect_hold_fade_and_ignore_later_menu_opens() {
        let now = Instant::now();
        let mut s = LoginScreen::default();
        assert!(s.frame(now, || true).is_none());
        assert!(s.begin(now));
        assert!(!s.begin(now));
        assert_eq!(s.frame(now, || true).unwrap().opacity, 1.0);
        s.observe(1, now);
        s.observe(2, now);
        s.close(1, now);
        let later = now + Duration::from_secs(3);
        assert_eq!(s.generation(), Some(2));
        assert_eq!(s.frame(later, || true).unwrap().seconds, 3.0);
        s.close(2, later);
        assert_eq!(s.frame(later, || true).unwrap().opacity, 1.0);
        assert_eq!(s.frame(later + FADE / 2, || true).unwrap().opacity, 0.5);
        assert!(s.frame(later + FADE, || true).is_none());
        s.observe(3, later + FADE);
        s.begin(later + FADE);
        assert!(s.frame(later + FADE, || true).is_none());
    }
    #[test]
    fn wait_for_native_dialog_or_reveal_a_chat_only_error() {
        let t = Instant::now();
        for has_dialog in [false, true] {
            let mut s = LoginScreen::default();
            s.observe(1, t);
            s.close(1, t);
            assert_eq!(s.frame(t, || false).unwrap().opacity, 1.0);
            let start = if has_dialog {
                t + DIALOG_GRACE / 2
            } else {
                t + DIALOG_GRACE
            };
            assert_eq!(s.frame(start, || has_dialog).unwrap().opacity, 1.0);
            assert_eq!(s.frame(start + FADE / 2, || false).unwrap().opacity, 0.5);
            assert!(s.frame(start + FADE, || false).is_none());
        }
    }
    #[test]
    fn a_lost_server_cannot_leave_the_screen_covering_errors() {
        let now = Instant::now();
        let mut s = LoginScreen::default();
        s.begin(now);
        s.begin(now + WATCHDOG / 2);
        assert!(s.frame(now + WATCHDOG, || true).is_none());
        s = LoginScreen::default();
        s.observe(1, now);
        s.observe(1, now + WATCHDOG / 2);
        assert!(s.frame(now + WATCHDOG, || true).is_none());
    }
}
