//! FIDE's (sum of) progressive scores (C.07 of 2026, Article 7.5): the points a ranking had after
//! each round, added up.

use plugin_factory::{Phrase, Plugin, compatibility::Declaration};
use serde::{Deserialize, Serialize};

use super::{Cell, Metric, MetricColumn, OldMetrics, ToCell};
use crate::{
    entities::{Bye, DivisionData, Match, RankingId},
    plugins::{
        facts::CalculatesMetric,
        metrics_calculator::{Calculator, points_by_round::PointsByRound, provides_metric},
        ranker::{Comparison, CriterionColumn, RankingCriterion, requires_metric},
    },
    score::Score,
};

/// The points a ranking had after each round, from the first to the last round anything counted
/// in of its division.
#[derive(Default, Debug, PartialEq, Eq, Clone, Serialize, Deserialize)]
pub struct ProgressiveScores(Vec<Score>);

impl ProgressiveScores {
    /// The points after each round, added up.
    pub fn total(&self) -> Score {
        self.0.iter().copied().sum()
    }

    /// The points after each round but the first `first` rounds, added up.
    pub fn without_first(&self, first: u32) -> Score {
        self.0
            .iter()
            .skip(usize::try_from(first).expect("a number of rounds fits a usize"))
            .copied()
            .sum()
    }

    /// The progressive scores of the points gained `by_round`, up to the round `rounds`.
    fn of(by_round: &PointsByRound, rounds: u32) -> Self {
        let mut gained = by_round.rounds().iter().peekable();
        let mut points = Score::ZERO;
        Self(
            (1..=rounds)
                .map(|round| {
                    while let Some((_, gain)) = gained.next_if(|(of, _)| of.get() <= round) {
                        points += *gain;
                    }
                    points
                })
                .collect(),
        )
    }
}

impl Metric for ProgressiveScores {
    const LABEL: &'static str = "progressive scores";
    const DESCRIPTION: Option<&'static str> = Some("the points after each round, added up");

    fn column() -> Option<MetricColumn> {
        Some(MetricColumn::new::<Self>("progressive"))
    }
}

crate::metric!(
    ProgressiveScores,
    id = "tournament_engine::progressive_scores"
);

impl ToCell for ProgressiveScores {
    fn to_cell(&self) -> Cell {
        Cell::Number(self.total())
    }
}

/// Calculates the [`ProgressiveScores`] from the [`PointsByRound`], which therefore have to be
/// calculated before.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::progressive_scores",
    label = "progressive scores",
    description = "the points after each round, added up",
    declare_static = Self::declare_static
)]
pub struct ProgressiveScoresCalculator {
    /// The last round anything counted in, which every ranking's progressive scores reach.
    #[serde(default)]
    #[plugin(skip)]
    rounds: u32,
}

impl ProgressiveScoresCalculator {
    fn declare_static(declaration: &mut Declaration) {
        provides_metric::<Self>(declaration);
        declaration.require::<CalculatesMetric<PointsByRound>>(Phrase::new(
            "points-by-round",
            "the points by round",
        ));
    }

    /// The progressive scores that changed when `rankings` counted something in `round`: theirs,
    /// or, in a round later than any before, every ranking's.
    fn changes<'a>(
        &mut self,
        data: &DivisionData,
        rankings: impl Iterator<Item = &'a RankingId>,
        round: u32,
    ) -> Vec<(RankingId, ProgressiveScores)> {
        let changed: Vec<&RankingId> = if round > self.rounds {
            self.rounds = round;
            data.rankings().keys().collect()
        } else {
            rankings.collect()
        };
        changed
            .into_iter()
            .filter_map(|id| {
                let ranking = &data.rankings()[id];
                let by_round = ranking
                    .metric::<PointsByRound>()
                    .expect("the phase calculates the points by round");
                let scores = ProgressiveScores::of(by_round, self.rounds);
                (ranking.metric::<ProgressiveScores>() != Some(&scores)).then_some((*id, scores))
            })
            .collect()
    }
}

impl Calculator for ProgressiveScoresCalculator {
    type Metric = ProgressiveScores;

    fn after_match(
        &mut self,
        data: &DivisionData,
        r#match: &Match,
        _: &OldMetrics,
    ) -> Vec<(RankingId, ProgressiveScores)> {
        self.changes(data, r#match.rankings(), r#match.round().get())
    }

    fn after_bye(
        &mut self,
        data: &DivisionData,
        bye: &Bye,
        _: &OldMetrics,
    ) -> Vec<(RankingId, ProgressiveScores)> {
        self.changes(data, [bye.ranking()].iter(), bye.round().get())
    }

    fn prepare(
        &mut self,
        _: &plugin_factory::schema::DependencyOrderedSet<dyn super::MetricsCalculator>,
    ) {
        self.rounds = 0;
    }
}

crate::register_calculator!(ProgressiveScoresCalculator);

/// Ranks by the [`ProgressiveScores`], where more is better, leaving out as many of the first
/// rounds as it says.
#[derive(Debug, Default, Clone, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::more_progressive_scores",
    label = "more progressive scores",
    description = "a tie break favouring those who scored early",
    declare_static = requires_metric::<Self>
)]
pub struct MoreProgressiveScores {
    #[plugin(
        label = "first rounds left out",
        description = "how many of the first rounds are left out, 1 for FIDE's cut 1",
        min = 0,
        max = 2,
        default = 0,
        level = expert
    )]
    first: u32,
}

impl MoreProgressiveScores {
    /// Ranks by the progressive scores leaving out the first `first` rounds.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn cut(first: u32) -> Self {
        Self { first }
    }
}

impl RankingCriterion for MoreProgressiveScores {
    type Metric = ProgressiveScores;

    fn compare(&self, first: &ProgressiveScores, second: &ProgressiveScores) -> Comparison {
        Comparison::greater_is_better(
            first
                .without_first(self.first)
                .cmp(&second.without_first(self.first)),
        )
    }

    fn column(&self) -> Option<CriterionColumn> {
        let first = self.first;
        if first == 0 {
            return None;
        }
        let label = match first {
            1 => "progressive scores cut 1, the first round left out".to_owned(),
            _ => format!("progressive scores cut {first}, the first {first} rounds left out"),
        };
        Some(CriterionColumn::new(
            Phrase::new("cut", format!("progressive C{first}")).with("first", first),
            Phrase::new("cut-label", label).with("first", first),
            move |scores: &ProgressiveScores| Cell::Number(scores.without_first(first)),
        ))
    }
}

crate::register_criterion!(MoreProgressiveScores);

#[cfg(test)]
mod tests;
