use std::num::NonZeroU32;

use plugin_factory::{Plugin, config::PluginConfig, register};
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};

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
        phase_format::{
            ByScore, Length, PhaseFormat, PhaseSuggestions, Replan, Schedule,
            round_robin::{circle::Circle, full_rounds},
        },
    },
    transitions::AddedMatch,
};

/// Randomly chosen rounds of a round robin, all scheduled at once.
///
/// If there are more rounds than a full round robin has, a full round robin is scheduled instead.
/// With an odd number of rankings, one ranking has a bye in every round, and no ranking has two.
/// A ranking joining late is fitted into the rounds, see [`PhaseFormat::take_late_entrant`].
#[derive(Debug, Clone, Deserialize, Serialize, Plugin)]
#[plugin(
    id = "tournament_engine::random_rounds",
    label = "random rounds",
    description = "for many entrants and little time: some rounds of a round robin, chosen at \
                   random, so that nobody meets anyone twice",
    declare_static = super::provide_no_absence_byes
)]
pub struct RandomRounds {
    #[plugin(
        label = "rounds",
        level = basic,
        description = "a full round robin is scheduled if that is shorter",
        min = 1,
        default = 5
    )]
    rounds: u32,
}

impl RandomRounds {
    /// Schedules `rounds` randomly chosen rounds of a round robin.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn new(rounds: u32) -> Self {
        Self { rounds }
    }
}

#[register]
impl PhaseFormat for RandomRounds {
    /// Every round is drawn by lot, whatever order the entrants start in.
    fn reads_seeding(&self) -> bool {
        false
    }

    /// Every round is scheduled at the start, whatever the results.
    fn accepts_correction(&self, _: &DivisionData, _: &Match, _: &Part) -> bool {
        true
    }

    /// Ranked by points, then the score, if any, Buchholz, Sonneborn-Berger and Buchholz of
    /// Buchholz, and showing the wins, draws and losses as well.
    fn suggestions(&self, match_format: &dyn MatchFormat) -> PhaseSuggestions {
        let by_score = ByScore::of(match_format);
        PhaseSuggestions {
            ranking: [
                vec![PluginConfig::of::<MorePoints>()],
                by_score.criteria.clone(),
                vec![
                    PluginConfig::of::<MoreBuchholz>(),
                    PluginConfig::of::<MoreSonnebornBerger>(),
                    PluginConfig::of::<MoreBuchholzOfBuchholz>(),
                ],
            ]
            .concat(),
            metrics: [
                vec![
                    PluginConfig::of::<WinsDrawsLossesCalculator>(),
                    PluginConfig::of::<PointsCalculator>(),
                    PluginConfig::of::<BuchholzCalculator>(),
                    PluginConfig::of::<SonnebornBergerCalculator>(),
                    PluginConfig::of::<BuchholzOfBuchholzCalculator>(),
                ],
                by_score.metrics,
            ]
            .concat(),
            across: [PhaseSuggestions::across_by_points(), by_score.criteria].concat(),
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
    /// bye of a round, else, in a round not under way (see [`RoundRobin`]), a ranking whose match
    /// there is split by lot, its opponent getting a bye, so that nobody meets anyone twice and
    /// nobody has two byes. It has a bye in a planned round where nothing fits, and misses a round
    /// under way where it plays nobody.
    ///
    /// [`RoundRobin`]: super::RoundRobin
    fn take_late_entrant(&mut self, phase: &DivisionView<'_>, ranking: RankingId) -> Replan {
        late::take(phase.data(), ranking)
    }
}

mod late;

#[cfg(test)]
mod tests;
