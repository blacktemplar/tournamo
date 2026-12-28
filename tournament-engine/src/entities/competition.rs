use std::num::NonZeroU32;

use indexmap::IndexSet;
use itertools::Itertools;
use plugin_factory::{compatibility::Declaration, draft::Draft};
use rand::{RngExt, seq::SliceRandom};
use serde::{Deserialize, Serialize};
use vec1::{Vec1, vec1};

use super::seed::Entropy;
#[cfg(doc)]
use crate::plugins::teams::Teams;
use crate::{
    Columns, Entrant, EntrantId, Match, MatchId, Origin, Part, Phase, PhaseId, PhaseStanding,
    Qualifier, Ranking, RankingId, Seed, Source, SourceOf,
    map::{IdAble, IdMap, Map},
    plugins::{PhasePlugins, teams::TeamsView, template::TemplateOrigin},
};

/// A competition: its entrants, its phases, and the random seed everything random in it derives
/// from.
#[derive(Default, Serialize, Deserialize)]
pub struct Competition {
    entrants: IdMap<Entrant>,
    phases: IdMap<Phase>,
    started: bool,
    seed: Seed,
    /// The entrants by lot, best first; empty until the competition starts.
    lots: Vec<EntrantId>,
    /// The entrants in the order of the registration, best first; empty until the competition
    /// starts.
    registration: Vec<EntrantId>,
    /// The highest number of a match so far, or kept for the matches of a division, 0 for none.
    highest_number: u32,
    /// The entrants withdrawn, in the order they withdrew.
    #[serde(default)]
    withdrawn: Vec<EntrantId>,
    /// The entrants who joined after the start, in the order they joined, each with the place by
    /// rating they joined at, see [`AddLateEntrant`](crate::AddLateEntrant).
    #[serde(default)]
    joined_late: Vec<(EntrantId, Option<NonZeroU32>)>,
    /// The names of the places open, see [`SetPlaces`](crate::SetPlaces).
    #[serde(default)]
    open_places: IndexSet<String>,
    /// The matches started, in the order they were, each with its place, if any, and whatever
    /// became of the match: whether it is played is only told on reading ([`Self::playing`]), so
    /// that reporting its result need not know of starts.
    #[serde(default)]
    started_matches: IdMap<StartedMatch>,
    /// See [`Self::round_at_once`].
    #[serde(default)]
    round_at_once: bool,
}

/// A match started, see [`Competition::playing`].
#[derive(Debug, Clone, Serialize, Deserialize)]
struct StartedMatch {
    phase_id: PhaseId,
    match_id: MatchId,
    /// The name of the place it was started at last, if any.
    place: Option<String>,
}

impl IdAble for StartedMatch {
    type Id = (PhaseId, MatchId);

    fn id(&self) -> Self::Id {
        (self.phase_id, self.match_id)
    }
}

/// A row of the overall standings of a phase as it counts in the competition, see
/// [`Competition::rows_as_taken`].
struct RowAsTaken<'a> {
    standing: PhaseStanding<'a>,
    /// The place it counts at: the one a started phase took it at, or else one of those left.
    place: NonZeroU32,
    /// The phase it went on to, or will once that starts.
    taker: Option<PhaseId>,
}

/// Where an entrant is placed in the competition, see [`Competition::ranking`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Placed {
    pub entrant: EntrantId,
    /// One more than the rows placed before the entrant's, a team one row; shared by entrants
    /// placed equal.
    pub place: NonZeroU32,
    /// The latest started phase the entrant is in, which places them; for an entrant of the
    /// registration waiting for a phase not started yet, that phase.
    pub phase: PhaseId,
    /// The ranking of the entrant in that phase, `None` while it has not started.
    pub ranking: Option<RankingId>,
}

impl Competition {
    pub fn is_started(&self) -> bool {
        self.started
    }

    pub fn entrants(&self) -> &IdMap<Entrant> {
        &self.entrants
    }

    pub(crate) fn add_entrant(&mut self, entrant: Entrant) {
        self.entrants.insert(entrant);
    }

    pub(crate) fn remove_entrant(&mut self, entrant_id: &EntrantId) {
        self.entrants.remove(entrant_id);
    }

    pub(crate) fn set_seed(&mut self, seed: Seed) {
        self.seed = seed;
    }

    pub fn seed(&self) -> Seed {
        self.seed
    }

    /// Every entrant, ordered by lot, drawn when the competition starts, those joining later
    /// after them in the order they joined (see [`AddLateEntrant`](crate::AddLateEntrant)); empty
    /// before. The lot breaks every tie nothing else breaks, see
    /// [`Ranking::lot`](crate::Ranking::lot).
    pub fn lots(&self) -> &[EntrantId] {
        &self.lots
    }

    /// The registration, what [`SourceOf::Registration`] takes places of: every entrant of the
    /// start (not those joining later, see [`AddLateEntrant`](crate::AddLateEntrant)), in the
    /// order the start gave (see [`StartCompetition`](crate::StartCompetition)), its tiers in
    /// order, each by lot, then everyone else by lot. Empty before the start; without an order
    /// given it is [`Self::lots`] of the start.
    pub fn registration(&self) -> &[EntrantId] {
        &self.registration
    }

    /// The entrants withdrawn from the competition, in the order they withdrew, see
    /// [`WithdrawEntrant`](crate::WithdrawEntrant).
    pub fn withdrawn(&self) -> &[EntrantId] {
        &self.withdrawn
    }

    /// The names of the places matches can be started at, in the order given, see
    /// [`SetPlaces`](crate::SetPlaces).
    pub fn open_places(&self) -> impl ExactSizeIterator<Item = &str> {
        self.open_places.iter().map(String::as_str)
    }

    /// Whether the matches of a round are played at once, each at a place of its own, e.g. at the
    /// boards of a chess tournament, rather than one after another at the places falling free. Then
    /// a consumer has no need to start them.
    pub fn round_at_once(&self) -> bool {
        self.round_at_once
    }

    /// The matches played now, i.e. started (see [`StartMatch`](crate::StartMatch)) and without a
    /// result, in the order they were started: each with its phase and the name of its place, if it
    /// has one. Several may be at one place, which need not be one of [`Self::open_places`].
    pub fn playing(&self) -> impl Iterator<Item = (PhaseId, &Match, Option<&str>)> {
        self.started_matches.values().filter_map(|started| {
            let r#match = self.open_match(started.phase_id, &started.match_id)?;
            Some((started.phase_id, r#match, started.place.as_deref()))
        })
    }

    /// Whether the match `id` of the phase `phase` is played now, see [`Self::playing`].
    pub fn is_playing(&self, phase: PhaseId, id: MatchId) -> bool {
        self.started_matches.contains_key(&(phase, id)) && self.open_match(phase, &id).is_some()
    }

    /// The name of the place the match `id` of the phase `phase` is played at now, see
    /// [`Self::playing`]; `None` if it is not played or at no place.
    pub fn place_of(&self, phase: PhaseId, id: MatchId) -> Option<&str> {
        let started = self.started_matches.get(&(phase, id))?;
        self.open_match(phase, &id).and(started.place.as_deref())
    }

    /// The match `id` of the phase `phase`, if it is there and has no result.
    fn open_match(&self, phase: PhaseId, id: &MatchId) -> Option<&Match> {
        let (_, division) = self.phases.get(&phase)?.division_of(id)?;
        let r#match = &division.data().matches()[id];
        (!r#match.is_finished()).then_some(r#match)
    }

    pub(crate) fn set_places(&mut self, places: IndexSet<String>, round_at_once: bool) {
        self.open_places = places;
        self.round_at_once = round_at_once;
    }

    /// Starts the match at `place`, if any, or moves it there if it is started.
    pub(crate) fn start_match(
        &mut self,
        phase_id: PhaseId,
        match_id: MatchId,
        place: Option<String>,
    ) {
        self.started_matches.insert(StartedMatch {
            phase_id,
            match_id,
            place,
        });
    }

    /// The latest started phase `entrant` plays in, which places them, with the index of their
    /// division and their ranking there; `None` if they play in no started phase.
    pub fn latest_phase_of(&self, entrant: &EntrantId) -> Option<(&Phase, usize, RankingId)> {
        self.phases.values().rev().find_map(|phase| {
            phase
                .divisions()
                .iter()
                .enumerate()
                .find_map(|(index, division)| {
                    let ranking = division
                        .data()
                        .rankings()
                        .values()
                        .find(|ranking| ranking.entrants().contains(entrant))?;
                    Some((phase, index, ranking.id()))
                })
        })
    }

    /// Withdraws `entrant`: their ranking of the latest started phase they play in withdraws from
    /// the rest of it, see [`Phase::withdraw`], and a phase not started yet takes no place of the
    /// registration with them. `voids_byes` as [`Division::withdraw`] takes it.
    pub(crate) fn withdraw(&mut self, entrant: EntrantId, voids_byes: bool) {
        self.withdrawn.push(entrant);
        let latest = self
            .latest_phase_of(&entrant)
            .map(|(phase, index, ranking)| {
                (phase.id(), index, ranking, self.held_place(phase, ranking))
            });
        if let Some((phase, index, ranking, held)) = latest
            && !self.phases[&phase].divisions()[index]
                .data()
                .is_withdrawn(ranking)
        {
            self.phases
                .get_mut(&phase)
                .expect("the phase exists")
                .withdraw(index, ranking, held, voids_byes, &mut self.highest_number);
        }
    }

    /// Adds `entrant` to the competition once it has started, with the lot after every other, and
    /// a ranking of theirs to a division of the phase `phase_id`, see [`Phase::add_late`], rated
    /// as the entrant at `place` in the registration, before them, or after everyone without a
    /// place; they take no place of the registration.
    ///
    /// # Panics
    /// Panics if there is no such phase, or as [`Phase::add_late`] does.
    pub(crate) fn add_late_entrant(
        &mut self,
        entrant: Entrant,
        phase_id: PhaseId,
        place: Option<NonZeroU32>,
        missed: crate::AbsenceKind,
    ) {
        let id = entrant.id();
        self.entrants.insert(entrant);
        self.lots.push(id);
        self.joined_late.push((id, place));
        let lot = self.lot(&id).expect("the entrant has a lot");
        let orders: Map<EntrantId, _> = self
            .entrants
            .keys()
            .map(|entrant| (*entrant, self.rating_order(entrant)))
            .collect();
        let rated_above = |ranking: &Ranking| orders[ranking.entrants().first()] < orders[&id];
        let phase = self.phases.get_mut(&phase_id).expect("the phase exists");
        phase.add_late(id, lot, missed, rated_above, &mut self.highest_number);
    }

    /// Where `entrant` stands in the order of the ratings: one of the registration by their place
    /// in it, one who joined late just before the entrant at the place they joined at, after those
    /// joining there before, or after everyone if they joined without one.
    fn rating_order(&self, entrant: &EntrantId) -> (u32, bool, usize) {
        if let Some(index) = self.registration.iter().position(|e| e == entrant) {
            return (index as u32 + 1, true, 0);
        }
        self.joined_late
            .iter()
            .position(|(e, _)| e == entrant)
            .map_or((u32::MAX, true, usize::MAX), |index| {
                let place = self.joined_late[index].1.map_or(u32::MAX, NonZeroU32::get);
                (place, false, index)
            })
    }

    /// The place the ranking `ranking` of `phase` holds once it withdraws (see
    /// [`PhaseStanding::place`]): its place, if `phase` is finished and a started phase took places
    /// of it after that one, so that nobody moves up past those.
    fn held_place(&self, phase: &Phase, ranking: RankingId) -> Option<NonZeroU32> {
        if !phase.is_finished() {
            return None;
        }
        let place = phase
            .standings()
            .iter()
            .find(|standing| standing.ranking().id() == ranking)?
            .place();
        self.phases
            .values()
            .any(|taker| {
                taker.is_started()
                    && taker.sources().iter().any(|source| {
                        source.of() == SourceOf::Phase(phase.id())
                            && source.to().is_none_or(|to| to > place)
                    })
            })
            .then_some(place)
    }

    /// The lot of `entrant`, i.e. their place in [`Self::lots`]; `None` before the start.
    pub fn lot(&self, entrant: &EntrantId) -> Option<NonZeroU32> {
        self.lots
            .iter()
            .position(|e| e == entrant)
            .map(|index| NonZeroU32::new(index as u32 + 1).expect("one more than an index"))
    }

    pub(crate) fn add_phase(
        &mut self,
        id: PhaseId,
        name: Option<String>,
        sources: Vec1<Source>,
        plugins: PhasePlugins,
        columns: Columns,
        template: Option<TemplateOrigin>,
    ) {
        let seed = Seed::new(self.seed.rng(id).random());
        self.phases.insert(Phase::new(
            id, name, sources, plugins, columns, template, seed,
        ));
    }

    /// Declares the facts that hold for a phase of this competition taking its entrants from
    /// `sources` before any of its plugins declare theirs, i.e. the context of its
    /// [`PhasePlugins`] for a [`Draft`] and for [`plugin_factory::compatibility`], see
    /// [`PhasePlugins::draft`].
    pub(crate) fn declare_phase_context(&self, sources: &[Source], declaration: &mut Declaration) {
        PhasePlugins::declare_context(self.entrants_per_qualifier(sources), declaration);
    }

    /// A draft of the plugins of a phase of this competition taking its entrants from `sources`,
    /// with nothing answered yet: [`PhasePlugins::draft`] of how many entrants each of their
    /// qualifiers stands for ([`Self::entrants_per_qualifier`]). Building [`PhasePlugins`] from it
    /// is the way to make them, see their example.
    pub fn phase_draft(&self, sources: &[Source]) -> Draft<PhasePlugins> {
        PhasePlugins::draft(self.entrants_per_qualifier(sources))
    }

    /// How many entrants each qualifier of a field taken from `sources` stands for: one for the
    /// registration, for a phase as many as each of its rankings, see
    /// [`Self::entrants_per_ranking`]. `None` if the sources send qualifiers of different sizes,
    /// take places of a phase this competition does not have, or are none.
    pub fn entrants_per_qualifier(&self, sources: &[Source]) -> Option<NonZeroU32> {
        entrants_per_qualifier(sources, |phase| self.entrants_per_ranking(phase))
    }

    /// How many entrants each ranking of the phase `phase_id` stands for: what its teams make of
    /// the qualifiers coming in, see [`Teams::entrants_per_team`]. `None` if there is no such
    /// phase or its teams are not all of one size.
    pub fn entrants_per_ranking(&self, phase_id: &PhaseId) -> Option<NonZeroU32> {
        let phase = self.phase(phase_id)?;
        phase
            .plugins()
            .teams()
            .entrants_per_team(self.entrants_per_qualifier(phase.sources()))
    }

    /// The phases, in the order they were added in; a phase takes entrants only from phases
    /// before it.
    pub fn phases(&self) -> &IdMap<Phase> {
        &self.phases
    }

    pub fn phase(&self, phase_id: &PhaseId) -> Option<&Phase> {
        self.phases.get(phase_id)
    }

    /// The first phase of this competition, once one is added.
    pub fn only_phase(&self) -> Option<&Phase> {
        self.phases.values().next()
    }

    /// Draws the lots, orders the registration by the tiers of `order` (see
    /// [`Self::registration`]) and starts every phase fed by the registration alone.
    pub(crate) fn start(&mut self, order: &[Vec1<EntrantId>]) {
        let mut lots: Vec<_> = self.entrants().keys().copied().collect();
        // Note that keys() is not guaranteed to give a stable ordering. To make sure ordering is
        // stable we sort before shuffling
        lots.sort_by_key(|e| e.uuid());
        lots.shuffle(&mut self.seed.rng(Entropy::CompetitionStart));
        let lot_of: Map<EntrantId, usize> = lots.iter().copied().zip(0..).collect();
        // the tier of every entrant named by the order, the rest after the last tier
        let tier_of: Map<EntrantId, usize> = order
            .iter()
            .zip(0..)
            .flat_map(|(tier, index)| tier.iter().map(move |entrant| (*entrant, index)))
            .collect();
        let mut registration = lots.clone();
        registration.sort_by_key(|entrant| {
            (
                tier_of.get(entrant).copied().unwrap_or(order.len()),
                lot_of[entrant],
            )
        });
        self.lots = lots;
        self.registration = registration;
        self.started = true;
        let starting: Vec<_> = self
            .phases
            .values()
            .filter(|phase| phase.is_fed_by_registration_alone())
            .map(Phase::id)
            .collect();
        for phase_id in starting {
            self.start_phase(phase_id);
        }
    }

    /// Starts the phase `phase_id` with its teams, see [`Self::teams_of`].
    ///
    /// # Panics
    /// Panics if there is no such phase.
    pub(crate) fn start_phase(&mut self, phase_id: PhaseId) {
        let taken = self.phases[&phase_id]
            .sources()
            .iter()
            .flat_map(|source| {
                let rows = self.rows_taken(source).into_iter();
                rows.map(|(from, row)| (from.id(), row.standing.ranking().id(), row.place))
            })
            .collect();
        let field = self
            .teams_of(&phase_id)
            .into_iter()
            .map(|qualifier| {
                let lot = qualifier
                    .entrants
                    .iter()
                    .map(|entrant| self.lot(entrant).expect("every entrant has a lot"))
                    .min()
                    .expect("a qualifier has entrants");
                (qualifier, lot)
            })
            .collect();
        self.phases
            .get_mut(&phase_id)
            .expect("the phase exists")
            .start(field, taken, &self.entrants, &mut self.highest_number);
    }

    /// How many qualifiers the field of the phase `phase_id` has as things stand, see
    /// [`Self::field_of`], counting the whole registration before the start too. 0 if there is no
    /// such phase.
    pub fn field_len(&self, phase_id: &PhaseId) -> usize {
        self.phase(phase_id).map_or(0, |phase| {
            phase
                .sources()
                .iter()
                .map(|source| self.count_taken(source))
                .sum()
        })
    }

    /// How many qualifiers `source` takes as things stand: of the registration those not
    /// withdrawn, before the start as many as there are entrants for; of a phase the rows not
    /// withdrawn, none before it has started.
    pub fn count_taken(&self, source: &Source) -> usize {
        match source.of() {
            SourceOf::Registration if !self.started => source.count(self.entrants.len()),
            _ => self.taken(source).len(),
        }
    }

    /// The field of the phase `phase_id` formed into its teams, what its draw deals, see
    /// [`Teams`]: each team a qualifier of its entrants, with the origins of the qualifiers of the
    /// field they come from. Empty if there is no such phase.
    pub fn teams_of(&self, phase_id: &PhaseId) -> Vec<Qualifier> {
        let Some(phase) = self.phase(phase_id) else {
            return Vec::new();
        };
        let field = self.field_of(phase_id);
        let teams = phase.plugins().teams();
        let formed = teams.form(&TeamsView::new(&field, &self.entrants, phase.seed()));
        let position_of: Map<EntrantId, usize> = field
            .iter()
            .enumerate()
            .flat_map(|(position, qualifier)| {
                qualifier
                    .entrants
                    .iter()
                    .map(move |entrant| (*entrant, position))
            })
            .collect();
        debug_assert!(
            formed
                .iter()
                .flatten()
                .map(|entrant| entrant.uuid())
                .sorted()
                .eq(position_of.keys().map(|entrant| entrant.uuid()).sorted())
                && self.entrants_per_ranking(phase_id).is_none_or(|size| {
                    formed.iter().all(|team| team.len() == size.get() as usize)
                }),
            "teams take every entrant of the field once, each of the size they stand for"
        );
        formed
            .into_iter()
            .map(|entrants| {
                let positions: Vec<_> = entrants
                    .iter()
                    .map(|entrant| position_of[entrant])
                    .sorted()
                    .dedup()
                    .collect();
                let origins = positions
                    .into_iter()
                    .flat_map(|position| field[position].origins.iter().copied())
                    .dedup()
                    .collect::<Vec<_>>();
                Qualifier {
                    entrants,
                    origins: Vec1::try_from_vec(origins).expect("an entrant comes from a row"),
                }
            })
            .collect()
    }

    /// The field of the phase `phase_id`, what it starts with as things stand: its sources in
    /// order, each the rows of its range best first, as many as there are, without those
    /// withdrawn. A row a started phase took on stays with it, whatever its place is since a
    /// correction (see [`CorrectMatchResult`](crate::CorrectMatchResult)), and the others count on
    /// the places left, so that no row goes on twice or is passed over. A phase that has not
    /// started has no rows. Empty if there is no such phase.
    pub fn field_of(&self, phase_id: &PhaseId) -> Vec<Qualifier> {
        self.phase(phase_id).map_or_else(Vec::new, |phase| {
            let sources = phase.sources().iter();
            sources.flat_map(|source| self.taken(source)).collect()
        })
    }

    /// The qualifiers `source` takes as things stand, best first, see [`Self::field_of`].
    fn taken(&self, source: &Source) -> Vec<Qualifier> {
        match source.of() {
            SourceOf::Registration => self
                .registration
                .iter()
                .zip(NonZeroU32::MIN..)
                .filter(|&(entrant, place)| {
                    source.takes(place) && !self.withdrawn.contains(entrant)
                })
                .map(|(entrant, place)| {
                    Qualifier::new(vec1![*entrant], Origin::Registration { place })
                })
                .collect(),
            SourceOf::Phase(_) => self
                .rows_taken(source)
                .into_iter()
                .filter(|(_, row)| !row.standing.is_withdrawn())
                .map(|(from, RowAsTaken { standing, .. })| {
                    Qualifier::new(
                        standing.ranking().entrants().clone(),
                        Origin::Phase {
                            phase: from.id(),
                            division: standing.division(),
                            rank: standing.in_division().rank(),
                            unique_rank: standing.in_division().unique_rank(),
                            overall_rank: standing.rank(),
                            overall_unique_rank: standing.unique_rank(),
                        },
                    )
                })
                .collect(),
        }
    }

    /// The rows counting at the places of `source` as things stand, see [`Self::rows_as_taken`],
    /// also those withdrawn, each with its phase; none of the registration.
    fn rows_taken(&self, source: &Source) -> Vec<(&Phase, RowAsTaken<'_>)> {
        let SourceOf::Phase(from) = source.of() else {
            return Vec::new();
        };
        self.phase(&from).map_or_else(Vec::new, |from| {
            let rows = self.rows_as_taken(from).into_iter();
            rows.filter(|row| source.takes(row.place))
                .map(|row| (from, row))
                .collect()
        })
    }

    /// Finishes the match `match_id` of the phase `phase_id` with what was `entered` for it.
    ///
    /// # Panics
    /// Panics if there is no such phase, or as [`Phase::report_match`] does.
    pub(crate) fn report_match(&mut self, phase_id: PhaseId, match_id: MatchId, entered: Part) {
        self.phases
            .get_mut(&phase_id)
            .expect("the phase exists")
            .report_match(match_id, entered, &mut self.highest_number);
    }

    /// Marks `absence` in the phase `phase_id`, see [`Phase::mark_absent`].
    pub(crate) fn mark_absent(&mut self, phase_id: PhaseId, absence: crate::Absence) {
        self.phases
            .get_mut(&phase_id)
            .expect("the phase exists")
            .mark_absent(absence, &mut self.highest_number);
    }

    /// Pairs round `round` of the division `division` of the phase `phase_id`, see
    /// [`Phase::pair_round`].
    pub(crate) fn pair_round(&mut self, phase_id: PhaseId, division: usize, round: NonZeroU32) {
        self.phases
            .get_mut(&phase_id)
            .expect("the phase exists")
            .pair_round(division, round, &mut self.highest_number);
    }

    /// Changes the matches of a division by hand as `change` says, see [`Phase::change_matches`].
    pub(crate) fn change_matches(&mut self, change: &crate::ChangeMatches) {
        self.phases
            .get_mut(&change.phase_id())
            .expect("the phase exists")
            .change_matches(change, &mut self.highest_number);
    }

    /// Corrects the finished match `match_id` of the phase `phase_id` in place, see
    /// [`Phase::correct_match`].
    pub(crate) fn correct_match(&mut self, phase_id: PhaseId, match_id: MatchId, entered: Part) {
        self.phases
            .get_mut(&phase_id)
            .expect("the phase exists")
            .correct_match(match_id, entered);
    }

    /// The slot the overall standings of the phase `phase_id` start at, see [`Self::slots`];
    /// `None` if there is no such phase.
    fn first_slot(&self, phase_id: &PhaseId) -> Option<NonZeroU32> {
        let phase = self.phase(phase_id)?;
        phase
            .sources()
            .iter()
            .map(|source| match source.of() {
                SourceOf::Registration => Some(source.from()),
                SourceOf::Phase(from) => self
                    .first_slot(&from)?
                    .checked_add(self.entrants_before(&from, source.from())),
            })
            .min()
            .flatten()
    }

    /// The number of entrants in the rows of the overall standings of the phase `phase_id` with
    /// a place before `place` (see [`PhaseStanding::place`]), not counting rows withdrawn; each
    /// place the phase does not have (yet) counts as many as a ranking of it stands for, see
    /// [`Self::entrants_per_ranking`], or else as one.
    fn entrants_before(&self, phase_id: &PhaseId, place: NonZeroU32) -> u32 {
        let rows = place.get() - 1;
        let Some(phase) = self.phase(phase_id) else {
            return rows;
        };
        let standings = phase.standings();
        let known: Vec<_> = standings
            .iter()
            .filter(|standing| standing.place() < place)
            .collect();
        let missing = rows.saturating_sub(known.len() as u32);
        let entrants: u32 = known
            .iter()
            .filter(|standing| !standing.is_withdrawn())
            .map(|standing| standing.ranking().entrants().len() as u32)
            .sum();
        let per_ranking = self
            .entrants_per_ranking(phase_id)
            .map_or(1, NonZeroU32::get);
        entrants + missing * per_ranking
    }

    /// The phase with a source taking the place `place` of the phase `phase_id`.
    fn taker_at(&self, phase_id: &PhaseId, place: NonZeroU32) -> Option<PhaseId> {
        self.phases
            .values()
            .find(|taker| {
                taker
                    .sources()
                    .iter()
                    .any(|source| source.of() == SourceOf::Phase(*phase_id) && source.takes(place))
            })
            .map(Phase::id)
    }

    /// The phase each row of the overall standings of the phase `phase_id` goes on to, by the
    /// row's ranking, without the rows that go on to none. A started phase took the rows it
    /// started with, whatever their places are since a correction (see
    /// [`CorrectMatchResult`](crate::CorrectMatchResult)); one not started yet takes the rows of
    /// its [field](Self::field_of).
    pub fn takers_of(&self, phase_id: &PhaseId) -> Map<RankingId, PhaseId> {
        self.phase(phase_id).map_or_else(Map::default, |phase| {
            self.rows_as_taken(phase)
                .iter()
                .filter_map(|row| Some((row.standing.ranking().id(), row.taker?)))
                .collect()
        })
    }

    /// The rows of the overall standings of `phase` in the order they count in the competition,
    /// those withdrawn last, each with the place it counts at and the phase it goes on to. They
    /// count as they stand, except that the rows a started phase took keep the places it took them
    /// at (see [`Phase::taken`]), and the others follow on the places left.
    fn rows_as_taken<'a>(&self, phase: &'a Phase) -> Vec<RowAsTaken<'a>> {
        let taken: Map<RankingId, (NonZeroU32, PhaseId)> = self
            .phases
            .values()
            .flat_map(|taker| {
                let taken = taker
                    .taken()
                    .iter()
                    .filter(|(from, ..)| *from == phase.id());
                taken.map(|&(_, ranking, place)| (ranking, (place, taker.id())))
            })
            .collect();
        let mut left =
            (NonZeroU32::MIN..).filter(|place| taken.values().all(|(taken, _)| taken != place));
        let mut standings: Vec<_> = phase.standings().iter().copied().collect();
        standings.sort_by_key(PhaseStanding::place);
        let mut rows: Vec<_> = standings
            .into_iter()
            .map(|standing| {
                let (place, taker) = match taken.get(&standing.ranking().id()) {
                    Some(&(place, taker)) => (place, Some(taker)),
                    None => {
                        let place = left.next().expect("fewer rows than places");
                        (place, self.taker_at(&phase.id(), place))
                    }
                };
                RowAsTaken {
                    standing,
                    place,
                    taker: taker.filter(|_| !standing.is_withdrawn()),
                }
            })
            .collect();
        rows.sort_by_key(|row| (row.standing.is_withdrawn(), row.place));
        rows
    }

    /// The ranking, slot, unique slot and taker (see [`Self::takers_of`]) of each row of the
    /// overall standings of the phase `phase_id`, in the order of [`Self::rows_as_taken`]
    /// (withdrawn rows after the others, see [`PhaseStanding::is_withdrawn`]). Slots count
    /// entrants, so that rows of phases of teams of different sizes compare: a row's slot is the
    /// slot its phase starts at plus the entrants of the rows before it, where a cut goes through
    /// rows sharing a rank those before the first row of its side of the cut, its unique slot
    /// those before it.
    fn slots(&self, phase_id: &PhaseId) -> Vec<(&Ranking, u32, u32, Option<PhaseId>)> {
        let (Some(phase), Some(start)) = (self.phase(phase_id), self.first_slot(phase_id)) else {
            return Vec::new();
        };
        let start = start.get();
        let rows = self.rows_as_taken(phase);
        // the entrants in the rows before each row
        let before: Vec<u32> = rows
            .iter()
            .scan(0, |entrants, row| {
                let before = *entrants;
                *entrants += row.standing.ranking().entrants().len() as u32;
                Some(before)
            })
            .collect();
        // the entrants before the first row of each rank and taker; until the phase is finished,
        // a cut through a rank is not decided, so its rows stay together
        let finished = phase.is_finished();
        let side = |taker: Option<PhaseId>| taker.filter(|_| finished);
        let mut first_of: Map<(NonZeroU32, Option<PhaseId>), u32> = Map::default();
        for (row, &before) in rows.iter().zip(&before) {
            first_of
                .entry((row.standing.rank(), side(row.taker)))
                .or_insert(before);
        }
        rows.into_iter()
            .zip(before)
            .map(|(row, before)| {
                let first = first_of[&(row.standing.rank(), side(row.taker))];
                let ranking = row.standing.ranking();
                (ranking, start + first, start + before, row.taker)
            })
            .collect()
    }

    /// The place in the competition every entrant of a started phase has as things stand, best
    /// first. An entrant is placed by the latest started phase they are in, by their row there;
    /// the members of a team share its row. A row's place is one more than the rows ranked before
    /// it, rows of one rank of a phase sharing the place of the first; where the cut of a source
    /// goes through rows sharing a rank of a finished phase, each side of the cut shares the place
    /// of its first row, so that the rows the lot left behind are placed after those it took on,
    /// while until the phase is finished they all share it. A phase's rows
    /// come where those of its sources it took on were: a phase starts where the first of them
    /// was, a source of the registration at its first place. The rows a started phase took on stay
    /// so after a correction, see [`Self::takers_of`]: a row corrected into the places it took is
    /// placed after them, first of those left behind. A row going on to a phase not started yet
    /// counts as the rows that phase will form of its entrants, but at least as one: a pair to be
    /// split up counts as two, so that the places after it are those they will be, while entrants
    /// to be paired keep a row each until they are.
    ///
    /// An entrant of the registration that a phase not started yet takes is placed by that
    /// phase, without a ranking, a row of their own, sharing the place where their range of the
    /// registration starts with the others of it. Final once every phase is finished. Entrants of
    /// the registration in no phase are not placed, each keeping a place free; entrants of places
    /// of a phase that no phase takes are placed by the phase they stopped in.
    pub fn ranking(&self) -> Vec<Placed> {
        // (slot, index of the phase, unique slot, rows counted, placed) of every entrant placed
        // so far, see `slots`
        let mut placed: Map<EntrantId, (u32, usize, u32, u32, Placed)> = Map::default();
        for (index, phase) in self.phases.values().enumerate() {
            for (ranking, slot, unique, taker) in self.slots(&phase.id()) {
                // a taker placing the row has started, and replaces it below
                let rows = taker.map_or(1, |taker| {
                    let per_ranking = self.entrants_per_ranking(&taker).map_or(1, NonZeroU32::get);
                    (ranking.entrants().len() as u32 / per_ranking).max(1)
                });
                for entrant in ranking.entrants() {
                    let entry = Placed {
                        entrant: *entrant,
                        place: NonZeroU32::MIN,
                        phase: phase.id(),
                        ranking: Some(ranking.id()),
                    };
                    placed.insert(*entrant, (slot, index, unique, rows, entry));
                }
            }
        }
        // the entrants of the registration a phase not started yet takes, a row each, sharing
        // the place their range of the registration starts at
        for (index, phase) in self.phases.values().enumerate() {
            if phase.is_started() {
                continue;
            }
            for source in phase.sources() {
                if source.of() != SourceOf::Registration {
                    continue;
                }
                for (entrant, place) in self.registration.iter().zip(NonZeroU32::MIN..) {
                    if !source.takes(place) || placed.contains_key(entrant) {
                        continue;
                    }
                    let entry = Placed {
                        entrant: *entrant,
                        place: NonZeroU32::MIN,
                        phase: phase.id(),
                        ranking: None,
                    };
                    let slot = source.from().get();
                    placed.insert(*entrant, (slot, index, place.get(), 1, entry));
                }
            }
        }
        let mut placed: Vec<_> = placed.into_values().collect();
        placed.sort_by_key(|&(slot, index, unique, ..)| (slot, index, unique));
        // number the rows: rows sharing a slot in a phase share a place, and each slot left free
        // before a row (an entrant of the registration in no started phase) counts as a row
        let mut next_slot = 1;
        let mut rows_before = 0;
        let mut last_group = None;
        let mut last_row: Option<(usize, Result<RankingId, EntrantId>)> = None;
        let mut place = NonZeroU32::MIN;
        for (slot, index, _, rows, placed) in &mut placed {
            if last_group != Some((*slot, *index)) {
                last_group = Some((*slot, *index));
                rows_before += slot.saturating_sub(next_slot);
                next_slot = next_slot.max(*slot);
                place = NonZeroU32::MIN.saturating_add(rows_before);
            }
            // a row of a ranking, or of an entrant waiting for a phase
            let row = (*index, placed.ranking.ok_or(placed.entrant));
            if last_row != Some(row) {
                last_row = Some(row);
                rows_before += *rows;
            }
            next_slot += 1;
            placed.place = place;
        }
        placed.into_iter().map(|(.., placed)| placed).collect()
    }
}

/// How many entrants each qualifier of a field taken from `sources` stands for, each ranking of a
/// phase standing for `per_ranking` of its id, see [`Competition::entrants_per_qualifier`].
pub(crate) fn entrants_per_qualifier(
    sources: &[Source],
    per_ranking: impl Fn(&PhaseId) -> Option<NonZeroU32>,
) -> Option<NonZeroU32> {
    let mut sizes = sources.iter().map(|source| match source.of() {
        SourceOf::Registration => Some(NonZeroU32::MIN),
        SourceOf::Phase(phase) => per_ranking(&phase),
    });
    let first = sizes.next()??;
    sizes.all(|size| size == Some(first)).then_some(first)
}
