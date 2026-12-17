//! What the overview of the competition shows: before its start what is set up of it, see
//! [`Session::checklist`]; once started how far each phase is and, once finished, the podium.

use tournament_engine::PhaseId;

use super::Session;
use crate::view::{Checklist, MatchesOf, PlacedRow, RoundSummary};

impl Session {
    /// What is set up of the competition for its start: its entrants, how it is played, and why
    /// the start would be refused.
    pub fn checklist(&self) -> Checklist {
        let entrants = self.entrants();
        Checklist {
            entrants: entrants.len(),
            rated: entrants
                .iter()
                .filter(|entrant| entrant.rating.is_some())
                .count(),
            phases: self.competition().phases().len(),
            refusal: self.start_refusal(),
        }
    }

    /// The earliest round of the phase `phase` with a match without a result; `None` while it has
    /// none, e.g. before its start, once it is finished, or while a round is to be paired.
    pub fn current_round(&self, phase: PhaseId) -> Option<RoundSummary> {
        self.rounds(MatchesOf::phase(phase))
            .into_iter()
            .find(|summary| summary.open > 0)
    }

    /// The rows of the [`ranking`](Self::ranking) placed first to third, best first, once it is
    /// final; `None` before.
    pub fn podium(&self) -> Option<Vec<PlacedRow>> {
        let ranking = self.ranking();
        ranking.is_final.then(|| {
            ranking
                .rows
                .into_iter()
                .filter(|row| row.medal.is_some())
                .collect()
        })
    }
}
