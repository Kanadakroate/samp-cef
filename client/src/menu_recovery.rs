pub(crate) fn is_interactive_menu(id: u32) -> bool {
    matches!(id, 62401 | 62402 | 62404 | 62406..=62410)
}

// F11 goes through the GTA window before CEF can consume it. Remember a
// complete press even if Ctrl is released first or Windows repeats keydown.
#[derive(Default)]
pub(crate) struct RecoveryKey {
    captured: bool,
    pending: bool,
}

impl RecoveryKey {
    pub(crate) fn handle_f11(&mut self, down: bool, repeat: bool, control: bool) -> bool {
        if !down {
            return std::mem::take(&mut self.captured);
        }
        if !repeat && control {
            self.captured = true;
            self.pending = true;
        }
        self.captured
    }

    pub(crate) fn take_request(&mut self) -> bool {
        std::mem::take(&mut self.pending)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_targets_only_liberty_menus() {
        for id in [62401, 62402, 62404, 62406, 62407, 62408, 62409, 62410] {
            assert!(is_interactive_menu(id));
        }
        for id in [0, 62403, 62405, 62411, 70000] {
            assert!(!is_interactive_menu(id));
        }
    }

    #[test]
    fn consumes_the_chord_once_even_if_control_is_released_first() {
        let mut key = RecoveryKey::default();
        assert!(key.handle_f11(true, false, true));
        assert!(key.take_request());
        assert!(key.handle_f11(true, true, false));
        assert!(!key.take_request());
        assert!(key.handle_f11(false, false, false));
        assert!(key.handle_f11(true, false, true));
        assert!(key.take_request());
    }

    #[test]
    fn bare_f11_and_repeats_after_focus_loss_do_not_request_recovery() {
        let mut key = RecoveryKey::default();
        assert!(!key.handle_f11(true, false, false));
        assert!(!key.handle_f11(true, true, true));
        assert!(!key.handle_f11(false, false, true));
        assert!(!key.take_request());
    }
}
