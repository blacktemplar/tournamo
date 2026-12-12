use std::{collections::HashMap, num::NonZeroU32};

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
/// matches added are numbered after every match of the competition, as matches scheduled are; a
/// bye dropped that had counted has the metrics of the division calculated anew. Undoing it
/// restores the matches and byes as they were.
///
/// Applying it fails with a [`ChangeMatchesError`] unless it changes something, every match
/// dropped is open and no catch-up, every bye dropped is one the format left (not that of an
/// absence), everything added is in a round paired already, of rankings of the division, and,
/// after the change, every round it touches has each ranking in at most one match or bye (a
/// catch-up apart) and every ranking that had one there before still in one.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangeMatches {
    phase_id: PhaseId,
    division: usize,
    dropped_matches: Vec<MatchId>,
    dropped_byes: Vec<ByeId>,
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
        let new = NewMatch::new(self.sides.a.clone(), self.sides.b.clone(), self.round);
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
            dropped_matches: Vec::new(),
            dropped_byes: Vec::new(),
            added_matches: Vec::new(),
            added_byes: Vec::new(),
        }
    }

    /// Drops the open match `match_id` as well.
    #[must_use]
    pub fn dropping(mut self, match_id: MatchId) -> Self {
        self.dropped_matches.push(match_id);
        self
    }

    /// Drops the bye `bye_id` as well.
    #[must_use]
    pub fn dropping_bye(mut self, bye_id: ByeId) -> Self {
        self.dropped_byes.push(bye_id);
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

    pub fn dropped_matches(&self) -> &[MatchId] {
        &self.dropped_matches
    }

    pub fn dropped_byes(&self) -> &[ByeId] {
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
            if r#match.is_catch_up() {
                return Err(E::CatchUp(*id));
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
        // how many matches (catch-ups apart) and byes each ranking has in each round touched,
        // before and after
        for round in self.rounds(data) {
            let mut before: HashMap<RankingId, usize> = HashMap::new();
            let mut after: HashMap<RankingId, usize> = HashMap::new();
            for r#match in data.matches().values() {
                if r#match.round() != round || r#match.is_catch_up() {
                    continue;
                }
                let kept = !self.dropped_matches.contains(&r#match.id());
                for ranking in r#match.rankings() {
                    *before.entry(*ranking).or_default() += 1;
                    if kept {
                        *after.entry(*ranking).or_default() += 1;
                    }
                }
            }
            for bye in data.byes().values().filter(|bye| bye.round() == round) {
                *before.entry(bye.ranking()).or_default() += 1;
                if !self.dropped_byes.contains(&bye.id()) {
                    *after.entry(bye.ranking()).or_default() += 1;
                }
            }
            let added = self
                .added_matches
                .iter()
                .filter(|added| added.round == round)
                .flat_map(AddedMatch::rankings)
                .chain(
                    self.added_byes
                        .iter()
                        .filter(|added| added.round == round)
                        .map(|added| added.ranking),
                );
            for ranking in added {
                *after.entry(ranking).or_default() += 1;
            }
            // in the order of the rankings, so that the error does not depend on a hash map's
            for ranking in data.rankings().keys() {
                let after = after.get(ranking).copied().unwrap_or(0);
                if after > 1 {
                    return Err(E::Twice(*ranking, round));
                }
                if after == 0 && before.contains_key(ranking) {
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
    /// A match dropped is a catch-up of a ranking that joined late, which a change keeps.
    #[error("match is a catch-up")]
    CatchUp(MatchId),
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
    /// After the change, the ranking would have more than one match or bye in the round.
    #[error("the ranking would play round {1} twice")]
    Twice(RankingId, NonZeroU32),
    /// After the change, the ranking would have no match or bye in the round it had one in.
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
        Ok(self.check(division.data())?)
    }

    fn apply(&self, competition: &mut Competition) {
        competition.change_matches(self);
    }
}
