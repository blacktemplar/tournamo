use plugin_factory::{Phrase, Plugin, compatibility::Declaration, schema::DependencyOrderedSet};
use serde::{Deserialize, Serialize};

use super::{
    Cell, Metric, MetricColumn, MetricsCalculator, OldMetrics, ToCell,
    unplayed_rounds::{Counted, FideRounds, OfTally, Opponent, Tally, UnplayedRounds},
};
use crate::{
    entities::{Bye, DivisionData, Match, MatchResult, RankingId, ResultOfTeam, Team},
    map::Map,
    plugins::{
        facts::{CalculatesMetric, NoDraws},
        metrics_calculator::{Calculator, points::Points, provides_metric},
        ranker::{Comparison, CriterionColumn, RankingCriterion, requires_metric},
    },
    score::Score,
    type_map::TypeMapValue,
};

/// The points of all opponents less those of the partners, as [`BuchholzCalculator`] counts them,
/// with what each round added, for a criterion leaving some rounds out.
#[derive(Default, Debug, PartialEq, Eq, Clone, Serialize, Deserialize)]
pub struct Buchholz(Tally);

impl Buchholz {
    /// The sum of what every round added.
    pub fn total(&self) -> Score {
        self.0.total()
    }

    /// The sum leaving out the rounds against the `lowest` opponents of the fewest points and then
    /// the `highest` of the most, as FIDE's modifiers do (cut 1: one lowest, median 1: one of
    /// each); where the ranking has rounds it was not available to play, a cut of the lowest leaves
    /// out the one of them that added the least instead, unless it added less (C.07, Article 16.5).
    pub fn cut(&self, lowest: u32, highest: u32) -> Score {
        self.0.cut(lowest, highest)
    }
}

impl OfTally for Buchholz {
    fn tally(&self) -> &Tally {
        &self.0
    }
}

impl From<Tally> for Buchholz {
    fn from(tally: Tally) -> Self {
        Self(tally)
    }
}

impl Metric for Buchholz {
    const LABEL: &'static str = "Buchholz";
    const DESCRIPTION: Option<&'static str> = Some("the points of all opponents");

    fn column() -> Option<MetricColumn> {
        Some(MetricColumn::new::<Self>("Buchholz"))
    }
}

crate::metric!(Buchholz, id = "tournament_engine::buchholz");

impl ToCell for Buchholz {
    fn to_cell(&self) -> Cell {
        Cell::Number(self.total())
    }
}

impl AsRef<Score> for Buchholz {
    fn as_ref(&self) -> &Score {
        self.0.total_ref()
    }
}

/// The total of a phase saved before FIDE's rules were followed, which knows nothing of the rounds.
impl From<Score> for Buchholz {
    fn from(total: Score) -> Self {
        Self(Tally::of_total(total))
    }
}

/// Ranks by the [`Buchholz`], where more is better, leaving out as many rounds as it says.
#[derive(Debug, Default, Clone, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::more_buchholz",
    label = "more Buchholz",
    description = "a tie break favouring those who met stronger opponents",
    declare_static = requires_metric::<Self>
)]
pub struct MoreBuchholz {
    #[plugin(
        label = "lowest left out",
        description = "how many rounds against the opponents with the fewest points are left \
                       out, 1 for FIDE's cut 1 and its median 1, a round not played by choice \
                       first",
        min = 0,
        max = 2,
        default = 0,
        level = expert
    )]
    lowest: u32,
    #[plugin(
        label = "highest left out",
        description = "how many rounds against the opponents with the most points are left out, 1 \
                       for FIDE's median 1",
        min = 0,
        max = 2,
        default = 0,
        level = expert
    )]
    highest: u32,
}

impl MoreBuchholz {
    /// Ranks by the Buchholz leaving out the rounds against the `lowest` opponents of the fewest
    /// points and the `highest` of the most, see [`Buchholz::cut`].
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn cut(lowest: u32, highest: u32) -> Self {
        Self { lowest, highest }
    }
}

impl RankingCriterion for MoreBuchholz {
    type Metric = Buchholz;

    fn compare(&self, first: &Buchholz, second: &Buchholz) -> Comparison {
        Comparison::greater_is_better(
            first
                .cut(self.lowest, self.highest)
                .cmp(&second.cut(self.lowest, self.highest)),
        )
    }

    fn column(&self) -> Option<CriterionColumn> {
        let (lowest, highest) = (self.lowest, self.highest);
        let (header, label) = cut_phrases("Buchholz", lowest, highest)?;
        Some(CriterionColumn::new(
            header,
            label,
            move |metric: &Buchholz| Cell::Number(metric.cut(lowest, highest)),
        ))
    }
}

crate::register_criterion!(MoreBuchholz);

/// The header and the label of the column of a criterion ranking by the metric `metric` leaving
/// out the rounds against the `lowest` opponents of the fewest points and the `highest` of the
/// most, named as FIDE names its modifiers where one fits (Article 14), or `None` if it leaves
/// out none.
fn cut_phrases(metric: &str, lowest: u32, highest: u32) -> Option<(Phrase, Phrase)> {
    let rounds = |count: u32| if count == 1 { "round" } else { "rounds" };
    let (key, header, label) = match (lowest, highest) {
        (0, 0) => return None,
        (_, 0) => (
            "cut",
            format!("{metric} C{lowest}"),
            match lowest {
                1 => format!("{metric} cut 1, the lowest round left out"),
                _ => format!("{metric} cut {lowest}, the {lowest} lowest rounds left out"),
            },
        ),
        _ if lowest == highest => (
            "median",
            format!("{metric} M{lowest}"),
            match lowest {
                1 => format!("{metric} median 1, the lowest and the highest round left out"),
                _ => format!(
                    "{metric} median {lowest}, the {lowest} lowest and the {lowest} highest rounds \
                     left out"
                ),
            },
        ),
        _ => (
            "left-out",
            format!("{metric} \u{2212}{lowest}/\u{2212}{highest}"),
            format!(
                "{metric}, the {lowest} lowest {} and the {highest} highest {} left out",
                rounds(lowest),
                rounds(highest)
            ),
        ),
    };
    let label_key = match key {
        "cut" => "cut-label",
        "median" => "median-label",
        _ => "left-out-label",
    };
    Some((
        Phrase::new(key, header)
            .with("lowest", lowest)
            .with("highest", highest),
        Phrase::new(label_key, label)
            .with("lowest", lowest)
            .with("highest", highest),
    ))
}

/// Counts the points of the opponents of every match, less those of the partners where teams have
/// several rankings: a strong partner makes a match easier as a strong opponent makes it harder.
///
/// Counts the rounds a ranking did not play as FIDE's tie-break regulations do (C.07 of 2026,
/// Article 16): the score of an opponent who asked for a bye at the end counts that bye as a draw,
/// and a round not played counts a dummy opponent of the ranking's own score, which a forfeit
/// caps at what the match as scheduled would count, and a bye at the points of a draw in every
/// round. A phase of a competition saved before counts as it did then: every opponent and no
/// partner, and, if older still, a forfeit as a match played and a bye as no opponent.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::buchholz",
    label = "Buchholz",
    description = "the points of all opponents",
    declare_static = Self::declare_static
)]
pub struct BuchholzCalculator {
    /// The default for a phase configured now; a phase saved before keeps the way it was saved
    /// with, or that the converter of the file format gives it.
    #[serde(default)]
    #[plugin(skip)]
    unplayed_rounds: UnplayedRounds,
    #[serde(default)]
    #[plugin(skip)]
    fide_rounds: FideRounds,
}

impl BuchholzCalculator {
    /// Counts the rounds not played as FIDE's tie-break regulations do.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub fn new() -> Self {
        Self::default()
    }

    /// Counts as a phase of a competition saved with `unplayed_rounds` does.
    #[cfg(test)]
    pub(crate) fn saved_with(unplayed_rounds: UnplayedRounds) -> Self {
        Self {
            unplayed_rounds,
            ..Self::default()
        }
    }

    fn declare_static(declaration: &mut Declaration) {
        provides_metric::<Self>(declaration);
        declaration.require::<CalculatesMetric<Points>>(Phrase::new("points", "the points"));
    }
}

impl Calculator for BuchholzCalculator {
    type Metric = Buchholz;

    fn after_match(
        &mut self,
        phase_data: &DivisionData,
        r#match: &Match,
        old_metrics: &OldMetrics,
    ) -> Vec<(RankingId, Buchholz)> {
        match self.unplayed_rounds {
            UnplayedRounds::AsBefore => weighted_opponent_sum_changes::<Points, Buchholz>(
                phase_data,
                Some(r#match),
                old_metrics,
                |_| Score::ONE,
            ),
            counting => self.fide_rounds.changes(
                phase_data,
                old_metrics,
                Counted::Match(r#match),
                counting,
                Opponent::score,
            ),
        }
    }

    /// A bye counts a dummy opponent, see [`BuchholzCalculator`], and the points it is worth count
    /// for the opponents of its ranking.
    fn after_bye(
        &mut self,
        phase_data: &DivisionData,
        bye: &Bye,
        old_metrics: &OldMetrics,
    ) -> Vec<(RankingId, Buchholz)> {
        match self.unplayed_rounds {
            UnplayedRounds::AsBefore => weighted_opponent_sum_changes::<Points, Buchholz>(
                phase_data,
                None,
                old_metrics,
                |_| Score::ONE,
            ),
            counting => self.fide_rounds.changes(
                phase_data,
                old_metrics,
                Counted::Bye(bye),
                counting,
                Opponent::score,
            ),
        }
    }

    fn prepare(&mut self, calculators: &DependencyOrderedSet<dyn MetricsCalculator>) {
        self.fide_rounds.prepare(calculators);
    }
}

crate::register_calculator!(BuchholzCalculator);

#[derive(Default, Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
pub struct BuchholzOfBuchholz(pub Score);

impl Metric for BuchholzOfBuchholz {
    const LABEL: &'static str = "Buchholz of Buchholz";
    const DESCRIPTION: Option<&'static str> = Some("the Buchholz of all opponents");

    fn column() -> Option<MetricColumn> {
        Some(MetricColumn::new::<Self>("Buchholz of Buchholz"))
    }
}

crate::metric!(
    BuchholzOfBuchholz,
    id = "tournament_engine::buchholz_of_buchholz"
);

impl ToCell for BuchholzOfBuchholz {
    fn to_cell(&self) -> Cell {
        Cell::Number(self.0)
    }
}

impl AsRef<Score> for BuchholzOfBuchholz {
    fn as_ref(&self) -> &Score {
        &self.0
    }
}

impl From<Score> for BuchholzOfBuchholz {
    fn from(value: Score) -> Self {
        Self(value)
    }
}

/// Ranks by the [`BuchholzOfBuchholz`], where more is better.
#[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::more_buchholz_of_buchholz",
    label = "more Buchholz of Buchholz",
    description = "a tie break for when the Buchholz is level too, by the opponents’ opponents",
    declare_static = requires_metric::<Self>
)]
pub struct MoreBuchholzOfBuchholz;

impl RankingCriterion for MoreBuchholzOfBuchholz {
    type Metric = BuchholzOfBuchholz;

    fn compare(&self, first: &BuchholzOfBuchholz, second: &BuchholzOfBuchholz) -> Comparison {
        Comparison::greater_is_better(first.0.cmp(&second.0))
    }
}

crate::register_criterion!(MoreBuchholzOfBuchholz);

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::buchholz_of_buchholz",
    label = "Buchholz of Buchholz",
    description = "the Buchholz of all opponents",
    declare_static = Self::declare_static
)]
pub struct BuchholzOfBuchholzCalculator;

impl BuchholzOfBuchholzCalculator {
    fn declare_static(declaration: &mut Declaration) {
        provides_metric::<Self>(declaration);
        declaration.require::<CalculatesMetric<Buchholz>>(Phrase::new("buchholz", "the Buchholz"));
    }
}

impl Calculator for BuchholzOfBuchholzCalculator {
    type Metric = BuchholzOfBuchholz;

    fn after_match(
        &mut self,
        phase_data: &DivisionData,
        r#match: &Match,
        old_metrics: &OldMetrics,
    ) -> Vec<(RankingId, BuchholzOfBuchholz)> {
        weighted_opponent_sum_changes::<Buchholz, BuchholzOfBuchholz>(
            phase_data,
            Some(r#match),
            old_metrics,
            |_| Score::ONE,
        )
    }

    /// A bye has no opponent to count, but a change of the buchholz of its ranking counts for the
    /// opponents of that ranking.
    fn after_bye(
        &mut self,
        phase_data: &DivisionData,
        _: &Bye,
        old_metrics: &OldMetrics,
    ) -> Vec<(RankingId, BuchholzOfBuchholz)> {
        weighted_opponent_sum_changes::<Buchholz, BuchholzOfBuchholz>(
            phase_data,
            None,
            old_metrics,
            |_| Score::ONE,
        )
    }
}

crate::register_calculator!(BuchholzOfBuchholzCalculator);

/// The weighted points of the opponents less those of the partners, as
/// [`SonnebornBergerCalculator`] counts them, with what each round added, for a criterion leaving
/// some rounds out.
#[derive(Default, Debug, PartialEq, Eq, Clone, Serialize, Deserialize)]
pub struct SonnebornBerger(Tally);

impl SonnebornBerger {
    /// The sum of what every round added.
    pub fn total(&self) -> Score {
        self.0.total()
    }

    /// The sum leaving out the rounds against the `lowest` opponents of the fewest points and then
    /// the `highest` of the most, as FIDE's modifiers do (cut 1: one lowest, median 1: one of
    /// each); where the ranking has rounds it was not available to play, a cut of the lowest leaves
    /// out the one of them that added the least instead, unless it added less (C.07, Article 16.5).
    pub fn cut(&self, lowest: u32, highest: u32) -> Score {
        self.0.cut(lowest, highest)
    }
}

impl OfTally for SonnebornBerger {
    fn tally(&self) -> &Tally {
        &self.0
    }
}

impl From<Tally> for SonnebornBerger {
    fn from(tally: Tally) -> Self {
        Self(tally)
    }
}

impl Metric for SonnebornBerger {
    const LABEL: &'static str = "Sonneborn-Berger";
    const DESCRIPTION: Option<&'static str> =
        Some("the points of the opponents that were beaten or played to a draw");

    fn column() -> Option<MetricColumn> {
        Some(MetricColumn::new::<Self>("Sonneborn-Berger"))
    }
}

crate::metric!(SonnebornBerger, id = "tournament_engine::sonneborn_berger");

impl ToCell for SonnebornBerger {
    fn to_cell(&self) -> Cell {
        Cell::Number(self.total())
    }
}

impl AsRef<Score> for SonnebornBerger {
    fn as_ref(&self) -> &Score {
        self.0.total_ref()
    }
}

/// The total of a phase saved before FIDE's rules were followed, which knows nothing of the rounds.
impl From<Score> for SonnebornBerger {
    fn from(total: Score) -> Self {
        Self(Tally::of_total(total))
    }
}

/// Ranks by the [`SonnebornBerger`], where more is better, leaving out as many rounds as it says.
#[derive(Debug, Default, Clone, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::more_sonneborn_berger",
    label = "more Sonneborn-Berger",
    description = "a tie break favouring those who beat or drew stronger opponents",
    declare_static = requires_metric::<Self>
)]
pub struct MoreSonnebornBerger {
    #[plugin(
        label = "lowest left out",
        description = "how many rounds against the opponents with the fewest points are left \
                       out, 1 for FIDE's cut 1 and its median 1, a round not played by choice \
                       first",
        min = 0,
        max = 2,
        default = 0,
        level = expert
    )]
    lowest: u32,
    #[plugin(
        label = "highest left out",
        description = "how many rounds against the opponents with the most points are left out, 1 \
                       for FIDE's median 1",
        min = 0,
        max = 2,
        default = 0,
        level = expert
    )]
    highest: u32,
}

impl MoreSonnebornBerger {
    /// Ranks by the Sonneborn-Berger leaving out the rounds against the `lowest` opponents of the
    /// fewest points and the `highest` of the most, see [`SonnebornBerger::cut`].
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn cut(lowest: u32, highest: u32) -> Self {
        Self { lowest, highest }
    }
}

impl RankingCriterion for MoreSonnebornBerger {
    type Metric = SonnebornBerger;

    fn compare(&self, first: &SonnebornBerger, second: &SonnebornBerger) -> Comparison {
        Comparison::greater_is_better(
            first
                .cut(self.lowest, self.highest)
                .cmp(&second.cut(self.lowest, self.highest)),
        )
    }

    fn column(&self) -> Option<CriterionColumn> {
        let (lowest, highest) = (self.lowest, self.highest);
        let (header, label) = cut_phrases("Sonneborn-Berger", lowest, highest)?;
        Some(CriterionColumn::new(
            header,
            label,
            move |metric: &SonnebornBerger| Cell::Number(metric.cut(lowest, highest)),
        ))
    }
}

crate::register_criterion!(MoreSonnebornBerger);

/// Offered with the classical weights: the points of a beaten opponent count fully, those of an
/// opponent that was played to a draw count half.
///
/// Counts the rounds a ranking did not play as FIDE's tie-break regulations do (C.07 of 2026,
/// Article 16), as [`BuchholzCalculator`] does, a round not played weighted by the result its
/// points correspond to, and the opponents of a match less the partners, weighted by its result. A
/// phase of a competition saved before counts as it did then, as with [`BuchholzCalculator`].
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::sonneborn_berger",
    label = "Sonneborn-Berger",
    description = "the points of the opponents that were beaten or played to a draw",
    declare_static = Self::declare_static
)]
pub struct SonnebornBergerCalculator {
    #[plugin(
        label = "weight of a beaten opponent",
        description = "the points of that opponent are multiplied by this",
        min = 0,
        max = 1000,
        default = Score::ONE
    )]
    weight_for_win: Score,
    #[plugin(
        label = "weight of an opponent played to a draw",
        description = "the points of that opponent are multiplied by this",
        min = 0,
        max = 1000,
        default = Score::new(0.5),
        irrelevant_with = NoDraws
    )]
    weight_for_draw: Score,
    /// The default for a phase configured now; a phase saved before keeps the way it was saved
    /// with, or that the converter of the file format gives it.
    #[serde(default)]
    #[plugin(skip)]
    unplayed_rounds: UnplayedRounds,
    #[serde(default)]
    #[plugin(skip)]
    fide_rounds: FideRounds,
}

impl SonnebornBergerCalculator {
    /// Counts the points of every beaten opponent with `weight_for_win` and the points of every
    /// opponent that was played to a draw with `weight_for_draw`, the points of an opponent that
    /// won are never counted.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn new(weight_for_win: Score, weight_for_draw: Score) -> Self {
        Self {
            weight_for_win,
            weight_for_draw,
            unplayed_rounds: UnplayedRounds::FideLessPartners,
            fide_rounds: FideRounds::new(),
        }
    }

    /// Counts as a phase of a competition saved with `unplayed_rounds` does.
    #[cfg(test)]
    pub(crate) const fn saved_with(mut self, unplayed_rounds: UnplayedRounds) -> Self {
        self.unplayed_rounds = unplayed_rounds;
        self
    }

    fn declare_static(declaration: &mut Declaration) {
        provides_metric::<Self>(declaration);
        declaration.require::<CalculatesMetric<Points>>(Phrase::new("points", "the points"));
    }

    /// What a round against `opponent` adds: its score, weighted by the result against it.
    fn value(&self, opponent: Opponent) -> Score {
        self.weight(opponent.result()) * opponent.score()
    }

    fn weight(&self, result: ResultOfTeam) -> Score {
        match result {
            ResultOfTeam::Win => self.weight_for_win,
            ResultOfTeam::Draw => self.weight_for_draw,
            ResultOfTeam::Loss => Score::ZERO,
        }
    }
}

impl Calculator for SonnebornBergerCalculator {
    type Metric = SonnebornBerger;

    fn after_match(
        &mut self,
        phase_data: &DivisionData,
        r#match: &Match,
        old_metrics: &OldMetrics,
    ) -> Vec<(RankingId, SonnebornBerger)> {
        match self.unplayed_rounds {
            UnplayedRounds::AsBefore => weighted_opponent_sum_changes::<Points, SonnebornBerger>(
                phase_data,
                Some(r#match),
                old_metrics,
                |result| self.weight(result),
            ),
            counting => {
                let weights = *self;
                self.fide_rounds.changes(
                    phase_data,
                    old_metrics,
                    Counted::Match(r#match),
                    counting,
                    |opponent| weights.value(opponent),
                )
            }
        }
    }

    /// A bye counts a dummy opponent, weighted by the result its points correspond to, see
    /// [`SonnebornBergerCalculator`], and the points it is worth count for the opponents that beat
    /// its ranking or played it to a draw.
    fn after_bye(
        &mut self,
        phase_data: &DivisionData,
        bye: &Bye,
        old_metrics: &OldMetrics,
    ) -> Vec<(RankingId, SonnebornBerger)> {
        match self.unplayed_rounds {
            UnplayedRounds::AsBefore => weighted_opponent_sum_changes::<Points, SonnebornBerger>(
                phase_data,
                None,
                old_metrics,
                |result| self.weight(result),
            ),
            counting => {
                let weights = *self;
                self.fide_rounds.changes(
                    phase_data,
                    old_metrics,
                    Counted::Bye(bye),
                    counting,
                    |opponent| weights.value(opponent),
                )
            }
        }
    }

    fn prepare(&mut self, calculators: &DependencyOrderedSet<dyn MetricsCalculator>) {
        self.fide_rounds.prepare(calculators);
    }
}

crate::register_calculator!(SonnebornBergerCalculator);

/// The result of `match`, a match a ranking played.
fn played(r#match: &Match) -> MatchResult {
    r#match.result().expect("a played match is finished")
}

/// The updates of the metric `B`, which sums the metric `M` of all opponents of a ranking, each
/// multiplied by the `weight` of the result the ranking achieved against that opponent, after the
/// result of `match` was reported, or, without a match, after a bye was scheduled.
fn weighted_opponent_sum_changes<M, B>(
    phase_data: &DivisionData,
    r#match: Option<&Match>,
    old_metrics: &OldMetrics,
    weight: impl Fn(ResultOfTeam) -> Score,
) -> Vec<(RankingId, B)>
where
    M: TypeMapValue + AsRef<Score>,
    B: TypeMapValue + AsRef<Score> + From<Score>,
{
    let mut changes: Map<_, Score> = Map::default();
    for (r_id, old_metric) in old_metrics.of::<M>() {
        let ranking = &phase_data.rankings()[&r_id];
        let new_metric = ranking.metric::<M>().unwrap();
        let m_diff = *new_metric.as_ref() - *old_metric.as_ref();
        if !m_diff.is_zero() {
            // `B` of all opponents of this ranking change, according to their result against it
            for match_id in ranking.played_matches() {
                if r#match.is_some_and(|r#match| match_id == &r#match.id()) {
                    // we don't consider the newly reported match here as we will account for it
                    // later separately
                    continue;
                }
                let match_of_r = &phase_data.matches()[match_id];
                let opponent_team = match_of_r.team_of(&r_id).unwrap().opponent();
                let opponent_weight = weight(played(match_of_r).for_team(opponent_team));
                if !opponent_weight.is_zero() {
                    let change = opponent_weight * m_diff;
                    for opponent in match_of_r.rankings_of(opponent_team) {
                        *changes.entry(*opponent).or_default() += change;
                    }
                }
            }
        }
    }
    // now also account for the new match
    for (r#match, team) in r#match
        .into_iter()
        .flat_map(|r#match| [(r#match, Team::A), (r#match, Team::B)])
    {
        let team_weight = weight(played(r#match).for_team(team));
        if team_weight.is_zero() {
            continue;
        }
        // add metric `M` of the opponent team, weighted, to `B` of team
        let m_sum: Score = r#match
            .rankings_of(team.opponent())
            .iter()
            .map(|r_id| *phase_data.rankings()[r_id].metric::<M>().unwrap().as_ref())
            .sum();
        let change = team_weight * m_sum;
        for r_id in r#match.rankings_of(team) {
            *changes.entry(*r_id).or_default() += change;
        }
    }
    changes
        .into_iter()
        .map(|(r_id, change)| {
            let old_b = *phase_data.rankings()[&r_id].metric::<B>().unwrap().as_ref();
            (r_id, B::from(old_b + change))
        })
        .collect()
}

#[cfg(test)]
mod tests;
