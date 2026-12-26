//! A round played at once, each match at its board: which board that is. Nothing of it is saved but
//! that rounds are played so, see [`Session::set_round_at_once`].

use std::{
    collections::{HashMap, HashSet},
    num::NonZeroU32,
};

use tournament_engine::{Division, Match, Phase, PhaseId};

use super::{Session, views::number};
use crate::view::{Board, MatchRow};

impl Session {
    /// The board of each match of the phases of `rows`, by the number of the match; none unless a
    /// round is played at once.
    pub(super) fn boards(&self, rows: &[MatchRow]) -> HashMap<usize, Board> {
        if !self.plays_round_at_once() {
            return HashMap::new();
        }
        let places = self.places();
        self.board_indices(rows.iter().map(|row| row.phase))
            .into_iter()
            .map(|(number, index)| {
                let board = match places.get(index) {
                    Some(place) => Board::Place(place.clone()),
                    None => Board::Number(index + 1),
                };
                (number, board)
            })
            .collect()
    }

    /// The index of the board of each match of `phases` among those of its phase, by the number of
    /// the match, whether or not a round is played at once.
    pub(super) fn board_indices(
        &self,
        phases: impl Iterator<Item = PhaseId>,
    ) -> HashMap<usize, usize> {
        let phases: HashSet<PhaseId> = phases.collect();
        phases
            .into_iter()
            .filter_map(|phase| self.phase(phase))
            .flat_map(boards_of)
            .collect()
    }
}

/// The matches of `division` as its rounds seat them, the top board of each first: as scheduled,
/// or by number where the format numbers its matches itself, as a bracket does, which schedules
/// them in the order their sides are known.
pub(super) fn in_board_order(division: &Division) -> Vec<&Match> {
    let mut matches: Vec<_> = division.data().matches().values().collect();
    if division.format().highest_number().is_some() {
        matches.sort_by_key(|r#match| r#match.number());
    }
    matches
}

/// The board of each match of `phase`, as the match's number and the index of its board among
/// those of the phase: counted through each round of a division from the first board of the
/// division, which is the same in every round, after as many as the divisions before may need.
fn boards_of(phase: &Phase) -> Vec<(usize, usize)> {
    let mut matches = phase
        .divisions()
        .iter()
        .flat_map(|division| division.data().matches().values());
    // of any division, since one may have paired nothing yet
    let Some(per_match) = matches.next().map(|r#match| r#match.rankings().count()) else {
        return Vec::new();
    };
    let mut boards = Vec::new();
    let mut first = 0;
    for division in phase.divisions() {
        let mut taken: HashMap<NonZeroU32, usize> = HashMap::new();
        for r#match in in_board_order(division) {
            let taken = taken.entry(r#match.round()).or_default();
            boards.push((number(r#match), first + *taken));
            *taken += 1;
        }
        // more than everyone playing once only with catch-ups
        let at_most = division.data().rankings().len() / per_match;
        first += taken.into_values().fold(at_most, usize::max);
    }
    boards
}
