use std::num::NonZeroU32;

use rand::seq::SliceRandom;
use vec1::vec1;

use crate::{
    entities::{Bye, DivisionData, NewMatch, RankingId},
    plugins::phase_format::{Schedule, round_robin::full_rounds},
};

/// FIDE's Berger table for the rankings of a division, see
/// <https://handbook.fide.com/chapter/C05Annex1>: who meets whom in which round and on which side.
/// Shared by the formats that schedule rounds of a round robin. FIDE prints it for up to 16; larger
/// ones follow the same rule.
pub(super) struct BergerTable {
    /// The rankings by their number in the table. With an odd number of them, the highest number
    /// of the table is the bye.
    numbered: Vec<RankingId>,
    /// The number of rounds, one less than the numbers of the table.
    rounds: usize,
}

impl BergerTable {
    /// The table of the rankings of `data`, at least one, their numbers drawn by lot.
    pub(super) fn drawn(data: &DivisionData) -> Self {
        let mut numbered: Vec<_> = data.rankings().keys().copied().collect();
        numbered.shuffle(&mut data.rng());
        let rounds = full_rounds(numbered.len());
        Self { numbered, rounds }
    }

    /// Turns the numbers, all but the highest of the table, until `a` and `b`, two different
    /// rankings of it, meet in the last round, as they do after exactly one of the turns.
    pub(super) fn turned_to_end_with(mut self, a: RankingId, b: RankingId) -> Self {
        for _ in 0..self.rounds {
            let meet = |pair| pair == (Some(a), Some(b)) || pair == (Some(b), Some(a));
            let meet_last = self.pairs(self.rounds - 1).any(meet);
            if meet_last {
                break;
            }
            self.numbered[..self.rounds].rotate_right(1);
        }
        self
    }

    /// The matches and byes of the first `rounds` rounds of the table, of all where it has fewer.
    pub(super) fn schedule(&self, rounds: usize) -> Schedule {
        let mut schedule = Schedule::default();
        for (index, round) in (0..rounds.min(self.rounds)).zip(NonZeroU32::MIN..) {
            for pair in self.pairs(index) {
                match pair {
                    (Some(a), Some(b)) => {
                        let r#match = NewMatch::new(vec1![a], vec1![b], round);
                        schedule.matches.push(r#match);
                    }
                    (Some(ranking), None) | (None, Some(ranking)) => {
                        schedule.byes.push(Bye::new(ranking, round));
                    }
                    (None, None) => unreachable!("only the highest number is a bye"),
                }
            }
        }
        schedule
    }

    /// The pairs of the round `index`, counted from 0, in the order of the table, side A first;
    /// `None` is the bye.
    ///
    /// Round 1 pairs the lowest number with the highest and so on inwards. Each round after it adds
    /// half the numbers to every one but the highest, which changes sides instead.
    fn pairs(
        &self,
        index: usize,
    ) -> impl Iterator<Item = (Option<RankingId>, Option<RankingId>)> + '_ {
        let half = self.rounds.div_ceil(2);
        let holder = move |seat: usize| {
            let number = if seat == self.rounds {
                seat
            } else {
                (seat + index * half) % self.rounds
            };
            self.numbered.get(number).copied()
        };
        (0..half).map(move |seat| {
            let (a, b) = (holder(seat), holder(self.rounds - seat));
            if seat == 0 && index % 2 == 1 {
                (b, a)
            } else {
                (a, b)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use itertools::Itertools;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::entities::DivisionBuilder;

    /// The tables as FIDE prints them, a line per round.
    const PRINTED: [&str; 7] = [
        "1-4, 2-3
         4-3, 1-2
         2-4, 3-1",
        "1-6, 2-5, 3-4
         6-4, 5-3, 1-2
         2-6, 3-1, 4-5
         6-5, 1-4, 2-3
         3-6, 4-2, 5-1",
        "1-8, 2-7, 3-6, 4-5
         8-5, 6-4, 7-3, 1-2
         2-8, 3-1, 4-7, 5-6
         8-6, 7-5, 1-4, 2-3
         3-8, 4-2, 5-1, 6-7
         8-7, 1-6, 2-5, 3-4
         4-8, 5-3, 6-2, 7-1",
        "1-10, 2-9, 3-8, 4-7, 5-6
         10-6, 7-5, 8-4, 9-3, 1-2
         2-10, 3-1, 4-9, 5-8, 6-7
         10-7, 8-6, 9-5, 1-4, 2-3
         3-10, 4-2, 5-1, 6-9, 7-8
         10-8, 9-7, 1-6, 2-5, 3-4
         4-10, 5-3, 6-2, 7-1, 8-9
         10-9, 1-8, 2-7, 3-6, 4-5
         5-10, 6-4, 7-3, 8-2, 9-1",
        "1-12, 2-11, 3-10, 4-9, 5-8, 6-7
         12-7, 8-6, 9-5, 10-4, 11-3, 1-2
         2-12, 3-1, 4-11, 5-10, 6-9, 7-8
         12-8, 9-7, 10-6, 11-5, 1-4, 2-3
         3-12, 4-2, 5-1, 6-11, 7-10, 8-9
         12-9, 10-8, 11-7, 1-6, 2-5, 3-4
         4-12, 5-3, 6-2, 7-1, 8-11, 9-10
         12-10, 11-9, 1-8, 2-7, 3-6, 4-5
         5-12, 6-4, 7-3, 8-2, 9-1, 10-11
         12-11, 1-10, 2-9, 3-8, 4-7, 5-6
         6-12, 7-5, 8-4, 9-3, 10-2, 11-1",
        "1-14, 2-13, 3-12, 4-11, 5-10, 6-9, 7-8
         14-8, 9-7, 10-6, 11-5, 12-4, 13-3, 1-2
         2-14, 3-1, 4-13, 5-12, 6-11, 7-10, 8-9
         14-9, 10-8, 11-7, 12-6, 13-5, 1-4, 2-3
         3-14, 4-2, 5-1, 6-13, 7-12, 8-11, 9-10
         14-10, 11-9, 12-8, 13-7, 1-6, 2-5, 3-4
         4-14, 5-3, 6-2, 7-1, 8-13, 9-12, 10-11
         14-11, 12-10, 13-9, 1-8, 2-7, 3-6, 4-5
         5-14, 6-4, 7-3, 8-2, 9-1, 10-13, 11-12
         14-12, 13-11, 1-10, 2-9, 3-8, 4-7, 5-6
         6-14, 7-5, 8-4, 9-3, 10-2, 11-1, 12-13
         14-13, 1-12, 2-11, 3-10, 4-9, 5-8, 6-7
         7-14, 8-6, 9-5, 10-4, 11-3, 12-2, 13-1",
        "1-16, 2-15, 3-14, 4-13, 5-12, 6-11, 7-10, 8-9
         16-9, 10-8, 11-7, 12-6, 13-5, 14-4, 15-3, 1-2
         2-16, 3-1, 4-15, 5-14, 6-13, 7-12, 8-11, 9-10
         16-10, 11-9, 12-8, 13-7, 14-6, 15-5, 1-4, 2-3
         3-16, 4-2, 5-1, 6-15, 7-14, 8-13, 9-12, 10-11
         16-11, 12-10, 13-9, 14-8, 15-7, 1-6, 2-5, 3-4
         4-16, 5-3, 6-2, 7-1, 8-15, 9-14, 10-13, 11-12
         16-12, 13-11, 14-10, 15-9, 1-8, 2-7, 3-6, 4-5
         5-16, 6-4, 7-3, 8-2, 9-1, 10-15, 11-14, 12-13
         16-13, 14-12, 15-11, 1-10, 2-9, 3-8, 4-7, 5-6
         6-16, 7-5, 8-4, 9-3, 10-2, 11-1, 12-15, 13-14
         16-14, 15-13, 1-12, 2-11, 3-10, 4-9, 5-8, 6-7
         7-16, 8-6, 9-5, 10-4, 11-3, 12-2, 13-1, 14-15
         16-15, 1-14, 2-13, 3-12, 4-11, 5-10, 6-9, 7-8
         8-16, 9-7, 10-6, 11-5, 12-4, 13-3, 14-2, 15-1",
    ];

    /// Turned or not, the table is the printed one, the highest number being the bye with an odd
    /// number of rankings.
    #[test]
    fn it_is_the_table_fide_prints() {
        for (printed, highest) in PRINTED.into_iter().zip((4_u32..).step_by(2)) {
            let lines = printed.lines().map(str::trim).collect_vec();
            for players in [highest - 1, highest] {
                let division = DivisionBuilder::new().add_players(players).build();
                let (a, b) = division
                    .data()
                    .rankings()
                    .keys()
                    .copied()
                    .next_tuple()
                    .unwrap();
                let drawn = || BergerTable::drawn(division.data());

                for table in [drawn(), drawn().turned_to_end_with(a, b)] {
                    let number = |ranking: Option<RankingId>| {
                        ranking.map_or(highest as usize, |ranking| {
                            let is_it = |other: &RankingId| *other == ranking;
                            table.numbered.iter().position(is_it).unwrap() + 1
                        })
                    };
                    let rounds = (0..table.rounds)
                        .map(|index| {
                            table
                                .pairs(index)
                                .map(|(a, b)| format!("{}-{}", number(a), number(b)))
                                .join(", ")
                        })
                        .collect_vec();
                    assert_eq!(rounds, lines, "{players} rankings");
                }
            }
        }
    }
}
