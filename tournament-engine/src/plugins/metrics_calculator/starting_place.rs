//! FIDE's tournament pairing number (C.07 of 2026, Article 7.8): the place a ranking started its
//! division in.

use std::num::NonZeroU32;

use plugin_factory::Plugin;
use serde::{Deserialize, Serialize};

use crate::{
    entities::Ranking,
    plugins::ranker::{RankingScope, SliceRanker},
};

/// Ranks by the place a ranking started its division in ([`Ranking::initial_unique_rank`]), the
/// order its format seeds by, where the earlier place is better unless `reversed`: a last tie
/// break that never leaves a tie in a division, as FIDE's tournament pairing number. Rankings of
/// different divisions stay tied.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::earlier_starting_place",
    label = "earlier starting place",
    description = "a last tie break by the order of the start, the order the phase was seeded in"
)]
pub struct EarlierStartingPlace {
    #[plugin(
        label = "reversed",
        description = "whether the later starting place ranks higher instead",
        default = false,
        level = expert
    )]
    reversed: bool,
}

impl EarlierStartingPlace {
    /// Ranks by the earlier starting place, or by the later one if `reversed`.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn new(reversed: bool) -> Self {
        Self { reversed }
    }
}

#[plugin_factory::register]
impl SliceRanker for EarlierStartingPlace {
    fn rank(&self, scope: RankingScope<'_>, slice: &mut [(&Ranking, NonZeroU32)]) {
        let RankingScope::Division(_) = scope else {
            return;
        };
        let Some(&(_, start)) = slice.first() else {
            return;
        };
        if self.reversed {
            slice.sort_by_key(|(ranking, _)| std::cmp::Reverse(ranking.initial_unique_rank()));
        } else {
            slice.sort_by_key(|(ranking, _)| ranking.initial_unique_rank());
        }
        for (index, (_, rank)) in slice.iter_mut().enumerate() {
            *rank = start.saturating_add(u32::try_from(index).expect("an index fits a u32"));
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::{entities::DivisionBuilder, plugins::metrics_calculator::test_utils};

    /// The rank of each player, by its starting place, in a division of four ranked by `ranker`
    /// alone.
    fn ranks(ranker: EarlierStartingPlace) -> Vec<u32> {
        let division = test_utils::phase_with(
            DivisionBuilder::new().add_players(4).add_ranking(ranker),
            vec![],
        );
        (0..4)
            .map(|index| {
                let id = test_utils::ranking_id(&division, index);
                division
                    .standings()
                    .iter()
                    .find(|standing| standing.ranking().id() == id)
                    .unwrap()
                    .rank()
                    .get()
            })
            .collect()
    }

    #[test]
    fn the_earlier_starting_place_ranks_higher_unless_reversed() {
        assert_eq!(ranks(EarlierStartingPlace::default()), [1, 2, 3, 4]);
        assert_eq!(ranks(EarlierStartingPlace { reversed: true }), [4, 3, 2, 1]);
    }
}
