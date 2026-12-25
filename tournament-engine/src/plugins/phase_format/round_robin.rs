use std::num::NonZeroU32;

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
        phase_format::{ByScore, Length, PhaseFormat, PhaseSuggestions, Replan, Schedule},
    },
    transitions::AddedMatch,
};

mod circle;
mod late;
pub mod random_rounds;

/// Provides [`NoAbsenceByes`], for a format scheduling every round when the phase starts.
fn provide_no_absence_byes(declaration: &mut Declaration) {
    declaration.provide(NoAbsenceByes);
}

use circle::Circle;

/// The rounds in which each of `teams` teams, at least one, meets every other once: with an odd
/// number, each has a bye in one of them.
pub(super) const fn full_rounds(teams: usize) -> usize {
    teams.next_multiple_of(2) - 1
}

/// Everyone plays everyone once. With an odd number of rankings, every ranking has a bye in one of
/// the rounds.
///
/// All rounds are scheduled at once, when the phase starts. The top seed meets the others from the
/// last seed up to the second, so the top two meet in the last round. A ranking joining late is
/// fitted into them, see [`PhaseFormat::take_late_entrant`].
#[derive(Debug, Clone, Deserialize, Serialize, Plugin)]
#[plugin(
    id = "tournament_engine::round_robin",
    version = 2,
    label = "round robin",
    description = "everyone plays everyone",
    declare_static = provide_no_absence_byes
)]
pub struct RoundRobin;

#[register]
impl PhaseFormat for RoundRobin {
    /// Ranked by points, then the score, if any, and Sonneborn-Berger, and showing the wins, draws
    /// and losses as well. A bye scores no point: with an odd number of rankings each has one,
    /// which would add the same to every total.
    fn suggestions(&self, match_format: &dyn MatchFormat) -> PhaseSuggestions {
        let by_score = ByScore::of(match_format);
        PhaseSuggestions {
            ranking: [
                vec![PluginConfig::of::<MorePoints>()],
                by_score.criteria.clone(),
                vec![PluginConfig::of::<MoreSonnebornBerger>()],
            ]
            .concat(),
            metrics: [
                vec![
                    PluginConfig::of::<WinsDrawsLossesCalculator>(),
                    PluginConfig::of::<PointsCalculator>().with("points_for_bye", 0.0),
                    PluginConfig::of::<SonnebornBergerCalculator>(),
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
        let mut schedule = Schedule::default();
        let rotations = circle.rotations();
        // in steps of half the circle, the rotation in the middle, in which the top two seeds meet,
        // is the last
        let order = (0..rotations).map(|round| round * rotations.div_ceil(2) % rotations);
        for (rotation, round) in order.zip(NonZeroU32::MIN..) {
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
pub(in crate::plugins) mod tests;
