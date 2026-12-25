//! The first version of the round robin, see [`RoundRobinV1`]. A frozen copy: never changed, so
//! that what was saved with it keeps replaying as it was played. The first version of the
//! random rounds, [`RandomRoundsV1`](random_rounds::RandomRoundsV1), is built on it as the latest
//! is on the latest round robin.

mod circle;
mod late;
pub mod random_rounds;

use std::num::NonZeroU32;

use circle::Circle;
use plugin_factory::{Plugin, compatibility::Declaration, config::PluginConfig, register};
use serde::{Deserialize, Serialize};

use crate::{
    entities::{DivisionData, DivisionView, Match, RankingId, details::Part},
    plugins::{
        facts::NoAbsenceByes,
        match_format::MatchFormat,
        metrics_calculator::{
            buchholz::{MoreSonnebornBerger, SonnebornBergerCalculator},
            points::{MorePoints, PointsCalculator},
            wins_draws_losses::WinsDrawsLossesCalculator,
        },
        phase_format::{Length, PhaseFormat, PhaseSuggestions, Replan, Schedule},
    },
    transitions::AddedMatch,
};

/// Provides [`NoAbsenceByes`], for a format scheduling every round when the phase starts.
fn provide_no_absence_byes(declaration: &mut Declaration) {
    declaration.provide(NoAbsenceByes);
}

/// The rounds in which each of `teams` teams, at least one, meets every other once: with an odd
/// number, each has a bye in one of them.
const fn full_rounds(teams: usize) -> usize {
    teams.next_multiple_of(2) - 1
}

/// The first version of [`RoundRobin`], which competitions saved with it keep playing. It plays
/// the rounds of the circle method in their order, so the top two seeds meet about halfway, and
/// with an even number of rankings the last seed is on side B throughout, as is a ranking joining
/// late.
///
/// [`RoundRobin`]: crate::plugins::phase_format::RoundRobin
#[derive(Debug, Clone, Deserialize, Serialize, Plugin)]
#[plugin(
    id = "tournament_engine::round_robin",
    label = "round robin",
    description = "everyone plays everyone",
    declare_static = provide_no_absence_byes
)]
pub struct RoundRobinV1;

#[register]
impl PhaseFormat for RoundRobinV1 {
    /// Ranked by points, then Sonneborn-Berger, and showing the wins, draws and losses as well. A
    /// bye scores no point: with an odd number of rankings each has one, which would add the same
    /// to every total.
    fn suggestions(&self, _: &dyn MatchFormat) -> PhaseSuggestions {
        PhaseSuggestions {
            ranking: vec![
                PluginConfig::of::<MorePoints>(),
                PluginConfig::of::<MoreSonnebornBerger>(),
            ],
            metrics: vec![
                PluginConfig::of::<WinsDrawsLossesCalculator>(),
                PluginConfig::of::<PointsCalculator>().with("points_for_bye", 0.0),
                PluginConfig::of::<SonnebornBergerCalculator>(),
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
        let mut schedule = Schedule::default();
        for (rotation, round) in (0..circle.rotations()).zip(NonZeroU32::MIN..) {
            circle.schedule_round(rotation, round, &mut schedule);
        }
        schedule
    }

    fn length(&self, teams: usize) -> Option<Length> {
        let rounds = full_rounds(teams);
        Some(Length::exactly(rounds, rounds * (teams / 2)))
    }

    fn has_basic_divisions(&self) -> bool {
        true
    }

    /// Every round is scheduled at the start, whatever the results.
    fn accepts_correction(&self, _: &DivisionData, _: &Match, _: &Part) -> bool {
        true
    }

    /// Matches of one ranking against another: every round is scheduled at the start.
    fn accepts_changed_matches(&self, _: &DivisionData, added: &[AddedMatch]) -> bool {
        added.iter().all(|added| added.has_sides_of(1))
    }

    fn accepts_double_forfeits(&self) -> bool {
        true
    }

    fn accepts_late_entrants(&self) -> bool {
        true
    }

    /// Plays everyone once, fitted into the rounds: in each round where a ranking has a bye or
    /// whose match moves to a round added, and in catch-ups in the rounds under way (up to the
    /// first with an open match), as few as can be. The rounds are then as many as the new number
    /// of rankings needs, unless that leaves more catch-ups than fit, and each ranking keeps one
    /// match or bye per round, but for catch-ups.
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
        plugins::phase_format::round_robin::{sides::test_util::sides_of, tests::meetings},
        uuid::Uuid,
    };

    fn scheduled(format: impl PhaseFormat, players: u32) -> Division {
        let mut division = DivisionBuilder::new()
            .format(format)
            .add_players(players)
            .build();
        division.create_new_matches();
        division
    }

    /// Its saved tag, the plugin's id alone.
    #[test]
    fn it_is_serialized_under_the_plugins_id() {
        let format: Box<dyn PhaseFormat> = Box::new(RoundRobinV1);

        assert_eq!(
            serde_json::to_value(format).unwrap(),
            serde_json::json!({ "type": "tournament_engine::round_robin", "value": null })
        );
    }

    #[test]
    fn the_top_two_seeds_meet_halfway() {
        assert_eq!(
            meetings(RoundRobinV1, 6),
            [
                [(1, 6), (2, 5), (3, 4)],
                [(1, 4), (2, 3), (5, 6)],
                [(1, 2), (3, 5), (4, 6)],
                [(1, 5), (2, 4), (3, 6)],
                [(1, 3), (2, 6), (4, 5)],
            ]
        );
        assert_eq!(
            meetings(RoundRobinV1, 5),
            [
                [(2, 5), (3, 4)],
                [(1, 4), (2, 3)],
                [(1, 2), (3, 5)],
                [(1, 5), (2, 4)],
                [(1, 3), (4, 5)],
            ]
        );
    }

    #[test]
    fn the_last_seed_and_a_newcomer_have_side_b_throughout() {
        let mut division = scheduled(RoundRobinV1, 8);
        let last_seed = *division.data().rankings().keys().last().unwrap();
        assert_eq!(sides_of(division.data(), last_seed), [false; 7]);

        let newcomer = division.join_late(EntrantId::new(Uuid::from_u128(100)));

        assert_eq!(sides_of(division.data(), newcomer), [false; 8]);
    }
}
