//! The Dutch system of FIDE's Swiss rules (C.04.3).

mod colour;
pub mod matching;
mod pairing;
mod state;

use std::num::NonZeroU32;

pub use colour::{Paired, colour_of};
pub use pairing::{Pairing, Round, pair};
use plugin_factory::{Phrase, Plugin, compatibility::Declaration, config::PluginConfig, register};
use rand::RngExt;
use serde::{Deserialize, Serialize};
pub use state::{Colour, ColourPreference, Float, Game, PairingState, PlayerState, Strength};
use vec1::vec1;

use crate::{
    ByeKind, RankingId, Score,
    entities::{Bye, DivisionData, DivisionView, Match, NewMatch, details::Part},
    plugins::{
        facts::CalculatesMetric,
        match_format::MatchFormat,
        metrics_calculator::{
            BuchholzCalculator, MoreBuchholz, MorePoints, MorePointsInDirectEncounters,
            MoreSonnebornBerger, PointsAgainstOpponentsCalculator, PointsByRound,
            PointsByRoundCalculator, PointsCalculator, SonnebornBergerCalculator,
            WinsDrawsLossesCalculator,
        },
        phase_format::{
            Extent, Length, PhaseFormat, PhaseSuggestions, Schedule, round_robin::full_rounds,
        },
    },
    transitions::AddedMatch,
};

/// The Dutch system, pairing round by round: each round the players of the same score as far as
/// possible, none twice against the same opponent, with colours alternating.
///
/// Every round is paired when asked to (see [`PairRound`](crate::PairRound)), once the round before
/// is finished, leaving out the players absent from it: the first one by their initial order, the
/// top half against the bottom half, the last of an odd number with the bye; each later one by the
/// criteria of the Dutch system ([`pair`]).
///
/// Colours count as its field `colours` says, by default where the phase gives sides roles
/// ([`PhasePlugins::sides_have_roles`](crate::PhasePlugins::sides_have_roles)), as it suggests;
/// without them, for sports without colours, no player prefers one, and only the scores, the floats
/// and meeting nobody twice decide. Either way side A is given as white would be.
#[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::dutch",
    version = 2,
    label = "Dutch system",
    description = "the Swiss system of FIDE's rules for chess: every round, players of the same \
                   score meet, nobody twice against the same opponent, with colours alternating",
    declare_static = Self::declare_static
)]
pub struct Dutch {
    #[plugin(label = "rounds", level = basic, min = 1, default = 7)]
    rounds: u32,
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
    // a choice of three like `top_white`
    #[serde(default)]
    #[plugin(
        label = "pairing by colours",
        description = "white and black alternating for each player as far as the scores allow; \
                       without it, for sports without colours, only the scores, the floats and \
                       meeting nobody twice count",
        none = "as the roles of the sides",
        default,
        level = expert
    )]
    colours: Option<bool>,
    /// The round asked for in which no pairing fitted the players, after which nothing is paired.
    #[serde(default)]
    #[plugin(skip)]
    unpaired: Option<NonZeroU32>,
}

impl Dutch {
    /// The Dutch system of `rounds` rounds, the top player having white in the first round if
    /// `top_white`, black if not, and a colour drawn by lot if `None`.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn new(rounds: u32, top_white: Option<bool>) -> Self {
        Self {
            rounds,
            top_white,
            colours: None,
            unpaired: None,
        }
    }

    /// The same, pairing by colours if `colours` whatever the roles of the sides.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    #[must_use]
    pub const fn by_colours(mut self, colours: bool) -> Self {
        self.colours = Some(colours);
        self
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
    /// How many rounds it plays.
    pub fn rounds(&self) -> u32 {
        self.rounds
    }

    /// Whether the top player has white in the first round of `data`, a division played in this
    /// format: as configured, or else as drawn by lot from the division's seed.
    pub fn top_white_in(&self, data: &DivisionData) -> bool {
        self.top_white
            .unwrap_or_else(|| data.rng().random_bool(0.5))
    }

    fn initial_colour(&self, data: &DivisionData) -> Colour {
        if self.top_white_in(data) {
            Colour::White
        } else {
            Colour::Black
        }
    }

    /// The round after the last one paired, unless that was the last of the phase.
    fn round_after_last(&self, data: &DivisionData) -> Option<NonZeroU32> {
        // matches and byes are kept in the order they were scheduled in
        let last = [
            data.matches().values().next_back().map(Match::round),
            data.byes().values().next_back().map(Bye::round),
        ]
        .into_iter()
        .flatten()
        .max();
        match last {
            None => Some(NonZeroU32::MIN),
            Some(last) if last.get() >= self.rounds => None,
            Some(last) => Some(last.saturating_add(1)),
        }
    }

    /// The first round: the rankings not absent from it by their initial order, the top half
    /// against the bottom half, the last of an odd number with the bye; the byes of the absences
    /// if nobody is present.
    fn first_round(&self, view: &DivisionView<'_>) -> Schedule {
        let data = view.data();
        let round = NonZeroU32::MIN;
        let state = PairingState::of(view, round);
        let initial = self.initial_colour(data);
        // the rankings are ordered by their initial unique ranks; numbered as bbpPairings numbers
        // them, without those absent, who took part in no pairing before
        let mut present: Vec<_> = state
            .players()
            .filter(|(ranking, _)| data.absence_of(*ranking, round).is_none())
            .zip(NonZeroU32::MIN..)
            .map(|((ranking, state), number)| (ranking, Paired { state, number }))
            .collect();
        if present.is_empty() {
            return Schedule {
                matches: Vec::new(),
                byes: data.absence_byes(round),
            };
        }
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

    /// Round `round`, a later one than the first: the players not absent from it paired by the
    /// criteria of the Dutch system, side A playing white; the byes of the absences if nobody is
    /// present. Nothing if no pairing fits them.
    fn later_round(&self, view: &DivisionView<'_>, round: NonZeroU32) -> Schedule {
        let data = view.data();
        let last = NonZeroU32::new(round.get() - 1).expect("a round after the first");
        let state = PairingState::of(view, round);
        let absent = |ranking: RankingId| data.absence_of(ranking, round).is_some();
        // numbered as bbpPairings numbers them: a player absent from the round takes a number only
        // if they took part in a pairing before, with a match or the pairing-allocated bye
        let took_part = |ranking: RankingId| {
            data.matches()
                .values()
                .any(|r#match| r#match.rankings().any(|of| *of == ranking))
                || data
                    .byes()
                    .values()
                    .any(|bye| bye.ranking() == ranking && bye.kind() == ByeKind::Allocated)
        };
        let present: Vec<(RankingId, Paired<'_>)> = state
            .players()
            .filter(|(ranking, _)| !absent(*ranking) || took_part(*ranking))
            .zip(NonZeroU32::MIN..)
            .filter(|((ranking, _), _)| !absent(*ranking))
            .map(|((ranking, state), number)| (ranking, Paired { state, number }))
            .collect();
        if present.is_empty() {
            // a round nobody is present in is that of the absences
            return Schedule {
                matches: Vec::new(),
                byes: data.absence_byes(round),
            };
        }
        let players: Vec<_> = present
            .iter()
            .map(|(ranking, paired)| (*ranking, paired.state))
            .collect();
        let topscorers_above = (round.get() == self.rounds).then(|| {
            // half the points of winning every round before, as bbpPairings rounds them
            let most = view
                .calculator::<PointsCalculator>()
                .map_or(Score::ONE, |points| {
                    points.points_for_win().max(points.points_for_draw())
                });
            let tenths = (f64::from(last.get()) * most.get() * 10.0).round() as u64;
            Score::new((tenths / 2) as f64 / 10.0)
        });
        let Some(pairing) = pair(
            &players,
            Round {
                number: round,
                topscorers_above,
                colours: self.colours.unwrap_or(view.sides_have_roles()),
            },
        ) else {
            return Schedule::default();
        };
        let initial = self.initial_colour(data);
        let mut schedule = Schedule::default();
        for (u, v) in pairing.pairs {
            let ((first, first_paired), (second, second_paired)) = (present[u], present[v]);
            let (white, black) = match colour_of(first_paired, second_paired, initial) {
                Colour::White => (first, second),
                Colour::Black => (second, first),
            };
            schedule
                .matches
                .push(NewMatch::new(vec1![white], vec1![black], round));
        }
        if let Some(bye) = pairing.bye {
            schedule.byes.push(Bye::new(present[bye].0, round));
        }
        schedule
    }
}

#[register]
impl PhaseFormat for Dutch {
    /// Ranked by points, then Buchholz cut 1 (without the opponent of the fewest points), the whole
    /// Buchholz and Sonneborn-Berger, as chess tournaments commonly rank, and showing the wins,
    /// draws and losses as well; the pairing-allocated bye scores a win, as FIDE's rules give it.
    /// Sides have roles, white and black.
    fn suggestions(&self, _: &dyn MatchFormat) -> PhaseSuggestions {
        PhaseSuggestions {
            ranking: vec![
                PluginConfig::of::<MorePoints>(),
                PluginConfig::of::<MoreBuchholz>()
                    .with("lowest", 1)
                    .with("highest", 0),
                PluginConfig::of::<MoreBuchholz>(),
                PluginConfig::of::<MoreSonnebornBerger>(),
                // two who met only by forfeit have not met, as the pairing rules treat them
                PluginConfig::of::<MorePointsInDirectEncounters>().with("forfeits_count", false),
            ],
            metrics: vec![
                PluginConfig::of::<WinsDrawsLossesCalculator>(),
                PluginConfig::of::<PointsCalculator>(),
                PluginConfig::of::<PointsByRoundCalculator>(),
                PluginConfig::of::<BuchholzCalculator>(),
                PluginConfig::of::<SonnebornBergerCalculator>(),
                PluginConfig::of::<PointsAgainstOpponentsCalculator>(),
            ],
            across: PhaseSuggestions::across_by_points(),
            sides_have_roles: true,
        }
    }

    /// The round after the last one paired, side A playing white.
    fn create_new_matches(&mut self, phase: &DivisionView<'_>) -> Schedule {
        let Some(round) = self.next_round(phase.data()) else {
            return Schedule::default();
        };
        let schedule = if round == NonZeroU32::MIN {
            self.first_round(phase)
        } else {
            self.later_round(phase, round)
        };
        if schedule.matches.is_empty() && schedule.byes.is_empty() {
            self.unpaired = Some(round);
        }
        schedule
    }

    /// At most as many rounds as nobody meets anyone twice in. The fewest are not guaranteed, only
    /// missed in less than 1 % of simulated tournaments with up to 50 % draws: up to a number of
    /// rounds found by simulation, by which the players nearly run out of opponents, a pairing is
    /// as good as always left; with more rounds, the phase [may end
    /// early](Length::may_end_early).
    fn length(&self, teams: usize) -> Option<Length> {
        let selected = self.rounds as usize;
        let players = teams.next_multiple_of(2);
        let relied_on = match players {
            2 => 1,
            4 => 3,
            _ => players - 3,
        };
        let rounds = Extent {
            min: selected.min(relied_on),
            max: selected.min(full_rounds(teams)),
        };
        let per_round = teams / 2;
        Some(Length {
            rounds,
            matches: Extent {
                min: rounds.min * per_round,
                max: rounds.max * per_round,
            },
            may_end_early: selected > relied_on,
        })
    }

    /// Every round, so that who is absent from it or joins late can be said before it is paired.
    fn pairs_when_asked(&self) -> bool {
        true
    }

    /// The round after the last one paired, unless that was the last of the phase, or no pairing
    /// fitted the players when it was asked for.
    fn next_round(&self, phase: &DivisionData) -> Option<NonZeroU32> {
        self.round_after_last(phase)
            .filter(|round| self.unpaired != Some(*round))
    }

    /// A match for every two present in each round left, of at most as many rounds as nobody meets
    /// anyone twice in.
    fn matches_to_come(&self, phase: &DivisionData) -> usize {
        let most = u32::try_from(full_rounds(phase.rankings().len())).unwrap_or(u32::MAX);
        self.next_round(phase).map_or(0, |next| {
            phase.matches_in_rounds(next, self.rounds.min(most), 2)
        })
    }

    /// The last of the rounds it is set to play, or of those in which everyone can meet everyone
    /// if they are fewer, though it may find no pairing before; then the last one paired.
    fn last_round(&self, phase: &DivisionData) -> Option<NonZeroU32> {
        if self.unpaired.is_some() {
            return phase.paired_rounds().max();
        }
        let full = u32::try_from(full_rounds(phase.rankings().len())).unwrap_or(u32::MAX);
        NonZeroU32::new(self.rounds.min(full))
    }

    /// Any correction: the pairings made after it stay as they are, as FIDE's rules keep them.
    fn accepts_correction(&self, _: &DivisionData, _: &Match, _: &Part) -> bool {
        true
    }

    /// Matches of one player against another: every round is paired on the rounds before it.
    fn accepts_changed_matches(&self, _: &DivisionData, added: &[AddedMatch]) -> bool {
        added.iter().all(|added| added.has_sides_of(1))
    }

    fn accepts_double_forfeits(&self) -> bool {
        true
    }

    /// A ranking joining late is paired from the next round paired, as every round is paired
    /// among the rankings there are by then.
    fn accepts_late_entrants(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests;
