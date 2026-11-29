use std::num::NonZeroU32;

use plugin_factory::{Plugin, compatibility::Declaration, config::PluginConfig, register};
use serde::{Deserialize, Serialize};

use crate::{
    entities::{DivisionData, DivisionView, Match, details::Part},
    plugins::{
        facts::NoAbsenceByes,
        metrics_calculator::{
            buchholz::{MoreSonnebornBerger, SonnebornBergerCalculator},
            points::{MorePoints, PointsCalculator},
            wins_draws_losses::WinsDrawsLossesCalculator,
        },
        phase_format::{PhaseFormat, PhaseSuggestions, Schedule},
    },
};

mod circle;
pub mod random_rounds;

/// Provides [`NoAbsenceByes`], for a format scheduling every round when the phase starts.
fn provide_no_absence_byes(declaration: &mut Declaration) {
    declaration.provide(NoAbsenceByes);
}

use circle::Circle;

/// Everyone plays everyone once. With an odd number of rankings, every ranking has a bye in one of
/// the rounds.
///
/// All rounds are scheduled at once, when the phase starts.
#[derive(Debug, Clone, Deserialize, Serialize, Plugin)]
#[plugin(
    id = "tournament_engine::round_robin",
    label = "round robin",
    description = "everyone plays everyone",
    declare_static = provide_no_absence_byes
)]
pub struct RoundRobin;

#[register]
impl PhaseFormat for RoundRobin {
    /// Ranked by points, then Sonneborn-Berger, and showing the wins, draws and losses as well. A
    /// bye scores no point: with an odd number of rankings each has one, which would add the same
    /// to every total.
    fn suggestions(&self) -> PhaseSuggestions {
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

    fn has_basic_divisions(&self) -> bool {
        true
    }

    /// Every round is scheduled at the start, whatever the results.
    fn accepts_correction(&self, _: &DivisionData, _: &Match, _: &Part) -> bool {
        true
    }

    fn accepts_double_forfeits(&self) -> bool {
        true
    }

    /// Every match is scheduled when the phase starts, before any absence.
    fn leaves_out_absent(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests;
