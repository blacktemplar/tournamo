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
/// whose format takes rankings joining late ([`PhaseFormat::accepts_late_entrants`]).
///
/// The entrant is rated as the one at `place` in the registration, just before them (after the
/// entrants joining late at that place before), or after everyone without a place: the draw of the
/// phase deals them to a division by it ([`Draw::late_division`]), its seeding gives their initial
/// unique rank there ([`Seeding::late_position`], see [`Ranking::initial_unique_rank`]), the
/// rankings from there on moving back by one. The format then fits them in
/// ([`PhaseFormat::take_late_entrant`]); where it leaves them out of every round paired so far,
/// they are absent as `missed` from those (see [`DivisionData::missed`]), with a bye of that kind
/// in each. The entrant has the lot after every other and no place of the registration. Taken back
/// by undoing the entry.
///
/// Applying it fails with an [`AddLateEntrantError`].
///
/// [`Draw::late_division`]: crate::plugins::draw::Draw::late_division
/// [`Seeding::late_position`]: crate::plugins::seeding::Seeding::late_position
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddLateEntrant {
    entrant: Entrant,
    phase_id: PhaseId,
    place: Option<NonZeroU32>,
    missed: AbsenceKind,
}

impl AddLateEntrant {
    /// Adds `entrant` to the phase `phase_id`, rated as the entrant at `place` in the
    /// registration, absent as `missed` from the rounds paired so far where the format leaves
    /// them out.
    pub fn new(
        entrant: Entrant,
        phase_id: PhaseId,
        place: Option<NonZeroU32>,
        missed: AbsenceKind,
    ) -> Self {
        Self {
            entrant,
            phase_id,
            place,
            missed,
        }
    }

    pub fn entrant(&self) -> &Entrant {
        &self.entrant
    }

    pub fn phase_id(&self) -> PhaseId {
        self.phase_id
    }

    /// The place in the registration the entrant is rated as, just before the entrant there;
    /// `None` for after everyone.
    pub fn place(&self) -> Option<NonZeroU32> {
        self.place
    }

    /// What the entrant is absent as from the rounds paired before they joined, where the format
    /// leaves them out of those.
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
        if self.missed.is_bye()
            && compatibility::provides_fact::<NoAbsenceByes>(phase.plugins().format())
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
        competition.add_late_entrant(self.entrant.clone(), self.phase_id, self.place, self.missed);
    }
}
