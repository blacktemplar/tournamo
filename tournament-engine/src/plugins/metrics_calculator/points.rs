use plugin_factory::{Phrase, Plugin, compatibility::Declaration};
use serde::{Deserialize, Serialize};

use super::{Cell, Metric, MetricColumn, OldMetrics, ToCell};
use crate::{
    entities::{AbsenceKind, Bye, ByeKind, DivisionData, Match, RankingId},
    plugins::{
        facts::{CalculatesMetric, NoAbsenceByes, NoDraws},
        metrics_calculator::{Calculator, provides_metric, wins_draws_losses::WinsDrawsLosses},
        ranker::{Comparison, RankingCriterion, requires_metric},
    },
    score::Score,
};

/// The points of a ranking: those it scored in its matches plus those of its byes.
#[derive(Default, Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
pub struct Points {
    total: Score,
    of_matches: Score,
}

impl Points {
    /// The points `of_matches` scored in matches plus `of_byes` scored for byes.
    pub fn new(of_matches: Score, of_byes: Score) -> Self {
        Self {
            total: of_matches + of_byes,
            of_matches,
        }
    }

    /// All the points, those of the matches and those of the byes.
    pub const fn total(&self) -> Score {
        self.total
    }

    /// The points scored in matches, without those of the byes.
    pub const fn of_matches(&self) -> Score {
        self.of_matches
    }
}

impl Metric for Points {
    const LABEL: &'static str = "points";
    const DESCRIPTION: Option<&'static str> =
        Some("scored for every win, every draw and every bye");

    fn column() -> Option<MetricColumn> {
        Some(MetricColumn::new::<Self>("points"))
    }
}

crate::metric!(Points, id = "tournament_engine::points");

impl ToCell for Points {
    /// The total.
    fn to_cell(&self) -> Cell {
        Cell::Number(self.total)
    }
}

impl AsRef<Score> for Points {
    /// The total.
    fn as_ref(&self) -> &Score {
        &self.total
    }
}

/// Ranks by the total of the [`Points`], where more points are better.
#[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::more_points",
    label = "more points",
    description = "usually the first criterion; the points set what each result is worth",
    declare_static = requires_metric::<Self>
)]
pub struct MorePoints;

impl RankingCriterion for MorePoints {
    type Metric = Points;

    fn compare(&self, first: &Points, second: &Points) -> Comparison {
        Comparison::greater_is_better(first.total.cmp(&second.total))
    }
}

crate::register_criterion!(MorePoints);

/// Calculates the [`Points`] of a ranking from its [`WinsDrawsLosses`], which therefore have to
/// be calculated before.
///
/// Offered with the scoring system of chess and most other games scoring a draw as half a win,
/// with a bye worth as much as a win.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::points",
    label = "points",
    description = "scored for every win, every draw and every bye",
    declare_static = Self::declare_static
)]
pub struct PointsCalculator {
    #[plugin(label = "points for a win", min = 0, max = 1000, default = Score::ONE)]
    points_for_win: Score,
    #[plugin(
        label = "points for a draw",
        min = 0,
        max = 1000,
        default = Score::new(0.5),
        irrelevant_with = NoDraws
    )]
    points_for_draw: Score,
    #[plugin(
        label = "points for a bye",
        description = "a round without a match, e.g. with an odd number of entrants",
        min = 0,
        max = 1000,
        default = Score::ONE
    )]
    points_for_bye: Score,
    #[serde(default)]
    #[plugin(
        label = "points for a loss",
        description = "a match played and lost",
        min = 0,
        max = 1000,
        default = Score::ZERO,
        level = expert
    )]
    points_for_loss: Score,
    #[serde(default)]
    #[plugin(
        label = "points for a forfeit loss",
        description = "a match lost without being played, since the entrant did not turn up",
        min = 0,
        max = 1000,
        default = Score::ZERO,
        level = expert
    )]
    points_for_forfeit_loss: Score,
    #[serde(default = "full_point")]
    #[plugin(
        label = "points for a full-point bye",
        description = "a round the entrant asked to sit out with the points of a win",
        min = 0,
        max = 1000,
        default = Score::ONE,
        level = expert,
        irrelevant_with = NoAbsenceByes
    )]
    points_for_full_point_bye: Score,
    #[serde(default = "half_point")]
    #[plugin(
        label = "points for a half-point bye",
        description = "a round the entrant asked to sit out with the points of a draw",
        min = 0,
        max = 1000,
        default = Score::new(0.5),
        level = expert,
        irrelevant_with = NoAbsenceByes
    )]
    points_for_half_point_bye: Score,
    #[serde(default)]
    #[plugin(
        label = "points for a zero-point bye",
        description = "a round the entrant asked to sit out without points",
        min = 0,
        max = 1000,
        default = Score::ZERO,
        level = expert,
        irrelevant_with = NoAbsenceByes
    )]
    points_for_zero_point_bye: Score,
    #[serde(default)]
    #[plugin(
        label = "points for an absence",
        description = "a round the entrant was absent from without asking for a bye",
        min = 0,
        max = 1000,
        default = Score::ZERO,
        level = expert,
        irrelevant_with = NoAbsenceByes
    )]
    points_for_absence: Score,
}

// what a phase saved before absences loads with, as the form offers
const fn full_point() -> Score {
    Score::ONE
}

const fn half_point() -> Score {
    Score::new(0.5)
}

impl PointsCalculator {
    /// Scores every win with `points_for_win` and every draw with `points_for_draw` points, a
    /// loss and a bye the format leaves are worth no points, the byes of absences what the form
    /// offers.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn new(points_for_win: Score, points_for_draw: Score) -> Self {
        Self {
            points_for_win,
            points_for_draw,
            points_for_bye: Score::ZERO,
            points_for_loss: Score::ZERO,
            points_for_forfeit_loss: Score::ZERO,
            points_for_full_point_bye: Score::ONE,
            points_for_half_point_bye: Score::new(0.5),
            points_for_zero_point_bye: Score::ZERO,
            points_for_absence: Score::ZERO,
        }
    }

    /// Returns this calculator scoring a round absent from of `kind` with `points`.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn with_points_for_absence(mut self, kind: AbsenceKind, points: Score) -> Self {
        match kind {
            AbsenceKind::FullPointBye => self.points_for_full_point_bye = points,
            AbsenceKind::HalfPointBye => self.points_for_half_point_bye = points,
            AbsenceKind::ZeroPointBye => self.points_for_zero_point_bye = points,
            AbsenceKind::Absent => self.points_for_absence = points,
        }
        self
    }

    /// Returns this calculator scoring every loss in a match played with `points_for_loss` points,
    /// and every loss by forfeit with `points_for_forfeit_loss` points.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn with_points_for_losses(
        mut self,
        points_for_loss: Score,
        points_for_forfeit_loss: Score,
    ) -> Self {
        self.points_for_loss = points_for_loss;
        self.points_for_forfeit_loss = points_for_forfeit_loss;
        self
    }

    /// Returns this calculator scoring every bye with `points_for_bye` points.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn with_points_for_bye(mut self, points_for_bye: Score) -> Self {
        self.points_for_bye = points_for_bye;
        self
    }

    /// The points of a win.
    pub const fn points_for_win(&self) -> Score {
        self.points_for_win
    }

    /// The points of a draw.
    pub const fn points_for_draw(&self) -> Score {
        self.points_for_draw
    }

    /// The points of a bye.
    pub const fn points_for_bye(&self) -> Score {
        self.points_for_bye
    }

    /// The points of a loss in a match played.
    pub const fn points_for_loss(&self) -> Score {
        self.points_for_loss
    }

    /// The points of a loss by forfeit, by one side or by both.
    pub const fn points_for_forfeit_loss(&self) -> Score {
        self.points_for_forfeit_loss
    }

    /// The points of a bye of `kind`.
    pub const fn points_for(&self, kind: ByeKind) -> Score {
        match kind {
            ByeKind::Allocated => self.points_for_bye,
            ByeKind::Absence(AbsenceKind::FullPointBye) => self.points_for_full_point_bye,
            ByeKind::Absence(AbsenceKind::HalfPointBye) => self.points_for_half_point_bye,
            ByeKind::Absence(AbsenceKind::ZeroPointBye) => self.points_for_zero_point_bye,
            ByeKind::Absence(AbsenceKind::Absent) => self.points_for_absence,
        }
    }

    fn points_of(&self, ranking_id: &RankingId, phase_data: &DivisionData) -> Points {
        let WinsDrawsLosses {
            wins,
            draws,
            losses,
            forfeit_losses,
            byes,
            full_point_byes,
            half_point_byes,
            zero_point_byes,
            absences,
        } = *phase_data.rankings()[ranking_id]
            .metric::<WinsDrawsLosses>()
            .unwrap();
        let of =
            |kind: AbsenceKind, count: u32| self.points_for(ByeKind::Absence(kind)) * count.into();
        Points::new(
            self.points_for_win * wins.into()
                + self.points_for_draw * draws.into()
                + self.points_for_loss * (losses - forfeit_losses).into()
                + self.points_for_forfeit_loss * forfeit_losses.into(),
            self.points_for_bye * byes.into()
                + of(AbsenceKind::FullPointBye, full_point_byes)
                + of(AbsenceKind::HalfPointBye, half_point_byes)
                + of(AbsenceKind::ZeroPointBye, zero_point_byes)
                + of(AbsenceKind::Absent, absences),
        )
    }

    fn declare_static(declaration: &mut Declaration) {
        provides_metric::<Self>(declaration);
        declaration.require::<CalculatesMetric<WinsDrawsLosses>>(Phrase::new(
            "wins-draws-losses",
            "the wins, draws and losses",
        ));
    }
}

impl Calculator for PointsCalculator {
    type Metric = Points;

    fn after_match(
        &mut self,
        phase_data: &DivisionData,
        r#match: &Match,
        _: &OldMetrics,
    ) -> Vec<(RankingId, Points)> {
        // only the losers' points stay as they were, unless a loss scores
        let losses_score =
            !self.points_for_loss.is_zero() || !self.points_for_forfeit_loss.is_zero();
        let scoring: Box<dyn Iterator<Item = &RankingId>> = if losses_score {
            Box::new(r#match.rankings())
        } else {
            Box::new(r#match.non_losing_rankings())
        };
        scoring
            .map(|r_id| (*r_id, self.points_of(r_id, phase_data)))
            .collect()
    }

    fn after_bye(
        &mut self,
        phase_data: &DivisionData,
        bye: &Bye,
        _: &OldMetrics,
    ) -> Vec<(RankingId, Points)> {
        if self.points_for(bye.kind()).is_zero() {
            return vec![];
        }
        vec![(bye.ranking(), self.points_of(&bye.ranking(), phase_data))]
    }
}

crate::register_calculator!(PointsCalculator);

/// The [`Points`] a ranking scored in its matches divided by the number of its matches with a
/// result, byes left out of both; 0 before it played any.
#[derive(Default, Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
pub struct PointsPerMatch(pub Score);

impl Metric for PointsPerMatch {
    const LABEL: &'static str = "points per match";
    const DESCRIPTION: Option<&'static str> =
        Some("the points scored in matches divided by the matches played");

    fn column() -> Option<MetricColumn> {
        Some(MetricColumn::new::<Self>("P/M"))
    }
}

crate::metric!(PointsPerMatch, id = "tournament_engine::points_per_match");

impl ToCell for PointsPerMatch {
    /// The average rounded to two decimals, as a third does not fit a table.
    fn to_cell(&self) -> Cell {
        Cell::Number(Score::new((self.0.get() * 100.0).round() / 100.0))
    }
}

/// Ranks by the [`PointsPerMatch`], where more are better.
#[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::more_points_per_match",
    label = "more points per match",
    description = "compares entrants who played different numbers of matches, e.g. in groups of \
                   different sizes",
    declare_static = requires_metric::<Self>
)]
pub struct MorePointsPerMatch;

impl RankingCriterion for MorePointsPerMatch {
    type Metric = PointsPerMatch;

    fn compare(&self, first: &PointsPerMatch, second: &PointsPerMatch) -> Comparison {
        Comparison::greater_is_better(first.0.cmp(&second.0))
    }
}

crate::register_criterion!(MorePointsPerMatch);

/// Calculates the [`PointsPerMatch`] of a ranking from its [`Points`] and its
/// [`WinsDrawsLosses`], which therefore have to be calculated before.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::points_per_match",
    label = "points per match",
    description = "the points scored in matches divided by the matches played",
    declare_static = Self::declare_static
)]
pub struct PointsPerMatchCalculator;

impl PointsPerMatchCalculator {
    fn of(ranking_id: RankingId, phase_data: &DivisionData) -> (RankingId, PointsPerMatch) {
        let ranking = &phase_data.rankings()[&ranking_id];
        let points = ranking.metric::<Points>().unwrap().of_matches;
        let played = ranking
            .metric::<WinsDrawsLosses>()
            .unwrap()
            .matches_played();
        let per_match = if played == 0 {
            Score::ZERO
        } else {
            Score::new(points.get() / f64::from(played))
        };
        (ranking_id, PointsPerMatch(per_match))
    }

    fn declare_static(declaration: &mut Declaration) {
        provides_metric::<Self>(declaration);
        declaration.require::<CalculatesMetric<Points>>(Phrase::new("points", "the points"));
        declaration.require::<CalculatesMetric<WinsDrawsLosses>>(Phrase::new(
            "wins-draws-losses",
            "the wins, draws and losses",
        ));
    }
}

impl Calculator for PointsPerMatchCalculator {
    type Metric = PointsPerMatch;

    fn after_match(
        &mut self,
        phase_data: &DivisionData,
        r#match: &Match,
        _: &OldMetrics,
    ) -> Vec<(RankingId, PointsPerMatch)> {
        r#match
            .rankings()
            .map(|ranking_id| Self::of(*ranking_id, phase_data))
            .collect()
    }

    /// Nothing: a bye counts neither for the points nor for the matches.
    fn after_bye(
        &mut self,
        _: &DivisionData,
        _: &Bye,
        _: &OldMetrics,
    ) -> Vec<(RankingId, PointsPerMatch)> {
        vec![]
    }
}

crate::register_calculator!(PointsPerMatchCalculator);

#[cfg(test)]
mod tests;
