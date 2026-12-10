use std::{cmp::Ordering, fmt::Debug, num::NonZeroU32};

use dyn_clone::DynClone;
use itertools::Itertools;
use plugin_factory::{Phrase, Plugin, axis, compatibility::Declaration};

use crate::{
    entities::{DivisionData, Ranking},
    plugins::{
        facts::CalculatesMetric,
        metrics_calculator::{Cell, Metric, MetricEntry},
    },
    type_map::TypeMapValue,
};

/// Ranks rankings by slice rankers in order, each one breaking the ties of the ones before it:
/// those of a division by its ranking, or those of parallel divisions by the ranking across them.
#[derive(Debug, Clone, Copy)]
pub struct HierarchicalRanker<'a>(&'a [Box<dyn SliceRanker>]);

impl<'a> HierarchicalRanker<'a> {
    /// A ranker applying `slice_rankers` in order. Without any slice ranker, all rankings are tied.
    pub fn new(slice_rankers: &'a [Box<dyn SliceRanker>]) -> Self {
        Self(slice_rankers)
    }

    /// Every ranking of `data` with its rank, ordered by rank.
    ///
    /// The ranks satisfy the following invariant: ordered by rank, the first ranking has rank 1 and
    /// every following one has either the rank of its predecessor or rank `index + 1`. Equal ranks
    /// are therefore ties, and the rank after a tie skips the tied ranks.
    ///
    /// Rankings that have withdrawn (see [`DivisionData::withdrawals`]) rank after all the others,
    /// by the slice rankers among themselves.
    pub(crate) fn rank<'d>(&self, data: &'d DivisionData) -> Vec<(&'d Ranking, NonZeroU32)> {
        let scope = RankingScope::Division(data);
        let mut ranked: Vec<(&Ranking, NonZeroU32)> = data
            .rankings()
            .values()
            .map(|ranking| (ranking, NonZeroU32::MIN))
            .collect();
        if data.withdrawals().is_empty() {
            self.rank_tied(scope, &mut ranked);
            return ranked;
        }
        let (mut ranked, withdrawn): (Vec<_>, Vec<_>) = ranked
            .into_iter()
            .partition(|(ranking, _)| !data.is_withdrawn(ranking.id()));
        self.rank_tied(scope, &mut ranked);
        let after = NonZeroU32::MIN.saturating_add(ranked.len() as u32);
        let mut withdrawn: Vec<_> = withdrawn
            .into_iter()
            .map(|(ranking, _)| (ranking, after))
            .collect();
        self.rank_tied(scope, &mut withdrawn);
        ranked.extend(withdrawn);
        ranked
    }

    /// Reorders `slice`, whose rankings all come in with the same rank `r`, by the slice rankers
    /// in order and assigns the new ranks, as [`SliceRanker::rank`] does, each slice ranker
    /// seeing `scope`.
    pub(crate) fn rank_tied(&self, scope: RankingScope<'_>, slice: &mut [(&Ranking, NonZeroU32)]) {
        let mut slices = vec![slice];
        for slice_ranker in self.0 {
            slices = slices
                .drain(..)
                .flat_map(|slice| {
                    slice_ranker.rank(scope, slice);
                    slice
                        .chunk_by_mut(|(_, r1), (_, r2)| r1 == r2)
                        .filter(|s| s.len() > 1)
                })
                .collect();
            if slices.is_empty() {
                break;
            }
        }
    }
}

/// What a [`SliceRanker`] ranks rankings within.
#[derive(Debug, Clone, Copy)]
pub enum RankingScope<'a> {
    /// The rankings of one division, which holds them with their matches and byes.
    Division(&'a DivisionData),
    /// Rankings of different parallel divisions of a phase that share their rank in their
    /// divisions, see [`Phase::standings`](crate::Phase::standings). A slice ranker comparing
    /// rankings by what they did against each other leaves them tied.
    AcrossDivisions,
}

/// Ranks rankings that are tied so far, as one step of a [`HierarchicalRanker`].
///
/// A slice ranker sorting by a single metric is best written as a [`RankingCriterion`]. It ranks
/// whenever the standings of its phase are read, by what the phase holds, so it keeps no state.
#[axis]
pub trait SliceRanker: Plugin + DynClone {
    /// Reorders `slice` by the new ranks and assigns them.
    ///
    /// All rankings of `slice` come in with the same rank `r`. Afterwards, ordered as the slice
    /// is, the first ranking must have rank `r` and every following one either the rank of its
    /// predecessor or rank `r + index`.
    fn rank(&self, scope: RankingScope<'_>, slice: &mut [(&Ranking, NonZeroU32)]);

    /// The column of its own the tables of standings show for it, where what it ranks by is not
    /// what the column of its metric shows, e.g. a Buchholz leaving out the lowest value; `None`
    /// by default.
    fn column(&self) -> Option<CriterionColumn> {
        None
    }
}

dyn_clone::clone_trait_object!(SliceRanker);

/// A [`SliceRanker`] sorting by a single metric.
///
/// A criterion requires its [`Metric`](Self::Metric) by declaring [`requires_metric`] as its static
/// declaration, and registers as a [`SliceRanker`] ranking by [`rank_by`] with
/// [`register_criterion!`](crate::register_criterion). A criterion should say in its name which
/// way round it sorts, e.g. "more points".
///
/// # Examples
/// ```
/// use plugin_factory::Plugin;
/// use serde::{Deserialize, Serialize};
/// use tournament_engine::{
///     plugins::{
///         metrics_calculator::Points,
///         ranker::{Comparison, RankingCriterion, requires_metric},
///     },
///     register_criterion,
/// };
///
/// /// Ranks by the points, where fewer points are better.
/// #[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
/// #[plugin(
///     id = "my_crate::fewer_points",
///     label = "fewer points",
///     description = "for games in which points count against, e.g. golf",
///     declare_static = requires_metric::<Self>
/// )]
/// struct FewerPoints;
///
/// impl RankingCriterion for FewerPoints {
///     type Metric = Points;
///
///     fn compare(&self, first: &Points, second: &Points) -> Comparison {
///         Comparison::less_is_better(first.total().cmp(&second.total()))
///     }
/// }
///
/// register_criterion!(FewerPoints);
/// ```
pub trait RankingCriterion: Debug + Clone {
    /// The metric this criterion sorts by.
    type Metric: TypeMapValue;

    /// How a ranking whose metric is `first` compares to one whose metric is `second`.
    fn compare(&self, first: &Self::Metric, second: &Self::Metric) -> Comparison;

    /// See [`SliceRanker::column`].
    fn column(&self) -> Option<CriterionColumn> {
        None
    }
}

/// The column of a criterion of its own, see [`SliceRanker::column`]: the value it ranks by,
/// derived from its metric's, with a header and a label, phrases its plugin's texts translate.
pub struct CriterionColumn {
    metric: MetricEntry,
    header: Phrase,
    label: Phrase,
    cell: Box<CellOf>,
}

/// What makes the cell of a ranking of a [`CriterionColumn`].
type CellOf = dyn Fn(&Ranking, &DivisionData) -> Option<Cell>;

impl CriterionColumn {
    /// The column headed `header`, named `label` in full, showing what `cell` makes of a
    /// ranking's metric `M`.
    pub fn new<M: Metric>(
        header: Phrase,
        label: Phrase,
        cell: impl Fn(&M) -> Cell + 'static,
    ) -> Self {
        Self {
            metric: MetricEntry::of::<M>(),
            header,
            label,
            cell: Box::new(move |ranking, _| ranking.metric::<M>().map(&cell)),
        }
    }

    /// The column headed `header`, named `label` in full, of the metric `M`, showing what `cell`
    /// makes of a ranking of a division, for a value that the ranking's metric alone does not
    /// give, e.g. one depending on its opponents.
    pub fn of_division<M: Metric>(
        header: Phrase,
        label: Phrase,
        cell: impl Fn(&Ranking, &DivisionData) -> Option<Cell> + 'static,
    ) -> Self {
        Self {
            metric: MetricEntry::of::<M>(),
            header,
            label,
            cell: Box::new(cell),
        }
    }

    /// The metric the criterion ranks by.
    pub fn metric(&self) -> MetricEntry {
        self.metric
    }

    pub fn header(&self) -> &Phrase {
        &self.header
    }

    pub fn label(&self) -> &Phrase {
        &self.label
    }

    /// The cell of `ranking`, a ranking of `data`, or `None` if `ranking` has no such metric.
    pub fn cell(&self, ranking: &Ranking, data: &DivisionData) -> Option<Cell> {
        (self.cell)(ranking, data)
    }
}

impl Debug for CriterionColumn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CriterionColumn")
            .field("metric", &self.metric)
            .field("header", &self.header)
            .field("label", &self.label)
            .finish_non_exhaustive()
    }
}

/// Registers the [`RankingCriterion`] `$criterion` as a [`SliceRanker`] that ranks with
/// [`rank_by`], as [`plugin_factory::register`] registers a plugin; the crate calling it has to
/// depend on `plugin_factory` and `typetag`. See [`RankingCriterion`] for an example.
#[macro_export]
macro_rules! register_criterion {
    ($criterion:ty) => {
        #[::plugin_factory::register]
        impl $crate::plugins::ranker::SliceRanker for $criterion {
            fn rank(
                &self,
                _: $crate::plugins::ranker::RankingScope<'_>,
                slice: &mut [(&$crate::Ranking, ::std::num::NonZeroU32)],
            ) {
                $crate::plugins::ranker::rank_by(self, slice);
            }

            fn column(&self) -> Option<$crate::plugins::ranker::CriterionColumn> {
                $crate::plugins::ranker::RankingCriterion::column(self)
            }
        }
    };
}

/// Declares that the criterion `C` requires the [`CalculatesMetric`] of its metric, which is what
/// [`rank_by`] reads. Given to the derive of a criterion as
/// `declare_static = requires_metric::<Self>`.
pub fn requires_metric<C: RankingCriterion>(declaration: &mut Declaration) {
    declaration.require::<CalculatesMetric<C::Metric>>(Phrase::new(
        "ranked-metric",
        "the metric it ranks by",
    ));
}

/// Reorders `slice` by `criterion` and assigns the new ranks, as [`SliceRanker::rank`] requires.
/// Rankings that `criterion` finds equal stay tied, in the order they came in.
///
/// # Panics
/// Panics if a ranking of `slice` does not hold the metric of `criterion`, i.e. if the phase does
/// not calculate it.
pub fn rank_by<C: RankingCriterion>(criterion: &C, slice: &mut [(&Ranking, NonZeroU32)]) {
    let Some(&(_, start_rank)) = slice.first() else {
        return;
    };
    // This runs whenever standings are read, so every value is looked up once here rather than on
    // every comparison of the sort below.
    let mut sorted = slice
        .iter()
        .map(|&(ranking, _)| {
            let metric = ranking
                .metric::<C::Metric>()
                .expect("the phase calculates the metric of every criterion");
            (ranking, metric)
        })
        .collect_vec();
    sorted.sort_by(|(_, first), (_, second)| {
        criterion.compare(first, second).to_ordering_for_sorting()
    });

    let mut rank = start_rank;
    for (index, &(ranking, metric)) in sorted.iter().enumerate() {
        if index > 0 && criterion.compare(sorted[index - 1].1, metric) != Comparison::Equal {
            rank = start_rank.saturating_add(index as u32);
        }
        slice[index] = (ranking, rank);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparison {
    Better,
    Worse,
    Equal,
}

impl Comparison {
    pub fn to_ordering_for_sorting(self) -> Ordering {
        match self {
            Comparison::Better => Ordering::Less,
            Comparison::Worse => Ordering::Greater,
            Comparison::Equal => Ordering::Equal,
        }
    }

    pub fn less_is_better(ord: Ordering) -> Self {
        match ord {
            Ordering::Less => Comparison::Better,
            Ordering::Greater => Comparison::Worse,
            Ordering::Equal => Comparison::Equal,
        }
    }

    pub fn greater_is_better(ord: Ordering) -> Self {
        match ord {
            Ordering::Greater => Comparison::Better,
            Ordering::Less => Comparison::Worse,
            Ordering::Equal => Comparison::Equal,
        }
    }

    /// Compares two optional values where `None` is better than any value, and of two values the
    /// greater one is better, e.g. for a round that is `None` while it has not happened yet.
    pub fn none_or_greater_is_better<T: Ord>(first: Option<T>, second: Option<T>) -> Self {
        Self::greater_is_better(
            first
                .is_none()
                .cmp(&second.is_none())
                .then_with(|| first.cmp(&second)),
        )
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;
    use vec1::vec1;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::{
        entities::EntrantId,
        plugins::metrics_calculator::points::{MorePoints, Points},
    };

    /// The `index`th of a list of rankings, holding `points` if given.
    fn ranking(index: u128, points: Option<u32>) -> Ranking {
        let ranking = Ranking::new(
            vec1![EntrantId::new(Uuid::from_u128(index))],
            NonZeroU32::new(index as u32 + 1).unwrap(),
            NonZeroU32::new(index as u32 + 1).unwrap(),
        );
        match points {
            Some(points) => ranking.with_metric(Points::new(points.into(), crate::Score::ZERO)),
            None => ranking,
        }
    }

    fn rank(rank: u32) -> NonZeroU32 {
        NonZeroU32::new(rank).unwrap()
    }

    #[test]
    fn rank_by_sorts_the_slice_and_ranks_from_the_rank_it_came_in_with() {
        let rankings: Vec<_> = (0..)
            .zip([1, 3, 1, 2])
            .map(|(index, points)| ranking(index, Some(points)))
            .collect();
        let mut slice: Vec<_> = rankings.iter().map(|ranking| (ranking, rank(5))).collect();

        rank_by(&MorePoints, &mut slice);

        let ranked: Vec<_> = slice
            .iter()
            .map(|(ranking, rank)| (ranking.id(), rank.get()))
            .collect();
        assert_eq!(
            ranked,
            [
                (rankings[1].id(), 5),
                (rankings[3].id(), 6),
                // the tie keeps the order the rankings came in, and the rank after it would skip
                // the tied ranks
                (rankings[0].id(), 7),
                (rankings[2].id(), 7),
            ]
        );
    }

    #[test]
    fn none_is_better_than_any_value_and_the_greater_value_is_better() {
        let compare = Comparison::none_or_greater_is_better;
        assert_eq!(compare(None, Some(3)), Comparison::Better);
        assert_eq!(compare(Some(3), None), Comparison::Worse);
        assert_eq!(compare(Some(3), Some(2)), Comparison::Better);
        assert_eq!(compare(Some(2), Some(3)), Comparison::Worse);
        assert_eq!(compare(Some(2), Some(2)), Comparison::Equal);
        assert_eq!(compare(None::<u32>, None), Comparison::Equal);
    }

    #[test]
    #[should_panic(expected = "the phase calculates the metric of every criterion")]
    fn rank_by_panics_if_a_ranking_lacks_the_metric() {
        let rankings = [ranking(0, Some(1)), ranking(1, None)];
        let mut slice: Vec<_> = rankings.iter().map(|ranking| (ranking, rank(1))).collect();

        rank_by(&MorePoints, &mut slice);
    }
}
