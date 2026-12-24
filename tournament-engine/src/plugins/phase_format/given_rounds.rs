use std::{collections::HashMap, hash::Hash, num::NonZeroU32};

use plugin_factory::{Plugin, PluginType};
use serde::{Deserialize, Serialize};
use vec1::Vec1;

use crate::{
    Annotated, EntrantId, RankingId, Sides, WithoutRoles,
    entities::{Bye, DivisionData, DivisionView, Match, NewMatch, details::Part},
    plugins::{
        match_format::MatchFormat,
        phase_format::{Bracket, PhaseFormat, PhaseSuggestions, Schedule, Stage},
    },
    transitions::AddedMatch,
    type_map::TypeMap,
};

/// The matches and byes of a round, each named by entrants: a side of a match by one entrant of
/// each of its rankings, side A first, and a bye by one entrant of its ranking.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Pairings {
    pub matches: Vec<Sides<Vec1<EntrantId>>>,
    pub byes: Vec<EntrantId>,
    /// The indices in `matches` of the matches whose sides have no roles, scheduled annotated
    /// [`WithoutRoles`].
    #[serde(default)]
    pub without_roles: Vec<usize>,
}

impl Pairings {
    /// Whether these are the pairings of `other`, in any order of the matches and byes: the same
    /// sides, each side A of a match side A again, and the same byes, whether sides have roles or
    /// not.
    pub fn same_as(&self, other: &Self) -> bool {
        fn counted<T: Eq + Hash>(items: &[T]) -> HashMap<&T, usize> {
            let mut counts = HashMap::new();
            for item in items {
                *counts.entry(item).or_default() += 1;
            }
            counts
        }
        counted(&self.matches) == counted(&other.matches)
            && counted(&self.byes) == counted(&other.byes)
    }
}

/// What the inner format of a [`GivenRounds`] scheduled when asked: its matches and byes, each
/// with its round, in the order it scheduled them, named by entrants as in [`Pairings`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Answer {
    pub matches: Vec<(NonZeroU32, Sides<Vec1<EntrantId>>)>,
    pub byes: Vec<(NonZeroU32, EntrantId)>,
}

impl Answer {
    /// What `schedule` schedules in `data`, named by the first entrant of each ranking.
    fn of(schedule: &Schedule, data: &DivisionData) -> Self {
        let entrant_of = |ranking: &RankingId| data.rankings()[ranking].entrants()[0];
        let entrants_of = |rankings: &Vec1<RankingId>| rankings.mapped_ref(entrant_of);
        Self {
            matches: schedule
                .matches
                .iter()
                .map(|r#match| {
                    let sides =
                        Sides::new(entrants_of(r#match.team_a()), entrants_of(r#match.team_b()));
                    (r#match.round(), sides)
                })
                .collect(),
            byes: schedule
                .byes
                .iter()
                .map(|bye| (bye.round(), entrant_of(&bye.ranking())))
                .collect(),
        }
    }

    /// Whether the inner format scheduled nothing.
    pub fn is_empty(&self) -> bool {
        self.matches.is_empty() && self.byes.is_empty()
    }

    /// The matches and byes of round `round` the inner format scheduled.
    pub fn round(&self, round: NonZeroU32) -> Pairings {
        Pairings {
            matches: self
                .matches
                .iter()
                .filter(|(of, _)| *of == round)
                .map(|(_, sides)| sides.clone())
                .collect(),
            byes: self
                .byes
                .iter()
                .filter(|(of, _)| *of == round)
                .map(|(_, entrant)| *entrant)
                .collect(),
            without_roles: Vec::new(),
        }
    }
}

/// A format playing given rounds, and asking another format, its inner format, what it would
/// schedule instead: to compare a format with the pairings of another program, or to play a format
/// on from a given start.
///
/// The given rounds are scheduled one after the other, round 1 at the start and each further one
/// once every match scheduled before it is finished, or, where the inner format [pairs when
/// asked](PhaseFormat::pairs_when_asked), each when asked to. A given round pairing nobody is
/// scheduled as the byes of the rankings absent from it ([`DivisionData::absence_byes`]), so they
/// must be marked absent before it is. Before scheduling a round, and once the last one is
/// finished, the inner format is asked what it would schedule from the division as it is then, and
/// its [`Answer`] is kept ([`Self::answers`]) but not scheduled. After the given rounds the phase
/// is finished, or, [`then_inner`](Self::then_inner), the inner format schedules from there on, its
/// answer after the last given round scheduled as it gave it. It takes a double forfeit, which the
/// given rounds may hold; everything else of [`PhaseFormat`] is the inner format's.
///
/// This only makes sense with an inner format that derives everything it schedules from the
/// [`DivisionView`], as the Monster DYP does: one keeping state of its own, such as a knockout's
/// bracket, builds it from answers that were never scheduled.
///
/// Not offered in the catalog: a phase of it holds the rounds in its configuration, which suits a
/// test but not a saved competition.
///
/// Requires the `test-util` feature.
///
/// # Panics
/// When scheduling, if a given round names an entrant no ranking of the division has, or pairs
/// nobody while nobody is absent from it.
#[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_engine::given_rounds",
    label = "given rounds",
    description = "rounds given in advance, asking another format what it would schedule"
)]
pub struct GivenRounds {
    #[plugin(label = "format asked")]
    inner: Box<dyn PhaseFormat>,
    #[plugin(skip)]
    #[serde(default)]
    rounds: Vec<Pairings>,
    #[plugin(skip)]
    #[serde(default)]
    then_inner: bool,
    #[plugin(skip)]
    #[serde(default)]
    answers: Vec<Answer>,
}

impl GivenRounds {
    /// Plays `rounds`, round 1 first, asking `inner` before each and after the last, then stops.
    pub fn new(inner: Box<dyn PhaseFormat>, rounds: Vec<Pairings>) -> Self {
        Self {
            inner,
            rounds,
            then_inner: false,
            answers: Vec::new(),
        }
    }

    /// Lets the inner format schedule after the given rounds, instead of stopping.
    pub fn then_inner(mut self) -> Self {
        self.then_inner = true;
        self
    }

    /// What the inner format answered so far: the answer before given round `n` at index `n - 1`,
    /// and that once the last one is finished at the index of the number of given rounds.
    pub fn answers(&self) -> &[Answer] {
        &self.answers
    }

    /// The inner format.
    pub fn inner(&self) -> &dyn PhaseFormat {
        &*self.inner
    }
}

// tagged for `typetag` like a registered plugin, but kept out of the catalog, so that no consumer
// offers it
#[typetag::serde(name = <GivenRounds as PluginType>::ID)]
impl PhaseFormat for GivenRounds {
    fn create_new_matches(&mut self, phase: &DivisionView<'_>) -> Schedule {
        let data = phase.data();
        let scheduled = scheduled(data);
        if scheduled > self.rounds.len() {
            // after the given rounds, the inner format schedules on
            return self.inner.create_new_matches(phase);
        }
        // the inner format is asked once per round, when it is complete; again once a result of
        // it is corrected, its answer would be of another history
        if !data.matches().values().all(Match::is_finished) || self.answers.len() > scheduled {
            return Schedule::default();
        }
        let answer = self.inner.create_new_matches(phase);
        self.answers.push(Answer::of(&answer, data));
        let Some(given) = self.rounds.get(scheduled) else {
            return if self.then_inner {
                answer
            } else {
                Schedule::default()
            };
        };
        let round = u32::try_from(scheduled + 1)
            .ok()
            .and_then(NonZeroU32::new)
            .expect("fewer than 2^32 rounds");
        if given.matches.is_empty() && given.byes.is_empty() {
            let byes = data.absence_byes(round);
            assert!(
                !byes.is_empty(),
                "given round {round} pairs nobody, and nobody is absent from it"
            );
            return Schedule {
                matches: Vec::new(),
                byes,
            };
        }
        let ranking_of = rankings_of(data);
        let rankings = |entrants: &Vec1<EntrantId>| entrants.mapped_ref(|e| ranking_of(*e));
        Schedule {
            matches: given
                .matches
                .iter()
                .enumerate()
                .map(|(index, sides)| {
                    let r#match = NewMatch::new(rankings(&sides.a), rankings(&sides.b), round);
                    if given.without_roles.contains(&index) {
                        r#match.with_annotation(WithoutRoles)
                    } else {
                        r#match
                    }
                })
                .collect(),
            byes: given
                .byes
                .iter()
                .map(|&entrant| Bye::new(ranking_of(entrant), round))
                .collect(),
        }
    }

    fn suggestions(&self, match_format: &dyn MatchFormat) -> PhaseSuggestions {
        self.inner.suggestions(match_format)
    }

    fn pairs_when_asked(&self) -> bool {
        self.inner.pairs_when_asked()
    }

    /// The given round after the last one scheduled, or the round of the answer once the last one
    /// is finished; after them, the inner format's.
    fn next_round(&self, phase: &DivisionData) -> Option<NonZeroU32> {
        let scheduled = scheduled(phase);
        if scheduled > self.rounds.len() {
            return self.inner.next_round(phase);
        }
        if self.answers.len() > scheduled {
            return None;
        }
        u32::try_from(scheduled + 1).ok().and_then(NonZeroU32::new)
    }

    fn min_entrants(&self) -> usize {
        self.inner.min_entrants()
    }

    fn stage(&self, annotations: &TypeMap) -> Option<Stage> {
        self.inner.stage(annotations)
    }

    fn round_stage(&self, stages: &[Stage]) -> Option<Stage> {
        self.inner.round_stage(stages)
    }

    fn bracket(&self) -> Option<&Bracket> {
        self.inner.bracket()
    }

    fn highest_number(&self) -> Option<NonZeroU32> {
        self.inner.highest_number()
    }

    fn matches_to_come(&self, phase: &DivisionData) -> usize {
        self.inner.matches_to_come(phase)
    }

    fn reads_seeding(&self) -> bool {
        self.inner.reads_seeding()
    }

    fn has_basic_divisions(&self) -> bool {
        self.inner.has_basic_divisions()
    }

    fn accepts_correction(&self, phase: &DivisionData, r#match: &Match, corrected: &Part) -> bool {
        self.inner.accepts_correction(phase, r#match, corrected)
    }

    fn accepts_changed_matches(&self, phase: &DivisionData, added: &[AddedMatch]) -> bool {
        self.inner.accepts_changed_matches(phase, added)
    }

    fn accepts_double_forfeits(&self) -> bool {
        true
    }
}

/// How many rounds `data` has scheduled.
fn scheduled(data: &DivisionData) -> usize {
    data.matches()
        .values()
        .map(Match::round)
        .chain(data.byes().values().map(Bye::round))
        .max()
        .map_or(0, |round| round.get() as usize)
}

/// The ranking of each entrant of the division.
fn rankings_of(data: &DivisionData) -> impl Fn(EntrantId) -> RankingId {
    let rankings: HashMap<EntrantId, RankingId> = data
        .rankings()
        .values()
        .flat_map(|ranking| ranking.entrants().iter().map(|&e| (e, ranking.id())))
        .collect();
    move |entrant| {
        *rankings
            .get(&entrant)
            .unwrap_or_else(|| panic!("{entrant:?} is in no ranking of the division"))
    }
}

#[cfg(test)]
mod tests;
