//! The phases of the competition: what each is, where it is, starting and removing one, who
//! advances, and the ranking of the competition.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    num::NonZeroU32,
};

use plugin_factory::catalog::AnyAxis;
use tournament_engine::{
    AddPhase, Annotated as _, CompetitionStateMachineExt as _, CompetitionTransition, Division,
    Match, Phase, PhaseId, PhaseStanding, Placed, RankingId, Source, SourceOf, StartPhase,
    plugins::{draw::DivisionOrder, phase_format::PhaseFormat},
    transitions::{
        RemovePhaseError as EngineRemovePhaseError, StartPhaseError as Engine,
        UnstartPhaseError as EngineUnstartPhaseError,
    },
    undoable_state_machine::TransitionId,
};

use super::{
    CannotStart, Session, Taken, rejection,
    views::{number, stage},
};
use crate::{
    error::{RemovePhaseError, StartPhaseError, Tie, UnstartPhaseError},
    i18n::Message as _,
    view::{
        Advance, Advancing, CompetitionRanking, DivisionOverview, DivisionRef, Left, Medal, Open,
        OpenMatch, PhaseName, PhaseOverview, PhaseState, PlacedRow, Plugin, SourceProgress,
        SourceRow, Started,
    },
};

impl Session {
    /// Every phase, in the order they were added, which is the order they are played in: a phase
    /// takes entrants only from phases before it.
    pub fn phases(&self) -> Vec<PhaseOverview> {
        let competition = self.competition();
        competition
            .phases()
            .values()
            .map(|phase| PhaseOverview {
                id: phase.id(),
                name: self.phase_name(phase),
                sources: phase.sources().iter().map(SourceRow::of).collect(),
                state: self.phase_state(phase),
                configured_divisions: phase.plugins().divisions().get() as usize,
                order: phase.plugins().draw().order(),
                divisions: phase
                    .divisions()
                    .iter()
                    .enumerate()
                    .map(|(index, division)| {
                        let matches = division.data().matches();
                        DivisionOverview {
                            division: DivisionRef {
                                phase: phase.id(),
                                division: index,
                            },
                            played: matches.values().filter(|m| m.is_finished()).count(),
                            matches: matches.len() + division.matches_to_come(),
                            finished: division.is_finished(),
                        }
                    })
                    .collect(),
            })
            .collect()
    }

    /// What the phase `id` is called, see [`PhaseName`]; `None` if there is no such phase.
    pub fn name_of_phase(&self, id: PhaseId) -> Option<PhaseName> {
        self.phase(id).map(|phase| self.phase_name(phase))
    }

    /// What `phase`, a phase of the competition, is called.
    pub(super) fn phase_name(&self, phase: &Phase) -> PhaseName {
        let number = self
            .competition()
            .phases()
            .get_index_of(&phase.id())
            .map_or(0, |index| index + 1);
        named(number, phase.name(), phase.plugins().format())
    }

    /// What the phase the [`AddPhase`] of the log entry `entry` adds is called, the number it has
    /// counting the phases added by the entries before it in effect: also of a phase no longer
    /// added, e.g. as its adding is undone.
    pub(super) fn added_phase_name(&self, entry: TransitionId, added: &AddPhase) -> PhaseName {
        let before = self
            .machine
            .log()
            .iter()
            .take_while(|logged| logged.id() != entry)
            .filter(|logged| {
                matches!(
                    self.machine.effective_transition(logged.id()),
                    Some(CompetitionTransition::AddPhase(_))
                )
            })
            .count();
        named(before + 1, added.name(), added.plugins().format())
    }

    /// The phase shown first when the competition is opened: the first running phase, else the
    /// first that can start, else the last finished, else the first; `None` if there is no phase.
    pub fn shown_first(&self) -> Option<PhaseId> {
        let phases = self.competition().phases();
        let running = phases
            .values()
            .find(|phase| phase.is_started() && !phase.is_finished());
        let can_start = || {
            phases
                .values()
                .find(|phase| self.competition().is_started() && self.can_start(phase))
        };
        let finished = || phases.values().rev().find(|phase| phase.is_finished());
        running
            .or_else(can_start)
            .or_else(finished)
            .or_else(|| phases.values().next())
            .map(Phase::id)
    }

    /// Whether `phase` is not started and every phase it takes entrants from is finished.
    pub(super) fn can_start(&self, phase: &Phase) -> bool {
        !phase.is_started()
            && !phase.is_fed_by_registration_alone()
            && self.waiting_for(phase).is_empty()
    }

    /// The phases `phase` takes entrants from that are not finished, with their progress.
    fn waiting_for(&self, phase: &Phase) -> Vec<SourceProgress> {
        let mut waiting: Vec<SourceProgress> = Vec::new();
        for source in phase.sources() {
            let SourceOf::Phase(id) = source.of() else {
                continue;
            };
            let Some(from) = self.phase(id) else {
                continue;
            };
            if from.is_finished() || waiting.iter().any(|w| w.phase == id) {
                continue;
            }
            waiting.push(SourceProgress {
                phase: id,
                open: open_in(from),
            });
        }
        waiting
    }

    /// Where `phase` is.
    fn phase_state(&self, phase: &Phase) -> PhaseState {
        if !phase.is_started() {
            return PhaseState::NotStarted {
                waiting_for: self.waiting_for(phase),
            };
        }
        if !phase.is_finished() {
            return PhaseState::Running;
        }
        let started = self.competition().is_started();
        PhaseState::Finished {
            can_start: self
                .competition()
                .phases()
                .values()
                .filter(|next| {
                    started
                        && next
                            .sources()
                            .iter()
                            .any(|source| source.of() == SourceOf::Phase(phase.id()))
                        && self.can_start(next)
                })
                .map(Phase::id)
                .collect(),
        }
    }

    /// Why [`Self::start_phase`] would refuse to start the phase `id` now, or warns of starting
    /// it, see [`StartPhaseError::CutThroughTie`]; `None` if it would start it as it is.
    pub fn start_phase_refusal(&self, id: PhaseId) -> Option<StartPhaseError> {
        let competition = self.competition();
        let Some(phase) = self.phase(id) else {
            return Some(StartPhaseError::NoSuchPhase);
        };
        if phase.is_started() {
            return Some(StartPhaseError::Started);
        }
        if phase.is_fed_by_registration_alone() {
            return Some(StartPhaseError::WithTheCompetition);
        }
        if !competition.is_started() {
            return Some(StartPhaseError::CompetitionNotStarted);
        }
        let waiting = self.waiting_for(phase);
        if !waiting.is_empty() {
            let waiting = waiting
                .into_iter()
                .map(|source| (self.name_of_phase(source.phase), source))
                .filter_map(|(name, source)| Some((name?, source.open)))
                .collect();
            return Some(StartPhaseError::Waiting(waiting));
        }
        let field = competition.field_of(&id);
        let taken = Taken {
            qualifiers: field.len(),
            entrants: field.iter().map(|qualifier| qualifier.entrants.len()).sum(),
        };
        match self.cannot_start(phase, taken) {
            Some(CannotStart::Format(needed)) => {
                return Some(StartPhaseError::TooFewForFormat(needed));
            }
            Some(CannotStart::Divisions { divisions, needed }) => {
                return Some(StartPhaseError::TooFewForDivisions { divisions, needed });
            }
            Some(CannotStart::Teams(does_not_fit)) => {
                return Some(StartPhaseError::FieldDoesNotFit(does_not_fit));
            }
            None => {}
        }
        let ties = self.ties_at_cuts(phase);
        (!ties.is_empty()).then_some(StartPhaseError::CutThroughTie(ties))
    }

    /// Starts the phase `id`, taking the entrants of its sources as their standings are now, a
    /// tie at a cut decided by lot (see [`StartPhaseError::CutThroughTie`]).
    ///
    /// # Errors
    /// Returns an error if the phase does not exist, has started, starts with the competition,
    /// the competition has not started, a phase it takes entrants from is not finished, or it
    /// would start with fewer entrants than its format needs.
    pub fn start_phase(&mut self, id: PhaseId) -> Result<Started, StartPhaseError> {
        if let Some(refusal) = self.start_phase_refusal(id)
            && !matches!(refusal, StartPhaseError::CutThroughTie(_))
        {
            return Err(refusal);
        }
        let meta = self.meta();
        self.history
            .apply_new(&mut self.machine, StartPhase::new(id).into(), meta)
            .map_err(|error| {
                let error = rejection(error);
                match error.downcast_ref::<Engine>() {
                    Some(Engine::AlreadyStarted) => StartPhaseError::Started,
                    _ => StartPhaseError::Rejected(error),
                }
            })?;
        Ok(scheduled(self.phase(id)))
    }

    /// The ties the cuts of the sources of `phase`, not started, go through: for each phase it
    /// takes rows of, wherever the rows going on to it start or end, the rows sharing a rank on
    /// both sides of the cut, and of parallel divisions those sharing a rank in their division,
    /// which the overall standings set apart by its lots. The rows a started phase took on are
    /// left out: nothing is decided about them any more.
    fn ties_at_cuts(&self, phase: &Phase) -> Vec<Tie> {
        let competition = self.competition();
        let mut ties = Vec::new();
        let feeds = |from: &&Phase| {
            let from = SourceOf::Phase(from.id());
            phase.sources().iter().any(|source| source.of() == from)
        };
        for from_phase in competition.phases().values().filter(feeds) {
            let takers = competition.takers_of(&from_phase.id());
            let taker = |row: &PhaseStanding| takers.get(&row.ranking().id()).copied();
            let standings = from_phase.standings();
            let rows: Vec<PhaseStanding> = standings
                .iter()
                .filter(|row| {
                    taker(row).is_none_or(|taker| !competition.phases()[&taker].is_started())
                })
                .copied()
                .collect();
            let parallel = side_by_side(from_phase);
            let team = |standing: &PhaseStanding| {
                let data = from_phase.divisions()[standing.division()].data();
                self.team(data, &[standing.ranking().id()])
            };
            let goes_on = |row: &PhaseStanding| taker(row) == Some(phase.id());
            let cuts = (1..rows.len()).filter(|&at| goes_on(&rows[at - 1]) != goes_on(&rows[at]));
            for at in cuts {
                let (above, below) = rows.split_at(at);
                if let (Some(last), Some(first)) = (above.last(), below.first())
                    && last.rank() == first.rank()
                {
                    let rank = last.rank();
                    let tied = |range: &[PhaseStanding]| -> Vec<_> {
                        range
                            .iter()
                            .filter(|standing| standing.rank() == rank)
                            .map(team)
                            .collect()
                    };
                    ties.push(Tie {
                        phase: self.phase_name(from_phase),
                        division: None,
                        rank,
                        favoured: tied(above),
                        others: tied(below),
                    });
                }
                if !parallel {
                    continue;
                }
                for division in 0..from_phase.divisions().len() {
                    let of = |standing: &&PhaseStanding| standing.division() == division;
                    let (Some(last), Some(first)) = (above.iter().rfind(of), below.iter().find(of))
                    else {
                        continue;
                    };
                    let rank = last.in_division().rank();
                    if first.in_division().rank() != rank {
                        continue;
                    }
                    let tied = |range: &[PhaseStanding]| -> Vec<_> {
                        range
                            .iter()
                            .filter(|standing| {
                                standing.division() == division
                                    && standing.in_division().rank() == rank
                            })
                            .map(team)
                            .collect()
                    };
                    ties.push(Tie {
                        phase: self.phase_name(from_phase),
                        division: Some(division),
                        rank,
                        favoured: tied(above),
                        others: tied(below),
                    });
                }
            }
        }
        ties
    }

    /// Why [`Self::remove_phase`] would refuse to remove the phase `id`, or `None` if it would
    /// remove it.
    pub fn remove_phase_refusal(&self, id: PhaseId) -> Option<RemovePhaseError> {
        let phase = self.phase(id)?;
        if phase.is_started() {
            return Some(RemovePhaseError::Started);
        }
        let users: Vec<_> = self
            .competition()
            .phases()
            .values()
            .filter(|other| {
                other
                    .sources()
                    .iter()
                    .any(|source| source.of() == SourceOf::Phase(id))
            })
            .map(|other| self.phase_name(other))
            .collect();
        (!users.is_empty()).then_some(RemovePhaseError::InUse(users))
    }

    /// Removes the phase `id`, which has not started and from which no phase takes entrants. Undo
    /// brings it back.
    ///
    /// # Errors
    /// Returns an error if there is no such phase, it has started, or other phases take entrants
    /// from it.
    pub fn remove_phase(&mut self, id: PhaseId) -> Result<(), RemovePhaseError> {
        if let Some(refusal) = self.remove_phase_refusal(id) {
            return Err(refusal);
        }
        let meta = self.meta();
        self.machine
            .remove_phase(&mut self.history, id, meta)
            .map_err(|error| match error {
                EngineRemovePhaseError::NotAdded => RemovePhaseError::NoSuchPhase,
                EngineRemovePhaseError::Started => RemovePhaseError::Started,
                EngineRemovePhaseError::InUse(_) => {
                    unreachable!("a phase in use is refused before")
                }
                EngineRemovePhaseError::Rejected(error) => {
                    RemovePhaseError::Rejected(rejection(error))
                }
            })?;
        Ok(())
    }

    /// Why [`Self::unstart_phase`] would refuse to undo the start of the phase `id`, or `None` if
    /// it would undo it.
    pub fn unstart_phase_refusal(&self, id: PhaseId) -> Option<UnstartPhaseError> {
        self.phase(id)?;
        self.machine
            .started_by(id)
            .err()
            .map(|error| self.unstart_phase_error(error))
    }

    /// Undoes the start of the phase `id`, so that it can be changed, removed or started again; a
    /// phase taking entrants from the registration alone started with the competition, so this
    /// unstarts the competition, which goes back to its setup. Starting again draws the same lots.
    /// Undo starts it again.
    ///
    /// # Errors
    /// Returns an error if there is no such phase, it has not started, a phase it would unstart
    /// has results or matches started, a phase taking entrants from one of those has started, or a
    /// phase started since would start with others.
    pub fn unstart_phase(&mut self, id: PhaseId) -> Result<(), UnstartPhaseError> {
        if self.phase(id).is_none() {
            return Err(UnstartPhaseError::NoSuchPhase);
        }
        let meta = self.meta();
        self.machine
            .unstart_phase(&mut self.history, id, meta)
            .map_err(|error| self.unstart_phase_error(error))?;
        Ok(())
    }

    /// The error of the app for `error`, its phases named.
    fn unstart_phase_error(&self, error: EngineUnstartPhaseError) -> UnstartPhaseError {
        let names = |phases: Vec<PhaseId>| {
            phases
                .into_iter()
                .filter_map(|phase| self.name_of_phase(phase))
                .collect()
        };
        match error {
            EngineUnstartPhaseError::NotStarted => UnstartPhaseError::NotStarted,
            EngineUnstartPhaseError::Played(phases) => UnstartPhaseError::Played(names(phases)),
            EngineUnstartPhaseError::MatchesStarted(matches) => {
                UnstartPhaseError::MatchesStarted(self.numbers_of(matches))
            }
            EngineUnstartPhaseError::InUse(phases) => UnstartPhaseError::InUse(names(phases)),
            EngineUnstartPhaseError::StartsOtherwise(phases) => {
                UnstartPhaseError::StartsOtherwise(names(phases))
            }
            EngineUnstartPhaseError::Rejected(error) => {
                UnstartPhaseError::Rejected(rejection(error))
            }
        }
    }

    /// Every entrant's place in the competition, as things stand: by the latest started phase
    /// they are in, see [`Competition::ranking`](tournament_engine::Competition::ranking), the
    /// entrants of one ranking together. Final once every phase is finished.
    pub fn ranking(&self) -> CompetitionRanking {
        let competition = self.competition();
        let is_final = self.is_final();
        let ranking = competition.ranking();
        let medals = medals_by_place(&ranking);
        let mut rows: Vec<PlacedRow> = Vec::new();
        let mut last_ranking = None;
        for placed in ranking {
            let entrant = self.entrant_row(&placed.entrant);
            // the entrants of a ranking follow each other, being placed by their ranking; one
            // waiting for a phase has a row of their own
            if let Some(row) = rows.last_mut()
                && let Some(ranking) = placed.ranking
                && last_ranking == Some((placed.phase, ranking))
            {
                row.entrants.push(entrant);
                continue;
            }
            last_ranking = placed.ranking.map(|ranking| (placed.phase, ranking));
            rows.push(PlacedRow {
                place: placed.place,
                entrants: vec![entrant],
                phase: placed.phase,
                waiting: placed.ranking.is_none(),
                medal: last_ranking
                    .filter(|_| is_final)
                    .and_then(|ranking| medals.get(&ranking).copied()),
            });
        }
        let waiting = self
            .phases()
            .into_iter()
            .filter(|phase| rows.iter().any(|row| row.waiting && row.phase == phase.id))
            .filter_map(|phase| match self.start_phase_refusal(phase.id)? {
                refusal @ StartPhaseError::Waiting(_) => Some((phase.name, refusal.text())),
                _ => None,
            })
            .collect();
        CompetitionRanking {
            rows,
            is_final,
            waiting,
        }
    }

    /// Whether the [`ranking`](Self::ranking) is final, without working it out.
    pub(super) fn is_final(&self) -> bool {
        let competition = self.competition();
        competition.is_started()
            && competition
                .phases()
                .values()
                .all(|phase| phase.is_finished())
    }

    /// The places (unique ranks) in the parallel divisions of the phase `phase` that a cut of a
    /// source of another phase goes through, so that the comparison across the divisions decides
    /// who of them goes on. Empty for a phase of one division or of levels.
    pub(super) fn compared_places(&self, phase: PhaseId) -> BTreeSet<NonZeroU32> {
        let competition = self.competition();
        let Some(of) = competition.phase(&phase).filter(|of| side_by_side(of)) else {
            return BTreeSet::new();
        };
        // the phase taking a row by its place, not who a started one took: a correction since
        // moves entrants across the cut, not the cut
        let taker_of = |row: &PhaseStanding| {
            let takes = |source: &Source| {
                source.of() == SourceOf::Phase(phase) && source.takes(row.place())
            };
            competition
                .phases()
                .values()
                .find(|taker| !row.is_withdrawn() && taker.sources().iter().any(takes))
                .map(Phase::id)
        };
        let mut goes_to: BTreeMap<NonZeroU32, Option<PhaseId>> = BTreeMap::new();
        let mut compared = BTreeSet::new();
        for row in of.standings().iter() {
            let (place, to) = (row.in_division().unique_rank(), taker_of(row));
            if *goes_to.entry(place).or_insert(to) != to {
                compared.insert(place);
            }
        }
        compared
    }

    /// Where each row of the standings of the phase `phase` goes on to, or went on to once that
    /// phase started, see [`Competition::takers_of`](tournament_engine::Competition::takers_of):
    /// a function of the ranking of a row. It advances [`Compared`](Advancing::Compared) at one
    /// of the [`compared_places`](Self::compared_places), else [`ByPlace`](Advancing::ByPlace).
    pub(super) fn advancing(&self, phase: PhaseId) -> impl Fn(RankingId) -> Option<Advance> {
        let competition = self.competition();
        let compared = self.compared_places(phase);
        let mut advances: HashMap<RankingId, Advance> = HashMap::new();
        if let Some(of) = competition.phase(&phase) {
            let takers = competition.takers_of(&phase);
            for row in of.standings().iter() {
                let ranking = row.ranking().id();
                let Some(&to) = takers.get(&ranking) else {
                    continue;
                };
                let how = if compared.contains(&row.in_division().unique_rank()) {
                    Advancing::Compared
                } else {
                    Advancing::ByPlace
                };
                advances.insert(ranking, Advance { to, how });
            }
        }
        move |ranking| advances.get(&ranking).copied()
    }
}

/// What `phase`, not finished, has left to play.
fn open_in(phase: &Phase) -> Open {
    if !phase.is_started() {
        return Open::NotStarted;
    }
    if let [division] = phase.divisions() {
        let mut open: Vec<OpenMatch> = open_matches(division)
            .map(|r#match| OpenMatch {
                number: number(r#match),
                stage: stage(division, r#match.annotations()),
            })
            .collect();
        open.sort_by_key(|r#match| r#match.number);
        return match division.round_to_pair() {
            Some(round) if open.is_empty() => Open::Round(round),
            _ => Open::Matches(open),
        };
    }
    Open::Divisions {
        order: phase.plugins().draw().order(),
        open: phase
            .divisions()
            .iter()
            .enumerate()
            .filter_map(|(index, division)| {
                let left = match open_matches(division).count() {
                    0 => Left::Round(division.round_to_pair()?),
                    open => Left::Matches(open),
                };
                Some((index, left))
            })
            .collect(),
    }
}

/// The matches of `division` without a result.
fn open_matches(division: &Division) -> impl Iterator<Item = &Match> {
    division
        .data()
        .matches()
        .values()
        .filter(|r#match| !r#match.is_finished())
}

/// What the start of `phases`, just started, scheduled.
pub(super) fn scheduled<'a>(phases: impl IntoIterator<Item = &'a Phase>) -> Started {
    let mut started = Started {
        matches: 0,
        to_pair: false,
    };
    for division in phases.into_iter().flat_map(Phase::divisions) {
        started.matches += open_matches(division).count();
        started.to_pair |= division.round_to_pair().is_some();
    }
    started
}

/// The medal each ranking of `placed`, the places in the competition, wins should they be final:
/// the one rule for the ranking of the competition and the standings of its phases.
pub(super) fn medals_by_place(placed: &[Placed]) -> HashMap<(PhaseId, RankingId), Medal> {
    let place_of: HashMap<_, _> = placed
        .iter()
        .filter_map(|placed| Some(((placed.phase, placed.ranking?), placed.place)))
        .collect();
    // rows rather than entrants, a team being one
    let mut sharing: HashMap<NonZeroU32, usize> = HashMap::new();
    for place in place_of.values() {
        *sharing.entry(*place).or_default() += 1;
    }
    place_of
        .into_iter()
        .filter_map(|(ranking, place)| Some((ranking, Medal::of(place, sharing[&place])?)))
        .collect()
}

/// Whether the phase `phase` has started with several divisions side by side, e.g. groups, rather
/// than one or levels.
pub(super) fn side_by_side(phase: &Phase) -> bool {
    phase.divisions().len() > 1 && phase.plugins().draw().order() == DivisionOrder::Parallel
}

/// What the phase `number` with `name`, played in `format`, is called.
pub(crate) fn named(number: usize, name: Option<&str>, format: &dyn PhaseFormat) -> PhaseName {
    let id = plugin_factory::id_of(format);
    let entry = AnyAxis::of::<dyn PhaseFormat>().entry(id);
    PhaseName {
        number,
        name: name.map(str::to_owned),
        format: Plugin {
            id,
            label: entry.map_or(id, |entry| entry.label()),
            description: entry.and_then(|entry| entry.description()),
        },
    }
}
