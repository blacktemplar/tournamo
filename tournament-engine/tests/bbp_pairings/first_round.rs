//! A partial engine of the Dutch system, the first round alone.

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};
use tournament_engine::{
    Bye, DivisionView, NewMatch,
    plugin_factory::{Plugin, PluginType},
    plugins::phase_format::{PhaseFormat, Schedule},
};
use vec1::vec1;

/// The first round of the Dutch system, and no other: the rankings by their initial unique ranks,
/// the last of an odd number with the bye, the top half playing the bottom half in order, the top
/// ranking of each odd-numbered board on side A (white) if `top_white`, else on side B, and the
/// other way round on the even-numbered boards.
#[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
#[plugin(id = "test::first_round", label = "first round of the Dutch system")]
pub struct FirstRound {
    #[plugin(label = "the top player plays white")]
    top_white: bool,
}

impl FirstRound {
    pub fn new(top_white: bool) -> Self {
        Self { top_white }
    }
}

// not in the catalog, as GivenRounds
#[typetag::serde(name = <FirstRound as PluginType>::ID)]
impl PhaseFormat for FirstRound {
    fn create_new_matches(&mut self, phase: &DivisionView<'_>) -> Schedule {
        let data = phase.data();
        if data.has_schedule() {
            return Schedule::default();
        }
        let round = NonZeroU32::MIN;
        // the rankings are ordered by their initial unique ranks
        let mut rankings: Vec<_> = data.rankings().keys().copied().collect();
        let mut schedule = Schedule::default();
        if rankings.len() % 2 == 1 {
            let last = rankings.pop().expect("an odd number");
            schedule.byes.push(Bye::new(last, round));
        }
        let (top, bottom) = rankings.split_at(rankings.len() / 2);
        for (board, (&top, &bottom)) in top.iter().zip(bottom).enumerate() {
            let (white, black) = if (board % 2 == 0) == self.top_white {
                (top, bottom)
            } else {
                (bottom, top)
            };
            schedule
                .matches
                .push(NewMatch::new(vec1![white], vec1![black], round));
        }
        schedule
    }
}
