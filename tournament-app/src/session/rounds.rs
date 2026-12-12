//! Pairing the next round of a phase whose format pairs round by round when asked.

use tournament_engine::{
    CompetitionStateMachineExt as _, PairRound, PhaseId,
    transitions::{Change, UnpairRoundError},
};

use super::{Session, refused, views};
use crate::{
    error::{PairError, UnpairError},
    view::{DivisionRef, PairedRound, RoundOf, RoundToPair},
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
