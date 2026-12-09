//! FIDE's games played and won with black (C.07 of 2026, Articles 7.3 and 7.4): side B of a match
//! plays black where the sides have roles.

use plugin_factory::{Phrase, Plugin};
use serde::{Deserialize, Serialize};

use super::{Cell, Metric, MetricColumn, OldMetrics, ToCell};
use crate::{
    entities::{Bye, DivisionData, Match, RankingId, ResultOfTeam, Team},
    plugins::{
        metrics_calculator::{Calculator, provides_metric},
        ranker::{Comparison, CriterionColumn, RankingCriterion, requires_metric},
    },
    score::Score,
};

/// How many matches a ranking played as side B, which plays black in chess or away, and how many
/// of them it won; forfeits left out.
#[derive(Default, Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
pub struct MatchesAsSideB {
    pub played: u32,
    pub won: u32,
}

impl Metric for MatchesAsSideB {
    const LABEL: &'static str = "matches as side B";
    const DESCRIPTION: Option<&'static str> =
        Some("the matches played as side B, which plays black in chess or away");

    fn column() -> Option<MetricColumn> {
        Some(MetricColumn::new::<Self>("as side B"))
    }
}

crate::metric!(MatchesAsSideB, id = "tournament_engine::matches_as_side_b");

impl ToCell for MatchesAsSideB {
    fn to_cell(&self) -> Cell {
        Cell::Number(Score::from(self.played))
    }
}

/// Calculates the [`MatchesAsSideB`].
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::matches_as_side_b",
    label = "matches as side B",
    description = "the matches played as side B, which plays black in chess or away",
    declare_static = provides_metric::<Self>
)]
pub struct MatchesAsSideBCalculator;

impl Calculator for MatchesAsSideBCalculator {
    type Metric = MatchesAsSideB;

    fn after_match(
        &mut self,
        data: &DivisionData,
        r#match: &Match,
        _: &OldMetrics,
    ) -> Vec<(RankingId, MatchesAsSideB)> {
        if !r#match.was_played() {
            return Vec::new();
        }
        let result = r#match.result().expect("a reported match is finished");
        r#match
            .rankings_of(Team::B)
            .iter()
            .map(|id| {
                let mut metric = data.rankings()[id]
                    .metric::<MatchesAsSideB>()
                    .copied()
                    .unwrap_or_default();
                metric.played += 1;
                if result.for_team(Team::B) == ResultOfTeam::Win {
                    metric.won += 1;
                }
                (*id, metric)
            })
            .collect()
    }

    fn after_bye(
        &mut self,
        _: &DivisionData,
        _: &Bye,
        _: &OldMetrics,
    ) -> Vec<(RankingId, MatchesAsSideB)> {
        Vec::new()
    }
}

crate::register_calculator!(MatchesAsSideBCalculator);

/// Ranks by the matches played as side B of [`MatchesAsSideB`], where more are better.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::more_matches_as_side_b",
    label = "more matches as side B",
    description = "a tie break favouring those who played black more often, as FIDE's games \
                   played with black",
    declare_static = requires_metric::<Self>
)]
pub struct MoreMatchesAsSideB;

impl RankingCriterion for MoreMatchesAsSideB {
    type Metric = MatchesAsSideB;

    fn compare(&self, first: &MatchesAsSideB, second: &MatchesAsSideB) -> Comparison {
        Comparison::greater_is_better(first.played.cmp(&second.played))
    }
}

crate::register_criterion!(MoreMatchesAsSideB);

/// Ranks by the matches won as side B of [`MatchesAsSideB`], where more are better.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::more_wins_as_side_b",
    label = "more wins as side B",
    description = "a tie break favouring those who won with black more often, as FIDE's games \
                   won with black",
    declare_static = requires_metric::<Self>
)]
pub struct MoreWinsAsSideB;

impl RankingCriterion for MoreWinsAsSideB {
    type Metric = MatchesAsSideB;

    fn compare(&self, first: &MatchesAsSideB, second: &MatchesAsSideB) -> Comparison {
        Comparison::greater_is_better(first.won.cmp(&second.won))
    }

    fn column(&self) -> Option<CriterionColumn> {
        Some(CriterionColumn::new(
            Phrase::new("won", "won as side B"),
            Phrase::new("won-label", "matches won as side B"),
            |matches: &MatchesAsSideB| Cell::Number(Score::from(matches.won)),
        ))
    }
}

crate::register_criterion!(MoreWinsAsSideB);

#[cfg(test)]
mod tests {
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::{
        entities::{
            DivisionBuilder, MatchResult,
            details::{Decision, ResultReason},
        },
        plugins::metrics_calculator::test_utils::{self, match_id, metric_of},
    };

    #[test]
    fn side_b_counts_its_matches_played_and_won_but_no_forfeit() {
        let mut division = test_utils::phase_with(
            DivisionBuilder::new()
                .add_players(2)
                .add_metric(MatchesAsSideBCalculator),
            vec![
                (1, vec![0], vec![1]),
                (2, vec![0], vec![1]),
                (3, vec![0], vec![1]),
            ],
        );

        division.report_match_result(match_id(&division, 1, &[0], &[1]), MatchResult::BWins);
        division.report_match_result(match_id(&division, 2, &[0], &[1]), MatchResult::Draw);
        division.report_match_result(
            match_id(&division, 3, &[0], &[1]),
            Decision::new(MatchResult::BWins).with_reason(ResultReason::FORFEIT),
        );

        assert_eq!(
            metric_of::<MatchesAsSideB>(&division, 1),
            MatchesAsSideB { played: 2, won: 1 }
        );
        assert_eq!(
            metric_of::<MatchesAsSideB>(&division, 0),
            MatchesAsSideB::default()
        );
    }
}
