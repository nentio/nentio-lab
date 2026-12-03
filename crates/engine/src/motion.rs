//! Whether things may move: the system's reduced-motion setting decides.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Motion {
    /// The system asks for reduced motion.
    pub reduced: bool,
}

impl Motion {
    /// Continuous and scroll-linked motion may run.
    pub const fn enabled(self) -> bool {
        !self.reduced
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_system_setting() {
        assert!(Motion::default().enabled());
        assert!(!Motion { reduced: true }.enabled());
    }
}
