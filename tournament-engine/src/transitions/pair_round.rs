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
/// While a match of an earlier round is open, it pairs nothing, so that undoing a result of an
/// earlier round leaves the rounds after it unpaired, as they were before they were asked for,
/// rather than being refused for them.
///
/// Applying it fails with a [`PairRoundError`] if the division has paired `round` already, or
/// pairs another round next, or none any more, or its format schedules on its own.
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
    /// The division paired this round or a later one already, pairs another round next, or none
    /// any more.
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
        let data = division.data();
        let paired = data.paired_rounds().max();
        let reopened = division.round_to_pair().is_none()
            && data
                .matches()
                .values()
                .any(|r#match| !r#match.is_finished())
            && paired.is_some_and(|paired| paired < self.round);
        if division.round_to_pair() != Some(self.round) && !reopened {
            return Err(Box::new(PairRoundError::NotNext(self.round)));
        }
        Ok(())
    }

    fn apply(&self, competition: &mut Competition) {
        competition.pair_round(self.phase_id, self.division, self.round);
    }
}
