use indexmap::IndexSet;
use serde::{Deserialize, Serialize};
use undoable_state_machine::{Transition, TransitionError};

#[cfg(doc)]
use crate::StartMatch;
use crate::entities::Competition;

/// Sets the places matches are played at, e.g. the courts, tables or boards open, replacing those
/// before, and how they are played there: one match after another, each started at a place (see
/// [`StartMatch`]), or a round at once, every match of it at a place of its own.
///
/// A place left out is closed: a match on it stays there until it is finished. Always applies.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetPlaces {
    places: IndexSet<String>,
    #[serde(default)]
    round_at_once: bool,
}

impl SetPlaces {
    /// Opens the places named `places`, in that order, for one match after another; a name given
    /// again counts once.
    pub fn new(places: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            places: places.into_iter().map(Into::into).collect(),
            round_at_once: false,
        }
    }

    /// A round is played at once if `round_at_once`, see [`Competition::round_at_once`].
    #[must_use]
    pub fn with_round_at_once(self, round_at_once: bool) -> Self {
        Self {
            round_at_once,
            ..self
        }
    }

    /// The names of the places, in order.
    pub fn places(&self) -> impl ExactSizeIterator<Item = &str> {
        self.places.iter().map(String::as_str)
    }

    /// Whether a round is played at once.
    pub fn round_at_once(&self) -> bool {
        self.round_at_once
    }
}

impl Transition<Competition> for SetPlaces {
    fn check_applicable(&self, _: &Competition) -> Result<(), TransitionError> {
        Ok(())
    }

    fn apply(&self, competition: &mut Competition) {
        competition.set_places(self.places.clone(), self.round_at_once);
    }
}
