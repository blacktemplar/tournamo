//! Reporting results and taking them back.

use tournament_engine::{
    CompetitionStateMachineExt as _, CorrectMatchResult, Division, Match, MatchId, MatchResult,
    Part, PhaseId, ReportMatchResult,
    plugins::match_format::Template,
    transitions::{
        Change, CorrectMatchResultError, CorrectionError, ReplaceMatchResultError,
        ReportMatchResultError, UndoMatchResultError,
    },
    undoable_state_machine::Transition as _,
};

use super::{
    Session, UndoneReport,
    bracket::plays_bracket,
    obstacle::{Obstacle, OverAbsenceRefusal, numbers},
    refused,
};
use crate::{
    error::{EditReportError, Refusal, ReportError, UndoReportError},
    result_form::{ResultForm, ResultView},
    view::{DivisionRef, Edited, Finished, Redraw, Reopened, Reported},
};

impl Session {
    /// Reports `result` for the match `id` of the phase `phase`, with nothing else entered.
    ///
    /// # Errors
    /// Returns an error if the phase has not started, has no such match, the match has a result
    /// already, or its format does not take the result.
    pub fn report(
        &mut self,
        phase: PhaseId,
        id: MatchId,
        result: MatchResult,
    ) -> Result<Reported, ReportError> {
        self.report_contest(phase, id, Part::new().with_decision(result))
    }

    /// A form to enter the result of the match `id` of the phase `phase` into, see [`ResultForm`].
    /// If this session undid the report of the match ([`Self::undo`]), the form starts out at the
    /// result undone, so that it is reported again with a value corrected, as long as the match
    /// has the template it was reported with; else, e.g. with the match reopened
    /// ([`Self::undo_report`]) or its match format changed since, nothing is entered.
    ///
    /// # Errors
    /// Returns an error if the competition has not started, has no such match, or the match has a
    /// result already.
    pub fn result_form(&self, phase: PhaseId, id: MatchId) -> Result<ResultForm, ReportError> {
        let (division, r#match) = self.open_match(phase, id)?;
        let format = division.match_format();
        let template = format.template(division.data(), r#match);
        // the match format may have changed since, e.g. with the phase edited; one that takes the
        // result may still read it otherwise, e.g. a winner alone as chosen against the score
        let undone = self
            .undone_reports
            .get(&(phase, id))
            .filter(|undone| undone.template == template);
        let (double_forfeits, draws) = (
            division.format().accepts_double_forfeits(),
            division.format().allows_draws(),
        );
        let format = dyn_clone::clone_box(format);
        let form = match undone {
            Some(undone) => ResultForm::reported(phase, id, format, template, &undone.contest),
            None => ResultForm::new(phase, id, format, template),
        };
        Ok(form
            .with_double_forfeits(double_forfeits)
            .with_draws(draws)
            .in_language(self.language))
    }

    /// The [template](ResultForm::template) of the [form](Self::result_form) of the match `id` of
    /// the phase `phase`, without making the form.
    ///
    /// # Errors
    /// Returns an error as [`Self::result_form`] does.
    pub fn result_template(&self, phase: PhaseId, id: MatchId) -> Result<Template, ReportError> {
        let (division, r#match) = self.open_match(phase, id)?;
        Ok(division.match_format().template(division.data(), r#match))
    }

    /// The result of the finished match `id` of the phase `phase` as it was reported, to be
    /// shown, not changed: as a [`ResultForm`] shows it, a result reported against the values that
    /// suggest another one shown as chosen, with its warning. `None` if there is no such match or
    /// it is not finished.
    pub fn reported_result(&self, phase: PhaseId, id: MatchId) -> Option<ResultView> {
        let (_, division, r#match) = self.match_of(phase, id)?;
        if !r#match.is_finished() {
            return None;
        }
        let format = division.match_format();
        let template = format.template(division.data(), r#match);
        let form = ResultForm::reported(
            phase,
            id,
            dyn_clone::clone_box(format),
            template,
            r#match.contest(),
        )
        .with_double_forfeits(division.format().accepts_double_forfeits())
        .with_draws(division.format().allows_draws());
        Some(form.view())
    }

    /// Reports the result entered into `form`.
    ///
    /// # Errors
    /// Returns an error as [`Self::report`] does, if anything typed into the form was not taken
    /// ([`ResultForm::enter`]), and if the result neither says nor suggests who won.
    pub fn report_form(&mut self, form: &ResultForm) -> Result<Reported, ReportError> {
        if form.has_rejected() {
            return Err(ReportError::NotTaken);
        }
        self.report_contest(form.phase(), form.match_id(), form.report())
    }

    /// Reports `contest` as what was entered for the match `id` of the phase `phase`, see
    /// [`Self::report_form`].
    fn report_contest(
        &mut self,
        phase: PhaseId,
        id: MatchId,
        contest: Part,
    ) -> Result<Reported, ReportError> {
        let started = self.phase(phase).is_some_and(|phase| phase.is_started());
        if !started {
            return Err(ReportError::NotStarted);
        }
        let (index, division, _) = self.match_of(phase, id).ok_or(ReportError::UnknownMatch)?;
        let matches_before = division.data().matches().len();
        let report = ReportMatchResult::of(phase, id, contest).ok_or(ReportError::Undecided)?;
        let meta = self.meta();
        self.history
            .apply_new(&mut self.machine, report.into(), meta)
            .map_err(|error| {
                refused(error, ReportError::Rejected, |refusal| match refusal {
                    Refusal::MatchFinished => Some(ReportError::AlreadyFinished),
                    Refusal::DrawNotAllowed => Some(ReportError::DrawNotAllowed),
                    _ => None,
                })
            })?;
        let added = self.phase(phase).expect("still added");
        let division = &added.divisions()[index];
        let matches = division.data().matches();
        let row = self.match_row(phase, index, division, &matches[&id]);
        let finished_phase = added.is_finished();
        let round_finished = || {
            matches
                .values()
                .filter(|r#match| r#match.round() == row.round)
                .all(|r#match| r#match.is_finished())
        };
        let finished = if finished_phase {
            None
        } else if added.divisions().len() > 1 && division.is_finished() {
            Some(Finished::Division)
        } else if !plays_bracket(division) && round_finished() {
            Some(Finished::Round(row.round))
        } else {
            None
        };
        let phase_winners = (finished_phase && added.divisions().len() == 1)
            .then(|| self.winners(DivisionRef::first(phase)))
            .flatten();
        Ok(Reported {
            phase_winners,
            new_matches: matches.len() - matches_before,
            finished_phase,
            winners: self.competition_winners(),
            to_pair: division.round_to_pair(),
            moves: self.moves(
                DivisionRef {
                    phase,
                    division: index,
                },
                id,
            ),
            several_phases: self.competition().phases().len() > 1,
            finished,
            row,
        })
    }

    /// Undoes the result reported for the match `id` of the phase `phase`, which may be any
    /// reported match rather than only the one reported last. Every other change stays in effect.
    /// The form of the match starts out empty, see [`Self::result_form`]; to correct the result
    /// instead, see [`Self::edit_report`].
    ///
    /// # Errors
    /// Returns an error if the phase has not started, has no such match, the match has no result,
    /// later results depend on it ([`UndoReportError::DependedOnBy`], naming every one), or
    /// matches started do ([`UndoReportError::MatchesStarted`], naming them), the round after it is
    /// paired ([`UndoReportError::PairedAfter`]), or a phase taking entrants from its
    /// phase has started ([`UndoReportError::PhaseStarted`]).
    pub fn undo_report(
        &mut self,
        phase: PhaseId,
        id: MatchId,
    ) -> Result<Reopened, UndoReportError> {
        let started = self.phase(phase).is_some_and(|phase| phase.is_started());
        if !started {
            return Err(UndoReportError::NotStarted);
        }
        let Some((index, division, r#match)) = self.match_of(phase, id) else {
            return Err(UndoReportError::UnknownMatch);
        };
        let row = self.match_row(phase, index, division, r#match);
        let matches_before = division.data().matches().len();
        let meta = self.meta();
        self.machine
            .undo_match_result(&mut self.history, phase, id, meta)
            .map_err(|error| match error {
                UndoMatchResultError::NotReported => UndoReportError::NotReported,
                UndoMatchResultError::Rejected(_) => self.undo_refusal(phase, id),
            })?;
        self.undone_reports.remove(&(phase, id));
        let matches = self.phase(phase).expect("still added").divisions()[index]
            .data()
            .matches();
        Ok(Reopened {
            row,
            unscheduled: matches_before - matches.len(),
        })
    }

    /// Why undoing the result of the match `match_id` of the phase `phase_id` was rejected: the
    /// results that depend on it, if they can be told.
    fn undo_refusal(&self, phase_id: PhaseId, match_id: MatchId) -> UndoReportError {
        let report = self.machine.reported_by(phase_id, match_id);
        match self.obstacle(report.map(Change::Undo)) {
            Obstacle::Results(results) => UndoReportError::DependedOnBy(numbers(results)),
            Obstacle::Started(numbers) => UndoReportError::MatchesStarted(numbers),
            Obstacle::Paired(rounds) => UndoReportError::PairedAfter(rounds),
            Obstacle::PhaseStarted(phase) => UndoReportError::PhaseStarted(phase),
            Obstacle::ChangedByHand { .. } | Obstacle::Other(_) => UndoReportError::DependedOn,
        }
    }

    /// The match `id` of the phase `phase` with what was reported for it, if it has a result,
    /// which undoing its report takes back.
    pub(super) fn reported_contest(
        &self,
        phase: PhaseId,
        id: MatchId,
    ) -> Option<((PhaseId, MatchId), UndoneReport)> {
        let (_, division, r#match) = self.match_of(phase, id)?;
        r#match
            .is_finished()
            .then(|| ((phase, id), UndoneReport::of(division, r#match)))
    }

    /// A form to correct the result of the finished match `id` of the phase `phase` in, starting
    /// out at the result as it was reported, to be handed to [`Self::edit_report`].
    ///
    /// # Errors
    /// Returns an error if the phase has not started, has no such match, or the match has no
    /// result.
    pub fn edit_form(&self, phase: PhaseId, id: MatchId) -> Result<ResultForm, EditReportError> {
        let (division, r#match) = self.finished_match(phase, id)?;
        let format = division.match_format();
        let template = format.template(division.data(), r#match);
        let form = ResultForm::reported(
            phase,
            id,
            dyn_clone::clone_box(format),
            template,
            r#match.contest(),
        )
        .with_double_forfeits(division.format().accepts_double_forfeits())
        .with_draws(division.format().allows_draws());
        Ok(form.in_language(self.language))
    }

    /// Replaces the result of the finished match of `form`, see [`Self::edit_form`], by the one
    /// entered into it, as one action: undoing it brings the result before back. Every later
    /// result stays as long as it still applies, e.g. with the winner of the match unchanged. An
    /// edit that would draw rounds paired when asked or phases started since anew is not made but
    /// asked about ([`EditReportError::Redraws`]); a match that a knockout scheduled and that is
    /// still open changes without asking. A result entered as it was reported changes nothing, and
    /// is no action. A match corrected in place before ([`Self::correct_report`]) is corrected in
    /// place again. A match an absence decided is reported instead: the absence is kept for the
    /// other rounds alone (see [`CompetitionStateMachineExt::report_over_absence`]).
    ///
    /// # Errors
    /// Returns an error if the phase has not started, has no such match, the match has no result,
    /// anything typed into the form was not taken ([`ResultForm::enter`]), the result neither says
    /// nor suggests who won or is a draw the format does not take, or, with nothing changed, if
    /// rounds or later phases would be drawn anew ([`EditReportError::Redraws`]), later results no
    /// longer apply with it ([`EditReportError::DoesNotFit`], naming every one), matches started
    /// would not be there ([`EditReportError::MatchesStarted`], naming them), a later change of
    /// matches by hand does not ([`EditReportError::ChangedByHand`]), or a phase taking entrants
    /// from its phase has started and could not start any more
    /// ([`EditReportError::PhaseStarted`]). For a match an absence decided, anything played after
    /// it is in the way, whatever is entered, as is a round paired after it
    /// ([`EditReportError::PairedAfter`]) and the withdrawal of an entrant of it
    /// ([`EditReportError::Withdrawn`]).
    ///
    /// [`CompetitionStateMachineExt::report_over_absence`]:
    ///     tournament_engine::CompetitionStateMachineExt::report_over_absence
    pub fn edit_report(&mut self, form: &ResultForm) -> Result<Edited, EditReportError> {
        self.replace_report(form, None)
    }

    /// Edits as [`Self::edit_report`] does, but draws anew what `agreed` names, as the question
    /// before did ([`EditReportError::Redraws`]). What would be drawn anew is worked out again,
    /// since the competition may have changed since the question: if that is something else by
    /// now, it is asked again.
    ///
    /// # Errors
    /// Returns an error as [`Self::edit_report`] does.
    pub fn edit_report_redrawing(
        &mut self,
        form: &ResultForm,
        agreed: &Redraw,
    ) -> Result<Edited, EditReportError> {
        self.replace_report(form, Some(agreed))
    }

    /// See [`Self::edit_report`] and [`Self::edit_report_redrawing`].
    fn replace_report(
        &mut self,
        form: &ResultForm,
        agreed: Option<&Redraw>,
    ) -> Result<Edited, EditReportError> {
        let (phase, id) = (form.phase(), form.match_id());
        self.finished_match(phase, id)?;
        if form.has_rejected() {
            return Err(EditReportError::NotTaken);
        }
        if self.machine.reported_by(phase, id).is_none() {
            return self.report_over_absence(form);
        }
        if !self.machine.corrected_by(phase, id).is_empty() {
            return self.correct_report(form);
        }
        let report = || ReportMatchResult::of(phase, id, form.report());
        let replacement = report().ok_or(EditReportError::Undecided)?;
        let target = self
            .machine
            .reported_by(phase, id)
            .ok_or(EditReportError::NotReported)?;
        let effects = self.machine.effects_of(Change::Replace {
            target,
            with: &report().expect("decided").into(),
        });
        if let Ok(effects) = &effects
            && let Some(redraw) = self.redraw(&effects.gone, phase)
        {
            let in_the_way = numbers(self.results_among(&effects.conflicts));
            let asked = effects.conflicts.is_empty() && agreed != Some(&redraw);
            if asked || !in_the_way.is_empty() {
                return Err(EditReportError::Redraws {
                    redraw: Box::new(redraw),
                    in_the_way,
                });
            }
        }
        let meta = self.meta();
        self.machine
            .replace_match_result(&mut self.history, replacement, meta)
            .map_err(|error| match error {
                ReplaceMatchResultError::NotReported => EditReportError::NotReported,
                ReplaceMatchResultError::Corrected => unreachable!("corrected in place above"),
                ReplaceMatchResultError::Refused(error) => match Refusal::of(&error) {
                    Some(Refusal::DrawNotAllowed) => EditReportError::DrawNotAllowed,
                    _ => EditReportError::Rejected(error),
                },
                ReplaceMatchResultError::Rejected(_) => in_the_way(self.obstacle_among(effects)),
            })?;
        let (index, division, r#match) = self.match_of(phase, id).expect("still scheduled");
        Ok(Edited {
            row: self.match_row(phase, index, division, r#match),
        })
    }

    /// Reports the result entered into `form` for its match, which an absence decided, over that
    /// absence, see [`Self::edit_report`].
    fn report_over_absence(&mut self, form: &ResultForm) -> Result<Edited, EditReportError> {
        let (phase, id) = (form.phase(), form.match_id());
        let report =
            ReportMatchResult::of(phase, id, form.report()).ok_or(EditReportError::Undecided)?;
        let meta = self.meta();
        self.machine
            .report_over_absence(&mut self.history, report, meta)
            .map_err(|error| match self.over_absence_refusal(phase, error) {
                OverAbsenceRefusal::Refused(error) => match Refusal::of(&error) {
                    Some(Refusal::DrawNotAllowed) => EditReportError::DrawNotAllowed,
                    _ => EditReportError::Rejected(error),
                },
                OverAbsenceRefusal::Withdrawn(number) => EditReportError::Withdrawn(number),
                OverAbsenceRefusal::InTheWay(obstacle) => in_the_way(obstacle),
            })?;
        let (index, division, r#match) = self.match_of(phase, id).expect("still scheduled");
        Ok(Edited {
            row: self.match_row(phase, index, division, r#match),
        })
    }

    /// Corrects the result of the finished match of `form`, see [`Self::edit_form`], in place to
    /// the one entered into it, as one action: undoing it brings the result before back. Unlike
    /// [`Self::edit_report`], everything after the match stays as it is, even where it would not
    /// have been with the result entered, e.g. the matches scheduled and played, or a phase taking
    /// entrants from its phase, started with the field it had; the standings count the result
    /// entered. Meant for a result whose edit was refused or asked about, see
    /// [`Self::correctable`]. A result
    /// entered as it is changes nothing, and is no action.
    ///
    /// # Errors
    /// Returns an error if the phase has not started, has no such match, the match has no result,
    /// anything typed into the form was not taken ([`ResultForm::enter`]), the result neither says
    /// nor suggests who won or is a draw the format does not take, or the format keeps who won
    /// the match and the result entered changes that ([`EditReportError::NotAccepted`]).
    pub fn correct_report(&mut self, form: &ResultForm) -> Result<Edited, EditReportError> {
        let (phase, id) = (form.phase(), form.match_id());
        self.finished_match(phase, id)?;
        if form.has_rejected() {
            return Err(EditReportError::NotTaken);
        }
        let report =
            ReportMatchResult::of(phase, id, form.report()).ok_or(EditReportError::Undecided)?;
        let meta = self.meta();
        self.machine
            .correct_match_result(&mut self.history, report, meta)
            .map_err(|error| match error {
                CorrectionError::NotReported => EditReportError::NotReported,
                CorrectionError::Refused(error) => match error.downcast_ref() {
                    Some(CorrectMatchResultError::NotAccepted) => EditReportError::NotAccepted,
                    Some(CorrectMatchResultError::Report(
                        ReportMatchResultError::DrawNotAllowed,
                    )) => EditReportError::DrawNotAllowed,
                    _ => EditReportError::Rejected(error),
                },
            })?;
        let (index, division, r#match) = self.match_of(phase, id).expect("still scheduled");
        Ok(Edited {
            row: self.match_row(phase, index, division, r#match),
        })
    }

    /// Whether the result entered into `form` would be taken by [`Self::correct_report`], i.e.
    /// whether to offer correcting the match in place once [`Self::edit_report`] refused it or
    /// asked.
    pub fn correctable(&self, form: &ResultForm) -> bool {
        let (phase, id) = (form.phase(), form.match_id());
        if form.has_rejected()
            || self.finished_match(phase, id).is_err()
            || self.machine.reported_by(phase, id).is_none()
        {
            return false;
        }
        ReportMatchResult::of(phase, id, form.report()).is_some_and(|report| {
            CorrectMatchResult::new(report)
                .check_applicable(self.machine.current())
                .is_ok()
        })
    }

    /// The division of the match `id` of the started phase `phase`, and the match, which has a
    /// result.
    fn finished_match(
        &self,
        phase: PhaseId,
        id: MatchId,
    ) -> Result<(&Division, &Match), EditReportError> {
        let started = self.phase(phase).is_some_and(|phase| phase.is_started());
        if !started {
            return Err(EditReportError::NotStarted);
        }
        let (_, division, r#match) = self
            .match_of(phase, id)
            .ok_or(EditReportError::UnknownMatch)?;
        if !r#match.is_finished() {
            return Err(EditReportError::NotReported);
        }
        Ok((division, r#match))
    }

    /// The division of the match `id` of the started phase `phase`, and the match, which has no
    /// result yet.
    fn open_match(&self, phase: PhaseId, id: MatchId) -> Result<(&Division, &Match), ReportError> {
        let started = self.phase(phase).is_some_and(|phase| phase.is_started());
        if !started {
            return Err(ReportError::NotStarted);
        }
        let (_, division, r#match) = self.match_of(phase, id).ok_or(ReportError::UnknownMatch)?;
        if r#match.is_finished() {
            return Err(ReportError::AlreadyFinished);
        }
        Ok((division, r#match))
    }
}

/// The error of a result whose edit `obstacle` is in the way of.
fn in_the_way(obstacle: Obstacle) -> EditReportError {
    match obstacle {
        Obstacle::Results(results) => EditReportError::DoesNotFit(numbers(results)),
        Obstacle::Started(numbers) => EditReportError::MatchesStarted(numbers),
        Obstacle::Paired(rounds) => EditReportError::PairedAfter(rounds),
        Obstacle::PhaseStarted(phase) => EditReportError::PhaseStarted(phase),
        Obstacle::ChangedByHand { rounds, unpair } => {
            EditReportError::ChangedByHand { rounds, unpair }
        }
        Obstacle::Other(_) => EditReportError::DependedOn,
    }
}
