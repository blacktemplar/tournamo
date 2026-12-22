use plugin_factory::Plugin;
use serde::{Deserialize, Serialize};

use crate::{
    entities::{AbsenceKind, Bye, ByeKind, DivisionData, Match, RankingId, ResultOfTeam},
    plugins::{
        Phrase,
        metrics_calculator::{
            Calculator, Cell, Metric, MetricColumn, OldMetrics, ToCell, provides_metric,
            updated_for_each_team,
        },
        ranker::{Comparison, CriterionColumn, RankingCriterion, requires_metric},
    },
    score::Score,
};

/// How many of its matches a ranking won, drew and lost, how many of those losses were forfeits,
/// and how many byes it had, of each kind.
///
/// Each of the first three counts orders a ranking on its own, as does the number of matches they
/// add up to, see [`MoreWins`], [`MoreDraws`], [`FewerLosses`] and [`FewerMatchesPlayed`]. A match
/// decided by a forfeit counts as won or lost, a bye is not a match, so it counts as none of them.
#[derive(Default, Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
pub struct WinsDrawsLosses {
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    /// The losses by forfeit, by one side or by both, not played.
    #[serde(default)]
    pub forfeit_losses: u32,
    /// The byes the format left the ranking with ([`ByeKind::Allocated`]).
    pub byes: u32,
    /// The byes of each kind of [absence](crate::Absence).
    #[serde(default)]
    pub full_point_byes: u32,
    #[serde(default)]
    pub half_point_byes: u32,
    #[serde(default)]
    pub zero_point_byes: u32,
    /// The rounds absent from without a bye.
    #[serde(default)]
    pub absences: u32,
}

impl WinsDrawsLosses {
    /// How many matches the ranking played, i.e. how many of its matches got a result reported,
    /// byes not included.
    ///
    /// The same count as the length of [`Ranking::played_matches`](crate::Ranking::played_matches).
    pub const fn matches_played(&self) -> u32 {
        self.wins + self.draws + self.losses
    }

    /// How many rounds the ranking elected to play, as FIDE counts them (C.07 of 2026, Article
    /// 7.6): every round with a match or a bye but those it chose not to play, the half-point and
    /// zero-point byes it asked for, the rounds it was absent from and the matches it lost by
    /// forfeit.
    pub const fn rounds_elected_to_play(&self) -> u32 {
        self.matches_played() - self.forfeit_losses + self.byes + self.full_point_byes
    }
}

/// Shows the wins, draws and losses as the phrase `wins-draws-losses`, e.g. `2-1-0`, or, where the
/// ranking had byes of any kind, the phrase `wins-draws-losses-byes` that adds their number, e.g.
/// `2-1-0 +1 bye`. The rounds absent from without a bye are not shown.
impl ToCell for WinsDrawsLosses {
    fn to_cell(&self) -> Cell {
        let byes = self.byes + self.full_point_byes + self.half_point_byes + self.zero_point_byes;
        let record = format!("{}-{}-{}", self.wins, self.draws, self.losses);
        let phrase = match byes {
            0 => Phrase::new("wins-draws-losses", record),
            1 => Phrase::new("wins-draws-losses-byes", format!("{record} +1 bye")),
            _ => Phrase::new("wins-draws-losses-byes", format!("{record} +{byes} byes")),
        };
        let phrase = phrase
            .with("wins", self.wins)
            .with("draws", self.draws)
            .with("losses", self.losses);
        Cell::Text(if byes == 0 {
            phrase
        } else {
            phrase.with("byes", byes)
        })
    }
}

impl Metric for WinsDrawsLosses {
    const LABEL: &'static str = "win-draw-loss record";
    const DESCRIPTION: Option<&'static str> =
        Some("how many matches were won, drawn and lost, and the byes");

    fn column() -> Option<MetricColumn> {
        Some(MetricColumn::new::<Self>("W-D-L"))
    }
}

crate::metric!(WinsDrawsLosses, id = "tournament_engine::wins_draws_losses");

/// Ranks by the wins of [`WinsDrawsLosses`], where more wins are better.
#[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::more_wins",
    label = "more wins",
    description = "a tie break that ranks winning above drawing",
    declare_static = requires_metric::<Self>
)]
pub struct MoreWins;

impl RankingCriterion for MoreWins {
    type Metric = WinsDrawsLosses;

    fn compare(&self, first: &WinsDrawsLosses, second: &WinsDrawsLosses) -> Comparison {
        Comparison::greater_is_better(first.wins.cmp(&second.wins))
    }
}

crate::register_criterion!(MoreWins);

/// Ranks by the rounds a ranking elected to play, see [`WinsDrawsLosses::rounds_elected_to_play`],
/// where more are better.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::more_rounds_elected_to_play",
    label = "more rounds elected to play",
    description = "a tie break against byes asked for, absences and forfeits lost",
    declare_static = requires_metric::<Self>
)]
pub struct MoreRoundsElectedToPlay;

impl RankingCriterion for MoreRoundsElectedToPlay {
    type Metric = WinsDrawsLosses;

    fn compare(&self, first: &WinsDrawsLosses, second: &WinsDrawsLosses) -> Comparison {
        Comparison::greater_is_better(
            first
                .rounds_elected_to_play()
                .cmp(&second.rounds_elected_to_play()),
        )
    }

    fn column(&self) -> Option<CriterionColumn> {
        Some(CriterionColumn::new(
            Phrase::new("elected", "rounds elected"),
            Phrase::new("elected-label", "rounds elected to play"),
            |record: &WinsDrawsLosses| Cell::Number(Score::from(record.rounds_elected_to_play())),
        ))
    }
}

crate::register_criterion!(MoreRoundsElectedToPlay);

/// Ranks by the draws of [`WinsDrawsLosses`], where more draws are better.
///
/// Rank by [`FewerLosses`] instead where drawing a match should not rank above winning one.
#[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::more_draws",
    label = "more draws",
    description = "a tie break that ranks drawing above both winning and losing",
    declare_static = requires_metric::<Self>
)]
pub struct MoreDraws;

impl RankingCriterion for MoreDraws {
    type Metric = WinsDrawsLosses;

    fn compare(&self, first: &WinsDrawsLosses, second: &WinsDrawsLosses) -> Comparison {
        Comparison::greater_is_better(first.draws.cmp(&second.draws))
    }
}

crate::register_criterion!(MoreDraws);

/// Ranks by the losses of [`WinsDrawsLosses`], where fewer losses are better.
#[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::fewer_losses",
    label = "fewer losses",
    description = "a tie break that ranks drawing above losing",
    declare_static = requires_metric::<Self>
)]
pub struct FewerLosses;

impl RankingCriterion for FewerLosses {
    type Metric = WinsDrawsLosses;

    fn compare(&self, first: &WinsDrawsLosses, second: &WinsDrawsLosses) -> Comparison {
        Comparison::less_is_better(first.losses.cmp(&second.losses))
    }
}

crate::register_criterion!(FewerLosses);

/// Ranks by the matches a ranking played, see [`WinsDrawsLosses::matches_played`], where having
/// played fewer of them is better.
///
/// Meant as a tie break: of two rankings with the same result, the one that needed fewer matches
/// for it ranks higher. A phase that means to reward lasting longer instead, e.g. a knockout, needs
/// a criterion of its own that sorts the other way round.
#[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::fewer_matches_played",
    label = "fewer matches played",
    description = "the same result out of fewer matches ranks higher",
    declare_static = requires_metric::<Self>
)]
pub struct FewerMatchesPlayed;

impl RankingCriterion for FewerMatchesPlayed {
    type Metric = WinsDrawsLosses;

    fn compare(&self, first: &WinsDrawsLosses, second: &WinsDrawsLosses) -> Comparison {
        Comparison::less_is_better(first.matches_played().cmp(&second.matches_played()))
    }
}

crate::register_criterion!(FewerMatchesPlayed);

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::wins_draws_losses",
    label = "win-draw-loss record",
    description = "how many matches were won, drawn and lost, and the byes",
    declare_static = provides_metric::<Self>
)]
pub struct WinsDrawsLossesCalculator;

impl Calculator for WinsDrawsLossesCalculator {
    type Metric = WinsDrawsLosses;

    fn after_match(
        &mut self,
        phase_data: &DivisionData,
        r#match: &Match,
        _: &OldMetrics,
    ) -> Vec<(RankingId, WinsDrawsLosses)> {
        let result = r#match.result().expect("a reported match is finished");
        updated_for_each_team(
            phase_data,
            r#match,
            |metric: &mut WinsDrawsLosses, team| match result.for_team(team) {
                ResultOfTeam::Win => metric.wins += 1,
                ResultOfTeam::Draw => metric.draws += 1,
                ResultOfTeam::Loss => {
                    metric.losses += 1;
                    if !r#match.was_played() {
                        metric.forfeit_losses += 1;
                    }
                }
            },
        )
    }

    fn after_bye(
        &mut self,
        phase_data: &DivisionData,
        bye: &Bye,
        _: &OldMetrics,
    ) -> Vec<(RankingId, WinsDrawsLosses)> {
        let mut metric = *phase_data.rankings()[&bye.ranking()]
            .metric::<WinsDrawsLosses>()
            .unwrap();
        *match bye.kind() {
            ByeKind::Allocated => &mut metric.byes,
            ByeKind::Absence(AbsenceKind::FullPointBye) => &mut metric.full_point_byes,
            ByeKind::Absence(AbsenceKind::HalfPointBye) => &mut metric.half_point_byes,
            ByeKind::Absence(AbsenceKind::ZeroPointBye) => &mut metric.zero_point_byes,
            ByeKind::Absence(AbsenceKind::Absent) => &mut metric.absences,
        } += 1;
        vec![(bye.ranking(), metric)]
    }
}

crate::register_calculator!(WinsDrawsLossesCalculator);

#[cfg(test)]
mod tests;
