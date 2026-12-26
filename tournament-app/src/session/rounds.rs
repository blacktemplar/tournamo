//! Pairing the next round of a phase whose format pairs round by round when asked, and changing
//! the matches of a round by hand.

use std::num::NonZeroU32;

use tournament_engine::{
    ByeKind, ChangeMatches, CompetitionStateMachineExt as _, DivisionData, EntrantId, Match,
    PairRound, Phase, PhaseId, RankingId, Sides,
    transitions::{AddedMatch, Change, UnpairRoundError},
    vec1::Vec1,
};

use super::{
    Session,
    obstacle::{Obstacle, numbers},
    refused, views,
};
use crate::{
    error::{ChangeRefusal, ChangeRoundError, PairError, Refusal, UnpairError},
    view::{
        DivisionRef, EntrantRow, MatchesOf, PairedRound, Rematch, RoundOf, RoundPairing,
        RoundToPair,
    },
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
                let (withdrawn, absent): (Vec<_>, Vec<_>) = data
                    .rankings()
                    .keys()
                    .filter(|ranking| data.absence_of(**ranking, round).is_some())
                    .partition(|ranking| views::withdrawn_from(data, **ranking, round));
                let teams = |rankings: Vec<&RankingId>| {
                    views::by_names(
                        rankings
                            .into_iter()
                            .map(|ranking| self.team(data, &[*ranking]))
                            .collect(),
                    )
                };
                Some(RoundToPair {
                    division: DivisionRef {
                        phase,
                        division: index,
                    },
                    round,
                    absent: teams(absent),
                    withdrawn: teams(withdrawn),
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

    /// The round of each division of the phase `phase` that no pairing was found for when it was
    /// asked for (see [`Self::pair_round`]), after which the division pairs no more, in the order
    /// of the divisions. It can be unpaired, e.g. to correct a result or to set fewer rounds.
    pub fn rounds_without_pairing(&self, phase: PhaseId) -> Vec<RoundOf> {
        let divisions = self.phase(phase).map_or(&[][..], Phase::divisions);
        divisions
            .iter()
            .enumerate()
            .filter_map(|(index, division)| {
                let (_, round) = self.machine.paired_by(phase, index)?;
                let data = division.data();
                let paired = data
                    .matches()
                    .values()
                    .any(|r#match| r#match.round() == round)
                    || data.byes().values().any(|bye| bye.round() == round);
                (!paired).then_some(RoundOf {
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
    /// pairing, those of the round first of all ([`UnpairError::DependedOnBy`], naming every one),
    /// or else matches of the round are started ([`UnpairError::MatchesStarted`], naming them).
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
        let paired = self.machine.paired_by(division.phase, division.division);
        match self.obstacle(paired.map(|(target, _)| Change::Undo(target))) {
            Obstacle::Results(results) => UnpairError::DependedOnBy(numbers(results)),
            Obstacle::Started(numbers) => UnpairError::MatchesStarted(numbers),
            _ => UnpairError::DependedOn,
        }
    }
}

impl Session {
    /// The round `round` of each division of `of` whose matches [`Self::change_round`] can change
    /// now, in the order of the divisions: where the round has a match without a result and the
    /// format takes changes of its matches. None before the phase starts.
    pub fn rounds_to_change(&self, of: MatchesOf, round: NonZeroU32) -> Vec<RoundOf> {
        self.divisions_of(of)
            .into_iter()
            .filter(|(_, division)| {
                let data = division.data();
                data.matches()
                    .values()
                    .any(|r#match| r#match.round() == round && !r#match.is_finished())
                    && division.format().accepts_changed_matches(data, &[])
            })
            .map(|(index, _)| RoundOf {
                division: DivisionRef {
                    phase: of.phase,
                    division: index,
                },
                round,
            })
            .collect()
    }

    /// The open matches, the open catch-ups and the byes its format left of the round `of`, as
    /// [`Self::change_round`] changes them: in the order they were scheduled. `None` if the phase
    /// has not started or has no such division.
    pub fn round_pairing(&self, of: RoundOf) -> Option<RoundPairing> {
        let data = self.division(of.division)?.data();
        let open = |catch_up: bool| {
            data.matches()
                .values()
                .filter(move |r#match| {
                    r#match.round() == of.round
                        && !r#match.is_finished()
                        && r#match.is_catch_up() == catch_up
                })
                .map(|r#match| sides_of(data, r#match))
                .collect()
        };
        Some(RoundPairing {
            matches: open(false),
            catch_ups: open(true),
            byes: data
                .byes()
                .values()
                .filter(|bye| bye.round() == of.round && bye.kind() == ByeKind::Allocated)
                .map(|bye| data.rankings()[&bye.ranking()].entrants()[0])
                .collect(),
        })
    }

    /// The matches and catch-ups of `pairing`, changed from [`Self::round_pairing`] of the round
    /// `of`, whose teams have a match in another round of the division too, before it or after it:
    /// in the order of `pairing`. A match decided by a forfeit does not count, nor does `pairing`
    /// keeping a match the round has, whichever side is A. They warn the operator;
    /// [`Self::change_round`] takes them. Empty if the phase has not started or has no such
    /// division.
    pub fn rematches(&self, of: RoundOf, pairing: &RoundPairing) -> Vec<Rematch> {
        let Some(division) = self.division(of.division) else {
            return Vec::new();
        };
        let data = division.data();
        let meetings: Vec<_> = data
            .matches()
            .values()
            .filter(|r#match| !r#match.is_finished() || r#match.was_played())
            .map(|r#match| (r#match.round(), sides_of(data, r#match)))
            .collect();
        let rows = |side: &Vec1<EntrantId>| side.iter().map(|id| self.entrant_row(id)).collect();
        pairing
            .matches
            .iter()
            .chain(&pairing.catch_ups)
            .filter_map(|sides| {
                let mut rounds: Vec<_> = meetings
                    .iter()
                    .filter(|(_, met)| same_teams(sides, met))
                    .map(|(round, _)| *round)
                    .collect();
                rounds.sort_unstable();
                (!rounds.is_empty() && !rounds.contains(&of.round)).then(|| Rematch {
                    a: rows(&sides.a),
                    b: rows(&sides.b),
                    rounds,
                })
            })
            .collect()
    }

    /// Changes the matches of the round `of` by hand to `pairing` (see [`Self::round_pairing`]):
    /// its open matches and catch-ups not in it are dropped, as are the byes its format left that
    /// are not, and the matches, catch-ups and byes of it that are new are added. The round keeps
    /// its matches with a result and the byes of absences. Every team has one match or bye in it
    /// after the change, and at most one catch-up; a catch-up is added only in place of one of the
    /// same team dropped, e.g. to give the team that joined late another opponent. A team whose
    /// open catch-up was its only match in the round, which `pairing` leaves out, gets a bye. Undo
    /// changes it back.
    ///
    /// # Errors
    /// Returns an error if the phase has not started, an entrant plays in no team of the division,
    /// the format takes no such change, the round is not paired yet, nothing changes, a match
    /// that would change is started ([`ChangeRoundError::MatchesStarted`], naming every one), a
    /// team would have two matches or byes in the round, two catch-ups, or none of them, or a
    /// catch-up added replaces none or is a match the round has already.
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
        let mut started: Vec<_> = change
            .dropped_matches()
            .iter()
            .filter(|id| self.competition().is_playing(of.division.phase, **id))
            .map(|id| views::number(&data.matches()[id]))
            .collect();
        if !started.is_empty() {
            started.sort_unstable();
            return Err(ChangeRoundError::MatchesStarted(started));
        }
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
            ChangeRefusal::NewCatchUp => ChangeRoundError::NewCatchUp,
            ChangeRefusal::MatchTwice => ChangeRoundError::MatchTwice,
        })
    }
}

/// The sides of `r#match`, a match of `data`, each by its entrants.
fn sides_of(data: &DivisionData, r#match: &Match) -> Sides<Vec1<EntrantId>> {
    let entrants = |rankings: &Vec1<RankingId>| {
        Vec1::try_from_vec(
            rankings
                .iter()
                .flat_map(|ranking| data.rankings()[ranking].entrants().iter().copied())
                .collect(),
        )
        .expect("a ranking has an entrant")
    };
    Sides::new(entrants(r#match.team_a()), entrants(r#match.team_b()))
}

/// Whether the same two teams play in `one` and `other`, whichever side is A.
fn same_teams(one: &Sides<Vec1<EntrantId>>, other: &Sides<Vec1<EntrantId>>) -> bool {
    let same = |one: &Vec1<EntrantId>, other: &Vec1<EntrantId>| {
        one.len() == other.len() && one.iter().all(|entrant| other.contains(entrant))
    };
    (same(&one.a, &other.a) && same(&one.b, &other.b))
        || (same(&one.a, &other.b) && same(&one.b, &other.a))
}

/// The change of the matches of `data`, the division of `of`, that makes the open matches, the
/// open catch-ups and the byes its format left of the round `of` those of `pairing`, a bye added
/// for each team whose only match there was a catch-up dropped that `pairing` leaves out; refused
/// if `pairing` names a team, whose entrants `team` gives, twice among the matches and byes or
/// among the catch-ups.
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
    let ranked = |matches: &[Sides<Vec1<EntrantId>>]| {
        matches
            .iter()
            .map(|sides| Ok(Sides::new(side(&sides.a)?, side(&sides.b)?)))
            .collect::<Result<Vec<_>, ChangeRoundError>>()
    };
    let matches = ranked(&pairing.matches)?;
    let catch_ups = ranked(&pairing.catch_ups)?;
    let byes = pairing
        .byes
        .iter()
        .map(ranking_of)
        .collect::<Result<Vec<_>, _>>()?;
    let rankings = |matches: &[Sides<Vec1<RankingId>>]| -> Vec<RankingId> {
        matches
            .iter()
            .flat_map(|sides| sides.a.iter().chain(sides.b.iter()))
            .copied()
            .collect()
    };
    let slots: Vec<_> = rankings(&matches).into_iter().chain(byes.clone()).collect();
    for layer in [&slots, &rankings(&catch_ups)] {
        for (index, ranking) in layer.iter().enumerate() {
            if layer[..index].contains(ranking) {
                return Err(ChangeRoundError::Twice(team(*ranking)));
            }
        }
    }
    let mut change = ChangeMatches::new(of.division.phase, of.division.division);
    let mut dropped_catch_ups = Vec::new();
    for (catch_up, wanted) in [(false, matches), (true, catch_ups.clone())] {
        let open = data.matches().values().filter(|r#match| {
            r#match.round() == of.round
                && !r#match.is_finished()
                && r#match.is_catch_up() == catch_up
        });
        let mut kept = Vec::new();
        for r#match in open {
            let sides = Sides::new(r#match.team_a().clone(), r#match.team_b().clone());
            if wanted.contains(&sides) {
                kept.push(sides);
            } else {
                change = change.dropping(r#match.id());
                if catch_up {
                    dropped_catch_ups.push(r#match);
                }
            }
        }
        for sides in wanted.into_iter().filter(|sides| !kept.contains(sides)) {
            change = change.adding(AddedMatch {
                sides,
                round: of.round,
                without_roles: false,
                catch_up,
            });
        }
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
    // a team left with nothing by a catch-up dropped, e.g. one that joined late, gets a bye; what
    // else it has in the round is a match with a result or the bye of an absence, the rest being
    // in `pairing`
    let named: Vec<_> = slots.into_iter().chain(rankings(&catch_ups)).collect();
    let mut resting: Vec<RankingId> = Vec::new();
    for ranking in dropped_catch_ups
        .iter()
        .flat_map(|r#match| r#match.rankings())
    {
        let has_other = data.matches().values().any(|r#match| {
            r#match.round() == of.round
                && r#match.is_finished()
                && r#match.rankings().any(|r| r == ranking)
        }) || data.byes().values().any(|bye| {
            bye.round() == of.round && bye.ranking() == *ranking && bye.kind() != ByeKind::Allocated
        });
        if !has_other && !named.contains(ranking) && !resting.contains(ranking) {
            resting.push(*ranking);
            change = change.adding_bye(*ranking, of.round);
        }
    }
    Ok(change)
}

/// The round whose matches `change` changed.
pub(super) fn round_changed(change: &ChangeMatches) -> RoundOf {
    RoundOf {
        division: DivisionRef {
            phase: change.phase_id(),
            division: change.division(),
        },
        round: change
            .added_matches()
            .iter()
            .map(|added| added.round)
            .chain(change.added_byes().iter().map(|added| added.round))
            .min()
            .expect("a change adds a match or a bye"),
    }
}
