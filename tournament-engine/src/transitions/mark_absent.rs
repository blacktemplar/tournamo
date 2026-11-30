use std::num::NonZeroU32;

use plugin_factory::compatibility;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use undoable_state_machine::{Transition, TransitionError};

use super::report_match_result::{ReportMatchResult, ReportMatchResultError};
#[cfg(doc)]
use crate::CompetitionStateMachineExt;
use crate::{
    Part, Sides,
    entities::{Absence, Competition, Division, PhaseId, forfeit_by},
    plugins::facts::NoAbsenceByes,
};

/// Marks a ranking of a started phase [absent](Absence) from some of its rounds.
///
/// Every match of the ranking without a result in those rounds is lost by forfeit, by both sides
/// where the other is absent too (a match its opponent's absence lost already is corrected to a
/// double forfeit), and every round paired without a match for it gives it a bye of the absence's
/// kind, as does every round paired later. Taken back by undoing the entry, or changed by
/// replacing it, see [`CompetitionStateMachineExt::take_back_absence`].
///
/// Applying it fails with a [`MarkAbsentError`]: a round already played or, for a bye asked for,
/// already paired for the ranking cannot be covered, nor one the ranking is absent from already,
/// nor, where the format takes no double forfeit, one without a match of the ranking yet, since
/// it may pair it with another absent ranking; and a bye is asked for only where the format gives
/// one.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarkAbsent {
    phase_id: PhaseId,
    absence: Absence,
}

impl MarkAbsent {
    /// Marks `absence` in the phase `phase_id`.
    pub fn new(phase_id: PhaseId, absence: Absence) -> Self {
        Self { phase_id, absence }
    }

    pub fn phase_id(&self) -> PhaseId {
        self.phase_id
    }

    pub fn absence(&self) -> &Absence {
        &self.absence
    }
}

/// Why a [`MarkAbsent`] does not apply.
#[derive(Error, Debug)]
pub enum MarkAbsentError {
    #[error("phase does not exist")]
    PhaseDoesNotExist,
    /// No division of the phase has the ranking, e.g. since the phase has not started.
    #[error("the ranking does not play in the phase")]
    RankingDoesNotExist,
    /// The last round is before the first.
    #[error("no round from the first to the last")]
    NoRounds,
    /// A bye was asked for, but the format gives none for an absence (see
    /// [`NoAbsenceByes`]).
    #[error("the phase format gives no byes asked for")]
    ByesNotTaken,
    /// The ranking is absent from a round of them already.
    #[error("absent from round {0} already")]
    AlreadyAbsent(NonZeroU32),
    /// The ranking has a result in this round, other than a forfeit of an absent opponent that its
    /// format takes as a double forfeit in its place.
    #[error("round {0} is played")]
    Played(NonZeroU32),
    /// A bye was asked for, but the ranking has a match or a bye in this round already; or it is
    /// absent from it, but has a bye in it.
    #[error("round {0} is paired")]
    Paired(NonZeroU32),
    /// The format may pair the ranking in this round, or in every round from it on, possibly with
    /// another absent ranking, and takes no double forfeit.
    #[error("round {0} is not paired yet")]
    NotPaired(NonZeroU32),
    /// A match of the ranking in a round it would be absent from cannot be lost by forfeit, e.g. by
    /// both sides in a format that needs a winner.
    #[error(transparent)]
    Forfeit(#[from] ReportMatchResultError),
}

impl MarkAbsent {
    fn check(&self, division: &Division) -> Result<(), MarkAbsentError> {
        let absence = &self.absence;
        let ranking = absence.ranking();
        let data = division.data();
        if absence.until().is_some_and(|until| until < absence.from()) {
            return Err(MarkAbsentError::NoRounds);
        }
        if let Some(other) = data
            .withdrawals()
            .iter()
            .chain(data.absences())
            .find(|other| other.ranking() == ranking && other.overlaps(absence))
        {
            return Err(MarkAbsentError::AlreadyAbsent(
                other.from().max(absence.from()),
            ));
        }
        if absence.kind().is_bye()
            && compatibility::provides_fact::<NoAbsenceByes>(division.format())
        {
            return Err(MarkAbsentError::ByesNotTaken);
        }
        let mut with_absence: Vec<_> = data
            .withdrawals()
            .iter()
            .chain(data.absences())
            .copied()
            .collect();
        with_absence.push(*absence);
        let mut matches: Vec<_> = data
            .matches()
            .values()
            .filter(|r#match| {
                absence.covers(r#match.round()) && r#match.rankings().any(|r| *r == ranking)
            })
            .collect();
        matches.sort_by_key(|r#match| r#match.round());
        for r#match in &matches {
            let round = r#match.round();
            let absent = Sides::from_fn(|team| {
                r#match.rankings_of(team).iter().any(|r| {
                    with_absence
                        .iter()
                        .any(|absence| absence.ranking() == *r && absence.covers(round))
                })
            });
            let decision = forfeit_by(absent).expect("the ranking is absent");
            // a forfeit an absence of the other side decided becomes a double forfeit
            let decided_by_absence = data.is_decided_by_absence(r#match);
            let contest = Part::new().with_decision(decision.clone());
            if r#match.is_finished()
                && !(decided_by_absence
                    && division
                        .format()
                        .accepts_correction(data, r#match, &contest))
            {
                return Err(MarkAbsentError::Played(round));
            }
            if absence.kind().is_bye() {
                return Err(MarkAbsentError::Paired(round));
            }
            ReportMatchResult::new(self.phase_id, r#match.id(), decision)
                .check_fits(division, r#match)?;
        }
        if let Some(bye) = data
            .byes()
            .values()
            .filter(|bye| bye.ranking() == ranking && absence.covers(bye.round()))
            .min_by_key(|bye| bye.round())
        {
            return Err(MarkAbsentError::Paired(bye.round()));
        }
        // a match scheduled later between two absent rankings is a double forfeit
        if !division.format().accepts_double_forfeits() {
            let Some(until) = absence.until() else {
                return Err(MarkAbsentError::NotPaired(absence.from()));
            };
            for round in absence.from().get()..=until.get() {
                let round = NonZeroU32::new(round).expect("from a round on");
                if !matches.iter().any(|r#match| r#match.round() == round) {
                    return Err(MarkAbsentError::NotPaired(round));
                }
            }
        }
        Ok(())
    }
}

impl Transition<Competition> for MarkAbsent {
    fn check_applicable(&self, competition: &Competition) -> Result<(), TransitionError> {
        let phase = competition
            .phases()
            .get(&self.phase_id)
            .ok_or(MarkAbsentError::PhaseDoesNotExist)?;
        let (_, division) = phase
            .division_of_ranking(&self.absence.ranking())
            .ok_or(MarkAbsentError::RankingDoesNotExist)?;
        self.check(division)?;
        Ok(())
    }

    fn apply(&self, competition: &mut Competition) {
        competition.mark_absent(self.phase_id, self.absence);
    }
}
