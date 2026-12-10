//! FIDE's number of wins and of games won (C.07 of 2026, Articles 7.1 and 7.2).

use plugin_factory::{Phrase, Plugin, compatibility::Declaration, downcast_ref};
use serde::{Deserialize, Serialize};

use super::{Cell, Metric, MetricColumn, MetricsCalculator, OldMetrics, ToCell};
use crate::{
    entities::{Bye, DivisionData, Match, RankingId, ResultOfTeam},
    plugins::{
        facts::CalculatesMetric,
        metrics_calculator::{
            Calculator, PointsCalculator, points_by_round::PointsByRound, provides_metric,
        },
        ranker::{Comparison, CriterionColumn, RankingCriterion, requires_metric},
    },
    score::Score,
};

/// How many rounds a ranking won: in which it scored as many points as a win gives, by a match,
/// a forfeit or a bye, and how many of them by a match played.
#[derive(Default, Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
pub struct RoundsWon {
    /// The rounds that scored as many points as a win, played or not.
    pub rounds: u32,
    /// The matches won as played, forfeits left out.
    pub played: u32,
}

impl Metric for RoundsWon {
    const LABEL: &'static str = "rounds won";
    const DESCRIPTION: Option<&'static str> =
        Some("the rounds that scored as many points as a win, by a match, a forfeit or a bye");

    fn column() -> Option<MetricColumn> {
        Some(MetricColumn::new::<Self>("rounds won"))
    }
}

crate::metric!(RoundsWon, id = "tournament_engine::rounds_won");

impl ToCell for RoundsWon {
    fn to_cell(&self) -> Cell {
        Cell::Number(Score::from(self.rounds))
    }
}

/// Calculates the [`RoundsWon`] from the [`PointsByRound`], which therefore have to be calculated
/// before, and the points of a win as the points calculator of the division scores them.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::rounds_won",
    label = "rounds won",
    description = "the rounds that scored as many points as a win, by a match, a forfeit or a bye",
    declare_static = Self::declare_static
)]
pub struct RoundsWonCalculator {
    /// The points of a win, as the points calculator of the division scores them.
    #[serde(default)]
    #[plugin(skip)]
    win: Score,
}

impl RoundsWonCalculator {
    fn declare_static(declaration: &mut Declaration) {
        provides_metric::<Self>(declaration);
        declaration.require::<CalculatesMetric<PointsByRound>>(Phrase::new(
            "points-by-round",
            "the points by round",
        ));
    }

    /// The rounds won of the ranking `id` of `data`, its matches won as played changed by
    /// `played`.
    fn of(&self, data: &DivisionData, id: RankingId, played: u32) -> (RankingId, RoundsWon) {
        let ranking = &data.rankings()[&id];
        let rounds = ranking
            .metric::<PointsByRound>()
            .expect("the phase calculates the points by round")
            .rounds()
            .iter()
            .filter(|(_, points)| *points == self.win)
            .count();
        let before = ranking.metric::<RoundsWon>().copied().unwrap_or_default();
        (
            id,
            RoundsWon {
                rounds: u32::try_from(rounds).expect("a number of rounds fits a u32"),
                played: before.played + played,
            },
        )
    }
}

impl Calculator for RoundsWonCalculator {
    type Metric = RoundsWon;

    fn after_match(
        &mut self,
        data: &DivisionData,
        r#match: &Match,
        _: &OldMetrics,
    ) -> Vec<(RankingId, RoundsWon)> {
        let result = r#match.result().expect("a reported match is finished");
        r#match
            .rankings()
            .filter_map(|id| {
                let team = r#match.team_of(id)?;
                let won = r#match.was_played() && result.for_team(team) == ResultOfTeam::Win;
                Some(self.of(data, *id, u32::from(won)))
            })
            .collect()
    }

    fn after_bye(
        &mut self,
        data: &DivisionData,
        bye: &Bye,
        _: &OldMetrics,
    ) -> Vec<(RankingId, RoundsWon)> {
        vec![self.of(data, bye.ranking(), 0)]
    }

    fn prepare(
        &mut self,
        calculators: &plugin_factory::schema::DependencyOrderedSet<dyn MetricsCalculator>,
    ) {
        self.win = calculators
            .iter()
            .find_map(|calculator| downcast_ref::<PointsCalculator, _>(&**calculator))
            .map_or(Score::ONE, PointsCalculator::points_for_win);
    }
}

crate::register_calculator!(RoundsWonCalculator);

/// Ranks by the [`RoundsWon`], where more are better: every round won, or only the matches won as
/// played.
#[derive(Debug, Default, Clone, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::more_rounds_won",
    label = "more rounds won",
    description = "a tie break by the rounds won, forfeits and byes worth a win included unless \
                   only matches played count",
    declare_static = requires_metric::<Self>
)]
pub struct MoreRoundsWon {
    #[plugin(
        label = "only matches played",
        description = "whether only the matches won as played count, as FIDE's games won, not \
                       forfeits and byes worth a win, as its number of wins",
        default = false,
        level = expert
    )]
    only_played: bool,
}

impl MoreRoundsWon {
    /// Ranks by the matches won as played if `only_played`, else by every round won.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn new(only_played: bool) -> Self {
        Self { only_played }
    }

    fn of(&self, rounds: &RoundsWon) -> u32 {
        if self.only_played {
            rounds.played
        } else {
            rounds.rounds
        }
    }
}

impl RankingCriterion for MoreRoundsWon {
    type Metric = RoundsWon;

    fn compare(&self, first: &RoundsWon, second: &RoundsWon) -> Comparison {
        Comparison::greater_is_better(self.of(first).cmp(&self.of(second)))
    }

    fn column(&self) -> Option<CriterionColumn> {
        self.only_played.then(|| {
            CriterionColumn::new(
                Phrase::new("played", "matches won"),
                Phrase::new("played-label", "matches won as played"),
                |rounds: &RoundsWon| Cell::Number(Score::from(rounds.played)),
            )
        })
    }
}

crate::register_criterion!(MoreRoundsWon);

#[cfg(test)]
mod tests;
