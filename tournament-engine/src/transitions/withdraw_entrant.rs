use serde::{Deserialize, Serialize};
use thiserror::Error;
use undoable_state_machine::{Transition, TransitionError};

use super::report_match_result::{ReportMatchResult, ReportMatchResultError};
#[cfg(doc)]
use crate::{Absence, CompetitionStateMachineExt, DivisionData, PhaseStanding};
use crate::{
    EntrantId, Sides,
    entities::{Competition, forfeit_by},
};

/// Withdraws an entrant from a started competition, e.g. one who leaves partway through.
///
/// Their ranking of the latest started phase they play in, the one placing them in the
/// competition, withdraws from the rest of it (a team with all its members): it is absent to the
/// end from the first round it has no result of (see [`DivisionData::withdrawals`]), so that its
/// matches without a result are lost by forfeit, a bye its format gave it there becomes one of the
/// absence (but in a bracket), and its results stay as they are, also for the
/// metrics of its opponents. It ranks after the rankings of the phase not withdrawn and goes on to
/// no later phase: the next place moves up, but never past places a started phase took (see
/// [`PhaseStanding::place`]), and a phase not started yet takes no place of the registration with
/// the entrant. Taken back by undoing the entry, see [`CompetitionStateMachineExt::reinstate`].
///
/// Applying it fails with a [`WithdrawEntrantError`] before the start, for an entrant unknown or
/// withdrawn already, and where a match of theirs cannot be lost by forfeit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WithdrawEntrant {
    entrant_id: EntrantId,
    // not in what 0.6.0 saved, whose withdrawals left the byes of the format as they were
    #[serde(default)]
    voids_byes: bool,
}

impl WithdrawEntrant {
    pub fn new(entrant_id: EntrantId) -> Self {
        Self {
            entrant_id,
            voids_byes: true,
        }
    }

    pub fn entrant_id(&self) -> EntrantId {
        self.entrant_id
    }
}

/// Why a [`WithdrawEntrant`] does not apply.
#[derive(Error, Debug)]
pub enum WithdrawEntrantError {
    /// Before the start, an entrant is removed instead.
    #[error("the competition has not started")]
    NotStarted,
    #[error("no such entrant")]
    UnknownEntrant,
    #[error("the entrant has withdrawn already")]
    AlreadyWithdrawn,
    /// A match of the entrant cannot be lost by forfeit, e.g. by both sides in a format that
    /// needs a winner.
    #[error(transparent)]
    Forfeit(#[from] ReportMatchResultError),
}

impl WithdrawEntrant {
    fn check(&self, competition: &Competition) -> Result<(), WithdrawEntrantError> {
        if !competition.is_started() {
            return Err(WithdrawEntrantError::NotStarted);
        }
        if !competition.entrants().contains_key(&self.entrant_id) {
            return Err(WithdrawEntrantError::UnknownEntrant);
        }
        if competition.withdrawn().contains(&self.entrant_id) {
            return Err(WithdrawEntrantError::AlreadyWithdrawn);
        }
        let Some((phase, index, ranking)) = competition.latest_phase_of(&self.entrant_id) else {
            return Ok(());
        };
        let division = &phase.divisions()[index];
        let data = division.data();
        if data.is_withdrawn(ranking) {
            // with a member of its team
            return Ok(());
        }
        if phase.is_finished() {
            return Ok(());
        }
        if !division.format().accepts_double_forfeits() {
            return Err(ReportMatchResultError::DoubleForfeitNotAllowed.into());
        }
        let from = data.withdrawn_from(ranking);
        for r#match in data.matches().values().filter(|r#match| {
            !r#match.is_finished()
                && r#match.round() >= from
                && r#match.rankings().any(|r| *r == ranking)
        }) {
            let absent = Sides::from_fn(|team| {
                r#match
                    .rankings_of(team)
                    .iter()
                    .any(|r| *r == ranking || data.absence_of(*r, r#match.round()).is_some())
            });
            let decision = forfeit_by(absent).expect("the ranking is absent");
            ReportMatchResult::new(phase.id(), r#match.id(), decision)
                .check_fits(division, r#match)?;
        }
        Ok(())
    }
}

impl Transition<Competition> for WithdrawEntrant {
    fn check_applicable(&self, competition: &Competition) -> Result<(), TransitionError> {
        self.check(competition)?;
        Ok(())
    }

    fn apply(&self, competition: &mut Competition) {
        competition.withdraw(self.entrant_id, self.voids_byes);
    }
}
