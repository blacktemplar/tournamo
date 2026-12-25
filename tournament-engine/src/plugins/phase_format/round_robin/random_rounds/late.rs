//! Fitting a ranking that joins random rounds late into its rounds, see
//! [`RandomRounds`](super::RandomRounds).
//!
//! The rounds stay as many as they are, and which are under way is decided as for a round robin
//! (see `round_robin::late`). The ranking joining (the newcomer) needs one match or bye per round
//! and never meets anyone twice; nobody else gets a second bye or a match more than the others:
//!
//! 1. the newcomer plays the ranking with the bye of a round, in every round it can, by a matching
//!    of the rounds to the rankings with a bye there, the rounds under way first;
//! 2. in each planned round left, an open match X-Y is split, drawn by lot: the newcomer plays X,
//!    Y has a bye, Y one without a bye in any other round, all of them different;
//! 3. the newcomer has a bye in a planned round where nothing fits, and misses each round under
//!    way where it plays nobody.
//!
//! The search for the splits counts its steps, not time, so that the plan is the same on every
//! replay.

use rand::{rngs::StdRng, seq::SliceRandom};

use crate::{
    DivisionData, RankingId,
    plugins::phase_format::{
        Replan,
        round_robin::late::{Board, Counted, Plan, Planned, Rounds, SEARCH_STEPS, matching},
    },
};

/// The changes fitting the ranking `late`, which has just joined the division of `data`, into its
/// rounds, as the module explains.
pub(super) fn take(data: &DivisionData, late: RankingId) -> Replan {
    let board = Board::new(data, late);
    let plan = plan(&board, &mut data.rng_of_late(late));
    // so that more rounds keep the matches of the newcomer
    board.replan(data, &plan, Counted::RoundsSoFar)
}

/// The plan of the newcomer of `board`, the splits drawn from `rng`.
fn plan(board: &Board, rng: &mut StdRng) -> Plan {
    let n = board.n;
    let count = board.rounds.len();
    let under_way = board.fixed.min(count);
    let byes: Vec<Vec<usize>> = (0..count).map(|round| board.bye_holders(round)).collect();
    // (1) the byes filled, the rounds under way first
    let order: Vec<usize> = (0..count)
        .filter(|round| !byes[*round].is_empty())
        .collect();
    let mut filler = vec![None; count];
    for (round, ranking) in matching(&order, |round| byes[round].clone(), n) {
        filler[round] = Some(ranking);
    }
    let mut met = vec![false; n];
    let mut has_bye = vec![false; n];
    for round in 0..count {
        for &ranking in &byes[round] {
            if filler[round] == Some(ranking) {
                met[ranking] = true;
            } else {
                has_bye[ranking] = true;
            }
        }
    }
    // (2) the planned rounds left split
    let left: Vec<usize> = (under_way..count)
        .filter(|round| filler[*round].is_none())
        .collect();
    let options =
        left.iter()
            .map(|&round| {
                let mut options: Vec<Split> =
                    board.rounds[round]
                        .iter()
                        .enumerate()
                        .filter(|(_, planned)| {
                            !planned.catch_up && planned.scheduled.is_none_or(|(_, open)| open)
                        })
                        .flat_map(|(index, planned)| {
                            [(planned.a, planned.b), (planned.b, planned.a)]
                                .map(|(plays, bye)| Split { index, plays, bye })
                        })
                        .filter(|split| !has_bye[split.bye])
                        .collect();
                options.shuffle(rng);
                options
            })
            .collect();
    let mut search = Search {
        options,
        met,
        bye_taken: vec![false; n],
        picks: Vec::new(),
        best: Vec::new(),
        steps: 0,
    };
    search.run();
    let mut rounds: Rounds = board.rounds.clone();
    for (round, ranking) in filler.iter().enumerate() {
        if let Some(ranking) = ranking {
            rounds[round].push(Planned::new(*ranking, n, false));
        }
    }
    for (&round, split) in left.iter().zip(&search.best) {
        if let Some(split) = split {
            rounds[round].remove(split.index);
            rounds[round].push(Planned::new(split.plays, n, false));
        }
    }
    // (3) the rounds under way without a match missed
    Plan {
        rounds,
        missed: (0..under_way)
            .filter(|round| filler[*round].is_none())
            .collect(),
    }
}

/// A split of a planned round: its match of this index is dropped, the newcomer plays `plays`,
/// `bye` has a bye.
#[derive(Debug, Clone, Copy)]
struct Split {
    index: usize,
    plays: usize,
    bye: usize,
}

/// The search for a split of each planned round left, as many as can be.
struct Search {
    /// For each planned round left, its splits, in the order drawn.
    options: Vec<Vec<Split>>,
    /// For each ranking, whether the newcomer plays it already.
    met: Vec<bool>,
    /// For each ranking, whether a split gives it a bye already.
    bye_taken: Vec<bool>,
    /// The split of each round searched so far, if any.
    picks: Vec<Option<Split>>,
    /// The picks of the most splits found.
    best: Vec<Option<Split>>,
    steps: usize,
}

impl Search {
    /// Searches depth first, every round split if that can be, until every round is split or the
    /// steps run out; [`Self::best`] then holds the picks of the most splits.
    fn run(&mut self) -> bool {
        self.steps += 1;
        let round = self.picks.len();
        if round == self.options.len() {
            let splits = |picks: &[Option<Split>]| picks.iter().flatten().count();
            if self.best.is_empty() || splits(&self.picks) > splits(&self.best) {
                self.best.clone_from(&self.picks);
            }
            return splits(&self.best) == self.options.len();
        }
        // past the steps, the search ends at the first set of picks found
        if self.steps > SEARCH_STEPS && !self.best.is_empty() {
            return false;
        }
        for option in 0..self.options[round].len() {
            let split = self.options[round][option];
            if self.met[split.plays] || self.bye_taken[split.bye] {
                continue;
            }
            self.met[split.plays] = true;
            self.bye_taken[split.bye] = true;
            self.picks.push(Some(split));
            let done = self.run();
            self.picks.pop();
            self.met[split.plays] = false;
            self.bye_taken[split.bye] = false;
            if done {
                return true;
            }
        }
        // the newcomer has a bye in this round
        self.picks.push(None);
        let done = self.run();
        self.picks.pop();
        done
    }
}

#[cfg(test)]
mod tests;
