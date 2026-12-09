//! FIDE's Koya system (C.07 of 2026, Article 9.2): the points scored against the opponents who
//! scored at least half the points possible.

use std::{cmp::Reverse, num::NonZeroU32};

use plugin_factory::{Phrase, Plugin, compatibility::Declaration};
use serde::{Deserialize, Serialize};

use super::{Cell, direct_encounter::PointsAgainstOpponents, points::Points};
use crate::{
    entities::{DivisionData, Ranking},
    plugins::{
        facts::CalculatesMetric,
        ranker::{CriterionColumn, RankingScope, SliceRanker},
    },
    score::Score,
};

/// Ranks by the points scored against the opponents who scored at least a share of the most
/// points possible, where more are better: by default half, as FIDE's Koya system, which a
/// modifier raises or lowers. The most points possible are those of a win in every match of the
/// ranking that played the most so far. Rankings of different divisions stay tied.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::more_koya_points",
    label = "more Koya points",
    description = "a tie break for round robins by the points scored against those who scored at \
                   least half the points possible",
    declare_static = Self::declare_static
)]
pub struct MoreKoyaPoints {
    #[plugin(
        label = "limit in percent",
        description = "how much of the most points possible an opponent needs to count, 50 by \
                       FIDE's rules",
        min = 0,
        max = 100,
        default = 50,
        level = expert
    )]
    limit: u32,
}

impl Default for MoreKoyaPoints {
    fn default() -> Self {
        Self { limit: 50 }
    }
}

impl MoreKoyaPoints {
    /// Ranks by the points against the opponents who scored at least `limit` percent of the most
    /// points possible.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn new(limit: u32) -> Self {
        Self { limit }
    }

    fn declare_static(declaration: &mut Declaration) {
        declaration.require::<CalculatesMetric<PointsAgainstOpponents>>(Phrase::new(
            "ranked-metric",
            "the metric it ranks by",
        ));
    }

    /// The points an opponent of a ranking of `data` needs to count.
    fn limit(&self, data: &DivisionData) -> Score {
        let rankings = data.rankings().values();
        let win = rankings
            .clone()
            .filter_map(|ranking| ranking.metric::<PointsAgainstOpponents>())
            .map(PointsAgainstOpponents::win)
            .max()
            .unwrap_or(Score::ZERO);
        let matches = rankings
            .map(|ranking| ranking.played_matches().len())
            .max()
            .unwrap_or(0);
        let matches = u32::try_from(matches).expect("a number of matches fits a u32");
        Score::new(win.get() * f64::from(matches) * f64::from(self.limit) / 100.0)
    }

    /// The Koya points of `ranking`, a ranking of `data`, whose opponents count from `limit`.
    fn of(ranking: &Ranking, data: &DivisionData, limit: Score) -> Score {
        ranking
            .metric::<PointsAgainstOpponents>()
            .expect("the phase calculates the points against each opponent")
            .in_all_matches()
            .filter(|(opponent, _)| {
                data.rankings()[opponent]
                    .metric::<Points>()
                    .is_some_and(|points| points.total() >= limit)
            })
            .map(|(_, points)| points)
            .sum()
    }
}

#[plugin_factory::register]
impl SliceRanker for MoreKoyaPoints {
    fn rank(&self, scope: RankingScope<'_>, slice: &mut [(&Ranking, NonZeroU32)]) {
        let RankingScope::Division(data) = scope else {
            return;
        };
        let Some(&(_, start)) = slice.first() else {
            return;
        };
        let limit = self.limit(data);
        // stable, so that rankings still tied stay in the order they came in
        slice.sort_by_cached_key(|(ranking, _)| Reverse(Self::of(ranking, data, limit)));
        let mut previous = None;
        for index in 0..slice.len() {
            let points = Self::of(slice[index].0, data, limit);
            slice[index].1 = if previous == Some(points) {
                slice[index - 1].1
            } else {
                start.saturating_add(u32::try_from(index).expect("an index fits a u32"))
            };
            previous = Some(points);
        }
    }

    fn column(&self) -> Option<CriterionColumn> {
        let criterion = *self;
        let english = if self.limit == 50 {
            "Koya".to_owned()
        } else {
            format!("Koya {}%", self.limit)
        };
        Some(CriterionColumn::of_division::<PointsAgainstOpponents>(
            Phrase::new("koya", english).with("limit", self.limit),
            Phrase::new(
                "koya-label",
                format!(
                    "Koya points, against the opponents with at least {}% of the most points \
                     possible",
                    self.limit
                ),
            )
            .with("limit", self.limit),
            move |ranking, data| {
                ranking.metric::<PointsAgainstOpponents>()?;
                Some(Cell::Number(Self::of(ranking, data, criterion.limit(data))))
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::{
        entities::{Division, DivisionBuilder, MatchResult},
        plugins::metrics_calculator::{
            PointsAgainstOpponentsCalculator, PointsCalculator, WinsDrawsLossesCalculator,
            test_utils::{self, match_id},
        },
    };

    /// A round robin of four, played: 0 scores 2 points, 1 scores 1, 2 scores 2½ and 3 ½;
    /// ranked by `koya` alone.
    fn round_robin(koya: MoreKoyaPoints) -> Division {
        use MatchResult::{AWins, BWins, Draw};
        let results = [
            (1, 0, 1, AWins),
            (1, 2, 3, Draw),
            (2, 0, 2, BWins),
            (2, 1, 3, AWins),
            (3, 0, 3, AWins),
            (3, 1, 2, BWins),
        ];
        let mut division = test_utils::phase_with(
            DivisionBuilder::new()
                .add_players(4)
                .add_metric(WinsDrawsLossesCalculator)
                .add_metric(PointsCalculator::new(Score::ONE, Score::new(0.5)))
                .add_metric(PointsAgainstOpponentsCalculator::default())
                .add_ranking(koya),
            results
                .iter()
                .map(|&(round, a, b, _)| (round, vec![a], vec![b]))
                .collect(),
        );
        for (round, a, b, result) in results {
            division.report_match_result(match_id(&division, round, &[a], &[b]), result);
        }
        division
    }

    /// The Koya points of each player, as the column of `koya` shows them, by index.
    fn points(division: &Division, koya: MoreKoyaPoints) -> Vec<Option<Cell>> {
        let column = koya.column().unwrap();
        (0..4)
            .map(|index| {
                let ranking = &division.data().rankings()[&test_utils::ranking_id(division, index)];
                column.cell(ranking, division.data())
            })
            .collect()
    }

    /// The rank of each player, by index.
    fn ranks(division: &Division) -> Vec<u32> {
        (0..4)
            .map(|index| {
                let id = test_utils::ranking_id(division, index);
                division
                    .standings()
                    .iter()
                    .find(|standing| standing.ranking().id() == id)
                    .unwrap()
                    .rank()
                    .get()
            })
            .collect()
    }

    #[test]
    fn only_the_points_against_opponents_of_half_the_most_points_count() {
        let koya = MoreKoyaPoints::default();
        let division = round_robin(koya);

        // 1½ points needed: only 0 and 2 count
        let number = |points| Some(Cell::Number(Score::new(points)));
        assert_eq!(
            points(&division, koya),
            [number(0.0), number(0.0), number(1.0), number(0.5)]
        );
        assert_eq!(ranks(&division), [3, 3, 1, 2]);
    }

    #[test]
    fn a_lower_limit_counts_more_opponents() {
        let koya = MoreKoyaPoints { limit: 25 };
        let division = round_robin(koya);

        // ¾ of a point needed: 0, 1 and 2 count
        let number = |points| Some(Cell::Number(Score::new(points)));
        assert_eq!(
            points(&division, koya),
            [number(1.0), number(0.0), number(2.0), number(0.5)]
        );
        assert_eq!(koya.column().unwrap().header().to_string(), "Koya 25%");
    }
}
