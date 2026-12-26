use std::{any::Any, collections::VecDeque, num::NonZeroU32};

use itertools::Itertools;
use plugin_factory::{PluginType, downcast_ref, schema::DependencyOrderedSet};
use rand::{RngExt as _, rngs::StdRng};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use vec1::Vec1;

#[cfg(feature = "test-util")]
pub(super) mod builder;

use super::seed::Entropy;
use crate::{
    Absence, Annotated, Bye, ByeId, ByeKind, Decision, EntrantId, Match, MatchId, MatchResult,
    NewMatch, Part, Ranking, RankingId, ResultReason, Seed, Sides, Standing, Standings, Team,
    WithoutRoles,
    map::{IdMap, Map},
    plugins::{
        PhasePlugins,
        match_format::MatchFormat,
        metrics_calculator::{BoxedMetric, MetricsCalculator, OldMetrics},
        phase_format::{PhaseFormat, Replan, Schedule},
        ranker::{HierarchicalRanker, SliceRanker},
    },
    type_map::TypeMap,
};

/// A part of a [`Phase`](crate::Phase) played on its own: its rankings, matches and byes, and its
/// own copy of the phase's plugins, which holds the state of its format and calculators.
#[derive(Debug)]
pub struct Division {
    plugins: PhasePlugins,
    data: DivisionData,
    number_base: u32,
}

/// Everything a [`Division`] holds but its plugins: its rankings, matches, byes, absences and
/// seed. Where the rankings stand depends on how the division ranks them, see
/// [`Division::standings`].
#[derive(Debug)]
pub struct DivisionData {
    rankings: IdMap<Ranking>,
    matches: IdMap<Match>,
    byes: IdMap<Bye>,
    absences: Vec<Absence>,
    /// Absences to the end, as [`Division::withdraw`] marks them.
    withdrawals: Vec<Absence>,
    /// The rounds rankings joining late missed, as [`Division::add_late`] marks them.
    missed: Vec<Absence>,
    seed: Seed,
}

impl DivisionData {
    /// The rankings of this division, ordered by their [`Ranking::initial_unique_rank`].
    pub fn rankings(&self) -> &IdMap<Ranking> {
        &self.rankings
    }

    pub fn matches(&self) -> &IdMap<Match> {
        &self.matches
    }

    /// The byes of this division, in the order they were scheduled in.
    pub fn byes(&self) -> &IdMap<Bye> {
        &self.byes
    }

    /// How many matches of `per_match` rankings each those not absent can play in the rounds
    /// `from..=to`, each at most one a round.
    pub(crate) fn matches_in_rounds(&self, from: NonZeroU32, to: u32, per_match: usize) -> usize {
        (from.get()..=to)
            .filter_map(NonZeroU32::new)
            .map(|round| {
                let present = self
                    .rankings
                    .keys()
                    .filter(|ranking| self.absence_of(**ranking, round).is_none())
                    .count();
                present / per_match
            })
            .sum()
    }

    /// The absences of the rankings of this division, in the order they were marked in; no two of
    /// a ranking cover the same round.
    pub fn absences(&self) -> &[Absence] {
        &self.absences
    }

    /// The withdrawals of the rankings of this division, each an absence to the end of the phase
    /// of [`AbsenceKind::Absent`](crate::AbsenceKind::Absent), from the first round the ranking
    /// had no result of when it withdrew, in the order they were made; at most one per ranking.
    /// A withdrawal goes before an [absence](Self::absences) of the same round.
    pub fn withdrawals(&self) -> &[Absence] {
        &self.withdrawals
    }

    /// The rounds the rankings of this division that joined it late missed: rounds paired when it
    /// joined in which its format gave it nothing, each run of them an absence of the kind it
    /// joined with, see [`AddLateEntrant`](crate::AddLateEntrant); in the order they joined.
    pub fn missed(&self) -> &[Absence] {
        &self.missed
    }

    /// Whether `ranking` has withdrawn, see [`Self::withdrawals`].
    pub fn is_withdrawn(&self, ranking: RankingId) -> bool {
        self.withdrawals
            .iter()
            .any(|withdrawal| withdrawal.ranking() == ranking)
    }

    /// The absence of `ranking` from `round`, if it is absent from it: its withdrawal, if it
    /// covers the round, else the rounds it [missed](Self::missed), else its absence.
    ///
    /// A [`PhaseFormat`] pairing round by round leaves a ranking out of a round it is absent from,
    /// with no match and no bye: the division gives it the bye of its absence. A match a format
    /// schedules for it all the same, e.g. one a bracket has to pair, is lost by forfeit at once.
    pub fn absence_of(&self, ranking: RankingId, round: NonZeroU32) -> Option<&Absence> {
        self.all_absences()
            .find(|absence| absence.ranking() == ranking && absence.covers(round))
    }

    /// The byes of the rankings absent from `round`, each of its absence's kind: what a format
    /// pairing round by round schedules for a round nobody is present in, which has no match or
    /// bye of its own to give the division the round.
    pub fn absence_byes(&self, round: NonZeroU32) -> Vec<Bye> {
        self.rankings
            .keys()
            .filter_map(|ranking| {
                let absence = self.absence_of(*ranking, round)?;
                Some(Bye::of_absence(*ranking, round, absence.kind()))
            })
            .collect()
    }

    /// The withdrawals, the rounds missed and the absences, in this order.
    pub(crate) fn all_absences(&self) -> impl Iterator<Item = &Absence> {
        self.withdrawals
            .iter()
            .chain(&self.missed)
            .chain(&self.absences)
    }

    /// Whether any ranking is absent from any round.
    fn has_absences(&self) -> bool {
        self.all_absences().next().is_some()
    }

    /// The seed of this division: that of its phase.
    pub fn seed(&self) -> Seed {
        self.seed
    }

    /// The random stream of the [`PhaseFormat`] of this division. Every call starts the same stream
    /// again, so a format draws everything it needs from a single one.
    pub fn rng(&self) -> StdRng {
        self.seed.rng(Entropy::PhaseFormat)
    }

    /// The random stream of the [`PhaseFormat`] of this division for the round `round`, for a
    /// format drawing its rounds one at a time: independent of the streams of the other rounds and
    /// of [`Self::rng`]. Every call with the same round starts the same stream again.
    pub fn rng_of_round(&self, round: NonZeroU32) -> StdRng {
        self.seed.rng(Entropy::PhaseFormatRound(round))
    }

    /// The random stream of the [`PhaseFormat`] of this division for fitting in `ranking`, which
    /// joined late (see [`PhaseFormat::take_late_entrant`]): independent of the other streams.
    /// Every call with the same ranking starts the same stream again.
    pub fn rng_of_late(&self, ranking: RankingId) -> StdRng {
        self.seed.rng(Entropy::LateEntrant(ranking))
    }

    /// A coin flip between the two sides of the pairing of `sides` in `round`, e.g. after both
    /// forfeited it: drawn from the seed of this division, so the same pairing always gives the
    /// same side.
    pub(crate) fn coin_flip(&self, sides: Sides<RankingId>, round: NonZeroU32) -> Team {
        let id = MatchId::derive([&sides.a, &sides.b], round);
        if self.seed.rng(Entropy::DoubleForfeit(id)).random_bool(0.5) {
            Team::A
        } else {
            Team::B
        }
    }

    /// Whether any match or bye has been scheduled in this division.
    pub fn has_schedule(&self) -> bool {
        !self.matches.is_empty() || !self.byes.is_empty()
    }

    /// The rounds in which any match or bye has been scheduled, each once.
    pub(crate) fn paired_rounds(&self) -> impl Iterator<Item = NonZeroU32> {
        self.matches
            .values()
            .map(Match::round)
            .chain(self.byes.values().map(Bye::round))
            .unique()
    }

    /// The round a withdrawal of `ranking` starts with: the first in which it has a match without
    /// a result, or else the first not paired yet.
    pub(crate) fn withdrawn_from(&self, ranking: RankingId) -> NonZeroU32 {
        self.matches
            .values()
            .filter(|r#match| !r#match.is_finished() && r#match.rankings().contains(&ranking))
            .map(Match::round)
            .min()
            .unwrap_or_else(|| {
                self.paired_rounds()
                    .max()
                    .map_or(NonZeroU32::MIN, |last| last.saturating_add(1))
            })
    }

    /// Whether any match or bye has been scheduled in `round`.
    pub(crate) fn is_paired(&self, round: NonZeroU32) -> bool {
        self.matches
            .values()
            .any(|r#match| r#match.round() == round)
            || self.byes.values().any(|bye| bye.round() == round)
    }

    /// Whether `ranking` has a match or a bye in `round`.
    pub(crate) fn has_slot(&self, ranking: RankingId, round: NonZeroU32) -> bool {
        self.matches
            .values()
            .any(|r#match| r#match.round() == round && r#match.rankings().contains(&ranking))
            || self
                .byes
                .values()
                .any(|bye| bye.round() == round && bye.ranking() == ranking)
    }

    /// Whether a ranking of `team` of `match` is absent from its round.
    pub(crate) fn is_absent_from(&self, r#match: &Match, team: Team) -> bool {
        r#match
            .rankings_of(team)
            .iter()
            .any(|ranking| self.absence_of(*ranking, r#match.round()).is_some())
    }

    /// Whether `match` was lost by forfeit since a side was absent from its round, rather than
    /// reported: such a result goes with its absence, and changes only with it.
    pub fn is_decided_by_absence(&self, r#match: &Match) -> bool {
        r#match.decision().is_some() && r#match.decision() == self.absences_decide(r#match).as_ref()
    }

    /// How the absences decide `match`, open or not, if a ranking absent from its round plays it:
    /// lost by forfeit by the absent side, or by both where each has one.
    pub(crate) fn absences_decide(&self, r#match: &Match) -> Option<Decision> {
        forfeit_by(Sides::from_fn(|team| self.is_absent_from(r#match, team)))
    }
}

/// How a match is lost by forfeit by the sides `absent`: by the absent side, by both where both
/// are, `None` where neither is.
pub(crate) fn forfeit_by(absent: Sides<bool>) -> Option<Decision> {
    match (absent.a, absent.b) {
        (false, false) => None,
        (true, true) => Some(Decision::new(MatchResult::DoubleForfeit)),
        (true, false) => Some(Decision::new(MatchResult::BWins).with_reason(ResultReason::FORFEIT)),
        (false, true) => Some(Decision::new(MatchResult::AWins).with_reason(ResultReason::FORFEIT)),
    }
}

impl DivisionData {
    /// Checks, with debug assertions, that the `matches` and `byes` a format scheduled can be
    /// added: they are of rankings of this division, their ids and the numbers of the matches are
    /// new and unique, and no ranking has two of them, or one and one already scheduled, in a
    /// round.
    fn debug_check(&self, matches: &[Match], byes: &[Bye]) {
        debug_assert!(
            matches
                .iter()
                .flat_map(Match::rankings)
                .copied()
                .chain(byes.iter().map(Bye::ranking))
                .all(|r| self.rankings.contains_key(&r))
        );
        debug_assert!(
            self.matches
                .keys()
                .copied()
                .chain(matches.iter().map(Match::id))
                .all_unique()
        );
        debug_assert!(
            self.byes
                .keys()
                .copied()
                .chain(byes.iter().map(Bye::id))
                .all_unique()
        );
        debug_assert!(
            self.matches
                .values()
                .chain(matches)
                .map(Match::number)
                .all_unique()
        );
        // a catch-up apart, every ranking has one match or bye in a round, and at most one
        // catch-up
        for catch_up in [false, true] {
            debug_assert!(
                self.matches
                    .values()
                    .chain(matches)
                    .filter(|m| m.is_catch_up() == catch_up)
                    .flat_map(|m| m.rankings().map(|r| (m.round(), *r)))
                    .chain(
                        self.byes
                            .values()
                            .chain(byes)
                            .filter(|_| !catch_up)
                            .map(|b| (b.round(), b.ranking()))
                    )
                    .all_unique()
            );
        }
    }
}

/// A division as its format sees it when scheduling: its data, its standings when asked for, and
/// its other plugins, to read but not to change: its match format, its metrics calculators and
/// its ranking.
#[derive(Debug, Clone, Copy)]
pub struct DivisionView<'a> {
    data: &'a DivisionData,
    ranking: &'a [Box<dyn SliceRanker>],
    metrics: &'a DependencyOrderedSet<dyn MetricsCalculator>,
    match_format: &'a dyn MatchFormat,
    sides_have_roles: bool,
}

impl<'a> DivisionView<'a> {
    pub(crate) fn new(
        data: &'a DivisionData,
        ranking: &'a [Box<dyn SliceRanker>],
        metrics: &'a DependencyOrderedSet<dyn MetricsCalculator>,
        match_format: &'a dyn MatchFormat,
        sides_have_roles: bool,
    ) -> Self {
        Self {
            data,
            ranking,
            metrics,
            match_format,
            sides_have_roles,
        }
    }

    /// Whether the phase gives the sides of its matches roles, see
    /// [`PhasePlugins::sides_have_roles`].
    pub fn sides_have_roles(&self) -> bool {
        self.sides_have_roles
    }

    pub fn data(&self) -> &'a DivisionData {
        self.data
    }

    /// The standings, sorted on every call: ask once and keep them.
    pub fn standings(&self) -> Standings<'a> {
        Standings::new(HierarchicalRanker::new(self.ranking).rank(self.data))
    }

    /// The slice rankers the standings are sorted by, in order.
    pub fn ranking(&self) -> &'a [Box<dyn SliceRanker>] {
        self.ranking
    }

    /// The metrics calculators, in the order they run in.
    pub fn metrics(&self) -> impl Iterator<Item = &'a dyn MetricsCalculator> {
        self.metrics.iter().map(|calculator| &**calculator)
    }

    /// The first metrics calculator that is a `C`, if any, e.g. to read how it is configured.
    pub fn calculator<C: PluginType>(&self) -> Option<&'a C> {
        self.metrics()
            .find_map(|calculator| downcast_ref(calculator))
    }

    pub fn match_format(&self) -> &'a dyn MatchFormat {
        self.match_format
    }
}

/// What an absence [`Division::absent`] marks is.
enum Marked {
    Absence,
    Withdrawal { voids_byes: bool },
    Missed,
}

/// A finished match or a reached bye, counted again by [`Division::recount`].
#[derive(Debug, Clone, Copy)]
enum Counted {
    Match(MatchId),
    Bye(ByeId),
}

impl Division {
    /// A division without rankings, matches and byes yet.
    pub(super) fn new(plugins: PhasePlugins, seed: Seed) -> Self {
        Self {
            data: DivisionData {
                rankings: IdMap::new(),
                matches: IdMap::new(),
                byes: IdMap::new(),
                absences: Vec::new(),
                withdrawals: Vec::new(),
                missed: Vec::new(),
                seed,
            },
            plugins,
            number_base: 0,
        }
    }

    /// The rankings, matches and seed of this division, i.e. everything but its plugins.
    pub fn data(&self) -> &DivisionData {
        &self.data
    }

    /// The standings of this division, sorted on every call: a caller reading them more than once
    /// keeps them.
    pub fn standings(&self) -> Standings<'_> {
        self.view().standings()
    }

    /// This division as its format sees it.
    pub(crate) fn view(&self) -> DivisionView<'_> {
        self.plugins.view(&self.data)
    }

    /// The plugins this division is played with: its format, match format, ranking and metrics,
    /// holding the state of its format and calculators.
    pub fn plugins(&self) -> &PhasePlugins {
        &self.plugins
    }

    /// Whether the side named first in `match`, a match of this division, has a role of its own,
    /// such as white in chess or playing at home: if the phase gives sides roles
    /// ([`PhasePlugins::sides_have_roles`]) and the match is not annotated [`WithoutRoles`].
    pub fn sides_have_roles(&self, r#match: &Match) -> bool {
        self.plugins.sides_have_roles() && r#match.annotation::<WithoutRoles>().is_none()
    }

    /// What the numbers its format asks for are relative to: the highest number of a match in the
    /// competition when this division started. A match asking for number `n` has number
    /// `number_base + n`, see [`NewMatch::with_number`].
    pub fn number_base(&self) -> u32 {
        self.number_base
    }

    /// The format the matches of this division are scheduled by, with its state.
    pub fn format(&self) -> &dyn PhaseFormat {
        self.plugins.format()
    }

    /// The match format of this division: what is entered for its matches.
    pub fn match_format(&self) -> &dyn MatchFormat {
        self.plugins.match_format()
    }

    /// Starts this division with a ranking of each of `field`, its entrants and their best lot, in
    /// seeding order, and schedules its first matches, numbered after `highest`, the highest
    /// number of a match in the competition, which is raised to the highest number given.
    pub(crate) fn start(&mut self, field: Vec<(Vec1<EntrantId>, NonZeroU32)>, highest: &mut u32) {
        self.number_base = *highest;
        self.set_rankings(field);
        self.schedule(highest);
    }

    /// Gives this division a ranking of each of `field`, its entrants and lot, ranked initially in
    /// this order, with the default value of every metric calculated for it.
    pub(super) fn set_rankings(&mut self, field: Vec<(Vec1<EntrantId>, NonZeroU32)>) {
        self.data.rankings = field
            .into_iter()
            .zip(NonZeroU32::MIN..)
            .map(|((entrants, lot), initial_unique_rank)| {
                Ranking::new(entrants, initial_unique_rank, lot)
            })
            .collect();
        self.initialize_metrics();
    }

    /// Gives every ranking of this division the default value of every metric calculated for it,
    /// once every calculator has [prepared](MetricsCalculator::prepare).
    fn initialize_metrics(&mut self) {
        let calculators = self.plugins.metrics().clone();
        for calculator in self.plugins.metrics_mut() {
            calculator.prepare(&calculators);
        }
        let ranking_ids: Vec<_> = self.data.rankings.keys().copied().collect();
        let metrics: Vec<_> = self
            .plugins
            .metrics()
            .iter()
            .flat_map(|metrics_calculator| {
                ranking_ids
                    .iter()
                    .map(move |ranking_id| (*ranking_id, metrics_calculator.default_metric_value()))
            })
            .collect();
        for (ranking_id, metric) in metrics {
            self.data
                .rankings
                .get_mut(&ranking_id)
                .expect("Ranking must exist")
                .metrics
                .insert_boxed(metric);
        }
    }

    /// Adds the matches and byes the format schedules next, numbered after `highest` (see
    /// [`Self::start`]), and updates the metrics for every new bye its ranking reaches. A new
    /// match of a ranking absent from its round is lost by forfeit at once, which schedules again.
    /// Nothing for a format [pairing when asked](PhaseFormat::pairs_when_asked), see
    /// [`Self::pair_round`].
    pub(crate) fn schedule(&mut self, highest: &mut u32) {
        let scheduled = self.schedule_once(highest);
        self.forfeit_absent(scheduled, highest);
    }

    /// Pairs round `round`, which [`Self::round_to_pair`] names, as the format pairs it when asked,
    /// as [`Self::schedule`] schedules.
    pub(crate) fn pair_round(&mut self, round: NonZeroU32, highest: &mut u32) {
        debug_assert_eq!(self.round_to_pair(), Some(round), "checked by `PairRound`");
        let scheduled = self.schedule_asked(highest);
        self.forfeit_absent(scheduled, highest);
    }

    /// The round the format of this division, one [pairing when
    /// asked](PhaseFormat::pairs_when_asked), pairs when asked now: once every match is finished,
    /// the one it names. `None` for a format scheduling on its own.
    pub fn round_to_pair(&self) -> Option<NonZeroU32> {
        let format = self.format();
        if !format.pairs_when_asked()
            || self
                .data
                .matches
                .values()
                .any(|r#match| !r#match.is_finished())
        {
            return None;
        }
        format.next_round(&self.data)
    }

    /// Whether this division has no match left to play and no [round to
    /// pair](Self::round_to_pair).
    pub fn is_finished(&self) -> bool {
        self.data
            .matches
            .values()
            .all(|r#match| r#match.is_finished())
            && self.round_to_pair().is_none()
    }

    /// How many matches this division has still to schedule, besides those scheduled already, as
    /// far as its format can tell (see [`PhaseFormat::matches_to_come`]); none once it is
    /// [finished](Self::is_finished).
    pub fn matches_to_come(&self) -> usize {
        if self.is_finished() {
            0
        } else {
            self.format().matches_to_come(&self.data)
        }
    }

    /// The last round of this division once started, be it scheduled yet or not, so how many rounds
    /// it plays, see [`PhaseFormat::last_round`]; `None` if its format cannot tell or it has too
    /// few rankings to play.
    pub fn last_round(&self) -> Option<NonZeroU32> {
        let format = self.format();
        if self.data.rankings.len() < format.min_entrants() {
            return None;
        }
        // a late entrant may take more rounds than so many rankings need
        let last = format.last_round(&self.data)?;
        Some(self.data.paired_rounds().fold(last, NonZeroU32::max))
    }

    /// Adds the matches and byes the format schedules next, as [`Self::schedule`] does, and the
    /// byes of the rankings absent from a round it schedules for the first time (see
    /// [`Self::gives_absence_byes`]), and returns the ids of the new matches. Nothing for a format
    /// pairing when asked.
    fn schedule_once(&mut self, highest: &mut u32) -> Vec<MatchId> {
        if self.format().pairs_when_asked() {
            return Vec::new();
        }
        self.schedule_asked(highest)
    }

    /// Whether a ranking absent from a round paired without it gets a bye of its absence: not in a
    /// bracket, which schedules a round match by match, so that it may still pair the ranking in
    /// it.
    fn gives_absence_byes(&self) -> bool {
        self.format().bracket().is_none()
    }

    /// Adds what the format schedules next, as [`Self::schedule_once`] does, also for a format
    /// pairing when asked.
    fn schedule_asked(&mut self, highest: &mut u32) -> Vec<MatchId> {
        let Schedule { matches, mut byes } = self.plugins.schedule(&self.data);
        let matches = self.number(matches, highest);
        self.data.debug_check(&matches, &byes);
        if self.gives_absence_byes() && self.data.has_absences() {
            let rounds = matches
                .iter()
                .map(Match::round)
                .chain(byes.iter().map(Bye::round))
                .unique()
                .filter(|round| !self.data.is_paired(*round))
                .collect_vec();
            for round in rounds {
                let paired = |ranking: RankingId| {
                    matches
                        .iter()
                        .any(|m| m.round() == round && m.rankings().contains(&ranking))
                        || byes
                            .iter()
                            .any(|b| b.round() == round && b.ranking() == ranking)
                };
                byes.extend(
                    self.data
                        .rankings
                        .keys()
                        .filter(|ranking| !paired(**ranking))
                        .filter_map(|ranking| {
                            let absence = self.data.absence_of(*ranking, round)?;
                            Some(Bye::of_absence(*ranking, round, absence.kind()))
                        })
                        .collect_vec(),
                );
            }
        }
        let new_match_ids: Vec<_> = matches.iter().map(Match::id).collect();
        let new_bye_ids: Vec<_> = byes.iter().map(Bye::id).collect();
        self.data.matches.extend(matches);
        self.data.byes.extend(byes);
        let reached = self.reach_byes(new_bye_ids);
        // A round of byes alone has no result to make the format schedule what follows, so it is
        // asked again at once. Where the format scheduled a match too, its result will; a format
        // pairing when asked is asked for the next round as for any.
        if new_match_ids.is_empty() && reached && !self.format().pairs_when_asked() {
            return self.schedule_once(highest);
        }
        new_match_ids
    }

    /// `matches` numbered as they ask, relative to the number base of this division, or else each
    /// with the number after `highest`, the highest number given in the competition so far, which
    /// is raised to the highest number given or kept by the format.
    fn number(&self, matches: Vec<NewMatch>, highest: &mut u32) -> Vec<Match> {
        let relative = |number: NonZeroU32| {
            number
                .checked_add(self.number_base)
                .expect("fewer matches than u32::MAX")
        };
        let reserved = self
            .format()
            .highest_number()
            .map_or(0, |number| number.get().saturating_add(self.number_base));
        *highest = matches
            .iter()
            .filter_map(NewMatch::number)
            .map(|number| relative(number).get())
            .fold(reserved.max(*highest), u32::max);
        matches
            .into_iter()
            .map(|r#match| {
                let number = r#match.number().map_or_else(
                    || {
                        *highest = highest.checked_add(1).expect("fewer matches than u32::MAX");
                        NonZeroU32::new(*highest).expect("one more than a number")
                    },
                    relative,
                );
                r#match.numbered(number)
            })
            .collect()
    }

    /// Loses by forfeit each open match of `candidates`, in this order, that a ranking absent from
    /// its round plays, and each match scheduled after that of which the same holds, in the order
    /// they are scheduled.
    fn forfeit_absent(&mut self, candidates: Vec<MatchId>, highest: &mut u32) {
        if !self.data.has_absences() {
            return;
        }
        let mut candidates = VecDeque::from(candidates);
        while let Some(match_id) = candidates.pop_front() {
            let r#match = &self.data.matches[&match_id];
            if r#match.is_finished() {
                continue;
            }
            if let Some(decision) = self.data.absences_decide(r#match) {
                self.enter(match_id, Part::new().with_decision(decision));
                candidates.extend(self.schedule_once(highest));
            }
        }
    }

    /// Marks `absence` and gives its ranking the bye of it for every round already paired without
    /// it, in place of one the format gave it (see [`Self::gives_absence_byes`]), and loses by
    /// forfeit every match of the ranking without a result in a round it covers, scheduling what
    /// follows, numbered after `highest` (see [`Self::start`]). A match of such a round lost by
    /// forfeit since its other side is absent is corrected in place to a double forfeit. The
    /// metrics are calculated anew by `calculators`, as configured for the phase, after such a
    /// correction and where a bye replaced had counted (see [`Self::recount`]).
    ///
    /// # Panics
    /// Panics if the ranking is not one of this division, or with debug assertions if it is
    /// already absent from a round `absence` covers.
    pub(crate) fn mark_absent(
        &mut self,
        absence: Absence,
        calculators: DependencyOrderedSet<dyn MetricsCalculator>,
        highest: &mut u32,
    ) {
        debug_assert!(
            self.data
                .all_absences()
                .all(|other| other.ranking() != absence.ranking() || !other.overlaps(&absence))
        );
        self.absent(absence, Marked::Absence, calculators, highest);
    }

    /// Withdraws `ranking` from the rest of the phase: absent to the end (see
    /// [`DivisionData::withdrawals`]) from the first round in which it has a match without a
    /// result, or else the first round not paired yet, as [`Self::mark_absent`] marks an absence;
    /// the results it has, also of later rounds, stay as they are, and so do the byes the format
    /// gave it, unless `voids_byes`.
    ///
    /// # Panics
    /// Panics if the ranking is not one of this division, or with debug assertions if it has
    /// withdrawn already.
    pub(crate) fn withdraw(
        &mut self,
        ranking: RankingId,
        voids_byes: bool,
        calculators: DependencyOrderedSet<dyn MetricsCalculator>,
        highest: &mut u32,
    ) {
        debug_assert!(!self.data.is_withdrawn(ranking));
        let from = self.data.withdrawn_from(ranking);
        let withdrawal = Absence::new(ranking, from, None, crate::AbsenceKind::Absent);
        let marked = Marked::Withdrawal { voids_byes };
        self.absent(withdrawal, marked, calculators, highest);
    }

    /// Adds a ranking of `entrants` with the lot `lot` to this division once it has started, at
    /// the initial unique rank `position`, the rankings from there on moving back by one, with the
    /// default value of every metric, and fits it in as its format says (see
    /// [`PhaseFormat::take_late_entrant`]): matches and byes dropped and added, new matches
    /// numbered after `highest` (see [`Self::start`]), the metrics calculated anew by
    /// `calculators`, as configured for the phase, where a bye counted is dropped. Where the
    /// format gives it nothing in the rounds paired so far, it is absent as `missed` from them
    /// (see [`DivisionData::missed`]), with a bye of that kind in each. A new match of a ranking
    /// absent from its round is lost by forfeit at once.
    ///
    /// # Panics
    /// Panics if `position` is beyond one more than the rankings, or if the format drops a match
    /// that is finished or does not exist. With debug assertions, if the division has a ranking
    /// of `entrants` already.
    pub(crate) fn add_late(
        &mut self,
        entrants: Vec1<EntrantId>,
        position: NonZeroU32,
        lot: NonZeroU32,
        missed: crate::AbsenceKind,
        calculators: DependencyOrderedSet<dyn MetricsCalculator>,
        highest: &mut u32,
    ) {
        let mut ranking = Ranking::new(entrants, position, lot);
        debug_assert!(!self.data.rankings.contains_key(&ranking.id));
        for calculator in self.plugins.metrics().iter() {
            ranking
                .metrics
                .insert_boxed(calculator.default_metric_value());
        }
        for other in self.data.rankings.values_mut() {
            if other.initial_unique_rank >= position {
                other.initial_unique_rank = other.initial_unique_rank.saturating_add(1);
            }
        }
        let id = ranking.id;
        self.data
            .rankings
            .insert_at(position.get() as usize - 1, ranking);
        let paired = self.data.paired_rounds().max();
        let replan = self.plugins.take_late_entrant(&self.data, id);
        let added = self.replan(replan, calculators.clone(), highest);
        // the rounds paired before without a match or bye of the ranking are missed, each run of
        // them one absence
        let without_slot = (1..=paired.map_or(0, NonZeroU32::get))
            .map(|round| NonZeroU32::new(round).unwrap())
            .filter(|round| !self.data.has_slot(id, *round))
            .collect_vec();
        let mut runs: Vec<(NonZeroU32, NonZeroU32)> = Vec::new();
        for round in without_slot {
            match runs.last_mut() {
                Some((_, last)) if last.get() + 1 == round.get() => *last = round,
                _ => runs.push((round, round)),
            }
        }
        for (first, last) in runs {
            let absence = Absence::new(id, first, Some(last), missed);
            self.absent(absence, Marked::Missed, calculators.clone(), highest);
        }
        self.forfeit_absent(added, highest);
    }

    /// Changes what is scheduled as `replan` says: its matches and byes dropped, then its new ones
    /// added as [`Self::schedule_once`] adds them, without asking the format; the metrics
    /// calculated anew by `calculators` where a bye counted is dropped. A bye added, or one whose
    /// ranking no longer has an open match before it, counts once reached. Returns the ids of the
    /// new matches.
    fn replan(
        &mut self,
        replan: Replan,
        calculators: DependencyOrderedSet<dyn MetricsCalculator>,
        highest: &mut u32,
    ) -> Vec<MatchId> {
        let Replan {
            dropped_matches,
            dropped_byes,
            schedule: Schedule { matches, byes },
        } = replan;
        for match_id in dropped_matches {
            let dropped = self
                .data
                .matches
                .remove(&match_id)
                .expect("a match dropped exists");
            assert!(!dropped.is_finished(), "a match dropped is open");
        }
        let mut recount = false;
        for bye_id in dropped_byes {
            let dropped = self
                .data
                .byes
                .remove(&bye_id)
                .expect("a bye dropped exists");
            recount |= dropped.reached;
        }
        if recount {
            self.recount(calculators);
        }
        let matches = self.number(matches, highest);
        self.data.debug_check(&matches, &byes);
        let new_match_ids = matches.iter().map(Match::id).collect();
        self.data.matches.extend(matches);
        self.data.byes.extend(byes);
        // the byes added, and those a match dropped held back
        let unreached = self
            .data
            .byes
            .values()
            .filter(|bye| !bye.reached)
            .map(Bye::id)
            .collect_vec();
        self.reach_byes(unreached);
        new_match_ids
    }

    /// Changes the matches of this division by hand as `change` says (see
    /// [`ChangeMatches`](crate::ChangeMatches)), as [`Self::replan`] changes them: the matches
    /// added numbered after `highest` (see [`Self::start`]), `calculators` as configured for the
    /// phase. Each stands where a match dropped of its round stood, in the order of both, so that
    /// the others keep their places in the round; one more than were dropped stands last.
    ///
    /// # Panics
    /// Panics if a match or bye dropped does not exist, or a match dropped is finished; with debug
    /// assertions, if what is added does not fit. [`ChangeMatches`](crate::ChangeMatches) checks
    /// all of it.
    pub(crate) fn change_matches(
        &mut self,
        change: &crate::ChangeMatches,
        calculators: DependencyOrderedSet<dyn MetricsCalculator>,
        highest: &mut u32,
    ) {
        let matches = change
            .added_matches()
            .iter()
            .map(crate::transitions::AddedMatch::scheduled);
        let byes = change.added_byes().iter();
        let mut dropped: Vec<(usize, NonZeroU32)> = change
            .dropped_matches()
            .iter()
            .filter_map(|id| self.data.matches.get_full(id))
            .map(|(place, _, r#match)| (place, r#match.round()))
            .collect();
        dropped.sort_unstable();
        let replan = Replan {
            dropped_matches: change.dropped_matches().iter().copied().collect(),
            dropped_byes: change.dropped_byes().iter().copied().collect(),
            schedule: Schedule {
                matches: matches.collect(),
                byes: byes.map(|bye| Bye::new(bye.ranking, bye.round)).collect(),
            },
        };
        let mut added = self.replan(replan, calculators, highest);
        let matches = &mut self.data.matches;
        let mut left_out = 0;
        for (place, round) in dropped {
            if let Some(next) = added.iter().position(|id| matches[id].round() == round) {
                let r#match = matches.remove(&added.remove(next)).expect("it was added");
                matches.insert_at(place - left_out, r#match);
            } else {
                left_out += 1;
            }
        }
    }

    /// Marks `absence` as [`Self::mark_absent`] says, as what `marked` says it is.
    fn absent(
        &mut self,
        absence: Absence,
        marked: Marked,
        calculators: DependencyOrderedSet<dyn MetricsCalculator>,
        highest: &mut u32,
    ) {
        let ranking = absence.ranking();
        assert!(self.data.rankings.contains_key(&ranking));
        // the matches of its rounds an absence of the other side lost already; a result reported
        // stays as it is
        let forced: Vec<_> = self
            .data
            .matches
            .values()
            .filter(|r#match| {
                absence.covers(r#match.round())
                    && r#match.rankings().contains(&ranking)
                    && self.data.is_decided_by_absence(r#match)
            })
            .map(Match::id)
            .collect();
        match marked {
            Marked::Absence => self.data.absences.push(absence),
            Marked::Withdrawal { .. } => self.data.withdrawals.push(absence),
            Marked::Missed => self.data.missed.push(absence),
        }
        let gives_byes = self.gives_absence_byes();
        let mut recount = !forced.is_empty();
        if gives_byes && !matches!(marked, Marked::Withdrawal { voids_byes: false }) {
            for bye in self.data.byes.values_mut().filter(|bye| {
                bye.kind == ByeKind::Allocated
                    && bye.ranking() == ranking
                    && absence.covers(bye.round())
            }) {
                bye.kind = ByeKind::Absence(absence.kind());
                recount |= bye.reached;
            }
        }
        let rounds = self
            .data
            .paired_rounds()
            .filter(|round| {
                gives_byes && absence.covers(*round) && !self.data.has_slot(ranking, *round)
            })
            .collect_vec();
        let byes = rounds
            .into_iter()
            .map(|round| Bye::of_absence(ranking, round, absence.kind()))
            .collect_vec();
        let bye_ids = byes.iter().map(Bye::id).collect_vec();
        self.data.byes.extend(byes);
        self.reach_byes(bye_ids);
        for match_id in forced {
            let decision = self
                .data
                .absences_decide(&self.data.matches[&match_id])
                .expect("the ranking is absent");
            let r#match = self.data.matches.get_mut(&match_id).unwrap();
            r#match.contest.enter(Part::new().with_decision(decision));
            self.tally(match_id);
        }
        if recount {
            self.recount(calculators);
        }
        let candidates = self
            .data
            .matches
            .values()
            .filter(|r#match| {
                !r#match.is_finished()
                    && absence.covers(r#match.round())
                    && r#match.rankings().contains(&ranking)
            })
            .sorted_by_key(|r#match| r#match.round())
            .map(Match::id)
            .collect();
        self.forfeit_absent(candidates, highest);
    }

    /// Marks those of the byes `candidates` (in this order) whose ranking has no open match in an
    /// earlier round as reached, and updates the metrics for each, as if they were matches reported
    /// as soon as they can be played. Returns whether it reached any.
    fn reach_byes(&mut self, candidates: impl IntoIterator<Item = ByeId>) -> bool {
        let mut reached = false;
        for bye_id in candidates {
            let bye = &self.data.byes[&bye_id];
            if bye.reached {
                continue;
            }
            let (ranking, round) = (bye.ranking(), bye.round());
            let blocked = self.data.matches.values().any(|r#match| {
                r#match.round() < round
                    && !r#match.is_finished()
                    && r#match.rankings().any(|r| *r == ranking)
            });
            if blocked {
                continue;
            }
            self.data.byes.get_mut(&bye_id).unwrap().reached = true;
            self.update_metrics(|metrics_calculator, data, old_metrics| {
                metrics_calculator.update_after_bye(data, &data.byes[&bye_id], old_metrics)
            });
            reached = true;
        }
        reached
    }

    /// Reports `decision` alone for the match `match_id`, see [`Division::report`].
    #[cfg(test)]
    pub(crate) fn report_match_result(&mut self, match_id: MatchId, decision: impl Into<Decision>) {
        self.report_match(match_id, Part::new().with_decision(decision));
    }

    /// Reports what was `entered` for the match `match_id` of this division standing alone, see
    /// [`Division::report`].
    #[cfg(test)]
    pub(crate) fn report_match(&mut self, match_id: MatchId, entered: Part) {
        let mut highest = self.highest_number();
        self.report(match_id, entered, &mut highest);
    }

    /// Schedules what the format schedules next in this division standing alone, see
    /// [`Division::schedule`].
    #[cfg(test)]
    pub(crate) fn create_new_matches(&mut self) {
        let mut highest = self.highest_number();
        self.schedule(&mut highest);
    }

    /// Pairs the round its format pairs next when asked in this division standing alone, see
    /// [`Division::pair_round`].
    ///
    /// # Panics
    /// Panics if there is no round to pair.
    #[cfg(test)]
    pub(crate) fn pair_next_round(&mut self) {
        let round = self.round_to_pair().expect("a round to pair");
        let mut highest = self.highest_number();
        self.pair_round(round, &mut highest);
    }

    /// Adds a ranking of `entrant` joining late to this division standing alone, last, see
    /// [`Division::add_late`], and returns its id.
    #[cfg(test)]
    pub(crate) fn join_late(&mut self, entrant: EntrantId) -> RankingId {
        let mut highest = self.highest_number();
        let position = NonZeroU32::new(self.data.rankings.len() as u32 + 1).unwrap();
        let calculators = self.plugins.metrics().clone();
        self.add_late(
            vec1::vec1![entrant],
            position,
            position,
            crate::AbsenceKind::Absent,
            calculators,
            &mut highest,
        );
        *self
            .data
            .rankings
            .keys()
            .nth(position.get() as usize - 1)
            .unwrap()
    }

    /// The highest number of a match of this division standing alone, or of those its format
    /// keeps.
    #[cfg(test)]
    fn highest_number(&self) -> u32 {
        self.data
            .matches
            .values()
            .map(|r#match| r#match.number().get())
            .chain(self.format().highest_number().map(NonZeroU32::get))
            .max()
            .unwrap_or(0)
    }

    /// Finishes the match `match_id` with what was `entered` for it: its decision, values and
    /// parts, as its [contest](Match::contest), and schedules what follows, numbered after
    /// `highest` (see [`Self::start`]).
    ///
    /// # Panics
    /// Panics if the match is finished, or `entered` has no decision.
    pub(crate) fn report(&mut self, match_id: MatchId, entered: Part, highest: &mut u32) {
        self.enter(match_id, entered);
        self.schedule(highest);
    }

    /// Finishes the match `match_id` with what was `entered` for it, as [`Self::report`] does, but
    /// schedules nothing.
    fn enter(&mut self, match_id: MatchId, entered: Part) {
        assert!(entered.decision().is_some(), "a report decides its match");
        let r#match = self.data.matches.get_mut(&match_id).unwrap();
        assert!(!r#match.is_finished());
        r#match.contest.enter(entered);
        self.tally(match_id);
        for ranking_id in self.data.matches[&match_id].rankings() {
            let ranking = self.data.rankings.get_mut(ranking_id).unwrap();
            ranking.played_matches.push(match_id);
        }
        self.update_metrics(|metrics_calculator, data, old_metrics| {
            metrics_calculator.update_after_match_result(
                data,
                &data.matches[&match_id],
                old_metrics,
            )
        });
        // only the byes of the match's rankings can have been reached by its result
        let rankings: Vec<_> = self.data.matches[&match_id].rankings().copied().collect();
        let candidates: Vec<_> = self
            .data
            .byes
            .values()
            .filter(|bye| !bye.reached && rankings.contains(&bye.ranking()))
            .map(Bye::id)
            .collect();
        self.reach_byes(candidates);
    }

    /// Corrects the finished match `match_id` in place to what was `entered` for it: its decision,
    /// values and parts, as its [contest](Match::contest), keeping everything scheduled. The
    /// metrics are calculated anew by `calculators`, as configured for the phase, over every
    /// finished match and reached bye, see [`Self::recount`].
    ///
    /// # Panics
    /// Panics if the match is not finished, or `entered` has no decision.
    pub(crate) fn correct(
        &mut self,
        match_id: MatchId,
        entered: Part,
        calculators: DependencyOrderedSet<dyn MetricsCalculator>,
    ) {
        assert!(
            entered.decision().is_some(),
            "a correction decides its match"
        );
        let r#match = self.data.matches.get_mut(&match_id).unwrap();
        assert!(r#match.is_finished());
        r#match.contest.enter(entered);
        self.tally(match_id);
        self.recount(calculators);
    }

    /// Tallies the finished match `match_id` as its match format does, unless it was not played.
    fn tally(&mut self, match_id: MatchId) {
        let r#match = &self.data.matches[&match_id];
        let tallies = if r#match.was_played() {
            self.plugins.match_format().tally(&self.data, r#match)
        } else {
            TypeMap::new()
        };
        self.data.matches.get_mut(&match_id).unwrap().tallies = tallies;
    }

    /// Calculates every metric anew by `calculators`: from its default value, as if every finished
    /// match was reported and every reached bye reached again, round by round, a round's matches
    /// before its byes. As the metrics do not depend on the order results come in (see
    /// [`MetricsCalculator`]), they are those the results and byes give.
    fn recount(&mut self, calculators: DependencyOrderedSet<dyn MetricsCalculator>) {
        self.plugins.set_metrics(calculators);
        for ranking in self.data.rankings.values_mut() {
            ranking.played_matches.clear();
        }
        self.initialize_metrics();
        let mut counted: Vec<_> = self
            .data
            .matches
            .values()
            .filter(|r#match| r#match.is_finished())
            .map(|r#match| (r#match.round(), Counted::Match(r#match.id())))
            .chain(
                self.data
                    .byes
                    .values()
                    .filter(|bye| bye.reached)
                    .map(|bye| (bye.round(), Counted::Bye(bye.id()))),
            )
            .collect();
        // stable, so the matches of a round keep their order, before its byes
        counted.sort_by_key(|(round, _)| *round);
        // a calculator must not see a bye as reached before it is counted
        for bye in self.data.byes.values_mut() {
            bye.reached = false;
        }
        for (_, counted) in counted {
            match counted {
                Counted::Match(match_id) => {
                    for ranking_id in self.data.matches[&match_id].rankings() {
                        let ranking = self.data.rankings.get_mut(ranking_id).unwrap();
                        ranking.played_matches.push(match_id);
                    }
                    self.update_metrics(|metrics_calculator, data, old_metrics| {
                        metrics_calculator.update_after_match_result(
                            data,
                            &data.matches[&match_id],
                            old_metrics,
                        )
                    });
                }
                Counted::Bye(bye_id) => {
                    self.data.byes.get_mut(&bye_id).unwrap().reached = true;
                    self.update_metrics(|metrics_calculator, data, old_metrics| {
                        metrics_calculator.update_after_bye(data, &data.byes[&bye_id], old_metrics)
                    });
                }
            }
        }
    }

    /// Runs every metrics calculator, in order, through `updates_of` and stores the metrics it
    /// returns, handing each calculator the metrics replaced by the ones before it.
    fn update_metrics(
        &mut self,
        mut updates_of: impl FnMut(
            &mut dyn MetricsCalculator,
            &DivisionData,
            &OldMetrics,
        ) -> Vec<(RankingId, BoxedMetric)>,
    ) {
        let mut old_metrics = OldMetrics::default();
        for metrics_calculator in self.plugins.metrics_mut() {
            let updates = updates_of(metrics_calculator, &self.data, &old_metrics);
            // check requirements of the update methods of MetricsCalculator
            debug_assert!(updates.iter().all(|(ranking_id, metric)| {
                let metric: &dyn Any = &**metric;
                self.data.rankings.contains_key(ranking_id)
                    && (&*metrics_calculator.default_metric_value() as &dyn Any).type_id()
                        == metric.type_id()
            }));

            for (ranking_id, metric) in updates {
                let old_metric = self
                    .data
                    .rankings
                    .get_mut(&ranking_id)
                    .expect("Ranking must exist")
                    .metrics
                    .insert_boxed(metric)
                    .unwrap();
                old_metrics.push(ranking_id, old_metric);
            }
        }
    }
}

// A division is saved as a phase was when its rankings stored their ranks and its data the order
// of its standings: they are computed when it is written, and read but dropped when it is read,
// since a format that is not self-describing cannot skip them.
impl Serialize for Division {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        #[serde(rename = "Division")]
        struct Saved<'a> {
            plugins: &'a PhasePlugins,
            data: SavedData<'a>,
            number_base: u32,
        }
        #[derive(Serialize)]
        #[serde(rename = "PhaseData")]
        struct SavedData<'a> {
            rankings: Vec<SavedRanking<'a>>,
            ranking_ids_ordered_by_unique_rank: Vec<RankingId>,
            matches: &'a IdMap<Match>,
            byes: &'a IdMap<Bye>,
            absences: &'a [Absence],
            withdrawals: &'a [Absence],
            missed: &'a [Absence],
            seed: Seed,
        }
        #[derive(Serialize)]
        #[serde(rename = "Ranking")]
        struct SavedRanking<'a> {
            id: RankingId,
            entrants: &'a Vec1<EntrantId>,
            initial_unique_rank: NonZeroU32,
            lot: NonZeroU32,
            unique_rank: NonZeroU32,
            rank: NonZeroU32,
            played_matches: &'a [MatchId],
            metrics: &'a TypeMap,
        }

        let standings = self.standings();
        let standing_of: Map<RankingId, &Standing> = standings
            .iter()
            .map(|standing| (standing.ranking().id(), standing))
            .collect();
        let rankings = self
            .data
            .rankings
            .values()
            .map(|ranking| {
                let standing = standing_of[&ranking.id];
                SavedRanking {
                    id: ranking.id,
                    entrants: &ranking.entrants,
                    initial_unique_rank: ranking.initial_unique_rank,
                    lot: ranking.lot,
                    unique_rank: standing.unique_rank(),
                    rank: standing.rank(),
                    played_matches: &ranking.played_matches,
                    metrics: &ranking.metrics,
                }
            })
            .collect();
        Saved {
            plugins: &self.plugins,
            data: SavedData {
                rankings,
                ranking_ids_ordered_by_unique_rank: standings
                    .iter()
                    .map(|standing| standing.ranking().id())
                    .collect(),
                matches: &self.data.matches,
                byes: &self.data.byes,
                absences: &self.data.absences,
                withdrawals: &self.data.withdrawals,
                missed: &self.data.missed,
                seed: self.data.seed,
            },
            number_base: self.number_base,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Division {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename = "Division")]
        struct Saved {
            plugins: PhasePlugins,
            data: SavedData,
            number_base: u32,
        }
        #[derive(Deserialize)]
        #[serde(rename = "PhaseData")]
        struct SavedData {
            rankings: Vec<SavedRanking>,
            #[serde(rename = "ranking_ids_ordered_by_unique_rank")]
            _ranking_ids_ordered_by_unique_rank: Vec<RankingId>,
            matches: IdMap<Match>,
            byes: IdMap<Bye>,
            #[serde(default)]
            absences: Vec<Absence>,
            #[serde(default)]
            withdrawals: Vec<Absence>,
            #[serde(default)]
            missed: Vec<Absence>,
            seed: Seed,
        }
        #[derive(Deserialize)]
        #[serde(rename = "Ranking")]
        struct SavedRanking {
            id: RankingId,
            entrants: Vec1<EntrantId>,
            initial_unique_rank: NonZeroU32,
            lot: NonZeroU32,
            #[serde(rename = "unique_rank")]
            _unique_rank: NonZeroU32,
            #[serde(rename = "rank")]
            _rank: NonZeroU32,
            played_matches: Vec<MatchId>,
            metrics: TypeMap,
        }

        let saved = Saved::deserialize(deserializer)?;
        let rankings = saved
            .data
            .rankings
            .into_iter()
            .map(|ranking| Ranking {
                id: ranking.id,
                entrants: ranking.entrants,
                initial_unique_rank: ranking.initial_unique_rank,
                lot: ranking.lot,
                played_matches: ranking.played_matches,
                metrics: ranking.metrics,
            })
            .collect();
        Ok(Division {
            plugins: saved.plugins,
            data: DivisionData {
                rankings,
                matches: saved.data.matches,
                byes: saved.data.byes,
                absences: saved.data.absences,
                withdrawals: saved.data.withdrawals,
                missed: saved.data.missed,
                seed: saved.data.seed,
            },
            number_base: saved.number_base,
        })
    }
}

#[cfg(test)]
mod tests {
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::{
        DivisionBuilder, MatchResult,
        plugins::metrics_calculator::test_utils::{self, match_id},
    };

    /// The played matches of the ranking with the given index in the ordering by initial unique
    /// rank.
    fn played(division: &Division, ranking_index: usize) -> &[MatchId] {
        division
            .data()
            .rankings()
            .values()
            .nth(ranking_index)
            .unwrap()
            .played_matches()
    }

    #[test]
    fn every_ranking_of_both_teams_plays_a_reported_match() {
        let matches = vec![(1, vec![0, 1], vec![2, 3]), (1, vec![4], vec![5])];
        let mut division = test_utils::phase_with(DivisionBuilder::new().add_players(6), matches);
        let match_id = match_id(&division, 1, &[0, 1], &[2, 3]);

        division.report_match_result(match_id, MatchResult::BWins);

        for ranking_index in 0..4 {
            assert_eq!(played(&division, ranking_index), [match_id]);
        }
        // the rankings of the other, still unreported match have played nothing
        assert!(played(&division, 4).is_empty());
        assert!(played(&division, 5).is_empty());
    }

    #[test]
    fn played_matches_are_in_the_order_they_were_reported_in() {
        let matches = vec![
            (1, vec![0], vec![1]),
            (1, vec![2], vec![3]),
            (2, vec![0], vec![2]),
            (2, vec![1], vec![3]),
            (3, vec![1], vec![2]),
        ];
        let mut division =
            test_utils::phase_with(DivisionBuilder::new().add_players(4), matches.clone());
        let match_ids: Vec<_> = matches
            .iter()
            .map(|(round, team_a, team_b)| match_id(&division, *round, team_a, team_b))
            .collect();
        let [m_0_1, m_2_3, m_0_2, m_1_3, m_1_2] = match_ids[..] else {
            unreachable!("five matches are scheduled")
        };

        // reported in the reverse order of the schedule
        for match_id in match_ids.iter().rev() {
            division.report_match_result(*match_id, MatchResult::AWins);
        }

        assert_eq!(played(&division, 0), [m_0_2, m_0_1]);
        assert_eq!(played(&division, 1), [m_1_2, m_1_3, m_0_1]);
        assert_eq!(played(&division, 2), [m_1_2, m_0_2, m_2_3]);
        assert_eq!(played(&division, 3), [m_1_3, m_2_3]);
    }
}
