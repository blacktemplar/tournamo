use std::{collections::HashMap, num::NonZeroU32};

use indexmap::IndexSet;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use undoable_state_machine::{Transition, TransitionError};
use vec1::Vec1;

#[cfg(doc)]
use crate::plugins::phase_format::PhaseFormat;
use crate::{
    Annotated as _, ByeKind, DivisionData, NewMatch, RankingId, Sides, WithoutRoles,
    entities::{ByeId, Competition, MatchId, PhaseId},
};

/// Changes the matches of a division by hand, as the operator says: open matches and byes the
/// format left dropped, matches and byes added, in rounds paired already. A swap of two rankings
/// of a round drops their matches and adds the swapped ones; a round replaced as a whole drops
/// every open match and bye of it.
///
/// What the format scheduled stays as it is otherwise: it schedules on from the matches as
/// changed, so only a format that derives what it schedules from the division takes a change
/// (see [`PhaseFormat::accepts_changed_matches`]), not a knockout keeping its bracket. The
/// matches added are numbered after every match of the competition, as matches scheduled are, but
/// each stands in its round where a match dropped there stood, the first added for the first; a
/// bye dropped that had counted has the metrics of the division calculated anew. Undoing it
/// restores the matches and byes as they were.
///
/// Catch-ups ([`Match::is_catch_up`](crate::Match::is_catch_up)) are changed as well, as a layer
/// of their own: a catch-up is added only in place of one dropped in its round that shares a
/// ranking with it, so that playing twice in a round stays the exception of a ranking joining late
/// (its catch-up gets another opponent, or becomes a match of its own, or the ranking a bye).
///
/// Applying it fails with a [`ChangeMatchesError`] unless it changes something, every match
/// dropped is open and not started, every bye dropped is one the format left (not that of an
/// absence), everything added is in a round paired already, of rankings of the division and no
/// match there already, every catch-up added takes the place of one dropped as said, and, after the
/// change, every round it touches has each ranking in at most one match or bye and at most one
/// catch-up, and every ranking that had a match, catch-up or bye there before still in one.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangeMatches {
    phase_id: PhaseId,
    division: usize,
    dropped_matches: IndexSet<MatchId>,
    dropped_byes: IndexSet<ByeId>,
    added_matches: Vec<AddedMatch>,
    added_byes: Vec<AddedBye>,
}

/// A match a [`ChangeMatches`] adds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddedMatch {
    pub sides: Sides<Vec1<RankingId>>,
    pub round: NonZeroU32,
    /// Whether its sides have no roles although its phase gives them some, as a game forfeited
    /// before its colours were drawn: it is annotated [`WithoutRoles`].
    #[serde(default)]
    pub without_roles: bool,
    /// Whether it is a catch-up, see [`ChangeMatches`].
    #[serde(default)]
    pub catch_up: bool,
}

/// A bye a [`ChangeMatches`] adds: one of a ranking left without a match, as the format leaves
/// one ([`ByeKind::Allocated`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddedBye {
    pub ranking: RankingId,
    pub round: NonZeroU32,
}

impl AddedMatch {
    /// Whether each side of the match has `rankings` rankings.
    pub fn has_sides_of(&self, rankings: usize) -> bool {
        self.sides.a.len() == rankings && self.sides.b.len() == rankings
    }

    /// The match as its division schedules it.
    pub(crate) fn scheduled(&self) -> NewMatch {
        let mut new = NewMatch::new(self.sides.a.clone(), self.sides.b.clone(), self.round);
        if self.catch_up {
            new = new.as_catch_up();
        }
        if self.without_roles {
            new.with_annotation(WithoutRoles)
        } else {
            new
        }
    }

    fn rankings(&self) -> impl Iterator<Item = RankingId> + '_ {
        self.sides.a.iter().chain(self.sides.b.iter()).copied()
    }
}

impl ChangeMatches {
    /// A change of the division `division` (by index) of the phase `phase_id` that changes
    /// nothing yet.
    pub fn new(phase_id: PhaseId, division: usize) -> Self {
        Self {
            phase_id,
            division,
            dropped_matches: IndexSet::new(),
            dropped_byes: IndexSet::new(),
            added_matches: Vec::new(),
            added_byes: Vec::new(),
        }
    }

    /// Drops the open match `match_id` as well, once however often it is named.
    #[must_use]
    pub fn dropping(mut self, match_id: MatchId) -> Self {
        self.dropped_matches.insert(match_id);
        self
    }

    /// Drops the bye `bye_id` as well, once however often it is named.
    #[must_use]
    pub fn dropping_bye(mut self, bye_id: ByeId) -> Self {
        self.dropped_byes.insert(bye_id);
        self
    }

    /// Adds `added` as well.
    #[must_use]
    pub fn adding(mut self, added: AddedMatch) -> Self {
        self.added_matches.push(added);
        self
    }

    /// Adds a bye of `ranking` in `round` as well.
    #[must_use]
    pub fn adding_bye(mut self, ranking: RankingId, round: NonZeroU32) -> Self {
        self.added_byes.push(AddedBye { ranking, round });
        self
    }

    pub fn phase_id(&self) -> PhaseId {
        self.phase_id
    }

    /// The index of the division among those of the phase.
    pub fn division(&self) -> usize {
        self.division
    }

    pub fn dropped_matches(&self) -> &IndexSet<MatchId> {
        &self.dropped_matches
    }

    pub fn dropped_byes(&self) -> &IndexSet<ByeId> {
        &self.dropped_byes
    }

    pub fn added_matches(&self) -> &[AddedMatch] {
        &self.added_matches
    }

    pub fn added_byes(&self) -> &[AddedBye] {
        &self.added_byes
    }

    /// The rounds this change touches, ascending, each once.
    pub fn rounds(&self, data: &DivisionData) -> Vec<NonZeroU32> {
        let mut rounds: Vec<_> = self
            .dropped_matches
            .iter()
            .filter_map(|id| data.matches().get(id).map(crate::Match::round))
            .chain(
                self.dropped_byes
                    .iter()
                    .filter_map(|id| data.byes().get(id).map(crate::Bye::round)),
            )
            .chain(self.added_matches.iter().map(|added| added.round))
            .chain(self.added_byes.iter().map(|added| added.round))
            .collect();
        rounds.sort_unstable();
        rounds.dedup();
        rounds
    }

    fn check(&self, data: &DivisionData) -> Result<(), ChangeMatchesError> {
        use ChangeMatchesError as E;
        if self.dropped_matches.is_empty()
            && self.dropped_byes.is_empty()
            && self.added_matches.is_empty()
            && self.added_byes.is_empty()
        {
            return Err(E::Unchanged);
        }
        for id in &self.dropped_matches {
            let r#match = data.matches().get(id).ok_or(E::MatchDoesNotExist(*id))?;
            if r#match.is_finished() {
                return Err(E::MatchFinished(*id));
            }
        }
        for id in &self.dropped_byes {
            let bye = data.byes().get(id).ok_or(E::ByeDoesNotExist(*id))?;
            if bye.kind() != ByeKind::Allocated {
                return Err(E::ByeOfAbsence(*id));
            }
        }
        let added_rankings = self
            .added_matches
            .iter()
            .flat_map(AddedMatch::rankings)
            .chain(self.added_byes.iter().map(|added| added.ranking));
        for ranking in added_rankings {
            if !data.rankings().contains_key(&ranking) {
                return Err(E::RankingDoesNotExist(ranking));
            }
        }
        let added_rounds = self
            .added_matches
            .iter()
            .map(|added| added.round)
            .chain(self.added_byes.iter().map(|added| added.round));
        for round in added_rounds {
            if !data.is_paired(round) {
                return Err(E::RoundNotPaired(round));
            }
        }
        // a match added is no match kept or added already: the same rankings, sides and round
        let mut ids: Vec<MatchId> = data
            .matches()
            .keys()
            .copied()
            .filter(|id| !self.dropped_matches.contains(id))
            .collect();
        for added in &self.added_matches {
            // refused here, since such a match cannot even be made
            let Sides { a, b } = &added.sides;
            if let Some(ranking) = a.iter().find(|ranking| b.contains(ranking)) {
                return Err(E::Twice(*ranking, added.round));
            }
            let id = added.scheduled().id();
            if ids.contains(&id) {
                return Err(E::MatchTwice(added.round));
            }
            ids.push(id);
        }
        // a catch-up added takes the place of one dropped in its round, sharing a ranking
        for added in self.added_matches.iter().filter(|added| added.catch_up) {
            let replaces = self.dropped_matches.iter().any(|id| {
                let dropped = &data.matches()[id];
                dropped.is_catch_up()
                    && dropped.round() == added.round
                    && dropped
                        .rankings()
                        .any(|ranking| added.rankings().any(|r| r == *ranking))
            });
            if !replaces {
                return Err(E::NewCatchUp(added.round));
            }
        }
        // how many matches and byes (the slot) and catch-ups each ranking has in each round
        // touched, before and after
        #[derive(Default, Clone, Copy)]
        struct Held {
            slots: usize,
            catch_ups: usize,
        }
        impl Held {
            fn count(&mut self, catch_up: bool) {
                if catch_up {
                    self.catch_ups += 1;
                } else {
                    self.slots += 1;
                }
            }

            fn any(self) -> bool {
                self.slots + self.catch_ups > 0
            }
        }
        for round in self.rounds(data) {
            let mut before: HashMap<RankingId, Held> = HashMap::new();
            let mut after: HashMap<RankingId, Held> = HashMap::new();
            for r#match in data.matches().values() {
                if r#match.round() != round {
                    continue;
                }
                let kept = !self.dropped_matches.contains(&r#match.id());
                for ranking in r#match.rankings() {
                    before
                        .entry(*ranking)
                        .or_default()
                        .count(r#match.is_catch_up());
                    if kept {
                        after
                            .entry(*ranking)
                            .or_default()
                            .count(r#match.is_catch_up());
                    }
                }
            }
            for bye in data.byes().values().filter(|bye| bye.round() == round) {
                before.entry(bye.ranking()).or_default().count(false);
                if !self.dropped_byes.contains(&bye.id()) {
                    after.entry(bye.ranking()).or_default().count(false);
                }
            }
            for added in self
                .added_matches
                .iter()
                .filter(|added| added.round == round)
            {
                for ranking in added.rankings() {
                    after.entry(ranking).or_default().count(added.catch_up);
                }
            }
            for added in self.added_byes.iter().filter(|added| added.round == round) {
                after.entry(added.ranking).or_default().count(false);
            }
            // in the order of the rankings, so that the error does not depend on a hash map's
            for ranking in data.rankings().keys() {
                let held = after.get(ranking).copied().unwrap_or_default();
                if held.slots > 1 || held.catch_ups > 1 {
                    return Err(E::Twice(*ranking, round));
                }
                if !held.any() && before.get(ranking).is_some_and(|held| held.any()) {
                    return Err(E::LeftOut(*ranking, round));
                }
            }
        }
        Ok(())
    }
}

/// Why a [`ChangeMatches`] does not apply.
#[derive(Error, Debug)]
pub enum ChangeMatchesError {
    #[error("phase does not exist")]
    PhaseDoesNotExist,
    /// The phase has no such division, e.g. since it has not started.
    #[error("division does not exist")]
    DivisionDoesNotExist,
    /// The format of the phase schedules from something of its own that a change would
    /// contradict, e.g. a knockout's bracket, or does not take matches of these sides.
    #[error("the phase format does not take the change")]
    NotAccepted,
    /// The change drops nothing and adds nothing.
    #[error("nothing changes")]
    Unchanged,
    #[error("match does not exist")]
    MatchDoesNotExist(MatchId),
    /// A match dropped has a result.
    #[error("match is finished")]
    MatchFinished(MatchId),
    /// A match dropped is started; its start has to be taken back first, see
    /// [`StartMatch`](crate::StartMatch).
    #[error("match is started")]
    MatchStarted(MatchId),
    /// A match is added to the round that the division has already, or that is added twice, e.g.
    /// as a catch-up next to the same match.
    #[error("a match added to round {0} is there already")]
    MatchTwice(NonZeroU32),
    /// A catch-up is added to the round without taking the place of a catch-up dropped there that
    /// shares a ranking with it.
    #[error("a catch-up added to round {0} replaces none")]
    NewCatchUp(NonZeroU32),
    #[error("bye does not exist")]
    ByeDoesNotExist(ByeId),
    /// A bye dropped is that of an absence, which goes with the absence.
    #[error("bye is that of an absence")]
    ByeOfAbsence(ByeId),
    /// A ranking of a match or a bye added is not one of the division.
    #[error("ranking does not play in the division")]
    RankingDoesNotExist(RankingId),
    /// A match or a bye is added to a round without any yet.
    #[error("round {0} is not paired")]
    RoundNotPaired(NonZeroU32),
    /// After the change, the ranking would have more than one match or bye in the round, or more
    /// than one catch-up, or be on both sides of a match.
    #[error("the ranking would play round {1} twice")]
    Twice(RankingId, NonZeroU32),
    /// After the change, the ranking would have no match, catch-up or bye in the round it had one
    /// in.
    #[error("the ranking would have nothing in round {1}")]
    LeftOut(RankingId, NonZeroU32),
}

impl Transition<Competition> for ChangeMatches {
    fn check_applicable(&self, competition: &Competition) -> Result<(), TransitionError> {
        let phase = competition
            .phases()
            .get(&self.phase_id)
            .ok_or(ChangeMatchesError::PhaseDoesNotExist)?;
        let division = phase
            .divisions()
            .get(self.division)
            .ok_or(ChangeMatchesError::DivisionDoesNotExist)?;
        if !division
            .format()
            .accepts_changed_matches(division.data(), &self.added_matches)
        {
            return Err(Box::new(ChangeMatchesError::NotAccepted));
        }
        let started = |id: &&MatchId| competition.is_playing(self.phase_id, **id);
        if let Some(id) = self.dropped_matches.iter().find(started) {
            return Err(Box::new(ChangeMatchesError::MatchStarted(*id)));
        }
        Ok(self.check(division.data())?)
    }

    fn apply(&self, competition: &mut Competition) {
        competition.change_matches(self);
    }
}
