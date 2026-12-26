use crate::{RankingId, map::Map};

/// Gives rankings the sides of matches added to those they have, match by match, so that each has
/// both sides about equally often.
#[derive(Default)]
pub(super) struct Sides {
    had: Map<RankingId, Had>,
}

/// The sides a ranking had so far. The lower of two comes first in getting side A.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Had {
    /// How often it had side A more than side B.
    more_a: i32,
    /// Whether it had side A last.
    a_last: bool,
}

impl Sides {
    /// The sides of the next match, of `a` and `b`: side A gets who had it less often so far, else
    /// who had side B last, else `a`.
    pub(super) fn next(&mut self, a: RankingId, b: RankingId) -> (RankingId, RankingId) {
        let had = |ranking| self.had.get(&ranking).copied().unwrap_or_default();
        let (a, b) = if had(b) < had(a) { (b, a) } else { (a, b) };
        self.record(a, b);
        (a, b)
    }

    /// Counts a match in which `a` has side A and `b` side B.
    pub(super) fn record(&mut self, a: RankingId, b: RankingId) {
        for (ranking, side_a) in [(a, true), (b, false)] {
            let had = self.had.entry(ranking).or_default();
            had.more_a += if side_a { 1 } else { -1 };
            had.a_last = side_a;
        }
    }
}

/// Reading the sides of scheduled matches, for the tests of the formats.
#[cfg(test)]
pub(in crate::plugins) mod test_util {
    use itertools::Itertools;

    use crate::{DivisionData, RankingId};

    /// For each match of `ranking`, in the order of the rounds, whether it has side A.
    pub(in crate::plugins) fn sides_of(data: &DivisionData, ranking: RankingId) -> Vec<bool> {
        data.matches()
            .values()
            .filter(|r#match| r#match.rankings().contains(&ranking))
            .sorted_by_key(|r#match| r#match.round())
            .map(|r#match| r#match.team_a().contains(&ranking))
            .collect()
    }

    /// How much more often than the other a ranking with `sides` has one of them.
    pub(in crate::plugins) fn difference(sides: &[bool]) -> usize {
        let a = sides.iter().filter(|a| **a).count();
        a.abs_diff(sides.len() - a)
    }

    /// The greatest [`difference`] of any ranking of `data`.
    pub(in crate::plugins) fn greatest_difference(data: &DivisionData) -> usize {
        data.rankings()
            .keys()
            .map(|ranking| difference(&sides_of(data, *ranking)))
            .max()
            .unwrap_or(0)
    }
}
