//! Entrants joining a started competition late.

use std::num::NonZeroU32;

use tournament_engine::{
    AbsenceKind, AddEntrant, AddLateEntrant, AddPhase, ByeKind, CompetitionStateMachine,
    CompetitionStateMachineExt, CompetitionTransition, Division, Entrant, EntrantId, EntryMeta,
    Match, MatchResult, PhaseId, PhasePluginsBuilder, RankingId, ReportMatchResult, Score, Source,
    SourceOf, StartCompetition, StartPhase, WithdrawEntrant,
    plugins::{
        metrics_calculator::{
            WinsDrawsLossesCalculator,
            points::{Points, PointsCalculator},
        },
        phase_format::{MonsterDyp, SingleElimination},
        teams::RandomPairs,
    },
    transitions::{AddLateEntrantError, Change},
    undoable_state_machine::{LogEntry, LogEntryKind, SessionHistory, Transition, TransitionId},
    uuid::Uuid,
};
use vec1::vec1;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn phase_id() -> PhaseId {
    PhaseId::new(Uuid::from_u128(0x1a7e))
}

fn entrant(id: u128) -> EntrantId {
    EntrantId::new(Uuid::from_u128(id))
}

fn round(round: u32) -> NonZeroU32 {
    NonZeroU32::new(round).unwrap()
}

/// The entrant joining late in these tests.
fn late() -> EntrantId {
    entrant(99)
}

/// A Monster DYP drawn round by round, scoring the points.
fn swiss() -> PhasePluginsBuilder {
    PhasePluginsBuilder::new()
        .format(MonsterDyp::new(3).swiss())
        .add_metric(WinsDrawsLossesCalculator)
        .add_metric(PointsCalculator::new(Score::ONE, Score::new(0.5)))
}

/// A started competition of `entrants` entrants, registered in the order of their ids, playing
/// a phase of `plugins` fed by the registration.
fn started(entrants: u128, plugins: PhasePluginsBuilder) -> CompetitionStateMachine {
    let mut machine = CompetitionStateMachine::default();
    for id in 0..entrants {
        machine
            .apply_new(
                AddEntrant::new(Entrant::new(entrant(id))).into(),
                EntryMeta::default(),
            )
            .unwrap();
    }
    machine
        .apply_new(
            AddPhase::new(phase_id(), plugins.build().unwrap()).into(),
            EntryMeta::default(),
        )
        .unwrap();
    let order = (0..entrants).map(|id| vec1![entrant(id)]).collect();
    machine
        .apply_new(StartCompetition::new(order).into(), EntryMeta::default())
        .unwrap();
    machine
}

/// The entrant `late()` joining at the initial unique rank `position`, absent as `missed` from
/// the rounds paired before.
fn join(position: u32, missed: AbsenceKind) -> CompetitionTransition {
    AddLateEntrant::new(Entrant::new(late()), phase_id(), 0, round(position), missed).into()
}

fn division(machine: &CompetitionStateMachine) -> &Division {
    &machine.current().phases()[&phase_id()].divisions()[0]
}

/// The ranking of `of`.
fn ranking_of(machine: &CompetitionStateMachine, of: EntrantId) -> RankingId {
    division(machine)
        .data()
        .rankings()
        .values()
        .find(|ranking| ranking.entrants().contains(&of))
        .unwrap()
        .id()
}

/// The matches of `ranking` in `round`.
fn matches_of(machine: &CompetitionStateMachine, ranking: RankingId, round: u32) -> Vec<&Match> {
    division(machine)
        .data()
        .matches()
        .values()
        .filter(|m| m.round().get() == round && m.rankings().any(|r| *r == ranking))
        .collect()
}

/// Reports side A winning every open match but `leave` of them.
fn play(machine: &mut CompetitionStateMachine, leave: usize) {
    let open: Vec<_> = division(machine)
        .data()
        .matches()
        .values()
        .filter(|m| !m.is_finished())
        .map(Match::id)
        .collect();
    for id in &open[..open.len() - leave] {
        let report = ReportMatchResult::new(phase_id(), *id, MatchResult::AWins);
        machine
            .apply_new(report.into(), EntryMeta::default())
            .unwrap();
    }
}

#[track_caller]
fn refusal(machine: &CompetitionStateMachine, transition: CompetitionTransition) -> String {
    let error = transition
        .check_applicable(machine.current())
        .expect_err("the late entrant is refused");
    match error.downcast::<AddLateEntrantError>() {
        Ok(error) => format!("{error:?}"),
        Err(error) => panic!("refused for another reason: {error}"),
    }
}

#[test]
fn a_late_entrant_misses_the_rounds_paired_and_plays_the_next() {
    let mut machine = started(8, swiss());
    play(&mut machine, 1);

    machine
        .apply_new(join(1, AbsenceKind::HalfPointBye), EntryMeta::default())
        .unwrap();

    let late = ranking_of(&machine, late());
    let data = division(&machine).data();
    assert!(matches_of(&machine, late, 1).is_empty());
    let bye = data
        .byes()
        .values()
        .find(|bye| bye.ranking() == late)
        .unwrap();
    assert_eq!(
        (bye.round(), bye.kind()),
        (round(1), ByeKind::Absence(AbsenceKind::HalfPointBye))
    );
    let points = data.rankings()[&late].metric::<Points>().unwrap();
    assert_eq!(points.total(), Score::new(0.5));
    assert_eq!(data.missed().len(), 1);
    assert!(data.absences().is_empty());

    play(&mut machine, 0);
    assert_eq!(matches_of(&machine, late, 2).len(), 1);
}

#[test]
fn a_late_entrant_joining_between_rounds_misses_the_round_drawn() {
    let mut machine = started(8, swiss());
    play(&mut machine, 0);

    machine
        .apply_new(join(9, AbsenceKind::Absent), EntryMeta::default())
        .unwrap();

    let late = ranking_of(&machine, late());
    let missed = division(&machine).data().missed()[0];
    assert_eq!((missed.from(), missed.until()), (round(1), Some(round(2))));
    assert!(matches_of(&machine, late, 2).is_empty());
    play(&mut machine, 0);
    assert_eq!(matches_of(&machine, late, 3).len(), 1);
}

#[test]
fn a_late_entrant_moves_the_pairing_numbers_after_theirs_back() {
    let mut machine = started(8, swiss());

    machine
        .apply_new(join(3, AbsenceKind::Absent), EntryMeta::default())
        .unwrap();

    let order: Vec<_> = division(&machine)
        .data()
        .rankings()
        .values()
        .map(|ranking| (ranking.entrants()[0], ranking.initial_unique_rank().get()))
        .collect();
    let expected: Vec<_> = [0, 1, 99, 2, 3, 4, 5, 6, 7]
        .into_iter()
        .map(entrant)
        .zip(1..)
        .collect();
    assert_eq!(order, expected);
}

#[test]
fn a_late_entrant_has_the_last_lot_and_no_place_of_the_registration() {
    let mut machine = started(8, swiss());

    machine
        .apply_new(join(1, AbsenceKind::Absent), EntryMeta::default())
        .unwrap();

    let competition = machine.current();
    assert_eq!(competition.lot(&late()), Some(round(9)));
    assert!(!competition.registration().contains(&late()));
    let placed = competition
        .ranking()
        .into_iter()
        .find(|placed| placed.entrant == late())
        .unwrap();
    assert_eq!(placed.phase, phase_id());
}

#[test]
fn a_late_entrant_withdraws_as_any_other() {
    let mut machine = started(8, swiss());
    machine
        .apply_new(join(9, AbsenceKind::Absent), EntryMeta::default())
        .unwrap();
    play(&mut machine, 0);

    machine
        .apply_new(WithdrawEntrant::new(late()).into(), EntryMeta::default())
        .unwrap();

    let late = ranking_of(&machine, late());
    assert!(division(&machine).data().is_withdrawn(late));
    assert!(matches_of(&machine, late, 2)[0].is_finished());
}

#[test]
fn a_late_entrant_who_played_is_not_taken_back() {
    let mut machine = started(8, swiss());
    let mut history = SessionHistory::new();
    let joined = history
        .apply_new(
            &mut machine,
            join(1, AbsenceKind::Absent),
            EntryMeta::default(),
        )
        .unwrap();
    play(&mut machine, 0);
    play(&mut machine, 0);

    let conflicts = machine.conflicts_of(Change::Undo(joined)).unwrap();

    assert!(!conflicts.is_empty());
}

#[test]
fn a_late_entrant_taken_back_gives_the_pairing_numbers_back() {
    let mut machine = started(8, swiss());
    let mut history = SessionHistory::new();
    let joined = history
        .apply_new(
            &mut machine,
            join(1, AbsenceKind::Absent),
            EntryMeta::default(),
        )
        .unwrap();

    let undo = LogEntry::new(
        TransitionId::new(),
        LogEntryKind::Undo(joined),
        EntryMeta::default(),
    );
    history.apply(&mut machine, undo).unwrap();

    let competition = machine.current();
    assert!(!competition.entrants().contains_key(&late()));
    assert_eq!(competition.lots().len(), 8);
    let first = division(&machine)
        .data()
        .rankings()
        .values()
        .next()
        .unwrap();
    assert_eq!(
        (first.entrants()[0], first.initial_unique_rank()),
        (entrant(0), round(1))
    );
}

#[test]
fn a_late_entrant_needs_a_phase_pairing_round_by_round() {
    let drawn = started(8, PhasePluginsBuilder::new().format(MonsterDyp::new(3)));
    let knockout = started(
        8,
        PhasePluginsBuilder::new().format(SingleElimination::new()),
    );
    let round_robin = started(4, PhasePluginsBuilder::new());

    for machine in [drawn, knockout, round_robin] {
        assert_eq!(refusal(&machine, join(1, AbsenceKind::Absent)), "NotTaken");
    }
}

#[test]
fn a_late_entrant_needs_a_phase_ranking_single_entrants() {
    let machine = started(8, PhasePluginsBuilder::new().teams(RandomPairs));

    assert_eq!(refusal(&machine, join(1, AbsenceKind::Absent)), "Teams");
}

#[test]
fn a_late_entrant_needs_a_started_competition() {
    let mut machine = CompetitionStateMachine::default();
    machine
        .apply_new(
            AddPhase::new(phase_id(), swiss().build().unwrap()).into(),
            EntryMeta::default(),
        )
        .unwrap();

    assert_eq!(
        refusal(&machine, join(1, AbsenceKind::Absent)),
        "NotStarted"
    );
}

#[test]
fn a_late_entrant_is_refused_what_does_not_fit() {
    let machine = started(8, swiss());
    let other = |entrant: EntrantId, division: usize, position: u32| {
        AddLateEntrant::new(
            Entrant::new(entrant),
            phase_id(),
            division,
            round(position),
            AbsenceKind::Absent,
        )
        .into()
    };

    assert_eq!(
        refusal(&machine, other(entrant(0), 0, 1)),
        "AlreadyAttending"
    );
    assert_eq!(refusal(&machine, other(late(), 1, 1)), "NoSuchDivision");
    assert_eq!(
        refusal(&machine, other(late(), 0, 10)),
        "NoSuchPosition(10)"
    );
}

#[test]
fn a_late_entrant_joins_no_finished_phase() {
    let mut machine = started(4, swiss());
    for _ in 0..3 {
        play(&mut machine, 0);
    }
    assert!(machine.current().phases()[&phase_id()].is_finished());

    assert_eq!(
        refusal(&machine, join(1, AbsenceKind::Absent)),
        "PhaseFinished"
    );
}

#[test]
fn a_late_entrant_joins_a_running_phase_of_the_registration() {
    let mut machine = started(4, swiss());
    let next = PhaseId::new(Uuid::from_u128(0x2e));
    let sources = vec1![Source::new(SourceOf::Phase(phase_id()), round(1), None)];
    machine
        .apply_new(
            AddPhase::new(next, swiss().build().unwrap())
                .with_sources(sources)
                .into(),
            EntryMeta::default(),
        )
        .unwrap();
    let join_next = || -> CompetitionTransition {
        AddLateEntrant::new(Entrant::new(late()), next, 0, round(1), AbsenceKind::Absent).into()
    };
    assert_eq!(refusal(&machine, join_next()), "PhaseNotStarted");

    for _ in 0..3 {
        play(&mut machine, 0);
    }
    machine
        .apply_new(StartPhase::new(next).into(), EntryMeta::default())
        .unwrap();

    assert_eq!(refusal(&machine, join_next()), "NotOfRegistration");
}
