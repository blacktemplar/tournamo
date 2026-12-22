//! FIDE's average of opponents' Buchholz (C.07 of 2026, Article 8.2).

use std::{cmp::Reverse, num::NonZeroU32};

use plugin_factory::{Phrase, Plugin, compatibility::Declaration};
use serde::{Deserialize, Serialize};

use super::{Cell, buchholz::Buchholz};
use crate::{
    entities::{DivisionData, Ranking},
    plugins::{
        facts::CalculatesMetric,
        ranker::{CriterionColumn, RankingScope, SliceRanker},
    },
    score::Score,
};

/// Ranks by the average [`Buchholz`] of the opponents a ranking played, forfeits left out, where
/// a higher one is better, as FIDE's average of opponents' Buchholz; a ranking that played
/// nobody ranks last. Rankings of different divisions stay tied.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::higher_average_buchholz_of_opponents",
    label = "higher average Buchholz of opponents",
    description = "a tie break favouring those who met opponents who met stronger opponents",
    declare_static = Self::declare_static
)]
pub struct HigherAverageBuchholzOfOpponents;

impl HigherAverageBuchholzOfOpponents {
    fn declare_static(declaration: &mut Declaration) {
        declaration.require::<CalculatesMetric<Buchholz>>(Phrase::new(
            "ranked-metric",
            "the metric it ranks by",
        ));
    }

    /// The average Buchholz of the opponents `ranking`, a ranking of `data`, played, or `None`
    /// if it played nobody.
    fn of(ranking: &Ranking, data: &DivisionData) -> Option<Score> {
        let mut sum = Score::ZERO;
        let mut opponents = 0_u32;
        for r#match in ranking
            .played_matches()
            .iter()
            .map(|id| &data.matches()[id])
            .filter(|r#match| r#match.was_played())
        {
            let Some(team) = r#match.team_of(&ranking.id()) else {
                continue;
            };
            for opponent in r#match.rankings_of(team.opponent()) {
                sum += data.rankings()[opponent]
                    .metric::<Buchholz>()
                    .expect("the phase calculates the Buchholz")
                    .total();
                opponents += 1;
            }
        }
        (opponents > 0).then(|| Score::new(sum.get() / f64::from(opponents)))
    }
}

#[plugin_factory::register]
impl SliceRanker for HigherAverageBuchholzOfOpponents {
    fn rank(&self, scope: RankingScope<'_>, slice: &mut [(&Ranking, NonZeroU32)]) {
        let RankingScope::Division(data) = scope else {
            return;
        };
        let Some(&(_, start)) = slice.first() else {
            return;
        };
        // stable, so that rankings still tied stay in the order they came in
        slice.sort_by_cached_key(|(ranking, _)| Reverse(Self::of(ranking, data)));
        let mut previous = None;
        for index in 0..slice.len() {
            let average = Self::of(slice[index].0, data);
            slice[index].1 = if index > 0 && previous == Some(average) {
                slice[index - 1].1
            } else {
                start.saturating_add(u32::try_from(index).expect("an index fits a u32"))
            };
            previous = Some(average);
        }
    }

    fn column(&self) -> Option<CriterionColumn> {
        Some(CriterionColumn::of_division::<Buchholz>(
            Phrase::new("average", "opponents' Buchholz"),
            Phrase::new("average-label", "average Buchholz of the opponents played"),
            |ranking, data| {
                ranking.metric::<Buchholz>()?;
                Self::of(ranking, data).map(Cell::average)
            },
        ))
    }
}
