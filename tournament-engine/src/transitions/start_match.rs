use serde::{Deserialize, Serialize};
use thiserror::Error;
use undoable_state_machine::{Transition, TransitionError};

use crate::entities::{Competition, MatchId, PhaseId};

/// Starts a match, at a place if one is given, e.g. a court. It is played from then on until it has
/// a result, see [`Competition::playing`]; a match needs no start to be given one. Starting a match
/// already played moves it to the place given last, or to none.
///
/// Applies only to a match without a result, so that a change after which the match would not be
/// there, or have a result, is refused until the start is [taken back]. Whether the place is open
/// ([`SetPlaces`](crate::SetPlaces)) or taken is for the consumer to check.
///
/// [taken back]: super::CompetitionStateMachineExt::take_back_start
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartMatch {
    phase_id: PhaseId,
    match_id: MatchId,
    place: Option<String>,
}

impl StartMatch {
    /// Starts the match `match_id` of the phase `phase_id` at the place named `place`, if any.
    pub fn new(phase_id: PhaseId, match_id: MatchId, place: Option<String>) -> Self {
        Self {
            phase_id,
            match_id,
            place,
        }
    }

    pub fn phase_id(&self) -> PhaseId {
        self.phase_id
    }

    pub fn match_id(&self) -> MatchId {
        self.match_id
    }

    /// The name of the place the match is started at, if any.
    pub fn place(&self) -> Option<&str> {
        self.place.as_deref()
    }
}

#[derive(Error, Debug)]
pub enum StartMatchError {
    #[error("phase does not exist")]
    PhaseDoesNotExist,
    #[error("match does not exist")]
    MatchDoesNotExist,
    #[error("match already finished")]
    MatchAlreadyFinished,
}

impl Transition<Competition> for StartMatch {
    fn check_applicable(&self, competition: &Competition) -> Result<(), TransitionError> {
        let phase = competition
            .phases()
            .get(&self.phase_id)
            .ok_or(StartMatchError::PhaseDoesNotExist)?;
        let (_, division) = phase
            .division_of(&self.match_id)
            .ok_or(StartMatchError::MatchDoesNotExist)?;
        if division.data().matches()[&self.match_id].is_finished() {
            return Err(Box::new(StartMatchError::MatchAlreadyFinished));
        }
        Ok(())
    }

    fn apply(&self, competition: &mut Competition) {
        competition.start_match(self.phase_id, self.match_id, self.place.clone());
    }
}
