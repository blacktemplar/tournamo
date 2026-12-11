//! Pairing the next round of a phase whose format pairs round by round when asked.

use tournament_engine::{PairRound, PhaseId};

use super::{Session, refused, views};
use crate::{
    error::PairError,
    view::{DivisionRef, PairedRound, RoundToPair},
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
}
