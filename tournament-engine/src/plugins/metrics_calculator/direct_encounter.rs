//! FIDE's direct encounter (C.07 of 2026, Article 6): rankings tied so far ranked by the points
//! they scored against each other.

use std::num::NonZeroU32;

use plugin_factory::{Phrase, Plugin, compatibility::Declaration, downcast_ref};
use serde::{Deserialize, Serialize};

use super::{Metric, MetricsCalculator, OldMetrics};
use crate::{
    entities::{Bye, DivisionData, Match, Ranking, RankingId},
    plugins::{
        facts::CalculatesMetric,
        metrics_calculator::{Calculator, PointsCalculator, points::Points, provides_metric},
        ranker::{RankingScope, SliceRanker},
    },
    score::Score,
};

/// The points a ranking scored against each opponent in the matches it played against it, with
/// how many matches that were, and in the matches against it decided by a forfeit.
#[derive(Default, Debug, PartialEq, Eq, Clone, Serialize, Deserialize)]
pub struct PointsAgainstOpponents {
    /// The points of a win, as the phase scores matches, the most a match not played yet could
    /// give; zero before a match was counted.
    win: Score,
    /// What was scored against each opponent, by opponent.
    against: Vec<Against>,
}

/// What a ranking scored against one opponent.
#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
struct Against {
    opponent: RankingId,
    /// The points of the matches played.
    points: Score,
    /// How many matches were played.
    matches: u32,
    /// The points of the matches decided by a forfeit.
    forfeited: Score,
    /// How many matches were decided by a forfeit.
    forfeits: u32,
}

impl PointsAgainstOpponents {
    /// The points scored against `opponent`, as the average over the matches against it if there
    /// were several (Article 6.1.2), or `None` if the two did not play. Matches decided by a
    /// forfeit count as played if `forfeits`, else not at all.
    pub fn against(&self, opponent: &RankingId, forfeits: bool) -> Option<Score> {
        let against = self.of(opponent)?;
        let (points, matches) = if forfeits {
            (
                against.points + against.forfeited,
                against.matches + against.forfeits,
            )
        } else {
            (against.points, against.matches)
        };
        (matches > 0).then(|| Score::new(points.get() / f64::from(matches)))
    }

    /// The points of a win, as the phase scores matches; zero before a match was counted.
    pub fn win(&self) -> Score {
        self.win
    }

    /// The points scored against each opponent in all matches against it, those decided by a
    /// forfeit included, by opponent.
    pub fn in_all_matches(&self) -> impl Iterator<Item = (RankingId, Score)> {
        self.against
            .iter()
            .map(|against| (against.opponent, against.points + against.forfeited))
    }

    fn of(&self, opponent: &RankingId) -> Option<&Against> {
        let at = self
            .against
            .binary_search_by_key(opponent, |against| against.opponent)
            .ok()?;
        Some(&self.against[at])
    }

    /// Adds a match against `opponent` in which `points` were scored, played or else decided by a
    /// forfeit.
    fn add(&mut self, opponent: RankingId, points: Score, played: bool) {
        let at = match self
            .against
            .binary_search_by_key(&opponent, |against| against.opponent)
        {
            Ok(at) => at,
            Err(at) => {
                self.against.insert(
                    at,
                    Against {
                        opponent,
                        points: Score::ZERO,
                        matches: 0,
                        forfeited: Score::ZERO,
                        forfeits: 0,
                    },
                );
                at
            }
        };
        let against = &mut self.against[at];
        if played {
            against.points += points;
            against.matches += 1;
        } else {
            against.forfeited += points;
            against.forfeits += 1;
        }
    }
}

impl Metric for PointsAgainstOpponents {
    const LABEL: &'static str = "points against each opponent";
    const DESCRIPTION: Option<&'static str> =
        Some("the points scored against each opponent in the matches against it");
}

crate::metric!(
    PointsAgainstOpponents,
    id = "tournament_engine::points_against_opponents"
);

/// Calculates the [`PointsAgainstOpponents`] from the [`Points`], which therefore have to be
/// calculated before: what a match scored is the change of the points it made.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::points_against_opponents",
    label = "points against each opponent",
    description = "the points scored against each opponent in the matches against it",
    declare_static = Self::declare_static
)]
pub struct PointsAgainstOpponentsCalculator {
    /// The points of a win, as the points calculator of the division scores them.
    #[serde(default)]
    #[plugin(skip)]
    win: Score,
}

impl PointsAgainstOpponentsCalculator {
    fn declare_static(declaration: &mut Declaration) {
        provides_metric::<Self>(declaration);
        declaration.require::<CalculatesMetric<Points>>(Phrase::new("points", "the points"));
    }
}

impl Calculator for PointsAgainstOpponentsCalculator {
    type Metric = PointsAgainstOpponents;

    fn after_match(
        &mut self,
        data: &DivisionData,
        r#match: &Match,
        old_metrics: &OldMetrics,
    ) -> Vec<(RankingId, PointsAgainstOpponents)> {
        r#match
            .rankings()
            .filter_map(|id| {
                let team = r#match.team_of(id)?;
                let ranking = &data.rankings()[id];
                let points = ranking
                    .metric::<Points>()
                    .map_or(Score::ZERO, Points::total);
                // the points calculator leaves out the rankings whose points did not change
                let before = old_metrics
                    .of::<Points>()
                    .find(|(of, _)| of == id)
                    .map_or(points, |(_, old)| old.total());
                let mut against = ranking
                    .metric::<PointsAgainstOpponents>()
                    .cloned()
                    .unwrap_or_default();
                against.win = self.win;
                for opponent in r#match.rankings_of(team.opponent()) {
                    against.add(*opponent, points - before, r#match.was_played());
                }
                Some((*id, against))
            })
            .collect()
    }

    fn after_bye(
        &mut self,
        _: &DivisionData,
        _: &Bye,
        _: &OldMetrics,
    ) -> Vec<(RankingId, PointsAgainstOpponents)> {
        Vec::new()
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

crate::register_calculator!(PointsAgainstOpponentsCalculator);

/// Ranks the rankings tied so far by the points they scored against each other, as FIDE's direct
/// encounter does (Article 6): if all of them played each other, by those points, else only a
/// ranking that stays ahead of all the others however the matches they did not play would end, and
/// so on; rankings still tied are ranked again by the matches among them alone. A match decided by
/// a forfeit counts as played if forfeits count, else not at all. Rankings of different divisions
/// stay tied.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::more_points_in_direct_encounters",
    label = "more points in direct encounters",
    description = "a tie break by the results of the tied entrants against each other",
    declare_static = Self::declare_static
)]
pub struct MorePointsInDirectEncounters {
    #[plugin(
        label = "forfeits count",
        description = "whether a match decided by a forfeit counts as played, as FIDE counts it \
                       where the pairings are given in advance, as in a round robin, not in a \
                       Swiss system, where the two have not met",
        default = true,
        level = expert
    )]
    forfeits_count: bool,
}

impl Default for MorePointsInDirectEncounters {
    fn default() -> Self {
        Self {
            forfeits_count: true,
        }
    }
}

impl MorePointsInDirectEncounters {
    /// Ranks by direct encounter, a match decided by a forfeit counting as played if
    /// `forfeits_count`, else not at all.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn new(forfeits_count: bool) -> Self {
        Self { forfeits_count }
    }

    fn declare_static(declaration: &mut Declaration) {
        declaration.require::<CalculatesMetric<PointsAgainstOpponents>>(Phrase::new(
            "ranked-metric",
            "the metric it ranks by",
        ));
    }
}

#[plugin_factory::register]
impl SliceRanker for MorePointsInDirectEncounters {
    fn rank(&self, scope: RankingScope<'_>, slice: &mut [(&Ranking, NonZeroU32)]) {
        if let RankingScope::Division(_) = scope {
            direct_encounter(slice, self.forfeits_count);
        }
    }
}

/// The points against each opponent of `ranking`.
fn metric(ranking: &Ranking) -> &PointsAgainstOpponents {
    ranking
        .metric::<PointsAgainstOpponents>()
        .expect("the phase calculates the points against each opponent")
}

/// Ranks `slice`, tied so far, by direct encounter, see [`MorePointsInDirectEncounters`], counting
/// matches decided by a forfeit if `forfeits`.
fn direct_encounter(slice: &mut [(&Ranking, NonZeroU32)], forfeits: bool) {
    let Some(&(_, rank)) = slice.first() else {
        return;
    };
    if slice.len() < 2 {
        return;
    }
    let win = slice
        .iter()
        .map(|(ranking, _)| metric(ranking).win)
        .max()
        .unwrap_or(Score::ZERO);
    let others = u32::try_from(slice.len() - 1).expect("a number of rankings fits a u32");
    // the points of each ranking against the others, and the most they could become
    let scores: Vec<(RankingId, Score, Score)> = slice
        .iter()
        .map(|(ranking, _)| {
            let of = metric(ranking);
            let met: Vec<Score> = slice
                .iter()
                .filter(|(other, _)| other.id() != ranking.id())
                .filter_map(|(other, _)| of.against(&other.id(), forfeits))
                .collect();
            let points: Score = met.iter().copied().sum();
            let unplayed = others - u32::try_from(met.len()).expect("fits, as others does");
            (ranking.id(), points, points + win * Score::from(unplayed))
        })
        .collect();
    let score_of = |id: RankingId| {
        scores
            .iter()
            .find(|(of, ..)| *of == id)
            .map(|&(_, points, most)| (points, most))
            .expect("a score of every ranking of the slice")
    };
    // stable, so that rankings still tied stay in the order they came in
    slice.sort_by_key(|(ranking, _)| {
        let (points, most) = score_of(ranking.id());
        (std::cmp::Reverse(points), std::cmp::Reverse(most))
    });
    let all_met = scores.iter().all(|&(_, points, most)| points == most);
    // where each group of rankings still tied starts
    let mut starts = vec![0];
    if all_met {
        // Article 6.2: the points decide
        for index in 1..slice.len() {
            if score_of(slice[index].0.id()).0 != score_of(slice[index - 1].0.id()).0 {
                starts.push(index);
            }
        }
    } else {
        // Article 6.3: a ranking ahead of the most every ranking after it could score
        for index in 1..slice.len() {
            let ahead = score_of(slice[index - 1].0.id()).0;
            let most = slice[index..]
                .iter()
                .map(|(ranking, _)| score_of(ranking.id()).1)
                .max()
                .expect("rankings after it");
            if ahead <= most {
                break;
            }
            starts.push(index);
        }
    }
    starts.push(slice.len());
    for group in starts.windows(2) {
        let (start, end) = (group[0], group[1]);
        let at = rank.saturating_add(u32::try_from(start).expect("an index fits a u32"));
        for (_, of) in &mut slice[start..end] {
            *of = at;
        }
        // Article 6.2 and 6.3: ranked again among themselves, if that is fewer
        if end - start < slice.len() {
            direct_encounter(&mut slice[start..end], forfeits);
        }
    }
}

#[cfg(test)]
mod tests;
