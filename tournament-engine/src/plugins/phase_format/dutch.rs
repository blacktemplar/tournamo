//! The Dutch system of FIDE's Swiss rules (C.04.3).

mod bye;
mod colour;
pub mod matching;
mod state;

use std::num::NonZeroU32;

pub use bye::{ByeCriterion, Incomplete, Pairing, pair};
pub use colour::{Paired, colour_of};
use plugin_factory::{Phrase, Plugin, PluginType, compatibility::Declaration};
use rand::RngExt;
use serde::{Deserialize, Serialize};
pub use state::{Colour, ColourPreference, Float, Game, PairingState, PlayerState, Strength};
use vec1::vec1;

use crate::{
    entities::{Bye, DivisionData, DivisionView, Match, NewMatch, details::Part},
    plugins::{
        facts::CalculatesMetric,
        metrics_calculator::PointsByRound,
        phase_format::{PhaseFormat, Schedule},
    },
};

/// The Dutch system, pairing round by round: each round the players of the same score as far as
/// possible, none twice against the same opponent, with colours alternating.
///
/// So far it pairs the first round only: the players by their initial order, the top half against
/// the bottom half, the last of an odd number with the bye.
#[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::dutch",
    label = "Dutch system",
    description = "the Swiss system of FIDE's rules for chess: every round, players of the same \
                   score meet, nobody twice against the same opponent, with colours alternating",
    declare_static = Self::declare_static
)]
pub struct Dutch {
    // a choice of three (by lot, white, black) as an `Option<bool>`, since fields have no kind
    // choosing among named values; once more fields need one, such a kind is added and this
    // becomes an enum (with a converter of the saves, once released)
    #[serde(deserialize_with = "Option::deserialize")]
    #[plugin(
        label = "white for the top player",
        description = "in the first round, the colours alternating from board to board",
        none = "drawn by lot",
        default
    )]
    top_white: Option<bool>,
}

impl Dutch {
    /// The Dutch system, the top player having white in the first round if `top_white`, black if
    /// not, and a colour drawn by lot if `None`.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn new(top_white: Option<bool>) -> Self {
        Self { top_white }
    }

    fn declare_static(declaration: &mut Declaration) {
        declaration.require::<CalculatesMetric<PointsByRound>>(Phrase::new(
            "points-by-round",
            "the points of each round",
        ));
    }

    /// The colour of the top player in the first round, which decides the colours of players
    /// without a preference in every round: as configured, or drawn by the division's lot, the
    /// same on every call.
    fn initial_colour(&self, data: &DivisionData) -> Colour {
        let top_white = self
            .top_white
            .unwrap_or_else(|| data.rng().random_bool(0.5));
        if top_white {
            Colour::White
        } else {
            Colour::Black
        }
    }

    /// The first round: the rankings by their initial order, the top half against the bottom
    /// half, the last of an odd number with the bye.
    fn first_round(&self, view: &DivisionView<'_>) -> Schedule {
        let data = view.data();
        let round = NonZeroU32::MIN;
        let state = PairingState::of(view, round);
        let initial = self.initial_colour(data);
        // the rankings are ordered by their initial unique ranks; nobody is absent yet from the
        // first round, which is paired when the division starts
        let mut present: Vec<_> = state
            .players()
            .zip(NonZeroU32::MIN..)
            .map(|((ranking, state), number)| (ranking, Paired { state, number }))
            .collect();
        let mut schedule = Schedule::default();
        if present.len() % 2 == 1 {
            let (last, _) = present.pop().expect("an odd number");
            schedule.byes.push(Bye::new(last, round));
        }
        let (top, bottom) = present.split_at(present.len() / 2);
        for (&(top, top_paired), &(bottom, bottom_paired)) in top.iter().zip(bottom) {
            let (white, black) = match colour_of(top_paired, bottom_paired, initial) {
                Colour::White => (top, bottom),
                Colour::Black => (bottom, top),
            };
            schedule
                .matches
                .push(NewMatch::new(vec1![white], vec1![black], round));
        }
        schedule
    }
}

// kept out of the catalog until it pairs every round
#[typetag::serde(name = <Dutch as PluginType>::ID)]
impl PhaseFormat for Dutch {
    /// The first round when the division starts, side A playing white; nothing after it yet.
    fn create_new_matches(&mut self, phase: &DivisionView<'_>) -> Schedule {
        if phase.data().has_schedule() {
            Schedule::default()
        } else {
            self.first_round(phase)
        }
    }

    /// Any correction: the pairings made after it stay as they are, as FIDE's rules keep them.
    fn accepts_correction(&self, _: &DivisionData, _: &Match, _: &Part) -> bool {
        true
    }

    fn accepts_double_forfeits(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests;
