//! Reporting a match its absences decided: the absences give up its round, and the match has the
//! result reported.

use std::num::NonZeroU32;

use thiserror::Error;
use undoable_state_machine::{
    LogEntry, LogEntryKind, SessionHistory, StateMachineError, Transition, TransitionError,
    TransitionId,
};

use super::{
    Change, CompetitionStateMachine, CompetitionStateMachineExt, CompetitionTransition, Conflict,
    ConflictsError, EntryMeta, MarkAbsent, ReportMatchResult, replayed_with,
};
use crate::{
    Decision, Part,
    entities::{Absence, Competition, MatchId, MatchResult, PhaseId, RankingId},
};

/// Why a match was not reported over the absences that decided it.
#[derive(Debug, Error)]
pub enum OverAbsenceError {
    /// There is no such match, or no absence decided it.
    #[error("no absence decided the match")]
    NotDecidedByAbsence,
    /// An entrant of this match has withdrawn: without the absence, the match would be lost by the
    /// withdrawal, which covers every match without a result. It has to be taken back first.
    #[error("an entrant of the match has withdrawn")]
    Withdrawn(MatchId),
    /// These changes made since, at least one, would no longer apply with the match open, see
    /// [`CompetitionStateMachineExt::conflicts_of`].
    #[error("later changes depend on the result of the match")]
    Conflicts(Vec<Conflict>),
    /// As [`Self::Conflicts`], where the changes in the way cannot be listed.
    #[error(transparent)]
    Rejected(#[from] ConflictsError),
    /// The report, or an absence to mark, does not apply, e.g. since a round is played.
    #[error(transparent)]
    Refused(TransitionError),
    /// The state machine rejected the change for another reason.
    #[error(transparent)]
    StateMachine(#[from] StateMachineError),
}

/// See [`CompetitionStateMachineExt::mark_absent`].
pub(super) fn mark_absent(
    machine: &mut CompetitionStateMachine,
    history: &mut SessionHistory,
    phase_id: PhaseId,
    absence: Absence,
    meta: EntryMeta,
) -> Result<(), OverAbsenceError> {
    let Some((match_id, round)) = walkover_lost(machine.current(), phase_id, &absence) else {
        let mark = MarkAbsent::new(phase_id, absence);
        mark.check_applicable(machine.current())
            .map_err(OverAbsenceError::Refused)?;
        history.apply_new(machine, mark.into(), meta)?;
        return Ok(());
    };
    let both = ReportMatchResult::new(phase_id, match_id, MatchResult::DoubleForfeit);
    let rest = [before(&absence, round), after(&absence, round)];
    report(machine, history, both, rest.into_iter().flatten(), meta)
}

/// The first match `absence` of the phase `phase_id` covers that its ranking won by the absence of
/// the other side and would lose now, where the format keeps who won it, with its round.
fn walkover_lost(
    competition: &Competition,
    phase_id: PhaseId,
    absence: &Absence,
) -> Option<(MatchId, NonZeroU32)> {
    let ranking = absence.ranking();
    let (_, division) = competition
        .phase(&phase_id)?
        .division_of_ranking(&ranking)?;
    let (data, format) = (division.data(), division.format());
    if absence.kind().is_bye() || !format.accepts_double_forfeits() {
        return None;
    }
    let both = Part::new().with_decision(Decision::new(MatchResult::DoubleForfeit));
    data.matches()
        .values()
        .filter(|r#match| {
            let won = r#match.result().and_then(MatchResult::winner);
            absence.covers(r#match.round())
                && won.is_some()
                && won == r#match.team_of(&ranking)
                && data.is_decided_by_absence(r#match)
                && !format.accepts_correction(data, r#match, &both)
        })
        .map(|r#match| (r#match.id(), r#match.round()))
        .min_by_key(|&(_, round)| round)
}

/// Reports `report` for its match, which absences decided: ends each of them before the round of
/// the match, marks it again from the round after it on if it went on, marks `absences`, so that
/// the format knows every absence when it schedules on, and reports the match.
pub(super) fn report(
    machine: &mut CompetitionStateMachine,
    history: &mut SessionHistory,
    report: ReportMatchResult,
    absences: impl IntoIterator<Item = Absence>,
    meta: EntryMeta,
) -> Result<(), OverAbsenceError> {
    let (phase_id, match_id) = (report.phase_id(), report.match_id());
    let (data, r#match) = machine
        .current()
        .phase(&phase_id)
        .and_then(|phase| phase.division_of(&match_id))
        .map(|(_, division)| (division.data(), &division.data().matches()[&match_id]))
        .filter(|(data, r#match)| data.is_decided_by_absence(r#match))
        .ok_or(OverAbsenceError::NotDecidedByAbsence)?;
    if r#match
        .rankings()
        .any(|ranking| data.is_withdrawn(*ranking))
    {
        return Err(OverAbsenceError::Withdrawn(match_id));
    }
    if r#match.contest().is_entered_as(report.contest()) {
        return Ok(());
    }
    let round = r#match.round();
    let mark = |absence| CompetitionTransition::from(MarkAbsent::new(phase_id, absence));
    let plays = |ranking: RankingId| r#match.rankings().any(|other| *other == ranking);
    // each absence of the match with what is left of it before the round, if anything
    let mut ended = Vec::new();
    let mut added = Vec::new();
    for absence in data.absences() {
        if plays(absence.ranking()) && absence.covers(round) {
            let target = machine
                .marked_by(phase_id, absence)
                .ok_or(OverAbsenceError::NotDecidedByAbsence)?;
            ended.push((target, before(absence, round).map(mark)));
            added.extend(after(absence, round).map(mark));
        }
    }
    added.extend(absences.into_iter().map(mark));
    added.push(report.into());

    // tried first, so that a refusal leaves nothing in the log and names everything in the way
    let changes: Vec<_> = ended
        .iter()
        .map(|(target, with)| match with {
            None => Change::Undo(*target),
            Some(with) => Change::Replace {
                target: *target,
                with,
            },
        })
        .collect();
    let (mut competition, conflicts) = replayed_with(machine, &changes)?;
    if !conflicts.is_empty() {
        return Err(OverAbsenceError::Conflicts(conflicts));
    }
    for transition in &added {
        transition
            .check_applicable(&competition)
            .map_err(OverAbsenceError::Refused)?;
        transition.apply(&mut competition);
    }

    let ended = ended.into_iter().map(|(target, with)| match with {
        None => LogEntryKind::Undo(target),
        Some(with) => LogEntryKind::Replace { target, with },
    });
    let entries = ended
        .chain(added.into_iter().map(LogEntryKind::Apply))
        .map(|kind| LogEntry::new(TransitionId::new(), kind, meta));
    // the last borrow of the log ends with the entries collected
    let entries: Vec<_> = entries.collect();
    history.apply_all(machine, entries)?;
    Ok(())
}

/// What `absence` covers before `round`, if anything.
fn before(absence: &Absence, round: NonZeroU32) -> Option<Absence> {
    let until = NonZeroU32::new(round.get() - 1)?;
    (absence.from() <= until).then(|| {
        Absence::new(
            absence.ranking(),
            absence.from(),
            Some(until),
            absence.kind(),
        )
    })
}

/// What `absence` covers after `round`, if anything.
fn after(absence: &Absence, round: NonZeroU32) -> Option<Absence> {
    let from = round.saturating_add(1);
    absence
        .until()
        .is_none_or(|until| from <= until)
        .then(|| Absence::new(absence.ranking(), from, absence.until(), absence.kind()))
}
