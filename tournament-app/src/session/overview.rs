//! What the overview of the competition shows: before its start what is set up of it, see
//! [`Session::checklist`]; once started how far each phase is and, once finished, the podium.
//! And what a start opens instead of it, see [`Session::opening_view`].

use std::num::NonZeroU32;

#[cfg(doc)]
use tournament_engine::Division;
use tournament_engine::PhaseId;

use super::{Session, bracket::plays_bracket};
use crate::view::{
    Chart, Checklist, DivisionRef, MatchesOf, OpeningView, PhaseState, PlacedRow, RoundSummary,
};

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

    /// The view that shows best what was drawn for the phase `phase` once it started, which a GUI
    /// opens on its start: its bracket if its format hands one out, else its cross table if it has
    /// one and its format does not pair round by round (where it would show one cell per row),
    /// else its rounds. A phase of several divisions is shown as its first. `None` before it
    /// starts.
    pub fn opening_view(&self, phase: PhaseId) -> Option<OpeningView> {
        let first = DivisionRef::first(phase);
        let division = self.division(first)?;
        Some(if plays_bracket(division) {
            OpeningView::Bracket
        } else if !division.format().pairs_when_asked()
            && self.chart(first) == Some(Chart::CrossTable)
        {
            OpeningView::CrossTable
        } else {
            OpeningView::Rounds
        })
    }

    /// The phase the start of the competition started, with its [`Self::opening_view`], if it
    /// started one alone; `None` before the start and where it started several, which the
    /// overview shows side by side.
    pub fn opening_after_start(&self) -> Option<(PhaseId, OpeningView)> {
        let started: Vec<_> = self
            .phases()
            .into_iter()
            .filter(|phase| !matches!(phase.state, PhaseState::NotStarted { .. }))
            .collect();
        let [phase] = &started[..] else {
            return None;
        };
        Some((phase.id, self.opening_view(phase.id)?))
    }

    /// The earliest round of the phase `phase` with a match without a result; `None` while it has
    /// none, e.g. before its start, once it is finished, or while a round is to be paired.
    pub fn current_round(&self, phase: PhaseId) -> Option<RoundSummary> {
        self.rounds(MatchesOf::phase(phase))
            .into_iter()
            .find(|summary| summary.open > 0)
    }

    /// The last round of the matches of `of`, be it scheduled yet or not, so how many rounds they
    /// take: that of the division playing the most. `None` where the format of one cannot tell (see
    /// [`Division::last_round`]), and before the start of the phase.
    pub fn last_round(&self, of: MatchesOf) -> Option<NonZeroU32> {
        self.divisions_of(of)
            .into_iter()
            .map(|(_, division)| division.last_round())
            .collect::<Option<Vec<_>>>()?
            .into_iter()
            .max()
    }

    /// The rows of the [`ranking`](Self::ranking) placed first to third, best first, once it is
    /// final; `None` before.
    pub fn podium(&self) -> Option<Vec<PlacedRow>> {
        self.is_final().then(|| {
            self.ranking()
                .rows
                .into_iter()
                .filter(|row| row.medal.is_some())
                .collect()
        })
    }
}
