//! What is in the way of a change, and what the change would draw anew.

use std::collections::BTreeSet;

use tournament_engine::{
    CompetitionStateMachineExt as _, CompetitionTransition, MatchId, PhaseId,
    transitions::{Change, Conflict, Conflicting, Effects, EffectsError, Gone, OverAbsenceError},
    undoable_state_machine::{TransitionError, TransitionId},
};

use super::{Session, rounds::round_changed, views};
use crate::view::{DivisionRef, PhaseName, Redraw, RoundOf, RoundsInTheWay};

/// What is in the way of a change, see [`Session::obstacle`].
pub(super) enum Obstacle {
    /// The results of these matches, by phase and number, ascending by number and at least one.
    Results(Vec<(PhaseId, usize)>),
    /// The starts of the matches of these numbers, ascending and at least one, and no result is in
    /// the way.
    Started(Vec<usize>),
    /// These rounds are paired, and neither a result nor a start is in the way.
    Paired(RoundsInTheWay),
    /// The matches of these rounds were changed by hand, and none of the above is in the way.
    ChangedByHand {
        rounds: RoundsInTheWay,
        /// Whether unpairing the rounds, which takes the changes back too, clears the way: not
        /// where the format schedules them on its own.
        unpair: bool,
    },
    /// This phase has started.
    PhaseStarted(PhaseName),
    /// Anything else: with why the first entry in the way would not apply, if that is known.
    Other(Option<TransitionError>),
}

/// Why a match was not reported over the absences that decided it, see
/// [`Session::over_absence_refusal`].
pub(super) enum OverAbsenceRefusal {
    /// The engine did not take the result or the absence.
    Refused(TransitionError),
    /// An entrant of the match of this number has withdrawn.
    Withdrawn(usize),
    InTheWay(Obstacle),
}

impl Session {
    /// What is in the way of `change`, which was refused; `None` for a change whose entry was not
    /// found. Replays the log once, see
    /// [`effects_of`](tournament_engine::CompetitionStateMachineExt::effects_of).
    pub(super) fn obstacle(&self, change: Option<Change<'_>>) -> Obstacle {
        change.map_or(Obstacle::Other(None), |change| {
            self.obstacle_among(self.machine.effects_of(change))
        })
    }

    /// What is in the way of a change of these `effects`, which was refused.
    pub(super) fn obstacle_among(&self, effects: Result<Effects, EffectsError>) -> Obstacle {
        self.obstacle_of(effects.map(|effects| effects.conflicts))
    }

    /// What is in the way of a change with these conflicts.
    fn obstacle_of(&self, conflicts: Result<Vec<Conflict>, EffectsError>) -> Obstacle {
        let conflicts = match conflicts {
            Ok(conflicts) => conflicts,
            Err(EffectsError::Other(entry, error)) => {
                return self
                    .started_by(entry)
                    .map_or(Obstacle::Other(Some(error)), Obstacle::PhaseStarted);
            }
            Err(EffectsError::NotInEffect) => return Obstacle::Other(None),
        };
        let results = self.results_among(&conflicts);
        if results.is_empty() {
            let started = conflicts.iter().filter_map(|conflict| match conflict.what {
                Conflicting::Start(id) => Some((conflict.phase_id, id)),
                _ => None,
            });
            let started = self.numbers_of(started);
            if !started.is_empty() {
                return Obstacle::Started(started);
            }
            return self
                .paired(&conflicts)
                .or_else(|| self.changed_by_hand(&conflicts))
                .unwrap_or(Obstacle::Other(None));
        }
        Obstacle::Results(results)
    }

    /// The matches whose results are among `conflicts`, by phase and number, ascending by number.
    pub(super) fn results_among(&self, conflicts: &[Conflict]) -> Vec<(PhaseId, usize)> {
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
        results.sort_unstable_by_key(|&(_, number)| number);
        results
    }

    /// What of `gone` another result in the phase `of` would draw anew, to be asked about before:
    /// the rounds of `of` paired when asked and the later phases. `None` if there is nothing,
    /// though matches the format of `of` scheduled on its own may be gone, e.g. the next one of a
    /// knockout.
    pub(super) fn redraw(&self, gone: &[Gone], of: PhaseId) -> Option<Redraw> {
        let mut rounds: Vec<_> = gone
            .iter()
            .filter(|gone| gone.phase_id == of)
            .flat_map(|gone| &gone.matches)
            .filter_map(|id| {
                let (index, division, r#match) = self.match_of(of, *id)?;
                division.format().pairs_when_asked().then_some(RoundOf {
                    division: DivisionRef {
                        phase: of,
                        division: index,
                    },
                    round: r#match.round(),
                })
            })
            .collect();
        rounds.dedup();
        let redraw = Redraw {
            rounds: self.rounds_in_the_way(&rounds),
            phases: self.phases_redrawn(gone, of),
        };
        (redraw.rounds.is_some() || !redraw.phases.is_empty()).then_some(redraw)
    }

    /// The phases of `gone` but `of`, the one changed: those started that would start otherwise.
    pub(super) fn phases_redrawn(&self, gone: &[Gone], of: PhaseId) -> Vec<PhaseName> {
        gone.iter()
            .filter(|gone| gone.phase_id != of)
            .filter_map(|gone| self.name_of_phase(gone.phase_id))
            .collect()
    }

    /// Why a match of the phase `phase` was not reported over the absences that decided it.
    pub(super) fn over_absence_refusal(
        &self,
        phase: PhaseId,
        error: OverAbsenceError,
    ) -> OverAbsenceRefusal {
        let conflicts = match error {
            OverAbsenceError::Refused(error) => return OverAbsenceRefusal::Refused(error),
            OverAbsenceError::Withdrawn(id) => {
                let (_, _, r#match) = self.match_of(phase, id).expect("a match of the phase");
                return OverAbsenceRefusal::Withdrawn(views::number(r#match));
            }
            OverAbsenceError::Conflicts(conflicts) => Ok(conflicts),
            OverAbsenceError::Rejected(error) => Err(error),
            OverAbsenceError::NotDecidedByAbsence | OverAbsenceError::StateMachine(_) => {
                return OverAbsenceRefusal::InTheWay(Obstacle::Other(None));
            }
        };
        OverAbsenceRefusal::InTheWay(self.obstacle_of(conflicts))
    }

    /// The numbers of `matches`, ascending, each once.
    pub(super) fn numbers_of(
        &self,
        matches: impl IntoIterator<Item = (PhaseId, MatchId)>,
    ) -> Vec<usize> {
        let matches = matches.into_iter();
        let numbers: BTreeSet<_> = matches
            .filter_map(|(phase, id)| Some(views::number(self.match_of(phase, id)?.2)))
            .collect();
        numbers.into_iter().collect()
    }

    /// The pairings among `conflicts`, if there are any.
    fn paired(&self, conflicts: &[Conflict]) -> Option<Obstacle> {
        let paired = conflicts.iter().filter_map(|conflict| match conflict.what {
            Conflicting::Pairing { division, round } => Some(RoundOf {
                division: DivisionRef {
                    phase: conflict.phase_id,
                    division,
                },
                round,
            }),
            Conflicting::Result(_) | Conflicting::Start(_) | Conflicting::Change { .. } => None,
        });
        let paired = of_first_phase(paired);
        Some(Obstacle::Paired(self.rounds_in_the_way(&paired)?))
    }

    /// The changes of matches by hand among `conflicts`, if there are any.
    fn changed_by_hand(&self, conflicts: &[Conflict]) -> Option<Obstacle> {
        let changed = conflicts.iter().filter_map(|conflict| {
            match self.machine.effective_transition(conflict.entry)? {
                CompetitionTransition::ChangeMatches(change) => Some(round_changed(change)),
                _ => None,
            }
        });
        let changed = of_first_phase(changed);
        let unpair = changed.iter().all(|of| {
            self.machine
                .paired_by(of.division.phase, of.division.division)
                .is_some_and(|(_, latest)| latest == of.round)
        });
        Some(Obstacle::ChangedByHand {
            rounds: self.rounds_in_the_way(&changed)?,
            unpair,
        })
    }

    /// `rounds`, all of one phase, as a refusal names them; `None` if there are none.
    fn rounds_in_the_way(&self, rounds: &[RoundOf]) -> Option<RoundsInTheWay> {
        let phase = self.phase(rounds.first()?.division.phase)?;
        Some(RoundsInTheWay {
            phase: self.phase_name(phase),
            order: phase.plugins().draw().order(),
            several: phase.divisions().len() > 1,
            rounds: rounds
                .iter()
                .map(|of| (of.division.division, of.round))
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

/// Those of `rounds` that are of the phase of the first one, each once.
fn of_first_phase(rounds: impl Iterator<Item = RoundOf>) -> Vec<RoundOf> {
    let mut of_first: Vec<RoundOf> = Vec::new();
    for of in rounds {
        let first = of_first.first().unwrap_or(&of);
        if first.division.phase == of.division.phase && !of_first.contains(&of) {
            of_first.push(of);
        }
    }
    of_first
}

/// The numbers of the matches of `results`, see [`Obstacle::Results`].
pub(super) fn numbers(results: Vec<(PhaseId, usize)>) -> Vec<usize> {
    results.into_iter().map(|(_, number)| number).collect()
}
