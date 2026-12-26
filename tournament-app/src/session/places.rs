//! The places matches are played at, e.g. courts or tables, and the matches played, there or
//! anywhere.

use std::collections::{HashMap, HashSet};

use tournament_engine::{
    CompetitionStateMachineExt as _, CompetitionTransition, Division, EntrantId, MatchId, PhaseId,
    SetPlaces, StartMatch, Timestamp,
};

use super::{
    MAX_NAME, MAX_PLACES_ADDED, Session, entrants::folded, tidied, upcoming::entrants,
    views::number,
};
use crate::{
    error::{PlacesError, StartMatchError},
    view::MatchRow,
};

/// Who plays now, see [`Session::occupied`].
#[derive(Default)]
pub(super) struct Occupied {
    /// The numbers of the matches played.
    pub matches: HashSet<usize>,
    /// Each entrant of them, with the number of their match.
    pub entrants: HashMap<EntrantId, usize>,
}

impl Session {
    /// The names of the places matches can be started at, in the order given.
    pub fn places(&self) -> Vec<String> {
        self.competition()
            .open_places()
            .map(str::to_owned)
            .collect()
    }

    /// The names of the places without a match, in their order.
    pub fn free_places(&self) -> Vec<String> {
        let taken: HashSet<&str> = self
            .competition()
            .playing()
            .filter_map(|(.., place)| place)
            .collect();
        let mut places = self.places();
        places.retain(|place| !taken.contains(place.as_str()));
        places
    }

    /// Opens the places named `places` ([`tidied`]), in that order, closing every other, and
    /// returns whether that changed anything. A match on a place closed stays there until it has a
    /// result. A place renamed is one closed and another opened.
    ///
    /// # Errors
    /// Returns an error if a name is empty, longer than [`MAX_NAME`] characters, or given twice,
    /// but for case.
    pub fn set_places(&mut self, places: &[impl AsRef<str>]) -> Result<bool, PlacesError> {
        let places: Vec<_> = places.iter().map(|name| tidied(name.as_ref())).collect();
        let mut taken = HashSet::new();
        for name in &places {
            if name.is_empty() {
                return Err(PlacesError::EmptyName);
            }
            if name.chars().count() > MAX_NAME {
                return Err(PlacesError::NameTooLong);
            }
            if !taken.insert(folded(name)) {
                return Err(PlacesError::Twice(name.clone()));
            }
        }
        if self.competition().open_places().eq(&places) {
            return Ok(false);
        }
        let round_at_once = self.plays_round_at_once();
        self.apply_checked(SetPlaces::new(places).with_round_at_once(round_at_once));
        Ok(true)
    }

    /// Whether the matches of a round are played at once, each at its board, rather than one after
    /// another at the places falling free, see [`Self::set_round_at_once`].
    pub fn plays_round_at_once(&self) -> bool {
        self.competition().round_at_once()
    }

    /// Plays the matches of a round at once if `round_at_once`, as chess does, or else one after
    /// another, as a competition does at first, and returns whether that changed anything.
    ///
    /// At once, the lists of matches give each its board ([`ListedMatch::board`]), the floor orders
    /// them by round, then by board ([`Self::floor`]), and they need no start; one started before
    /// is still played, but no row names its place until this is changed back.
    ///
    /// [`ListedMatch::board`]: crate::view::ListedMatch::board
    pub fn set_round_at_once(&mut self, round_at_once: bool) -> bool {
        if self.plays_round_at_once() == round_at_once {
            return false;
        }
        let places = self.places();
        self.apply_checked(SetPlaces::new(places).with_round_at_once(round_at_once));
        true
    }

    /// Opens as many more places as `count` says, as typed, named `name` and a number, e.g. "Court
    /// 1" and "Court 2", the lowest no open place has; or one named `name` alone if `count` is
    /// blank. Returns their names, at least one.
    ///
    /// # Errors
    /// Returns an error if `name` is empty, a name too long or that of an open place, or `count`
    /// not a number from 1 to [`MAX_PLACES_ADDED`].
    pub fn add_places(&mut self, name: &str, count: &str) -> Result<Vec<String>, PlacesError> {
        let name = tidied(name);
        if name.is_empty() {
            return Err(PlacesError::EmptyName);
        }
        let mut places = self.places();
        let added: Vec<_> = if count.trim().is_empty() {
            vec![name]
        } else {
            let count = count
                .trim()
                .parse()
                .ok()
                .filter(|count| (1..=MAX_PLACES_ADDED).contains(count))
                .ok_or(PlacesError::Count)?;
            let open: HashSet<_> = places.iter().map(|place| folded(place)).collect();
            (1_usize..)
                .map(|number| format!("{name} {number}"))
                .filter(|place| !open.contains(&folded(place)))
                .take(count)
                .collect()
        };
        places.extend(added.iter().cloned());
        self.set_places(&places)?;
        Ok(added)
    }

    /// Closes the place named `place`, see [`Self::set_places`].
    pub fn remove_place(&mut self, place: &str) -> Result<bool, PlacesError> {
        let mut places = self.places();
        places.retain(|open| open != place);
        self.set_places(&places)
    }

    /// Starts the match `id` of the phase `phase`, at the place named `place` if one is given, or
    /// moves it there if it is played already, and returns whether that changed anything. It is
    /// played until it has a result, and again once that is undone. The order of play is only a
    /// suggestion: a match waiting for others can be started too, and one that was not can be
    /// given a result.
    ///
    /// A match started keeps what scheduled it from being undone or changed otherwise, e.g. the
    /// pairing of its round, until its start is taken back ([`Self::take_back_start`]).
    ///
    /// # Errors
    /// Returns an error if there is no such match or place, the match has a result, another match
    /// is played at the place, or an entrant of the match plays another one.
    pub fn start_match(
        &mut self,
        phase: PhaseId,
        id: MatchId,
        place: Option<&str>,
    ) -> Result<bool, StartMatchError> {
        let (_, division, r#match) = self.match_of(phase, id).ok_or(StartMatchError::NoMatch)?;
        if r#match.is_finished() {
            return Err(StartMatchError::Finished);
        }
        let competition = self.competition();
        if competition.is_playing(phase, id) && competition.place_of(phase, id) == place {
            return Ok(false);
        }
        if let Some(place) = place {
            if !competition.open_places().any(|open| open == place) {
                return Err(StartMatchError::NoPlace(place.to_owned()));
            }
            if let Some((_, there, _)) = competition.playing().find(|(.., at)| *at == Some(place)) {
                return Err(StartMatchError::Taken {
                    place: place.to_owned(),
                    number: number(there),
                });
            }
        }
        let mine = number(r#match);
        let playing = self.occupied().entrants;
        if let Some(elsewhere) = entrants(division, r#match)
            .filter_map(|entrant| playing.get(&entrant))
            .find(|number| **number != mine)
        {
            return Err(StartMatchError::Playing(*elsewhere));
        }
        self.apply_checked(StartMatch::new(phase, id, place.map(str::to_owned)));
        Ok(true)
    }

    /// Takes back the start of the match `id` of the phase `phase`, so that it is open as before,
    /// wherever it was moved since, and returns whether it was played.
    pub fn take_back_start(&mut self, phase: PhaseId, id: MatchId) -> bool {
        let playing = self.competition().is_playing(phase, id);
        if playing {
            let meta = self.meta();
            self.machine
                .take_back_start(&mut self.history, phase, id, meta);
        }
        playing
    }

    /// Applies `transition`, which is known to apply, as an action.
    fn apply_checked(&mut self, transition: impl Into<CompetitionTransition>) {
        let meta = self.meta();
        self.history
            .apply_new(&mut self.machine, transition.into(), meta)
            .expect("setting places always applies, and starting an open match too");
    }

    /// The matches played now in the whole competition, and who plays them.
    pub(super) fn occupied(&self) -> Occupied {
        let mut occupied = Occupied::default();
        for (phase, r#match, _) in self.competition().playing() {
            let number = number(r#match);
            occupied.matches.insert(number);
            if let Some((_, division, r#match)) = self.match_of(phase, r#match.id()) {
                let playing = entrants(division, r#match).map(|entrant| (entrant, number));
                occupied.entrants.extend(playing);
            }
        }
        occupied
    }

    /// The matches of `divisions` played now: those at an open place, in the order of the places,
    /// then those at a place closed since, then those at none, each in the order they were started.
    pub(super) fn matches_playing(
        &self,
        divisions: &[(PhaseId, usize, &Division)],
    ) -> Vec<MatchRow> {
        let places: Vec<_> = self.competition().open_places().collect();
        let mut playing: Vec<_> = self.competition().playing().collect();
        // an open place comes before a closed one, whose index is that after the last
        playing.sort_by_key(|(.., place)| {
            let index = place.map(|place| places.iter().position(|open| *open == place));
            index.map_or(places.len() + 1, |index| index.unwrap_or(places.len()))
        });
        playing
            .into_iter()
            .filter_map(|(phase, r#match, _)| {
                let (index, division, r#match) = self.match_of(phase, r#match.id())?;
                divisions
                    .iter()
                    .any(|&(of, division, _)| (of, division) == (phase, index))
                    .then(|| self.match_row(phase, index, division, r#match))
            })
            .collect()
    }

    /// When each match was started first, by the clock of the device that did, `None` for one whose
    /// entry has no time; a start taken back does not count.
    pub(super) fn started_at(&self) -> HashMap<(PhaseId, MatchId), Option<Timestamp>> {
        let mut started = HashMap::new();
        for (id, transition) in self.machine.rev_in_effect_applied() {
            if let CompetitionTransition::StartMatch(start) = transition {
                let at = self.machine.entry(id).and_then(|entry| entry.meta().at());
                // an earlier start replaces the later one that moved the match
                started.insert((start.phase_id(), start.match_id()), at);
            }
        }
        started
    }
}
