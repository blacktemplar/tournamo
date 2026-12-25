//! Teams absent from rounds of a phase: byes asked for, absences, and taking them back.

use std::num::NonZeroU32;

use plugin_factory::compatibility;
use tournament_engine::{
    Absence, AbsenceKind, CompetitionStateMachineExt as _, Division, EntrantId, MarkAbsent, Match,
    MatchResult, PhaseId, RankingId, SourceOf,
    plugins::facts::NoAbsenceByes,
    transitions::{Change, ChangeAbsenceError},
    undoable_state_machine::TransitionError,
};

use super::{
    Session,
    bracket::plays_bracket,
    obstacle::{Obstacle, OverAbsenceRefusal, numbers},
    views,
};
use crate::{
    error::{AbsenceError, Refusal},
    view::{AbsenceRow, EntrantRow, LostBy},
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
    /// phase with a match without a result, or that a division pairs next; `None` before it starts
    /// and once it is finished.
    pub fn first_open_round(&self, phase: PhaseId) -> Option<NonZeroU32> {
        self.phase(phase)?
            .divisions()
            .iter()
            .flat_map(|division| {
                let matches = division.data().matches().values();
                matches
                    .filter(|r#match| !r#match.is_finished())
                    .map(Match::round)
                    .chain(division.round_to_pair())
            })
            .min()
    }

    /// Whether a team of the phase `phase` can be marked absent: while the phase runs, and once it
    /// is finished, where a team may have been missing too, see [`Self::absent_from`].
    pub fn takes_absences(&self, phase: PhaseId) -> bool {
        let Some(added) = self.phase(phase).filter(|phase| phase.is_started()) else {
            return false;
        };
        !added.is_finished()
            || added
                .divisions()
                .iter()
                .flat_map(|division| division.data().rankings().values())
                .map(|ranking| ranking.entrants().first())
                .any(|entrant| self.absent_from(phase, *entrant).is_some())
    }

    /// The round an absence of the team of `entrant` in the phase `phase` marked now starts with
    /// unless said otherwise: [`Self::first_open_round`], or that of the last match the team
    /// finished, if it won it by the absence of its opponent, since it may have been missing too.
    /// The latter goes first in a knockout, where that match decides who moves on; elsewhere it
    /// counts once the phase is finished. `None` if neither is, or once a phase taking entrants
    /// from a finished one has started.
    pub fn absent_from(&self, phase: PhaseId, entrant: EntrantId) -> Option<NonZeroU32> {
        let (division, ranking) = self.division_playing(phase, entrant)?;
        let data = division.data();
        let open = self.first_open_round(phase);
        if open.is_none() && self.feeds_started(phase) {
            return None;
        }
        let walkover = data
            .matches()
            .values()
            .filter(|r#match| r#match.is_finished() && r#match.rankings().any(|r| *r == ranking))
            .max_by_key(|r#match| r#match.round())
            .filter(|r#match| {
                r#match.result().and_then(MatchResult::winner) == r#match.team_of(&ranking)
                    && views::lost_by(data, r#match)
                        .into_iter()
                        .any(|lost_by| lost_by == Some(LostBy::Absence))
            })
            .map(Match::round);
        if plays_bracket(division) {
            walkover.or(open)
        } else {
            open.or(walkover)
        }
    }

    /// Whether a phase taking entrants from the phase `phase` has started.
    fn feeds_started(&self, phase: PhaseId) -> bool {
        let mut phases = self.competition().phases().values();
        phases.any(|next| {
            let mut sources = next.sources().iter();
            next.is_started() && sources.any(|source| source.of() == SourceOf::Phase(phase))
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
    /// [`MarkAbsent`]. A match it won by the absence of its opponent is lost by both; in a
    /// knockout, it is reported so, and each is absent from the round after it on alone (see
    /// [`CompetitionStateMachineExt::mark_absent`]). Undo takes it back.
    ///
    /// # Errors
    /// Returns an error if the phase has not started, the entrant plays in none of its teams, or
    /// the absence does not apply, e.g. since a round is played or, for a bye asked for, paired, or
    /// matches of a knockout were played since the one now lost by both.
    ///
    /// [`CompetitionStateMachineExt::mark_absent`]:
    ///     tournament_engine::CompetitionStateMachineExt::mark_absent
    pub fn mark_absent(
        &mut self,
        phase: PhaseId,
        entrant: EntrantId,
        from: NonZeroU32,
        until: Option<NonZeroU32>,
        kind: AbsenceKind,
    ) -> Result<AbsenceRow, AbsenceError> {
        let started = self.phase(phase).filter(|phase| phase.is_started());
        if started.is_none() {
            return Err(AbsenceError::NotStarted);
        }
        let (_, ranking) = self
            .division_playing(phase, entrant)
            .ok_or(AbsenceError::UnknownEntrant)?;
        let absence = Absence::new(ranking, from, until, kind);
        let meta = self.meta();
        self.machine
            .mark_absent(&mut self.history, phase, absence, meta)
            .map_err(|error| match self.over_absence_refusal(phase, error) {
                OverAbsenceRefusal::Refused(error) => refused(error),
                OverAbsenceRefusal::Withdrawn(number) => AbsenceError::Withdrawn(number),
                OverAbsenceRefusal::InTheWay(Obstacle::Results(results)) => {
                    AbsenceError::PlayedSince(numbers(results))
                }
                OverAbsenceRefusal::InTheWay(obstacle) => in_the_way(obstacle),
            })?;
        Ok(self.absence_row(phase, &absence))
    }

    /// The division of the phase `phase` the team of `entrant` plays in, with its ranking.
    fn division_playing(
        &self,
        phase: PhaseId,
        entrant: EntrantId,
    ) -> Option<(&Division, RankingId)> {
        self.phase(phase)?.divisions().iter().find_map(|division| {
            let mut rankings = division.data().rankings().values();
            let ranking = rankings.find(|ranking| ranking.entrants().contains(&entrant))?;
            Some((division, ranking.id()))
        })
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
            ChangeAbsenceError::Refused(error) => refused(error),
            ChangeAbsenceError::Rejected(_) => {
                let with = with.map(|with| MarkAbsent::new(phase, with).into());
                let marked = self.machine.marked_by(phase, absence);
                let change = marked.map(|target| match &with {
                    None => Change::Undo(target),
                    Some(with) => Change::Replace { target, with },
                });
                in_the_way(self.obstacle(change))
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

/// The error of an absence the engine refused with `error`.
fn refused(error: TransitionError) -> AbsenceError {
    match Refusal::of(&error) {
        Some(Refusal::Absence(refusal)) => refusal.into(),
        _ => AbsenceError::Rejected(error),
    }
}

/// The error of an absence whose change `obstacle` is in the way of.
fn in_the_way(obstacle: Obstacle) -> AbsenceError {
    match obstacle {
        Obstacle::Results(results) => AbsenceError::DependedOnBy(numbers(results)),
        Obstacle::Started(numbers) => AbsenceError::MatchesStarted(numbers),
        Obstacle::Paired(rounds) => AbsenceError::PairedAfter(rounds),
        Obstacle::PhaseStarted(phase) => AbsenceError::PhaseStarted(phase),
        Obstacle::ChangedByHand { rounds, unpair } => {
            AbsenceError::ChangedByHand { rounds, unpair }
        }
        Obstacle::Other(_) => AbsenceError::DependedOn,
    }
}
