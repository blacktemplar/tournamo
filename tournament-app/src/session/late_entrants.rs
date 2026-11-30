//! Entrants joining a running phase after the start.

use std::num::NonZeroU32;

use tournament_engine::{
    AbsenceKind, AddLateEntrant, Division, Entrant, EntrantId, PhaseId, SourceOf, uuid::Uuid,
};

use super::{Session, entrants::name_problem, refused, tidied};
use crate::{
    error::{AddEntrantError, LateEntrantError},
    people::{Person, Rating},
    view::{EntrantRow, LateEntry},
};

impl Session {
    /// How an entrant arriving late joins the phase `phase`, see [`Self::add_late_entrant`];
    /// `None` if it takes none: unless it is running, takes places of the registration, ranks
    /// single entrants and its format pairs round by round, see [`AddLateEntrant`].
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
        if !takes {
            return None;
        }
        let divisions = found.divisions();
        let smallest = (0..divisions.len())
            .min_by_key(|&index| divisions[index].data().rankings().len())
            .unwrap_or_default();
        Some(LateEntry {
            divisions: divisions.len(),
            smallest,
            kinds: self.absence_kinds(phase),
        })
    }

    /// Adds an entrant of the name `name`, [`tidied`], rated by `rating` as typed (see
    /// [`Rating::parse`]; blank for none), to the division at `division` of the running phase
    /// `phase` after the start, see [`Self::late_entry`]: at the pairing number their rating
    /// gives, after those rated as high or higher, those unrated last, absent as `missed` from the
    /// rounds paired so far. Undo takes them back.
    ///
    /// # Errors
    /// Returns an error if the name is refused, as [`Self::add_entrant`] refuses it, the rating is
    /// no number, or the phase takes no late entrant.
    pub fn add_late_entrant(
        &mut self,
        phase: PhaseId,
        division: usize,
        name: &str,
        rating: &str,
        missed: AbsenceKind,
    ) -> Result<EntrantRow, LateEntrantError> {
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
        let joined = self
            .phase(phase)
            .and_then(|phase| phase.divisions().get(division))
            .ok_or(LateEntrantError::NotTaken)?;
        let position = self.pairing_number(joined, rating);
        let id = EntrantId::new(Uuid::new_v4());
        let added = AddLateEntrant::new(Entrant::new(id), phase, division, position, missed);
        let meta = self.meta();
        self.history
            .apply_new(&mut self.machine, added.into(), meta)
            .map_err(|error| refused(error, LateEntrantError::Rejected, |_| None))?;
        self.people.add(Person::new(id, &name).with_rating(rating));
        self.people_changes += 1;
        Ok(self.entrant_row(&id))
    }

    /// The pairing number of an entrant rated `rating` joining `division`: before the first
    /// ranking none of whose entrants is rated as high, i.e. after those rated as high or higher,
    /// or after all of them if unrated.
    fn pairing_number(&self, division: &Division, rating: Option<Rating>) -> NonZeroU32 {
        let rankings = division.data().rankings();
        let before = match rating {
            None => rankings.len(),
            Some(rating) => rankings
                .values()
                .position(|ranking| {
                    ranking
                        .entrants()
                        .iter()
                        .all(|entrant| self.people.rating(entrant) < Some(rating))
                })
                .unwrap_or(rankings.len()),
        };
        NonZeroU32::new(before as u32 + 1).expect("one more than a count")
    }
}
