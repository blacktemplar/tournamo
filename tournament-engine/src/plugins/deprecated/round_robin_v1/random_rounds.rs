//! The first version of the random rounds, see [`RandomRoundsV1`]. A frozen copy: never changed, so
//! that what was saved with it keeps replaying as it was played.

mod late;

use std::num::NonZeroU32;

use plugin_factory::{Plugin, config::PluginConfig, register};
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};

use super::{circle::Circle, full_rounds};
use crate::{
    entities::{DivisionData, DivisionView, Match, RankingId, details::Part},
    plugins::{
        match_format::MatchFormat,
        metrics_calculator::{
            buchholz::{
                BuchholzCalculator, BuchholzOfBuchholzCalculator, MoreBuchholz,
                MoreBuchholzOfBuchholz, MoreSonnebornBerger, SonnebornBergerCalculator,
            },
            points::{MorePoints, PointsCalculator},
            wins_draws_losses::WinsDrawsLossesCalculator,
        },
        phase_format::{Length, PhaseFormat, PhaseSuggestions, Replan, Schedule},
    },
    transitions::AddedMatch,
};

/// The first version of [`RandomRounds`], which competitions saved with it keep playing. It plays
/// rounds of the circle method drawn by lot, with the sides that gives them, so some are on one
/// side far more often than on the other, a ranking joining late on side B throughout.
///
/// [`RandomRounds`]: crate::plugins::phase_format::RandomRounds
#[derive(Debug, Clone, Deserialize, Serialize, Plugin)]
#[plugin(
    id = "tournament_engine::random_rounds",
    label = "random rounds",
    description = "for many entrants and little time: some rounds of a round robin, chosen at \
                   random, so that nobody meets anyone twice",
    declare_static = super::provide_no_absence_byes
)]
pub struct RandomRoundsV1 {
    #[plugin(
        label = "rounds",
        level = basic,
        description = "a full round robin is scheduled if that is shorter",
        min = 1,
        default = 5
    )]
    rounds: u32,
}

#[register]
impl PhaseFormat for RandomRoundsV1 {
    /// Every round is drawn by lot, whatever order the entrants start in.
    fn reads_seeding(&self) -> bool {
        false
    }

    /// Every round is scheduled at the start, whatever the results.
    fn accepts_correction(&self, _: &DivisionData, _: &Match, _: &Part) -> bool {
        true
    }

    /// Ranked by points, then Buchholz, Sonneborn-Berger and Buchholz of Buchholz, and showing the
    /// wins, draws and losses as well.
    fn suggestions(&self, _: &dyn MatchFormat) -> PhaseSuggestions {
        PhaseSuggestions {
            ranking: vec![
                PluginConfig::of::<MorePoints>(),
                PluginConfig::of::<MoreBuchholz>(),
                PluginConfig::of::<MoreSonnebornBerger>(),
                PluginConfig::of::<MoreBuchholzOfBuchholz>(),
            ],
            metrics: vec![
                PluginConfig::of::<WinsDrawsLossesCalculator>(),
                PluginConfig::of::<PointsCalculator>(),
                PluginConfig::of::<BuchholzCalculator>(),
                PluginConfig::of::<SonnebornBergerCalculator>(),
                PluginConfig::of::<BuchholzOfBuchholzCalculator>(),
            ],
            across: PhaseSuggestions::across_by_points(),
            ..PhaseSuggestions::default()
        }
    }

    fn create_new_matches(&mut self, phase: &DivisionView<'_>) -> Schedule {
        let phase_data = phase.data();
        // all rounds are scheduled at once, and nothing for fewer than two
        if phase_data.has_schedule() || phase_data.rankings().len() < 2 {
            return Schedule::default();
        }
        let circle = Circle::new(phase_data);
        // every rotation in an order drawn whatever the number of rounds, the first ones taken, so
        // that more rounds keep those drawn for fewer, e.g. when the phase is changed after the
        // start
        let mut rotations: Vec<_> = (0..circle.rotations()).collect();
        rotations.shuffle(&mut phase_data.rng());
        rotations.truncate(self.rounds as usize);
        let mut schedule = Schedule::default();
        for (rotation, round) in rotations.into_iter().zip(NonZeroU32::MIN..) {
            circle.schedule_round(rotation, round, &mut schedule);
        }
        schedule
    }

    fn length(&self, teams: usize) -> Option<Length> {
        let rounds = full_rounds(teams).min(self.rounds as usize);
        Some(Length::exactly(rounds, rounds * (teams / 2)))
    }

    /// The last one drawn at the start: a ranking joining late adds none.
    fn last_round(&self, phase: &DivisionData) -> Option<NonZeroU32> {
        phase.paired_rounds().max()
    }

    /// Matches of one ranking against another: every round is drawn at the start.
    fn accepts_changed_matches(&self, _: &DivisionData, added: &[AddedMatch]) -> bool {
        added.iter().all(|added| added.has_sides_of(1))
    }

    fn accepts_double_forfeits(&self) -> bool {
        true
    }

    fn accepts_late_entrants(&self) -> bool {
        true
    }

    /// Fitted into the rounds there are, however many those are: playing the ranking with the
    /// bye of a round, else, in a round not under way (see [`RoundRobinV1`]), a ranking whose match
    /// there is split by lot, its opponent getting a bye, so that nobody meets anyone twice and
    /// nobody has two byes. It has a bye in a planned round where nothing fits, and misses a round
    /// under way where it plays nobody.
    ///
    /// [`RoundRobinV1`]: super::RoundRobinV1
    fn take_late_entrant(&mut self, phase: &DivisionView<'_>, ranking: RankingId) -> Replan {
        late::take(phase.data(), ranking)
    }
}

#[cfg(test)]
mod tests {
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::{
        EntrantId,
        entities::{Division, DivisionBuilder},
        plugins::phase_format::round_robin::sides::test_util::sides_of,
        uuid::Uuid,
    };

    fn scheduled(format: impl PhaseFormat) -> Division {
        let mut division = DivisionBuilder::new()
            .format(format)
            .add_players(12)
            .build();
        division.create_new_matches();
        division
    }

    /// Its saved tag, the plugin's id alone.
    #[test]
    fn it_is_serialized_under_the_plugins_id() {
        let format: Box<dyn PhaseFormat> = Box::new(RandomRoundsV1 { rounds: 5 });

        assert_eq!(
            serde_json::to_value(format).unwrap(),
            serde_json::json!({ "type": "tournament_engine::random_rounds", "value": { "rounds": 5 } })
        );
    }

    #[test]
    fn the_last_seed_has_side_b_throughout() {
        let division = scheduled(RandomRoundsV1 { rounds: 5 });

        let last_seed = *division.data().rankings().keys().last().unwrap();
        assert_eq!(sides_of(division.data(), last_seed), [false; 5]);
    }

    #[test]
    fn a_newcomer_has_side_b_throughout() {
        let mut division = scheduled(RandomRoundsV1 { rounds: 5 });

        let newcomer = division.join_late(EntrantId::new(Uuid::from_u128(100)));

        assert!(!sides_of(division.data(), newcomer).contains(&true));
    }
}
