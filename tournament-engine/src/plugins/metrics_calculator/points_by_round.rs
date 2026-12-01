use std::num::NonZeroU32;

use plugin_factory::{Phrase, Plugin, compatibility::Declaration};
use serde::{Deserialize, Serialize};

use super::{Metric, OldMetrics};
use crate::{
    entities::{Bye, DivisionData, Match, RankingId},
    plugins::{
        facts::CalculatesMetric,
        metrics_calculator::{Calculator, points::Points, provides_metric},
    },
    score::Score,
};

/// The [`Points`] a ranking gained in each round in which a match or a bye of it counted, by
/// round: what the Swiss system needs to know the score of a ranking before a round.
#[derive(Default, Debug, PartialEq, Eq, Clone, Serialize, Deserialize)]
pub struct PointsByRound(Vec<(NonZeroU32, Score)>);

impl PointsByRound {
    /// The points gained in each round in which a match or a bye counted, in the order of the
    /// rounds, each round once.
    pub fn rounds(&self) -> &[(NonZeroU32, Score)] {
        &self.0
    }

    /// The points gained in `round`, if a match or a bye counted in it.
    pub fn of(&self, round: NonZeroU32) -> Option<Score> {
        self.0
            .binary_search_by_key(&round, |(of, _)| *of)
            .ok()
            .map(|index| self.0[index].1)
    }

    /// The points gained in the rounds before `round`.
    pub fn before(&self, round: NonZeroU32) -> Score {
        self.0
            .iter()
            .take_while(|(of, _)| *of < round)
            .map(|(_, points)| *points)
            .sum()
    }

    /// Adds `points` to those gained in `round`, where a ranking may count more than once, e.g.
    /// with a catch-up match next to its own.
    fn add(&mut self, round: NonZeroU32, points: Score) {
        match self.0.binary_search_by_key(&round, |(of, _)| *of) {
            Ok(index) => self.0[index].1 += points,
            Err(index) => self.0.insert(index, (round, points)),
        }
    }
}

impl Metric for PointsByRound {
    const LABEL: &'static str = "points by round";
    const DESCRIPTION: Option<&'static str> = Some("the points scored in each round");
}

crate::metric!(PointsByRound, id = "tournament_engine::points_by_round");

/// Calculates the [`PointsByRound`] of a ranking from its [`Points`], which therefore have to be
/// calculated before: what a result or a bye gained is the change of the points it made, so that
/// it follows how the points are scored.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::points_by_round",
    label = "points by round",
    description = "the points scored in each round",
    declare_static = Self::declare_static
)]
pub struct PointsByRoundCalculator;

impl PointsByRoundCalculator {
    /// The [`PointsByRound`] of each of `rankings`, with the points it just gained in `round`.
    fn gained<'a>(
        phase_data: &DivisionData,
        rankings: impl Iterator<Item = &'a RankingId>,
        round: NonZeroU32,
        old_metrics: &OldMetrics,
    ) -> Vec<(RankingId, PointsByRound)> {
        rankings
            .map(|r_id| {
                let ranking = &phase_data.rankings()[r_id];
                let points = ranking.metric::<Points>().unwrap().total();
                // the points calculator leaves out the rankings whose points did not change
                let before = old_metrics
                    .of::<Points>()
                    .find(|(of, _)| of == r_id)
                    .map_or(points, |(_, old)| old.total());
                let mut by_round = ranking.metric::<PointsByRound>().unwrap().clone();
                by_round.add(round, points - before);
                (*r_id, by_round)
            })
            .collect()
    }

    fn declare_static(declaration: &mut Declaration) {
        provides_metric::<Self>(declaration);
        declaration.require::<CalculatesMetric<Points>>(Phrase::new("points", "the points"));
    }
}

impl Calculator for PointsByRoundCalculator {
    type Metric = PointsByRound;

    fn after_match(
        &mut self,
        phase_data: &DivisionData,
        r#match: &Match,
        old_metrics: &OldMetrics,
    ) -> Vec<(RankingId, PointsByRound)> {
        Self::gained(phase_data, r#match.rankings(), r#match.round(), old_metrics)
    }

    fn after_bye(
        &mut self,
        phase_data: &DivisionData,
        bye: &Bye,
        old_metrics: &OldMetrics,
    ) -> Vec<(RankingId, PointsByRound)> {
        Self::gained(phase_data, [bye.ranking()].iter(), bye.round(), old_metrics)
    }
}

crate::register_calculator!(PointsByRoundCalculator);

#[cfg(test)]
mod tests;
