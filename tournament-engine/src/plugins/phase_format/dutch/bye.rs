//! The pairing-allocated bye of a round with an odd number of players to pair: the criterion
//! choosing who gets it, as weights of the matching ([`ByeCriterion`]), and a pairing of a round by
//! it ([`pair`]).

use super::{PlayerState, matching::max_weight_matching};
use crate::{RankingId, Score};

/// Who of the players to pair should get the pairing-allocated bye, as weights of the edges of the
/// matching: the eligible player ([`PlayerState::is_eligible_for_bye`]) of the lowest score whom
/// the others leave pairable.
///
/// With an odd number of players, a matching of the most pairs leaves exactly one of them unpaired,
/// who gets the bye. Each player weighs the more, the less they should get it: 0 if eligible and of
/// the lowest score of those eligible, one more for each higher score, the most if not eligible.
/// An edge weighs what its two players weigh, so that a matching of all but one weighs what every
/// player weighs minus what the one left out weighs: the heaviest leaves out the best candidate
/// the rest allows. Of several candidates of that score, the criteria below this one choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ByeCriterion {
    /// The weight of each player.
    weights: Vec<u32>,
    /// The weight of a player not eligible, above every other.
    ineligible: u32,
}

impl ByeCriterion {
    /// The criterion for `players`, those to pair, each named by their index in this order.
    pub fn new<'a>(players: impl IntoIterator<Item = &'a PlayerState>) -> Self {
        let players: Vec<&PlayerState> = players.into_iter().collect();
        let mut scores: Vec<Score> = players
            .iter()
            .filter(|player| player.is_eligible_for_bye())
            .map(|player| player.score())
            .collect();
        scores.sort_unstable();
        scores.dedup();
        let ineligible = u32::try_from(scores.len()).expect("fewer scores than `u32::MAX`");
        let weights = players
            .iter()
            .map(|player| {
                if player.is_eligible_for_bye() {
                    let rank = scores
                        .binary_search(&player.score())
                        .expect("every eligible score is listed");
                    u32::try_from(rank).expect("fewer scores than `u32::MAX`")
                } else {
                    ineligible
                }
            })
            .collect();
        Self {
            weights,
            ineligible,
        }
    }

    /// The weight of the edge between the players `u` and `v`, at most [`Self::max`].
    pub fn weight(&self, u: usize, v: usize) -> u32 {
        self.weights[u] + self.weights[v]
    }

    /// The greatest weight of an edge.
    pub fn max(&self) -> u32 {
        2 * self.ineligible
    }

    /// The player `mate`, a matching of the players by index, leaves for the bye: [`None`] if it
    /// pairs every player, `Err` if it leaves more than one unpaired or one not eligible.
    pub fn assignee(&self, mate: &[Option<usize>]) -> Result<Option<usize>, Incomplete> {
        let mut unpaired = (0..mate.len()).filter(|&player| mate[player].is_none());
        match (unpaired.next(), unpaired.next()) {
            (None, _) => Ok(None),
            (Some(player), None) if self.weights[player] < self.ineligible => Ok(Some(player)),
            _ => Err(Incomplete),
        }
    }
}

/// A matching leaves more than one player unpaired, or one not eligible for the bye: no pairing of
/// the round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Incomplete;

/// The pairing of a round: who plays whom, and who gets the pairing-allocated bye, each player by
/// their index among those paired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pairing {
    /// The pairs, each in the order of the players paired, ordered by their first player.
    pub pairs: Vec<(usize, usize)>,
    /// The player with the bye, [`None`] with an even number of players.
    pub bye: Option<usize>,
}

/// Pairs `players`, those to pair in a round, in the order of their pairing numbers: nobody meets
/// an opponent again, and with an odd number of players the bye goes to the eligible player of the
/// lowest score whom the others leave pairable, of those the lowest ranked. [`None`] if no such
/// pairing exists. Which of the pairings allowed it returns is unspecified, the same for the same
/// players.
pub fn pair(players: &[(RankingId, &PlayerState)]) -> Option<Pairing> {
    let bye = ByeCriterion::new(players.iter().map(|&(_, state)| state));
    let len = players.len();
    // the bye criterion above the pairing numbers of the players paired, each weighing the more,
    // the higher they rank, so that of the candidates of the same score the lowest ranked is left
    // out: whatever the pairs, a matching of all but one weighs `len · (b - b(x)) + (r - r(x))`,
    // where `x` is the player left out and `b` and `r` are the sums of every player's weights
    let mate = max_weight_matching(len, |u, v| {
        let (ranking, state) = players[u];
        let (other, other_state) = players[v];
        (!state.has_played(other) && !other_state.has_played(ranking)).then(|| {
            u64::from(bye.weight(u, v)) * len as u64 + (len - 1 - u) as u64 + (len - 1 - v) as u64
        })
    });
    let bye = bye.assignee(&mate).ok()?;
    let pairs = (0..len)
        .filter_map(|u| mate[u].filter(|&v| u < v).map(|v| (u, v)))
        .collect();
    Some(Pairing { pairs, bye })
}

#[cfg(test)]
mod tests;
