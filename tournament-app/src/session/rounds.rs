//! Pairing the next round of a phase whose format pairs round by round when asked, and changing
//! the matches of a round by hand.

use tournament_engine::{
    ByeKind, ChangeMatches, CompetitionStateMachineExt as _, DivisionData, EntrantId, PairRound,
    PhaseId, RankingId, Sides,
    transitions::{AddedMatch, Change, UnpairRoundError},
    vec1::Vec1,
};

use super::{Session, refused, views};
use crate::{
    error::{ChangeRefusal, ChangeRoundError, PairError, Refusal, UnpairError},
    view::{DivisionRef, EntrantRow, PairedRound, RoundOf, RoundPairing, RoundToPair},
};

impl Session {
    /// The round each division of the phase `phase` pairs next when asked (see
    /// [`Self::pair_round`]), in the order of the divisions: of each division whose format pairs
    /// round by round when asked, once every match of it is finished, until its last round. None
    /// before the phase starts.
    pub fn rounds_to_pair(&self, phase: PhaseId) -> Vec<RoundToPair> {
        let Some(started) = self.phase(phase) else {
            return Vec::new();
        };
        started
            .divisions()
            .iter()
            .enumerate()
            .filter_map(|(index, division)| {
                let round = division.round_to_pair()?;
                let data = division.data();
                let absent = data
                    .rankings()
                    .keys()
                    .filter(|ranking| data.absence_of(**ranking, round).is_some())
                    .map(|ranking| self.team(data, &[*ranking]))
                    .collect();
                Some(RoundToPair {
                    division: DivisionRef {
                        phase,
                        division: index,
                    },
                    round,
                    absent: views::by_names(absent),
                })
            })
            .collect()
    }

    /// Pairs the round the division `division` pairs next (see [`Self::rounds_to_pair`]), leaving
    /// out the teams absent from it. Undo unpairs it.
    ///
    /// The format may find no pairing for the round, e.g. once everyone has met everyone else;
    /// then it pairs nothing, and the phase is over.
    ///
    /// # Errors
    /// Returns an error if the division has no round to pair now: a match of it is left to play,
    /// it paired its last round, or its format pairs on its own.
    pub fn pair_round(&mut self, division: DivisionRef) -> Result<PairedRound, PairError> {
        let round = self
            .division(division)
            .and_then(|of| of.round_to_pair())
            .ok_or(PairError::NothingToPair)?;
        let meta = self.meta();
        self.history
            .apply_new(
                &mut self.machine,
                PairRound::new(division.phase, division.division, round).into(),
                meta,
            )
            .map_err(|error| refused(error, PairError::Rejected, |_| None))?;
        let data = self.division(division).expect("the division paired").data();
        Ok(PairedRound {
            division,
            round,
            matches: data
                .matches()
                .values()
                .filter(|r#match| r#match.round() == round)
                .count(),
        })
    }

    /// The round of each division of the phase `phase` that [`Self::unpair_round`] unpairs now, in
    /// the order of the divisions: the latest round a division paired when asked, while no match
    /// of it has a result reported (a match lost by forfeit for an absence aside, which goes with
    /// the pairing). None before the phase starts.
    pub fn rounds_to_unpair(&self, phase: PhaseId) -> Vec<RoundOf> {
        let Some(started) = self.phase(phase) else {
            return Vec::new();
        };
        (0..started.divisions().len())
            .filter_map(|index| {
                let (_, round) = self.machine.paired_by(phase, index)?;
                let data = started.divisions()[index].data();
                let played = data.matches().values().any(|r#match| {
                    r#match.round() == round
                        && r#match.is_finished()
                        && !data.is_decided_by_absence(r#match)
                });
                (!played).then_some(RoundOf {
                    division: DivisionRef {
                        phase,
                        division: index,
                    },
                    round,
                })
            })
            .collect()
    }

    /// Undoes the pairing of the latest round the division `division` paired when asked (see
    /// [`Self::rounds_to_unpair`]): its matches and byes go, and the round is the one to pair
    /// again, e.g. to mark someone absent from it first. Undo pairs it again. Returns the round.
    ///
    /// # Errors
    /// Returns an error if the division paired no round when asked, or results depend on the
    /// pairing, those of the round first of all ([`UnpairError::DependedOnBy`], naming every one).
    pub fn unpair_round(&mut self, division: DivisionRef) -> Result<RoundOf, UnpairError> {
        let meta = self.meta();
        let (_, round) = self
            .machine
            .unpair_round(&mut self.history, division.phase, division.division, meta)
            .map_err(|error| match error {
                UnpairRoundError::NotPaired => UnpairError::NothingToUnpair,
                UnpairRoundError::Rejected(_) => self.unpair_refusal(division),
            })?;
        Ok(RoundOf { division, round })
    }

    /// Why undoing the pairing of the latest round of `division` was rejected: the results that
    /// depend on it, if they can be told.
    fn unpair_refusal(&self, division: DivisionRef) -> UnpairError {
        let Some((target, _)) = self.machine.paired_by(division.phase, division.division) else {
            return UnpairError::DependedOn;
        };
        match self.conflicting_numbers(Change::Undo(target)) {
            Ok(numbers) if !numbers.is_empty() => UnpairError::DependedOnBy(numbers),
            _ => UnpairError::DependedOn,
        }
    }
}

impl Session {
    /// The open matches and the byes its format left of the round `of`, as
    /// [`Self::change_round`] changes them: in the order they were scheduled. `None` if the phase
    /// has not started or has no such division.
    pub fn round_pairing(&self, of: RoundOf) -> Option<RoundPairing> {
        let data = self.division(of.division)?.data();
        let entrants = |rankings: &Vec1<RankingId>| {
            Vec1::try_from_vec(
                rankings
                    .iter()
                    .flat_map(|ranking| data.rankings()[ranking].entrants().iter().copied())
                    .collect(),
            )
            .expect("a ranking has an entrant")
        };
        Some(RoundPairing {
            matches: data
                .matches()
                .values()
                .filter(|r#match| {
                    r#match.round() == of.round && !r#match.is_finished() && !r#match.is_catch_up()
                })
                .map(|r#match| Sides::new(entrants(r#match.team_a()), entrants(r#match.team_b())))
                .collect(),
            byes: data
                .byes()
                .values()
                .filter(|bye| bye.round() == of.round && bye.kind() == ByeKind::Allocated)
                .map(|bye| data.rankings()[&bye.ranking()].entrants()[0])
                .collect(),
        })
    }

    /// Changes the matches of the round `of` by hand to `pairing` (see [`Self::round_pairing`]):
    /// its open matches not in it are dropped, as are the byes its format left that are not, and
    /// the matches and byes of it that are new are added. The round keeps its matches with a
    /// result, its catch-ups and the byes of absences, and every team has one match or bye in it
    /// after the change, as before. Undo changes it back.
    ///
    /// # Errors
    /// Returns an error if the phase has not started, an entrant plays in no team of the division,
    /// the format takes no such change, the round is not paired yet, nothing changes, or a team
    /// would have two matches or byes in the round, or none.
    pub fn change_round(
        &mut self,
        of: RoundOf,
        pairing: &RoundPairing,
    ) -> Result<(), ChangeRoundError> {
        let data = self
            .division(of.division)
            .ok_or(ChangeRoundError::NotStarted)?
            .data();
        let change = round_change(data, of, pairing, |ranking| self.team(data, &[ranking]))?;
        let meta = self.meta();
        self.history
            .apply_new(&mut self.machine, change.into(), meta)
            .map_err(|error| {
                refused(error, ChangeRoundError::Rejected, |refusal| {
                    self.change_refusal(of, refusal)
                })
            })?;
        Ok(())
    }

    /// What `refusal` of a change of the round `of` says, if it is one.
    fn change_refusal(&self, of: RoundOf, refusal: Refusal) -> Option<ChangeRoundError> {
        let Refusal::Change(refusal) = refusal else {
            return None;
        };
        let team = |ranking| {
            let data = self.division(of.division)?.data();
            Some(self.team(data, &[ranking]))
        };
        Some(match refusal {
            ChangeRefusal::NotAccepted => ChangeRoundError::NotChangeable,
            ChangeRefusal::NotPaired(round) => ChangeRoundError::NotPaired(round),
            ChangeRefusal::Unchanged => ChangeRoundError::Unchanged,
            ChangeRefusal::Twice(ranking) => ChangeRoundError::Twice(team(ranking)?),
            ChangeRefusal::LeftOut(ranking) => ChangeRoundError::LeftOut(team(ranking)?),
        })
    }
}

/// The change of the matches of `data`, the division of `of`, that makes the open matches and the
/// byes its format left of the round `of` those of `pairing`, refused if `pairing` names a team,
/// whose entrants `team` gives, twice.
fn round_change(
    data: &DivisionData,
    of: RoundOf,
    pairing: &RoundPairing,
    team: impl Fn(RankingId) -> Vec<EntrantRow>,
) -> Result<ChangeMatches, ChangeRoundError> {
    let ranking_of = |entrant: &EntrantId| {
        data.rankings()
            .values()
            .find(|ranking| ranking.entrants().contains(entrant))
            .map(|ranking| ranking.id())
            .ok_or(ChangeRoundError::UnknownEntrant)
    };
    let side = |entrants: &Vec1<EntrantId>| -> Result<Vec1<RankingId>, ChangeRoundError> {
        let mut rankings: Vec<RankingId> = Vec::new();
        for entrant in entrants {
            let ranking = ranking_of(entrant)?;
            if !rankings.contains(&ranking) {
                rankings.push(ranking);
            }
        }
        Ok(Vec1::try_from_vec(rankings).expect("a side has an entrant"))
    };
    let matches = pairing
        .matches
        .iter()
        .map(|sides| Ok(Sides::new(side(&sides.a)?, side(&sides.b)?)))
        .collect::<Result<Vec<_>, ChangeRoundError>>()?;
    let byes = pairing
        .byes
        .iter()
        .map(ranking_of)
        .collect::<Result<Vec<_>, _>>()?;
    let mut named: Vec<RankingId> = Vec::new();
    let all = matches
        .iter()
        .flat_map(|sides| sides.a.iter().chain(sides.b.iter()))
        .chain(&byes);
    for ranking in all {
        if named.contains(ranking) {
            return Err(ChangeRoundError::Twice(team(*ranking)));
        }
        named.push(*ranking);
    }
    let mut change = ChangeMatches::new(of.division.phase, of.division.division);
    let open = data.matches().values().filter(|r#match| {
        r#match.round() == of.round && !r#match.is_finished() && !r#match.is_catch_up()
    });
    let mut kept = Vec::new();
    for r#match in open {
        let sides = Sides::new(r#match.team_a().clone(), r#match.team_b().clone());
        if matches.contains(&sides) {
            kept.push(sides);
        } else {
            change = change.dropping(r#match.id());
        }
    }
    for sides in matches.into_iter().filter(|sides| !kept.contains(sides)) {
        change = change.adding(AddedMatch {
            sides,
            round: of.round,
            without_roles: false,
        });
    }
    let left = data
        .byes()
        .values()
        .filter(|bye| bye.round() == of.round && bye.kind() == ByeKind::Allocated);
    let mut kept = Vec::new();
    for bye in left {
        if byes.contains(&bye.ranking()) {
            kept.push(bye.ranking());
        } else {
            change = change.dropping_bye(bye.id());
        }
    }
    for ranking in byes.into_iter().filter(|ranking| !kept.contains(ranking)) {
        change = change.adding_bye(ranking, of.round);
    }
    Ok(change)
}
