//! Undoing and redoing the actions of the session.

use tournament_engine::{
    CompetitionTransition, ReportMatchResult, Sides,
    undoable_state_machine::{LogEntryKind, RedoLastError, TransitionId, UndoLastError},
};

use super::{Session, UndonePhase, rounds::round_changed, views::number};
use crate::{
    error::{RedoError, UndoError},
    view::{self, Action, DivisionRef, MatchRow},
};

impl Session {
    /// The action [`Self::undo`] would undo now, if any, e.g. so that undoing the start, which
    /// leaves play, is asked about first. `None` if there is nothing to undo, or another session
    /// has undone the action already.
    pub fn next_undo(&self) -> Option<Action> {
        let ids = self.history.next_undo(&self.machine)?;
        Some(self.action_of(ids))
    }

    /// Undoes the latest action of this session that is still in effect, which may be an
    /// [`Self::undo_report`], bringing the result back, or every entrant of a list added at once.
    /// Returns the action undone. The form of a match whose report it undoes starts out at the
    /// result, see [`Self::result_form`].
    ///
    /// The changes of other sessions, caught up with, are not undone, and stay in effect.
    ///
    /// # Errors
    /// Returns [`UndoError::NothingToUndo`] if every action of the session is undone, and
    /// [`UndoError::ChangedElsewhere`] if a change of another session undid the action or does not
    /// apply without it; then nothing more can be undone, while what can be redone stays.
    pub fn undo(&mut self) -> Result<Action, UndoError> {
        let Some(ids) = self.history.next_undo(&self.machine).map(<[_]>::to_vec) else {
            let meta = self.meta();
            // nothing to undo, or undone elsewhere, which the history fails with and ends at
            return Err(match self.history.undo_last(&mut self.machine, meta) {
                Err(UndoLastError::NothingToUndo) => UndoError::NothingToUndo,
                _ => UndoError::ChangedElsewhere,
            });
        };
        // read before the undo, which removes the phase, or the result
        let phase = match ids.as_slice() {
            [id] => match self.applied(*id) {
                // a phase of a template comes back with its template, not as a form
                Some(CompetitionTransition::AddPhase(added)) if added.template().is_none() => {
                    self.phase(added.id()).map(|phase| UndonePhase {
                        name: phase.name().map(str::to_owned),
                        sources: phase.sources().clone(),
                        config: phase.config(),
                        columns: phase.columns().clone(),
                        left: self
                            .competition()
                            .phases()
                            .keys()
                            .copied()
                            .filter(|id| *id != phase.id())
                            .collect(),
                    })
                }
                _ => None,
            },
            _ => None,
        };
        let reported: Vec<_> = ids
            .iter()
            .filter_map(|id| match self.applied(*id) {
                Some(CompetitionTransition::ReportMatchResult(report)) => {
                    self.reported_contest(report.phase_id(), report.match_id())
                }
                _ => None,
            })
            .collect();
        let meta = self.meta();
        self.history
            .undo_last(&mut self.machine, meta)
            .map_err(|_| UndoError::ChangedElsewhere)?;
        if phase.is_some() {
            self.undone_phase = phase;
        }
        self.undone_reports.extend(reported);
        Ok(self.action_of(&ids))
    }

    /// Redoes the action this session undid last, as long as it took no other action since.
    /// Returns the action redone.
    ///
    /// # Errors
    /// Returns [`RedoError::NothingToRedo`] if there is no such action, and
    /// [`RedoError::ChangedElsewhere`] if a change of another session redid the action or does not
    /// apply with it; then nothing more can be redone, while what can be undone stays.
    pub fn redo(&mut self) -> Result<Action, RedoError> {
        let Some(ids) = self.history.next_redo(&self.machine).map(<[_]>::to_vec) else {
            let meta = self.meta();
            // nothing to redo, or redone elsewhere, which the history fails with and ends at
            return Err(match self.history.redo_last(&mut self.machine, meta) {
                Err(RedoLastError::NothingToRedo) => RedoError::NothingToRedo,
                _ => RedoError::ChangedElsewhere,
            });
        };
        let meta = self.meta();
        self.history
            .redo_last(&mut self.machine, meta)
            .map_err(|_| RedoError::ChangedElsewhere)?;
        Ok(self.action_of(&ids))
    }

    /// The transition the log entry `id` applies, if it applies one.
    fn applied(&self, id: TransitionId) -> Option<&CompetitionTransition> {
        match self.machine.entry(id)?.kind() {
            LogEntryKind::Apply(transition) => Some(transition),
            _ => None,
        }
    }

    /// The transition whose entry the log entry `id` undoes, if it undoes one.
    fn undoes(&self, id: TransitionId) -> Option<&CompetitionTransition> {
        match self.machine.entry(id)?.kind() {
            LogEntryKind::Undo(target) => self.applied(*target),
            _ => None,
        }
    }

    /// The action of this session whose entries in the log are `ids`, oldest first, as the
    /// competition shows it now: done, or about to be undone or redone, or just undone or redone.
    ///
    /// # Panics
    /// Panics if `ids` are no action of the session, or as [`Self::action_of_entry`] does.
    fn action_of(&self, ids: &[TransitionId]) -> Action {
        match ids {
            [id] => self.action_of_entry(*id),
            // reporting a match over the absences that decided it ends them, marks the rest of them
            // and reports it last: it is shown as the match edited
            [.., last]
                if matches!(
                    self.applied(*last),
                    Some(CompetitionTransition::ReportMatchResult(_))
                ) =>
            {
                match self.action_of_entry(*last) {
                    Action::Report(row) => Action::EditResult(Some(row)),
                    _ => unreachable!("the entry of a report"),
                }
            }
            // unpairing a round undoes the changes of its matches, newest first, then its pairing:
            // it is shown as the unpairing
            [.., last]
                if matches!(
                    self.undoes(*last),
                    Some(CompetitionTransition::PairRound(_))
                ) =>
            {
                self.action_of_entry(*last)
            }
            // saving the phases set up together takes some back before adding them anew; one alone
            // removed is shown so, above
            [first, ..]
                if matches!(
                    self.undoes(*first),
                    Some(CompetitionTransition::AddPhase(_))
                ) =>
            {
                Action::ChangePhases
            }
            // reopening a corrected match undoes its corrections, newest first, then its report: it
            // is shown as it was before, corrected last; so does taking back the start of a match
            // moved since
            [first, ..]
                if matches!(
                    self.machine.entry(*first).map(|entry| entry.kind()),
                    Some(LogEntryKind::Undo(_))
                ) =>
            {
                self.action_of_entry(*first)
            }
            _ => {
                let actions = ids.iter().map(|id| self.action_of_entry(*id));
                let mut entrants = Vec::new();
                let mut phases = Vec::new();
                let mut edited = Vec::new();
                for action in actions {
                    match action {
                        Action::AddEntrant(row) => entrants.push(row),
                        Action::AddPhase(name) => phases.push(name),
                        Action::EditPhase(name) => edited.push(name),
                        _ => unreachable!(
                            "the only actions of several entries add entrants or phases, or edit \
                             phases"
                        ),
                    }
                }
                if !edited.is_empty() {
                    Action::EditPhases(edited)
                } else if phases.is_empty() {
                    Action::AddEntrants(entrants)
                } else {
                    Action::AddPhases(phases)
                }
            }
        }
    }

    /// The action the entry `id` of an action of this session would be on its own, as
    /// [`Self::action_of`] shows it.
    ///
    /// # Panics
    /// Panics if `id` is no entry of an action of the session, or applies a report whose match is
    /// not scheduled, which it is while the report is in effect, and right after it was undone,
    /// since only the entries before a report schedule its match. The match of a report undone or
    /// replaced may be gone, as another session may have reopened it and unpaired its round: the
    /// action is then named without it. So it is with a phase whose start was undone, which another
    /// session may have removed.
    fn action_of_entry(&self, id: TransitionId) -> Action {
        let entry = self
            .machine
            .entry(id)
            .expect("an action is an entry of the log");
        // `None` if the match is not scheduled any more
        let reported = |report: &ReportMatchResult| {
            let (index, division, r#match) = self.match_of(report.phase_id(), report.match_id())?;
            // as reported, whatever the match has now
            let root = division
                .match_format()
                .template(division.data(), r#match)
                .root;
            Some(MatchRow {
                result: Some(report.match_result()),
                forfeit: report.decision().is_forfeit(),
                scores: view::scores_of(&root, report.contest()),
                parts_won: view::parts_won_of(&root, report.contest()),
                lost_by: Sides::default(),
                ..self.match_row(report.phase_id(), index, division, r#match)
            })
        };
        // `None` once another session changed the round of the match, which a start taken back and
        // a match reopened let
        let number_of = |phase, id| {
            let (_, _, r#match) = self.match_of(phase, id)?;
            Some(number(r#match))
        };
        match entry.kind() {
            LogEntryKind::Apply(transition) => match transition {
                CompetitionTransition::AddEntrant(added) => {
                    Action::AddEntrant(self.entrant_row(&added.entrant().id()))
                }
                CompetitionTransition::RemoveEntrant(removed) => {
                    Action::RemoveEntrant(self.entrant_row(&removed.entrant_id()))
                }
                CompetitionTransition::AddPhase(added) => {
                    Action::AddPhase(self.added_phase_name(id, added))
                }
                CompetitionTransition::StartCompetition(_) => Action::Start,
                CompetitionTransition::StartPhase(start) => Action::StartPhase(
                    self.name_of_phase(start.phase_id())
                        .expect("a phase started is added"),
                ),
                CompetitionTransition::ReportMatchResult(report) => {
                    Action::Report(reported(report).expect("the match of a report is scheduled"))
                }
                // corrected in place, which the operator chose after the edit was refused
                CompetitionTransition::CorrectMatchResult(correction) => {
                    Action::EditResult(reported(correction.report()))
                }
                CompetitionTransition::SetCompetitionSeed(_) => {
                    unreachable!("the seed is applied outside the history")
                }
                CompetitionTransition::MarkAbsent(marked) => {
                    Action::MarkAbsent(self.absence_row(marked.phase_id(), marked.absence()))
                }
                CompetitionTransition::WithdrawEntrant(withdrawn) => {
                    Action::Withdraw(self.entrant_row(&withdrawn.entrant_id()))
                }
                CompetitionTransition::AddLateEntrant(added) => {
                    Action::AddLateEntrant(self.entrant_row(&added.entrant().id()))
                }
                CompetitionTransition::PairRound(paired) => Action::PairRound(
                    DivisionRef {
                        phase: paired.phase_id(),
                        division: paired.division(),
                    },
                    paired.round(),
                ),
                CompetitionTransition::ChangeMatches(change) => {
                    let changed = round_changed(change);
                    Action::ChangeRound(changed.division, changed.round)
                }
                CompetitionTransition::SetPlaces(_) => Action::SetPlaces,
                CompetitionTransition::StartMatch(start) => Action::StartMatch {
                    number: number_of(start.phase_id(), start.match_id()),
                    place: start.place().map(str::to_owned),
                },
            },
            LogEntryKind::Replace { target, with } => match with {
                CompetitionTransition::AddPhase(added) => {
                    Action::EditPhase(self.added_phase_name(*target, added))
                }
                CompetitionTransition::ReportMatchResult(report) => {
                    Action::EditResult(reported(report))
                }
                CompetitionTransition::MarkAbsent(marked) => {
                    Action::ChangeAbsence(self.absence_row(marked.phase_id(), marked.absence()))
                }
                _ => unreachable!(
                    "the only replacements a session makes edit a phase, a result or an absence"
                ),
            },
            LogEntryKind::Undo(target) => match self.applied(*target) {
                Some(CompetitionTransition::ReportMatchResult(report)) => {
                    Action::Reopen(number_of(report.phase_id(), report.match_id()))
                }
                // undone with the report, as reopening a corrected match does
                Some(CompetitionTransition::CorrectMatchResult(correction)) => {
                    let report = correction.report();
                    Action::Reopen(number_of(report.phase_id(), report.match_id()))
                }
                Some(CompetitionTransition::AddPhase(added)) => {
                    Action::RemovePhase(self.added_phase_name(*target, added))
                }
                Some(CompetitionTransition::StartCompetition(_)) => Action::Unstart,
                Some(CompetitionTransition::StartPhase(start)) => {
                    Action::UnstartPhase(self.name_of_phase(start.phase_id()))
                }
                Some(CompetitionTransition::MarkAbsent(marked)) => {
                    Action::TakeBackAbsence(self.absence_row(marked.phase_id(), marked.absence()))
                }
                Some(CompetitionTransition::WithdrawEntrant(withdrawn)) => {
                    Action::Reinstate(self.entrant_row(&withdrawn.entrant_id()))
                }
                Some(CompetitionTransition::PairRound(paired)) => Action::UnpairRound(
                    DivisionRef {
                        phase: paired.phase_id(),
                        division: paired.division(),
                    },
                    paired.round(),
                ),
                Some(CompetitionTransition::StartMatch(start)) => {
                    Action::TakeBackStart(number_of(start.phase_id(), start.match_id()))
                }
                _ => unreachable!(
                    "the only undo a session takes as an action reopens a match, removes a \
                     phase, undoes a start, takes back an absence, a withdrawal or the start of a \
                     match"
                ),
            },
        }
    }
}
