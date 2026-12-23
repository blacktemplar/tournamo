//! What is in the way of a change that was refused.

use tournament_engine::{
    CompetitionStateMachineExt as _, CompetitionTransition, PhaseId,
    transitions::{Change, Conflict, Conflicting, ConflictsError},
    undoable_state_machine::{TransitionError, TransitionId},
};

use super::{Session, views};
use crate::view::{PairedRounds, PhaseName};

/// What is in the way of a change, see [`Session::obstacle`].
pub(super) enum Obstacle {
    /// The results of these matches, by phase and number, ascending by number and at least one.
    Results(Vec<(PhaseId, usize)>),
    /// These rounds are paired, and no result is in the way.
    Paired(PairedRounds),
    /// This phase has started.
    PhaseStarted(PhaseName),
    /// Anything else: with why the first entry in the way would not apply, if that is known.
    Other(Option<TransitionError>),
}

impl Session {
    /// What is in the way of `change`, which was refused; `None` for a change whose entry was not
    /// found. Replays the log once, see
    /// [`conflicts_of`](tournament_engine::CompetitionStateMachineExt::conflicts_of).
    pub(super) fn obstacle(&self, change: Option<Change<'_>>) -> Obstacle {
        let conflicts = match change.map(|change| self.machine.conflicts_of(change)) {
            Some(Ok(conflicts)) => conflicts,
            Some(Err(ConflictsError::Other(entry, error))) => {
                return self
                    .started_by(entry)
                    .map_or(Obstacle::Other(Some(error)), Obstacle::PhaseStarted);
            }
            Some(Err(ConflictsError::NotInEffect)) | None => return Obstacle::Other(None),
        };
        let mut results: Vec<_> = conflicts
            .iter()
            .filter_map(|conflict| {
                let Conflicting::Result(id) = conflict.what else {
                    return None;
                };
                let (_, _, r#match) = self.match_of(conflict.phase_id, id)?;
                Some((conflict.phase_id, views::number(r#match)))
            })
            .collect();
        if results.is_empty() {
            return self
                .paired_rounds(&conflicts)
                .map_or(Obstacle::Other(None), Obstacle::Paired);
        }
        results.sort_unstable_by_key(|&(_, number)| number);
        Obstacle::Results(results)
    }

    /// The rounds paired among `conflicts`, those of the first phase with any; `None` if there are
    /// none.
    fn paired_rounds(&self, conflicts: &[Conflict]) -> Option<PairedRounds> {
        let paired = || {
            conflicts.iter().filter_map(|conflict| match conflict.what {
                Conflicting::Pairing { division, round } => {
                    Some((conflict.phase_id, (division, round)))
                }
                Conflicting::Result(_) | Conflicting::Change { .. } => None,
            })
        };
        let (first, _) = paired().next()?;
        let phase = self.phase(first)?;
        Some(PairedRounds {
            phase: self.phase_name(phase),
            order: phase.plugins().draw().order(),
            several: phase.divisions().len() > 1,
            rounds: paired()
                .filter(|(phase, _)| *phase == first)
                .map(|(_, round)| round)
                .collect(),
        })
    }

    /// The phase the log entry `entry` starts, if it is a [`StartPhase`].
    ///
    /// [`StartPhase`]: tournament_engine::StartPhase
    fn started_by(&self, entry: TransitionId) -> Option<PhaseName> {
        match self.machine.effective_transition(entry)? {
            CompetitionTransition::StartPhase(start) => self.name_of_phase(start.phase_id()),
            _ => None,
        }
    }
}

/// The numbers of the matches of `results`, see [`Obstacle::Results`].
pub(super) fn numbers(results: Vec<(PhaseId, usize)>) -> Vec<usize> {
    results.into_iter().map(|(_, number)| number).collect()
}
