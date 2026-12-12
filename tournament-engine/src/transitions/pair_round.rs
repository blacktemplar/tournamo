use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use undoable_state_machine::{Transition, TransitionError};

use crate::entities::{Competition, PhaseId};

/// Pairs the next round of a division whose format [pairs when
/// asked](crate::plugins::phase_format::PhaseFormat::pairs_when_asked), round 1 included: the
/// round [`Division::round_to_pair`](crate::Division::round_to_pair) names, as the format pairs
/// it, leaving out who is absent from it. Before it, the round can be prepared: absences, byes
/// asked for, withdrawals, entrants joining late. Undoing it unpairs the round.
///
/// Applying it fails with a [`PairRoundError`] unless `round` is the round to pair: if the division
/// has paired it already, a match of the round before it is open, the division pairs another
/// round next or none any more, or its format schedules on its own. So a result of the round
/// before cannot be undone while the round is paired: undoing the pairing comes first
/// ([`CompetitionStateMachineExt::unpair_round`](crate::CompetitionStateMachineExt::unpair_round)).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairRound {
    phase_id: PhaseId,
    division: usize,
    round: NonZeroU32,
}

impl PairRound {
    /// Pairs round `round` of the division `division` (by index) of the phase `phase_id`.
    pub fn new(phase_id: PhaseId, division: usize, round: NonZeroU32) -> Self {
        Self {
            phase_id,
            division,
            round,
        }
    }

    pub fn phase_id(&self) -> PhaseId {
        self.phase_id
    }

    /// The index of the division among those of the phase.
    pub fn division(&self) -> usize {
        self.division
    }

    pub fn round(&self) -> NonZeroU32 {
        self.round
    }
}

/// Why a [`PairRound`] does not apply.
#[derive(Error, Debug)]
pub enum PairRoundError {
    #[error("phase does not exist")]
    PhaseDoesNotExist,
    /// The phase has no such division, e.g. since it has not started.
    #[error("division does not exist")]
    DivisionDoesNotExist,
    /// The format of the phase schedules on its own.
    #[error("the phase format pairs its rounds on its own")]
    NotWhenAsked,
    /// The division paired this round or a later one already, has a match of the round before
    /// open, pairs another round next, or none any more.
    #[error("round {0} is not the round to pair")]
    NotNext(NonZeroU32),
}

impl Transition<Competition> for PairRound {
    fn check_applicable(&self, competition: &Competition) -> Result<(), TransitionError> {
        let phase = competition
            .phases()
            .get(&self.phase_id)
            .ok_or(PairRoundError::PhaseDoesNotExist)?;
        let division = phase
            .divisions()
            .get(self.division)
            .ok_or(PairRoundError::DivisionDoesNotExist)?;
        if !division.format().pairs_when_asked() {
            return Err(Box::new(PairRoundError::NotWhenAsked));
        }
        if division.round_to_pair() != Some(self.round) {
            return Err(Box::new(PairRoundError::NotNext(self.round)));
        }
        Ok(())
    }

    fn apply(&self, competition: &mut Competition) {
        competition.pair_round(self.phase_id, self.division, self.round);
    }
}
