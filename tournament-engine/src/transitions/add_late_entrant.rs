use std::num::NonZeroU32;

use plugin_factory::compatibility;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use undoable_state_machine::{Transition, TransitionError};

use crate::{AbsenceKind, Entrant, PhaseId, entities::Competition, plugins::facts::NoAbsenceByes};
#[cfg(doc)]
use crate::{DivisionData, Ranking, SourceOf, plugins::phase_format::PhaseFormat};

/// Adds an entrant to a started competition, e.g. one who arrives late, as a ranking of their own
/// in a division of a running phase taking places of the registration ([`SourceOf::Registration`])
/// whose format pairs round by round ([`PhaseFormat::accepts_late_entrants`]).
///
/// The ranking goes in at the initial unique rank `position`, by which the format pairs (see
/// [`Ranking::initial_unique_rank`]), and the rankings from there on move back by one, which only
/// the rounds paired later see. It is absent as `missed` from every round of the division paired
/// so far (see [`DivisionData::missed`]), with a bye of that kind in each, and the format pairs it
/// from the next round it pairs on. The entrant has the lot after every other and no place of the
/// registration. Taken back by undoing the entry.
///
/// Applying it fails with an [`AddLateEntrantError`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddLateEntrant {
    entrant: Entrant,
    phase_id: PhaseId,
    division: usize,
    position: NonZeroU32,
    missed: AbsenceKind,
}

impl AddLateEntrant {
    /// Adds `entrant` to the division at index `division` of the phase `phase_id` at the initial
    /// unique rank `position`, absent as `missed` from the rounds paired so far.
    pub fn new(
        entrant: Entrant,
        phase_id: PhaseId,
        division: usize,
        position: NonZeroU32,
        missed: AbsenceKind,
    ) -> Self {
        Self {
            entrant,
            phase_id,
            division,
            position,
            missed,
        }
    }

    pub fn entrant(&self) -> &Entrant {
        &self.entrant
    }

    pub fn phase_id(&self) -> PhaseId {
        self.phase_id
    }

    /// The index of the division among those of the phase.
    pub fn division(&self) -> usize {
        self.division
    }

    /// The initial unique rank the entrant's ranking goes in at.
    pub fn position(&self) -> NonZeroU32 {
        self.position
    }

    /// What the entrant is absent as from the rounds paired before they joined.
    pub fn missed(&self) -> AbsenceKind {
        self.missed
    }
}

/// Why an [`AddLateEntrant`] does not apply.
#[derive(Error, Debug)]
pub enum AddLateEntrantError {
    /// Before the start, an entrant is added to the registration instead.
    #[error("the competition has not started")]
    NotStarted,
    #[error("entrant is already attending")]
    AlreadyAttending,
    #[error("phase does not exist")]
    PhaseDoesNotExist,
    #[error("the phase has not started")]
    PhaseNotStarted,
    #[error("the phase is finished")]
    PhaseFinished,
    /// The phase takes no places of the registration, but only rankings of earlier phases.
    #[error("the phase takes no places of the registration")]
    NotOfRegistration,
    /// The format of the phase cannot pair a ranking joining once it has started.
    #[error("the phase format takes no late entrants")]
    NotTaken,
    /// The phase ranks teams of several entrants, which a single entrant does not make.
    #[error("the phase ranks teams")]
    Teams,
    #[error("the phase has no such division")]
    NoSuchDivision,
    /// The position is beyond one more than the rankings of the division.
    #[error("no initial rank {0} in the division")]
    NoSuchPosition(NonZeroU32),
    /// A bye was asked for the rounds missed, but the format gives none for an absence (see
    /// [`NoAbsenceByes`]).
    #[error("the phase format gives no byes asked for")]
    ByesNotTaken,
}

impl AddLateEntrant {
    fn check(&self, competition: &Competition) -> Result<(), AddLateEntrantError> {
        if !competition.is_started() {
            return Err(AddLateEntrantError::NotStarted);
        }
        if competition.entrants().contains_key(&self.entrant.id()) {
            return Err(AddLateEntrantError::AlreadyAttending);
        }
        let phase = competition
            .phase(&self.phase_id)
            .ok_or(AddLateEntrantError::PhaseDoesNotExist)?;
        if !phase.is_started() {
            return Err(AddLateEntrantError::PhaseNotStarted);
        }
        if phase.is_finished() {
            return Err(AddLateEntrantError::PhaseFinished);
        }
        if !phase
            .sources()
            .iter()
            .any(|source| source.of() == crate::SourceOf::Registration)
        {
            return Err(AddLateEntrantError::NotOfRegistration);
        }
        if competition.entrants_per_ranking(&self.phase_id) != Some(NonZeroU32::MIN) {
            return Err(AddLateEntrantError::Teams);
        }
        if !phase.plugins().format().accepts_late_entrants() {
            return Err(AddLateEntrantError::NotTaken);
        }
        let division = phase
            .divisions()
            .get(self.division)
            .ok_or(AddLateEntrantError::NoSuchDivision)?;
        if self.position.get() as usize > division.data().rankings().len() + 1 {
            return Err(AddLateEntrantError::NoSuchPosition(self.position));
        }
        if self.missed.is_bye() && compatibility::provides_fact::<NoAbsenceByes>(division.format())
        {
            return Err(AddLateEntrantError::ByesNotTaken);
        }
        Ok(())
    }
}

impl Transition<Competition> for AddLateEntrant {
    fn check_applicable(&self, competition: &Competition) -> Result<(), TransitionError> {
        self.check(competition)?;
        Ok(())
    }

    fn apply(&self, competition: &mut Competition) {
        competition.add_late_entrant(
            self.entrant.clone(),
            self.phase_id,
            self.division,
            self.position,
            self.missed,
        );
    }
}
