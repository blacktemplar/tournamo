//! Entrants joining a running phase after the start.

use std::num::NonZeroU32;

use tournament_engine::{
    AbsenceKind, AddLateEntrant, Entrant, EntrantId, PhaseId, SourceOf, uuid::Uuid,
};

use super::{Session, entrants::name_problem, refused, tidied};
use crate::{
    error::{AddEntrantError, LateEntrantError},
    people::{Person, Rating},
    view::{DivisionRef, JoinedLate, LateEntry},
};

impl Session {
    /// How an entrant arriving late joins the phase `phase`, see [`Self::add_late_entrant`];
    /// `None` if it takes none: unless it is running, takes places of the registration, ranks
    /// single entrants and its format takes them, see [`AddLateEntrant`].
    pub fn late_entry(&self, phase: PhaseId) -> Option<LateEntry> {
        let competition = self.competition();
        let found = competition.phase(&phase)?;
        let takes = found.is_started()
            && !found.is_finished()
            && found
                .sources()
                .iter()
                .any(|source| source.of() == SourceOf::Registration)
            && competition.entrants_per_ranking(&phase) == Some(NonZeroU32::MIN)
            && found.plugins().format().accepts_late_entrants();
        takes.then(|| LateEntry {
            kinds: self.absence_kinds(phase),
        })
    }

    /// Adds an entrant of the name `name`, [`tidied`], rated by `rating` as typed (see
    /// [`Rating::parse`]; blank for none), to the running phase `phase` after the start, see
    /// [`Self::late_entry`]: placed among the registration by their rating, after those rated as
    /// high or higher, those unrated last, which the phase deals them to a division by and seeds
    /// them by there; absent as `missed` from the rounds paired so far where the format leaves them
    /// out. Undo takes them back.
    ///
    /// # Errors
    /// Returns an error if the name is refused, as [`Self::add_entrant`] refuses it, the rating is
    /// no number, or the phase takes no late entrant.
    pub fn add_late_entrant(
        &mut self,
        phase: PhaseId,
        name: &str,
        rating: &str,
        missed: AbsenceKind,
    ) -> Result<JoinedLate, LateEntrantError> {
        let name = tidied(name);
        if let Some(problem) = name_problem(&name, &mut self.names_taken()) {
            return Err(LateEntrantError::Entrant(problem));
        }
        let rating = if rating.trim().is_empty() {
            None
        } else {
            Some(Rating::parse(rating, self.language).ok_or_else(|| {
                LateEntrantError::Entrant(AddEntrantError::NoRating(rating.trim().to_owned()))
            })?)
        };
        if self.late_entry(phase).is_none() {
            return Err(LateEntrantError::NotTaken);
        }
        let place = rating.map(|rating| self.place_of(rating));
        let id = EntrantId::new(Uuid::new_v4());
        let added = AddLateEntrant::new(Entrant::new(id), phase, place, missed);
        let meta = self.meta();
        self.history
            .apply_new(&mut self.machine, added.into(), meta)
            .map_err(|error| refused(error, LateEntrantError::Rejected, |_| None))?;
        self.people.add(Person::new(id, &name).with_rating(rating));
        self.people_changes += 1;
        let divisions = self.phase(phase).map_or(0, |phase| phase.divisions().len());
        let division = self
            .phase(phase)
            .and_then(|found| {
                found.divisions().iter().position(|division| {
                    division
                        .data()
                        .rankings()
                        .values()
                        .any(|ranking| ranking.entrants().contains(&id))
                })
            })
            .filter(|_| divisions > 1)
            .map(|division| DivisionRef { phase, division });
        Ok(JoinedLate {
            entrant: self.entrant_row(&id),
            division,
        })
    }

    /// The place in the registration an entrant rated `rating` is rated as, see
    /// [`AddLateEntrant`]: that of the first entrant rated lower or not at all, after those rated
    /// as high or higher.
    fn place_of(&self, rating: Rating) -> NonZeroU32 {
        let registration = self.competition().registration();
        let before = registration
            .iter()
            .position(|entrant| self.people.rating(entrant) < Some(rating))
            .unwrap_or(registration.len());
        NonZeroU32::new(before as u32 + 1).expect("one more than a count")
    }
}
