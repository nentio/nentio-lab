//! Whether things may move: the visitor's choice on the page, and the system setting.

/// The choice made with the page's "Pause motion" / "Play motion" control.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Preference {
    /// Follow the system's reduced-motion setting.
    #[default]
    Auto,
    On,
    Off,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Motion {
    pub preference: Preference,
    /// The system asks for reduced motion.
    pub reduced: bool,
}

impl Motion {
    /// Continuous and scroll-linked motion may run.
    pub const fn enabled(self) -> bool {
        match self.preference {
            Preference::On => true,
            Preference::Off => false,
            Preference::Auto => !self.reduced,
        }
    }

    /// The state after pressing the motion control: it always flips what is shown.
    #[must_use]
    pub const fn toggled(self) -> Self {
        Self {
            preference: if self.enabled() {
                Preference::Off
            } else {
                Preference::On
            },
            reduced: self.reduced,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_follows_the_system_setting() {
        assert!(Motion::default().enabled());
        assert!(
            !Motion {
                reduced: true,
                ..Motion::default()
            }
            .enabled()
        );
    }

    #[test]
    fn the_control_overrides_the_system_and_always_flips() {
        for reduced in [false, true] {
            let m = Motion {
                preference: Preference::Auto,
                reduced,
            };
            let t = m.toggled();
            assert_ne!(m.enabled(), t.enabled());
            assert_ne!(t.enabled(), t.toggled().enabled());
        }
    }
}
