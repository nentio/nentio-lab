//! The four illustrations of the areas of work, behind one interface.
//!
//! Each unfolds as it crosses the view, forward and back with the scroll; its own control
//! takes over from the scroll; and at rest it shows its finished result.

use crate::lorenz::Lorenz;
use crate::parse::Parse;
use crate::scene::Scene;
use crate::search::Search;
use crate::waves::Waves;

/// What an illustration's control asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Run it again ("Run again from a nearby start", "Search again", "Parse again").
    Again,
    /// Start or stop the waves.
    Play,
    /// Show or hide where the waves cancel.
    Cancellation,
}

impl Action {
    /// The action named by a control's `data-action` attribute.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "again" => Some(Self::Again),
            "play" => Some(Self::Play),
            "cancellation" => Some(Self::Cancellation),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub enum Illustration {
    Waves(Waves),
    Lorenz(Lorenz),
    Search(Search),
    Parse(Parse),
}

impl Illustration {
    /// The illustration named by a figure's `data-illustration` attribute.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "waves" => Some(Self::Waves(Waves::new())),
            "lorenz" => Some(Self::Lorenz(Lorenz::new())),
            "search" => Some(Self::Search(Search::new())),
            "parse" => Some(Self::Parse(Parse::new())),
            _ => None,
        }
    }

    /// Shows the state for scroll progress `p`, from entering the view (0) to complete (1).
    pub fn scrub(&mut self, p: f64) {
        match self {
            Self::Waves(w) => w.scrub(p),
            Self::Lorenz(l) => l.scrub(p),
            Self::Search(s) => s.scrub(p),
            Self::Parse(x) => x.scrub(p),
        }
    }

    /// Shows the finished result, still.
    pub fn complete(&mut self) {
        match self {
            Self::Waves(w) => w.complete(),
            Self::Lorenz(l) => l.complete(),
            Self::Search(s) => s.complete(),
            Self::Parse(x) => x.complete(),
        }
    }

    /// Motion was paused: stop anything running and show the finished result.
    pub fn rest(&mut self) {
        if let Self::Waves(w) = self {
            w.stop();
        }
        self.complete();
    }

    /// Carries out a control's action. `animate` is false when motion is paused or
    /// reduced; the result is then shown at once. Returns whether the action
    /// applies to this illustration.
    pub fn act(&mut self, action: Action, animate: bool) -> bool {
        match (self, action) {
            // Waves only play while motion is allowed; otherwise they stay complete and still.
            (Self::Waves(w), Action::Play) if animate => w.toggle_playing(),
            (Self::Waves(w), Action::Play) => w.complete(),
            (Self::Waves(w), Action::Cancellation) => w.toggle_cancellation(),
            (Self::Lorenz(l), Action::Again) => l.run_again(animate),
            (Self::Search(s), Action::Again) => s.search_again(animate),
            (Self::Parse(x), Action::Again) => x.parse_again(animate),
            _ => return false,
        }
        true
    }

    /// Whether a toggle control is on.
    pub fn is_on(&self, action: Action) -> bool {
        match (self, action) {
            (Self::Waves(w), Action::Play) => w.is_playing(),
            (Self::Waves(w), Action::Cancellation) => w.shows_cancellation(),
            _ => false,
        }
    }

    /// Whether it runs on its own clock and needs frames.
    pub fn is_running(&self) -> bool {
        match self {
            Self::Waves(w) => w.is_running(),
            Self::Lorenz(l) => l.is_running(),
            Self::Search(s) => s.is_running(),
            Self::Parse(x) => x.is_running(),
        }
    }

    /// Advances its own clock.
    pub fn step(&mut self, dt: f64) {
        match self {
            Self::Waves(w) => w.step(dt),
            Self::Lorenz(l) => l.step(dt),
            Self::Search(s) => s.step(dt),
            Self::Parse(x) => x.step(dt),
        }
    }

    pub fn draw(&self, scene: &mut Scene) {
        match self {
            Self::Waves(w) => w.draw(scene),
            Self::Lorenz(l) => l.draw(scene),
            Self::Search(s) => s.draw(scene),
            Self::Parse(x) => x.draw(scene),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_resolve() {
        for name in ["waves", "lorenz", "search", "parse"] {
            assert!(Illustration::parse(name).is_some());
        }
        assert!(Illustration::parse("nope").is_none());
        assert_eq!(Action::parse("again"), Some(Action::Again));
        assert_eq!(Action::parse(""), None);
    }

    #[test]
    fn controls_apply_only_where_they_belong() {
        let mut waves = Illustration::parse("waves");
        let mut lorenz = Illustration::parse("lorenz");
        assert_eq!(
            waves.as_mut().map(|w| w.act(Action::Again, true)),
            Some(false)
        );
        assert_eq!(
            lorenz.as_mut().map(|l| l.act(Action::Play, true)),
            Some(false)
        );
        assert_eq!(
            lorenz.as_mut().map(|l| l.act(Action::Again, true)),
            Some(true)
        );
        assert_eq!(lorenz.as_ref().map(Illustration::is_running), Some(true));
    }

    #[test]
    fn the_waves_stay_still_when_motion_is_off() {
        let Some(mut waves) = Illustration::parse("waves") else {
            panic!("waves");
        };
        assert!(waves.act(Action::Play, false));
        assert!(!waves.is_on(Action::Play) && !waves.is_running());
        assert!(waves.act(Action::Play, true));
        assert!(waves.is_on(Action::Play) && waves.is_running());
    }

    #[test]
    fn resting_stops_everything_and_shows_the_result() {
        for name in ["waves", "lorenz", "search", "parse"] {
            let Some(mut ill) = Illustration::parse(name) else {
                continue;
            };
            ill.act(Action::Again, true);
            ill.act(Action::Play, true);
            ill.step(1.0 / 60.0);
            ill.rest();
            assert!(!ill.is_running(), "{name}");
            let mut scene = Scene::default();
            ill.draw(&mut scene);
            assert!(!scene.commands().is_empty(), "{name}");
        }
    }
}
