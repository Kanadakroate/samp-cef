#[derive(Clone, Copy)]
pub(super) enum HiddenBy {
    Owner,
    Game,
    Device,
}

#[derive(Default)]
pub(super) struct Visibility {
    owner: bool,
    game: bool,
    device: bool,
}

impl Visibility {
    pub(super) fn hidden(&self) -> bool {
        self.owner || self.game || self.device
    }

    pub(super) fn set(&mut self, reason: HiddenBy, hidden: bool) {
        match reason {
            HiddenBy::Owner => self.owner = hidden,
            HiddenBy::Game => self.game = hidden,
            HiddenBy::Device => self.device = hidden,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{HiddenBy::*, Visibility};

    #[test]
    fn focus_and_device_can_return_in_either_order() {
        for (first, second) in [(Game, Device), (Device, Game)] {
            for (resume, last) in [(Game, Device), (Device, Game)] {
                let mut view = Visibility::default();
                for _ in 0..4 {
                    view.set(first, true);
                    view.set(second, true);
                    view.set(second, true);
                    view.set(resume, false);
                    assert!(view.hidden());
                    view.set(last, false);
                    assert!(!view.hidden());
                }
            }
        }
    }

    #[test]
    fn latest_server_visibility_survives_suspension() {
        for requested in [false, true] {
            let mut view = Visibility::default();
            view.set(Owner, !requested);
            view.set(Game, true);
            view.set(Device, true);
            view.set(Owner, requested);
            view.set(Device, false);
            assert!(view.hidden());
            view.set(Game, false);
            assert_eq!(view.hidden(), requested);
        }
    }
}
