//! Who plays in a phase, and where an entrant plays: what a phase's players and the entrants after
//! the start show.

use std::num::NonZeroU32;

use tournament_engine::{Division, EntrantId, PhaseId, RankingId};

use super::{Session, bracket::still_in};
use crate::view::{AbsenceRow, DivisionRef, LateEntry, PlayerRow, PlayerStatus, Players};

impl Session {
    /// Who plays in the phase `phase`: its teams, by division, each in the order the phase seeded
    /// them, with what they are in the round to come, [`Self::first_open_round`], while it is not
    /// finished; `None` before it starts.
    pub fn players(&self, phase: PhaseId) -> Option<Players> {
        let started = self.phase(phase).filter(|found| found.is_started())?;
        let round = self.first_open_round(phase);
        let registration = self.competition().registration();
        let several = started.divisions().len() > 1;
        let rows = started
            .divisions()
            .iter()
            .enumerate()
            .flat_map(|(index, division)| {
                let data = division.data();
                let status = statuses(division, round);
                data.rankings().values().map(move |ranking| {
                    let id = ranking.id();
                    let joined_late = ranking
                        .entrants()
                        .iter()
                        .any(|entrant| !registration.contains(entrant));
                    PlayerRow {
                        entrants: self.team(data, &[id]),
                        division: several.then_some(DivisionRef {
                            phase,
                            division: index,
                        }),
                        status: status(id),
                        joined_late,
                        missed: data
                            .missed()
                            .iter()
                            .filter(|missed| missed.ranking() == id)
                            .map(|missed| self.absence_row(phase, missed))
                            .collect(),
                    }
                })
            })
            .collect();
        Some(Players { round, rows })
    }

    /// The absences of `entrant`, of every phase, in the order of the phases.
    pub fn absences_of(&self, entrant: EntrantId) -> Vec<AbsenceRow> {
        self.competition()
            .phases()
            .keys()
            .flat_map(|phase| self.absences(*phase))
            .filter(|row| row.entrants.iter().any(|of| of.id == entrant))
            .collect()
    }

    /// The phases `entrant` plays in that can mark them absent, in their order: the running ones,
    /// and a finished one where they may have been missing too, see [`Self::absent_from`].
    pub fn playing_in(&self, entrant: EntrantId) -> Vec<PhaseId> {
        self.competition()
            .phases()
            .values()
            .filter(|phase| phase.is_started())
            .filter(|phase| !phase.is_finished() || self.absent_from(phase.id(), entrant).is_some())
            .filter(|phase| {
                phase.divisions().iter().any(|division| {
                    division
                        .data()
                        .rankings()
                        .values()
                        .any(|ranking| ranking.entrants().contains(&entrant))
                })
            })
            .map(|phase| phase.id())
            .collect()
    }

    /// The phases an entrant arriving late can join now, each with how, see
    /// [`Self::late_entry`], in their order.
    pub fn late_entries(&self) -> Vec<(PhaseId, LateEntry)> {
        self.competition()
            .phases()
            .keys()
            .filter_map(|phase| Some((*phase, self.late_entry(*phase)?)))
            .collect()
    }
}

/// What each ranking of `division` is in the round `round`, `None` once its phase is finished.
fn statuses(
    division: &Division,
    round: Option<NonZeroU32>,
) -> impl Fn(RankingId) -> PlayerStatus + use<'_> {
    let data = division.data();
    let finished = division.is_finished();
    let still_in = still_in(division);
    move |ranking| {
        if data.is_withdrawn(ranking) {
            return PlayerStatus::Withdrawn;
        }
        if let Some(absence) = round.and_then(|round| data.absence_of(ranking, round)) {
            return PlayerStatus::Absent(absence.kind());
        }
        if finished
            || still_in
                .as_ref()
                .is_some_and(|still_in| !still_in.contains(&ranking))
        {
            return PlayerStatus::NoMoreMatches;
        }
        let has_bye = data
            .byes()
            .values()
            .any(|bye| Some(bye.round()) == round && bye.ranking() == ranking);
        if has_bye {
            return PlayerStatus::Bye;
        }
        let mut of_round = data
            .matches()
            .values()
            .filter(|r#match| Some(r#match.round()) == round)
            .peekable();
        if of_round.peek().is_none() || of_round.any(|r#match| r#match.team_of(&ranking).is_some())
        {
            PlayerStatus::Plays
        } else {
            PlayerStatus::Waits
        }
    }
}
