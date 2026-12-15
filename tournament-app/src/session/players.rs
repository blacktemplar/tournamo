//! Who plays in a phase, and where an entrant plays: what a phase's players and the entrants after
//! the start show.

use tournament_engine::{EntrantId, PhaseId};

use super::Session;
use crate::view::{AbsenceRow, DivisionRef, LateEntry, PlayerRow, Players};

impl Session {
    /// Who plays in the phase `phase`: its teams, by division, each in the order the phase seeded
    /// them, with what they are as of the round to come, [`Self::first_open_round`]; `None` before
    /// it starts.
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
                        absent: data.absence_of(id, round).map(|absence| absence.kind()),
                        withdrawn: data.is_withdrawn(id),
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

    /// The running phases `entrant` plays in, which can mark them absent, in their order.
    pub fn playing_in(&self, entrant: EntrantId) -> Vec<PhaseId> {
        self.competition()
            .phases()
            .values()
            .filter(|phase| phase.is_started() && !phase.is_finished())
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
