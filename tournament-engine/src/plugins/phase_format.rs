use std::num::NonZeroU32;

use dyn_clone::DynClone;
use plugin_factory::{Plugin, axis, compatibility, config::PluginConfig};

use crate::{
    entities::{
        Bye, ByeId, DivisionData, DivisionView, Match, MatchId, NewMatch, RankingId,
        details::{Decision, Part},
    },
    plugins::{
        Phrase,
        facts::{MatchTally, NoDraws},
        match_format::{GamesWon, MatchFormat, PointsScored},
        metrics_calculator::{
            GamesBalanceCalculator, GamesDifferenceCalculator, HigherGamesDifference,
            HigherPointsDifference, MorePoints, MorePointsPerMatch, MorePointsScored,
            PointsBalanceCalculator, PointsDifferenceCalculator,
        },
    },
    transitions::change_matches::AddedMatch,
    type_map::TypeMap,
};

/// How the matches of a phase are scheduled.
///
/// A format may keep state in `self` and update it in [`Self::create_new_matches`], in a field
/// left out of its schema with `#[plugin(skip)]`. That state is serialized together with the
/// phase, and it must only depend on what the [`DivisionView`]s showed the format and the calls it
/// has seen, so that replaying the transition log recomputes it.
#[axis]
pub trait PhaseFormat: Plugin + DynClone {
    /// Suggested ranking and scoring settings for this configuration, its matches entered by
    /// `match_format`, e.g. a tie break by the score where that provides the
    /// [tally](crate::plugins::facts::MatchTally) of one. Consumers apply these when starting a
    /// phase or explicitly restoring suggestions; they are not compatibility rules.
    fn suggestions(&self, match_format: &dyn MatchFormat) -> PhaseSuggestions {
        let _ = match_format;
        PhaseSuggestions::default()
    }

    /// The matches and byes to schedule next, given everything the phase has played so far. Empty
    /// if there is nothing to schedule, which is how a finished phase is reported.
    ///
    /// Called when the phase starts and again after every reported match result, or, for a format
    /// [pairing when asked](Self::pairs_when_asked), only when asked to pair a round. Scheduling a
    /// bye does not lead to another call.
    ///
    /// `phase` holds the data of the phase and, when asked for, its standings, which count every
    /// result reported so far and every bye reached. A format reading a metric, from the standings
    /// or the data, must require it in its declaration ([`CalculatesMetric`]), as a criterion does.
    ///
    /// An implementation must only schedule rankings of the phase, must not return a match or a
    /// bye whose id already exists in the phase, and must not put the same ranking into two matches
    /// or byes of the same round. Rounds have to order the matches of each ranking by when they are
    /// played, since metrics such as [`RoundOfFirstLoss`] read a later round as a later match.
    ///
    /// A match is numbered in the order it is scheduled, across the competition, unless it asks
    /// for a number with [`NewMatch::with_number`], e.g. its place in a bracket numbered from the
    /// start; a number asked for is relative to the division (see
    /// [`Division::number_base`](crate::Division::number_base)) and must not be one another match
    /// of the division has or asks for, nor above [`Self::highest_number`].
    ///
    /// Anything a consumer needs to know about a match or a bye beyond its round, e.g. the stage of
    /// a bracket it belongs to, is attached to it with [`Annotated::with_annotation`]. Every
    /// annotation a format writes has to be provided as a
    /// [`MatchAnnotation`](crate::plugins::facts::MatchAnnotation) in its declaration, so that the
    /// plugins reading it can require it.
    ///
    /// [`CalculatesMetric`]: crate::plugins::facts::CalculatesMetric
    /// [`RoundOfFirstLoss`]: super::metrics_calculator::round_of_first_loss::RoundOfFirstLoss
    /// [`Annotated::with_annotation`]: crate::entities::Annotated::with_annotation
    fn create_new_matches(&mut self, phase: &DivisionView<'_>) -> Schedule;

    /// Whether this format pairs round by round, each round only when asked to (see
    /// [`PairRound`](crate::PairRound)), round 1 included, rather than on its own when the phase
    /// starts and after every result: so that before a round is paired, who is absent from it or
    /// joins late can be said. [`Self::next_round`] says which round it pairs next.
    ///
    /// By default not.
    fn pairs_when_asked(&self) -> bool {
        false
    }

    /// The round this format [pairs when asked](Self::pairs_when_asked) next in `phase`, once every
    /// match of it is finished: `None` once it has paired its last round, or where it pairs nothing
    /// more, e.g. with too few rankings.
    ///
    /// By default `None`, for a format scheduling on its own.
    fn next_round(&self, phase: &DivisionData) -> Option<NonZeroU32> {
        let _ = phase;
        None
    }

    /// The fewest entrants this format schedules matches for, 2 unless it says otherwise; with
    /// fewer, it schedules none. The start is not refused for it, so that a log started with fewer
    /// still replays; a consumer may refuse to start such a phase.
    fn min_entrants(&self) -> usize {
        2
    }

    /// How many rounds and matches a division of `teams` teams takes, at least
    /// [`Self::min_entrants`] of them, as far as that is known before it starts; `None`, by
    /// default, if the format does not say.
    ///
    /// Only for a phase not started; of a running one it is no more than an estimate (see
    /// [`Self::last_round`] for its rounds). Absences, withdrawals, late entrants and matches lost
    /// by both sides are not considered.
    fn length(&self, teams: usize) -> Option<Length> {
        let _ = teams;
        None
    }

    /// The last round of `phase`, a started division of at least [`Self::min_entrants`] rankings,
    /// be it scheduled yet or not, so how many rounds it plays; `None` if that depends on the
    /// results or the format does not say. Consumers read [`Division::last_round`], which is never
    /// before a round scheduled already.
    ///
    /// By default the rounds [`Self::length`] says for its rankings, if it is sure of them.
    ///
    /// [`Division::last_round`]: crate::Division::last_round
    fn last_round(&self, phase: &DivisionData) -> Option<NonZeroU32> {
        let rounds = self.length(phase.rankings().len())?.rounds;
        (rounds.min == rounds.max)
            .then(|| u32::try_from(rounds.max).ok().and_then(NonZeroU32::new))
            .flatten()
    }

    /// The stage of the phase a match or a bye with `annotations` belongs to, e.g. the semifinals,
    /// or `None` if this format names no stages. Read from the annotations the format wrote on the
    /// match or the bye, see [`Annotated::annotations`].
    ///
    /// [`Annotated::annotations`]: crate::entities::Annotated::annotations
    fn stage(&self, annotations: &TypeMap) -> Option<Stage> {
        let _ = annotations;
        None
    }

    /// The stage that names a round whose matches and byes belong to `stages` (each distinct one
    /// once, at least one), e.g. the final for a round that also has the match for third place;
    /// `None` if no stage names the round. By default the stage all of them are, else `None`.
    fn round_stage(&self, stages: &[Stage]) -> Option<Stage> {
        match stages {
            [only] => Some(only.clone()),
            _ => None,
        }
    }

    /// The bracket the phase is played in, if this format plays one, e.g. a knockout; `None` before
    /// the phase starts. Each pairing is annotated as its match or bye will be, so with its stage.
    fn bracket(&self) -> Option<&Bracket> {
        None
    }

    /// The highest number a match of this format asks for, relative to its division, once it has
    /// scheduled for the first time: the numbers up to it are kept for its matches, and a match
    /// of another division asking for no number is numbered after them. `None` if it asks for
    /// none; by default the highest number of its [`bracket`](Self::bracket), if any.
    fn highest_number(&self) -> Option<NonZeroU32> {
        self.bracket().and_then(Bracket::highest_number)
    }

    /// How many matches this format has still to schedule in `phase`, besides those scheduled
    /// already, as far as it can tell: at most as many where that depends on the results, e.g. a
    /// grand final played again. Unlike [`length`](Self::length), it follows a running phase, its
    /// absences and withdrawals. Consumers show how far a phase is by it. By default those left in
    /// its [`bracket`](Self::bracket), none without one, as for a format scheduling every round at
    /// the start.
    fn matches_to_come(&self, phase: &DivisionData) -> usize {
        let _ = phase;
        self.bracket().map_or(0, Bracket::matches_to_come)
    }

    /// Whether the order of the rankings a division starts with means something to this format,
    /// as it does to a knockout seeding its bracket by it; `true` unless the format says otherwise,
    /// as one drawing its pairings by lot does, where the order changes no more than which pairings
    /// the lot gives. A consumer need not ask for a [`Seeding`] of a format that reads none.
    ///
    /// [`Seeding`]: crate::plugins::seeding::Seeding
    fn reads_seeding(&self) -> bool {
        true
    }

    /// Whether how many divisions a phase of this format is played in is something anyone
    /// setting up a competition decides, as for a round robin, whose matches grow with the square
    /// of the size of a group, so that splitting it into groups is what keeps it short; `false`
    /// unless the format says otherwise, and then a consumer asks for divisions only from those
    /// who know the formats.
    fn has_basic_divisions(&self) -> bool {
        false
    }

    /// Whether the finished match `match` of `phase` may be corrected in place to `corrected`,
    /// keeping everything scheduled after it as it is, see
    /// [`CorrectMatchResult`](crate::CorrectMatchResult): the format's state stays as it was, so a
    /// format whose state depends on the result has to refuse a correction that changes it.
    ///
    /// By default one keeping the [result](crate::MatchResult) of the match, since a format may
    /// keep who won, as a knockout does with who moved on. A format keeping nothing of the results,
    /// e.g. one scheduling every round at the start, accepts any.
    fn accepts_correction(&self, phase: &DivisionData, r#match: &Match, corrected: &Part) -> bool {
        let _ = phase;
        r#match.result() == corrected.decision().map(Decision::result)
    }

    /// Whether the operator may change the matches of `phase` by hand to have `added` as well (see
    /// [`ChangeMatches`](crate::ChangeMatches)), open matches and byes of it dropped: the format
    /// then schedules on from the matches as changed, so it has to derive what it schedules from
    /// the division alone, as one pairing round by round on the results or one scheduling every
    /// round at the start does, not keep something of its own a change would contradict, as a
    /// knockout keeps its bracket. It may refuse matches it would never schedule, e.g. of another
    /// number of rankings per side.
    ///
    /// By default not.
    fn accepts_changed_matches(&self, phase: &DivisionData, added: &[AddedMatch]) -> bool {
        let _ = (phase, added);
        false
    }

    /// Whether a match may be lost by both sides, as a [`MatchResult::DoubleForfeit`]. A format
    /// accepting one has to schedule on after it, e.g. with nobody moving on from it.
    ///
    /// By default not, since a format may need a winner.
    ///
    /// [`MatchResult::DoubleForfeit`]: crate::MatchResult::DoubleForfeit
    fn accepts_double_forfeits(&self) -> bool {
        false
    }

    /// Whether a ranking may join a division of this format once it has started, see
    /// [`AddLateEntrant`](crate::AddLateEntrant), which [`Self::take_late_entrant`] then fits in.
    /// A format pairing round by round, reading the rankings anew for each round, can, as can one
    /// scheduling every round at the start that fits the ranking into its rounds; one that placed
    /// every ranking in a bracket cannot.
    ///
    /// By default not.
    fn accepts_late_entrants(&self) -> bool {
        false
    }

    /// Fits in `ranking`, which has just joined the division of `phase` once it started (see
    /// [`Self::accepts_late_entrants`]): what to change of what is scheduled. By default nothing,
    /// the format pairing it from the next round it schedules on.
    ///
    /// The rules of [`Self::create_new_matches`] hold for what it adds, but for catch-ups
    /// ([`NewMatch::as_catch_up`]): a ranking may have a catch-up in a round next to its match
    /// there, at most one of each. It drops only open matches and byes of the division; a match
    /// it moves to another round is dropped and added there anew. Where it gives `ranking` no
    /// match or bye in a round paired so far, `ranking` misses it (see [`DivisionData::missed`]).
    /// It never gives `ranking` one in a round under way but where the opponent has a bye or in a
    /// catch-up, so that nobody else plays more than the rounds hold.
    fn take_late_entrant(&mut self, phase: &DivisionView<'_>, ranking: RankingId) -> Replan {
        let _ = (phase, ranking);
        Replan::default()
    }
}

dyn_clone::clone_trait_object!(PhaseFormat);

impl dyn PhaseFormat {
    /// Whether a match of this format may end in a [`MatchResult::Draw`]: unless it provides
    /// [`NoDraws`], which a format whose every match has to produce a winner does.
    ///
    /// A draw reported for a format that allows none is rejected, so
    /// [`PhaseFormat::create_new_matches`] never sees one.
    ///
    /// [`MatchResult::Draw`]: crate::entities::MatchResult::Draw
    pub fn allows_draws(&self) -> bool {
        !compatibility::provides_fact::<NoDraws>(self)
    }
}

/// The ranking criteria, in priority order, metrics and roles of the sides suggested for a phase.
/// Each config must belong to the corresponding axis. Suggestions are validated like user choices.
#[derive(Debug, Default)]
pub struct PhaseSuggestions {
    pub ranking: Vec<PluginConfig>,
    pub metrics: Vec<PluginConfig>,
    /// The criteria comparing entrants of the same place in different groups, in priority order,
    /// suggested only for a phase played in several, see
    /// [`PhasePlugins::default_value`](crate::plugins::PhasePlugins::default_value).
    pub across: Vec<PluginConfig>,
    /// Whether the sides of the matches have roles, see
    /// [`PhasePlugins::sides_have_roles`](crate::plugins::PhasePlugins::sides_have_roles).
    pub sides_have_roles: bool,
}

impl PhaseSuggestions {
    /// The comparison across groups of a format ranking by points: more points per match, which
    /// suits groups of different sizes, then more points.
    pub(crate) fn across_by_points() -> Vec<PluginConfig> {
        vec![
            PluginConfig::of::<MorePointsPerMatch>(),
            PluginConfig::of::<MorePoints>(),
        ]
    }
}

/// The tie breaks by the score, for entrants of equally many points, as a format ranking by points
/// suggests them.
struct ByScore {
    /// The criteria, in priority order: by the games, then by the points scored in them, each only
    /// where the match format tallies them; none without a score.
    criteria: Vec<PluginConfig>,
    /// The calculators of what the criteria read, each after those it reads from.
    metrics: Vec<PluginConfig>,
}

impl ByScore {
    /// The tie breaks by the tallies `match_format` provides.
    fn of(match_format: &dyn MatchFormat) -> Self {
        let mut by_score = Self {
            criteria: Vec::new(),
            metrics: Vec::new(),
        };
        if compatibility::provides_fact::<MatchTally<GamesWon>>(match_format) {
            by_score
                .criteria
                .push(PluginConfig::of::<HigherGamesDifference>());
            by_score.metrics.extend([
                PluginConfig::of::<GamesBalanceCalculator>(),
                PluginConfig::of::<GamesDifferenceCalculator>(),
            ]);
        }
        if compatibility::provides_fact::<MatchTally<PointsScored>>(match_format) {
            by_score.criteria.extend([
                PluginConfig::of::<HigherPointsDifference>(),
                PluginConfig::of::<MorePointsScored>(),
            ]);
            by_score.metrics.extend([
                PluginConfig::of::<PointsBalanceCalculator>(),
                PluginConfig::of::<PointsDifferenceCalculator>(),
            ]);
        }
        by_score
    }
}

/// The name of a stage of a phase, as a [`PhaseFormat`] names a match or a bye by, see
/// [`PhaseFormat::stage`]: the phrase of its key among the format's stages, e.g. `"final"`.
pub type Stage = Phrase;

/// What a [`PhaseFormat`] changes of what is scheduled when a ranking joins late, see
/// [`PhaseFormat::take_late_entrant`].
#[derive(Debug, Default)]
pub struct Replan {
    /// The open matches to drop.
    pub dropped_matches: Vec<MatchId>,
    /// The byes to drop.
    pub dropped_byes: Vec<ByeId>,
    /// The matches and byes to add.
    pub schedule: Schedule,
}

/// What a [`PhaseFormat`] schedules at once, see [`PhaseFormat::create_new_matches`].
#[derive(Debug, Default)]
pub struct Schedule {
    pub matches: Vec<NewMatch>,
    pub byes: Vec<Bye>,
}

impl From<Vec<NewMatch>> for Schedule {
    /// Schedules `matches` and no byes.
    fn from(matches: Vec<NewMatch>) -> Self {
        Self {
            matches,
            byes: Vec::new(),
        }
    }
}

mod bracket;
pub mod double_elimination;
pub mod dutch;
#[cfg(feature = "test-util")]
pub mod given_rounds;
mod length;
pub mod monster_dyp;
pub mod round_robin;
pub mod single_elimination;

pub(crate) use bracket::seeding_order;
pub use bracket::{Advance, Bracket, BracketPairing, BracketSide, PairingId, Seat};
// what an earlier version of a format, see `plugins::deprecated`, builds its bracket with
pub(crate) use bracket::{BracketBuilder, Source, phase_round};
pub use double_elimination::{DoubleElimination, DoubleEliminationRound};
pub use dutch::Dutch;
#[cfg(feature = "test-util")]
pub use given_rounds::{Answer, GivenRounds, Pairings};
pub use length::{Extent, Length};
pub use monster_dyp::MonsterDyp;
pub use round_robin::{RoundRobin, random_rounds::RandomRounds};
pub use single_elimination::{KnockoutRound, SingleElimination};

#[cfg(test)]
mod tests {
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;

    /// A format allows draws unless it provides that there are none, as the eliminations do.
    #[test]
    fn only_a_format_providing_no_draws_allows_none() {
        let allows = |format: Box<dyn PhaseFormat>| format.allows_draws();

        assert!(allows(Box::new(RoundRobin)));
        assert!(!allows(Box::new(SingleElimination::new())));
        assert!(!allows(Box::new(DoubleElimination::new())));
    }
}
