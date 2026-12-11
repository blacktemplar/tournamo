//! Teams absent from rounds of a phase: byes asked for, absences, and taking them back.

use std::num::NonZeroU32;

use plugin_factory::compatibility;
use tournament_engine::{
    Absence, AbsenceKind, CompetitionStateMachineExt as _, EntrantId, MarkAbsent, Match, PhaseId,
    plugins::facts::NoAbsenceByes,
    transitions::{Change, ChangeAbsenceError, ConflictsError},
};

use super::{Session, refused, views};
use crate::{
    error::{AbsenceError, Refusal},
    view::{AbsenceRow, EntrantRow},
};

impl Session {
    /// The absences of the teams of the phase `phase`, by division, then in the order they were
    /// marked; none before it starts.
    pub fn absences(&self, phase: PhaseId) -> Vec<AbsenceRow> {
        self.phase(phase)
            .into_iter()
            .flat_map(|phase| phase.divisions())
            .flat_map(|division| division.data().absences())
            .map(|absence| self.absence_row(phase, absence))
            .collect()
    }

    /// The teams of the phase `phase`, any of which can be marked absent, in the order of the names
    /// of their entrants; none before it starts.
    pub fn phase_teams(&self, phase: PhaseId) -> Vec<Vec<EntrantRow>> {
        let teams = self
            .phase(phase)
            .into_iter()
            .flat_map(|phase| phase.divisions())
            .flat_map(|division| {
                let data = division.data();
                data.rankings()
                    .keys()
                    .map(move |ranking| self.team(data, &[*ranking]))
            })
            .collect();
        views::by_names(teams)
    }

    /// The round an absence marked now starts with unless said otherwise: the first round of the
    /// phase with a match without a result, or else the round after the last one paired.
    pub fn first_open_round(&self, phase: PhaseId) -> NonZeroU32 {
        let divisions = || {
            self.phase(phase)
                .into_iter()
                .flat_map(|phase| phase.divisions())
        };
        let open = divisions()
            .flat_map(|division| division.data().matches().values())
            .filter(|r#match| !r#match.is_finished())
            .map(Match::round)
            .min();
        open.unwrap_or_else(|| {
            divisions()
                .flat_map(|division| {
                    let data = division.data();
                    data.matches()
                        .values()
                        .map(Match::round)
                        .chain(data.byes().values().map(|bye| bye.round()))
                })
                .max()
                .map_or(NonZeroU32::MIN, |last| last.saturating_add(1))
        })
    }

    /// What a team of the phase `phase` can be absent as: a bye asked for of each kind where its
    /// format gives one, and absent; none before it starts.
    pub fn absence_kinds(&self, phase: PhaseId) -> Vec<AbsenceKind> {
        let Some(phase) = self.phase(phase).filter(|phase| phase.is_started()) else {
            return Vec::new();
        };
        let byes = !compatibility::provides_fact::<NoAbsenceByes>(phase.plugins().format());
        AbsenceKind::ALL
            .into_iter()
            .filter(|kind| byes || !kind.is_bye())
            .collect()
    }

    /// Marks the team of `entrant` in the phase `phase` absent from the round `from` until the
    /// round `until`, or to the end if `None`, as `kind`: its matches of those rounds without a
    /// result are lost by forfeit, and a round paired without it gives it a bye of `kind`, see
    /// [`MarkAbsent`]. Undo takes it back.
    ///
    /// # Errors
    /// Returns an error if the phase has not started, the entrant plays in none of its teams, or
    /// the absence does not apply, e.g. since a round is played or, for a bye asked for, paired.
    pub fn mark_absent(
        &mut self,
        phase: PhaseId,
        entrant: EntrantId,
        from: NonZeroU32,
        until: Option<NonZeroU32>,
        kind: AbsenceKind,
    ) -> Result<AbsenceRow, AbsenceError> {
        let started = self.phase(phase).filter(|phase| phase.is_started());
        let Some(started) = started else {
            return Err(AbsenceError::NotStarted);
        };
        let ranking = started
            .divisions()
            .iter()
            .flat_map(|division| division.data().rankings().values())
            .find(|ranking| ranking.entrants().contains(&entrant))
            .ok_or(AbsenceError::UnknownEntrant)?
            .id();
        let absence = Absence::new(ranking, from, until, kind);
        let meta = self.meta();
        self.history
            .apply_new(
                &mut self.machine,
                MarkAbsent::new(phase, absence).into(),
                meta,
            )
            .map_err(|error| refused(error, AbsenceError::Rejected, refusal))?;
        Ok(self.absence_row(phase, &absence))
    }

    /// Takes back `absence` of the phase `phase`: the matches it lost by forfeit are open again,
    /// and the byes it gave are gone. Undo marks it again.
    ///
    /// # Errors
    /// Returns an error if no such absence is marked, or a later result depends on it.
    pub fn take_back_absence(
        &mut self,
        phase: PhaseId,
        absence: &Absence,
    ) -> Result<(), AbsenceError> {
        let meta = self.meta();
        self.machine
            .take_back_absence(&mut self.history, phase, absence, meta)
            .map_err(|error| self.absence_error(phase, absence, error, None))?;
        Ok(())
    }

    /// Changes `absence` of the phase `phase` to end with the round `until`, or with none: what
    /// the rounds it still covers got stays as it is, the rounds after them are open again. Undo
    /// changes it back.
    ///
    /// # Errors
    /// Returns an error if no such absence is marked, the changed one does not apply, e.g. since
    /// it ends before it starts, or a later result depends on the rounds it no longer covers.
    pub fn change_absence(
        &mut self,
        phase: PhaseId,
        absence: &Absence,
        until: Option<NonZeroU32>,
    ) -> Result<AbsenceRow, AbsenceError> {
        let with = Absence::new(absence.ranking(), absence.from(), until, absence.kind());
        let meta = self.meta();
        self.machine
            .change_absence(&mut self.history, phase, absence, with, meta)
            .map_err(|error| self.absence_error(phase, absence, error, Some(with)))?;
        Ok(self.absence_row(phase, &with))
    }

    /// The error of the app for `error`, of taking back `absence` of the phase `phase` or changing
    /// it to `with`: with the results in the way, if they can be told.
    fn absence_error(
        &self,
        phase: PhaseId,
        absence: &Absence,
        error: ChangeAbsenceError,
        with: Option<Absence>,
    ) -> AbsenceError {
        match error {
            ChangeAbsenceError::NotMarked => AbsenceError::NotMarked,
            ChangeAbsenceError::Refused(error) => Refusal::of(&error)
                .and_then(refusal)
                .unwrap_or(AbsenceError::Rejected(error)),
            ChangeAbsenceError::Rejected(_) => {
                let Some(target) = self.machine.marked_by(phase, absence) else {
                    return AbsenceError::DependedOn;
                };
                let with = with.map(|with| MarkAbsent::new(phase, with).into());
                let change = match &with {
                    None => Change::Undo(target),
                    Some(with) => Change::Replace { target, with },
                };
                match self.conflicting_numbers(change) {
                    Ok(numbers) if !numbers.is_empty() => AbsenceError::DependedOnBy(numbers),
                    Ok(_) => self
                        .conflicting_pairings(change)
                        .map_or(AbsenceError::DependedOn, AbsenceError::PairedAfter),
                    Err(ConflictsError::Other(entry, _)) => self
                        .started_by(entry)
                        .map_or(AbsenceError::DependedOn, AbsenceError::PhaseStarted),
                    _ => AbsenceError::DependedOn,
                }
            }
        }
    }

    /// `absence` of the phase `phase` as a screen shows it.
    pub(super) fn absence_row(&self, phase: PhaseId, absence: &Absence) -> AbsenceRow {
        let entrants = self
            .phase(phase)
            .and_then(|phase| phase.division_of_ranking(&absence.ranking()))
            .map(|(_, division)| self.team(division.data(), &[absence.ranking()]))
            .unwrap_or_default();
        AbsenceRow {
            phase,
            entrants,
            from: absence.from(),
            until: absence.until(),
            kind: absence.kind(),
            absence: *absence,
        }
    }
}

/// The error of an absence the engine refused for `refusal`, if it is one of an absence.
fn refusal(refusal: Refusal) -> Option<AbsenceError> {
    match refusal {
        Refusal::Absence(refusal) => Some(refusal.into()),
        _ => None,
    }
}
