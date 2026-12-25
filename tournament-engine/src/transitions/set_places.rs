use indexmap::IndexSet;
use serde::{Deserialize, Serialize};
use undoable_state_machine::{Transition, TransitionError};

#[cfg(doc)]
use crate::StartMatch;
use crate::entities::Competition;

/// Sets the places matches can be started at (see [`StartMatch`]), e.g. the courts, tables or
/// boards open, replacing those before.
///
/// A place left out is closed: a match on it stays there until it is finished. Always applies.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetPlaces {
    places: IndexSet<String>,
}

impl SetPlaces {
    /// Opens the places named `places`, in that order; a name given again counts once.
    pub fn new(places: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            places: places.into_iter().map(Into::into).collect(),
        }
    }

    /// The names of the places, in order.
    pub fn places(&self) -> impl ExactSizeIterator<Item = &str> {
        self.places.iter().map(String::as_str)
    }
}

impl Transition<Competition> for SetPlaces {
    fn check_applicable(&self, _: &Competition) -> Result<(), TransitionError> {
        Ok(())
    }

    fn apply(&self, competition: &mut Competition) {
        competition.set_places(self.places.clone());
    }
}
