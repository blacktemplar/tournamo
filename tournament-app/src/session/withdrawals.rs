//! Entrants withdrawing from the competition once it has started, and taking that back.

use tournament_engine::{
    CompetitionStateMachineExt as _, EntrantId, WithdrawEntrant,
    transitions::{Change, ReinstateError},
};

use super::{
    Session,
    obstacle::{Obstacle, numbers},
    refused,
};
use crate::{
    error::{Refusal, WithdrawError},
    view::EntrantRow,
};

impl Session {
    /// The entrants withdrawn, in the order they withdrew.
    pub fn withdrawn(&self) -> Vec<EntrantRow> {
        self.competition()
            .withdrawn()
            .iter()
            .map(|id| self.entrant_row(id))
            .collect()
    }

    /// Whether the entrant `id` has withdrawn.
    pub fn is_withdrawn(&self, id: EntrantId) -> bool {
        self.competition().withdrawn().contains(&id)
    }

    /// Withdraws the entrant `id` from the competition, see [`WithdrawEntrant`]: they lose their
    /// matches left in the phase they play in by forfeit, a team with any of its members, keep
    /// the results they have, rank after the others of the phase, and go on to no later phase,
    /// where the next place moves up, but never past places a started phase took. Undo takes it
    /// back.
    ///
    /// # Errors
    /// Returns an error before the start, for an entrant unknown or withdrawn already, and where
    /// a match of theirs cannot be lost by forfeit.
    pub fn withdraw(&mut self, id: EntrantId) -> Result<EntrantRow, WithdrawError> {
        let meta = self.meta();
        self.history
            .apply_new(&mut self.machine, WithdrawEntrant::new(id).into(), meta)
            .map_err(|error| {
                refused(error, WithdrawError::Rejected, |refusal| match refusal {
                    Refusal::Started => Some(WithdrawError::NotStarted),
                    Refusal::UnknownEntrant => Some(WithdrawError::UnknownEntrant),
                    Refusal::AlreadyWithdrawn => Some(WithdrawError::AlreadyWithdrawn),
                    _ => None,
                })
            })?;
        Ok(self.entrant_row(&id))
    }

    /// Takes back the withdrawal of the entrant `id`: their matches lost by forfeit for it are
    /// open again. Undo withdraws them again.
    ///
    /// # Errors
    /// Returns an error if they have not withdrawn, or a later result or start depends on it.
    pub fn reinstate(&mut self, id: EntrantId) -> Result<EntrantRow, WithdrawError> {
        let meta = self.meta();
        self.machine
            .reinstate(&mut self.history, id, meta)
            .map_err(|error| match error {
                ReinstateError::NotWithdrawn => WithdrawError::NotWithdrawn,
                ReinstateError::Rejected(_) => self.reinstate_refusal(id),
            })?;
        Ok(self.entrant_row(&id))
    }

    /// Why taking back the withdrawal of the entrant `id` was rejected: the results that depend
    /// on it, if they can be told.
    fn reinstate_refusal(&self, id: EntrantId) -> WithdrawError {
        let withdrawn = self.machine.withdrawn_by(id);
        match self.obstacle(withdrawn.map(Change::Undo)) {
            Obstacle::Results(results) => WithdrawError::DependedOnBy(numbers(results)),
            Obstacle::Started(numbers) => WithdrawError::MatchesStarted(numbers),
            Obstacle::Paired(rounds) => WithdrawError::PairedAfter(rounds),
            Obstacle::PhaseStarted(phase) => WithdrawError::PhaseStarted(phase),
            Obstacle::ChangedByHand { rounds, unpair } => {
                WithdrawError::ChangedByHand { rounds, unpair }
            }
            Obstacle::Other(_) => WithdrawError::DependedOn,
        }
    }
}
