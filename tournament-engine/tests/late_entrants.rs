//! Entrants joining a started competition late.

use std::num::NonZeroU32;

use tournament_engine::{
    AbsenceKind, AddEntrant, AddLateEntrant, AddPhase, ByeKind, CompetitionStateMachine,
    CompetitionStateMachineExt, CompetitionTransition, Division, Entrant, EntrantId, EntryMeta,
    Match, MatchResult, PairRound, PhaseId, PhasePluginsBuilder, RankingId, ReportMatchResult,
    Score, Source, SourceOf, StartCompetition, StartPhase, WithdrawEntrant,
    plugins::{
        draw::{Blocks, Draw, Random, Snake},
        metrics_calculator::{
            WinsDrawsLossesCalculator,
            points::{Points, PointsCalculator},
        },
        phase_format::{MonsterDyp, RandomRounds, SingleElimination},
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
/// a phase of `plugins` fed by the registration, its first round paired where it pairs when
/// asked.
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
    pair(&mut machine);
    machine
}

/// Pairs the round each division of the phase pairs next, if any.
fn pair(machine: &mut CompetitionStateMachine) {
    let rounds: Vec<_> = machine.current().phases()[&phase_id()]
        .divisions()
        .iter()
        .enumerate()
        .filter_map(|(index, division)| Some((index, division.round_to_pair()?)))
        .collect();
    for (division, round) in rounds {
        machine
            .apply_new(
                PairRound::new(phase_id(), division, round).into(),
                EntryMeta::default(),
            )
            .unwrap();
    }
}

/// The entrant `late()` joining, rated as the entrant at `place` in the registration, absent as
/// `missed` from the rounds paired before where the format leaves them out.
fn join(place: u32, missed: AbsenceKind) -> CompetitionTransition {
    AddLateEntrant::new(Entrant::new(late()), phase_id(), Some(round(place)), missed).into()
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

/// Reports side A winning every open match but `leave` of them, then pairs the next round where
/// one is to pair.
fn play(machine: &mut CompetitionStateMachine, leave: usize) {
    report_all(machine, leave);
    pair(machine);
}

/// Reports side A winning every open match but `leave` of them.
fn report_all(machine: &mut CompetitionStateMachine, leave: usize) {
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
fn a_late_entrant_joining_before_a_round_is_drawn_plays_it() {
    let mut machine = started(8, swiss());
    report_all(&mut machine, 0);

    machine
        .apply_new(join(9, AbsenceKind::Absent), EntryMeta::default())
        .unwrap();
    pair(&mut machine);

    let late = ranking_of(&machine, late());
    let missed = division(&machine).data().missed()[0];
    assert_eq!((missed.from(), missed.until()), (round(1), Some(round(1))));
    assert_eq!(matches_of(&machine, late, 2).len(), 1);
}

#[test]
fn a_late_entrant_joining_after_a_round_is_drawn_misses_it() {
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

    let conflicts = machine.effects_of(Change::Undo(joined)).unwrap().conflicts;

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
fn a_late_entrant_needs_a_phase_taking_them() {
    let drawn = started(8, PhasePluginsBuilder::new().format(MonsterDyp::new(3)));
    let knockout = started(
        8,
        PhasePluginsBuilder::new().format(SingleElimination::new()),
    );

    for machine in [drawn, knockout] {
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
fn a_late_entrant_is_no_entrant_attending() {
    let machine = started(8, swiss());
    let again = AddLateEntrant::new(
        Entrant::new(entrant(0)),
        phase_id(),
        None,
        AbsenceKind::Absent,
    );

    assert_eq!(refusal(&machine, again.into()), "AlreadyAttending");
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
        AddLateEntrant::new(Entrant::new(late()), next, None, AbsenceKind::Absent).into()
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

/// The division of `machine` holding `of`, by index.
fn division_of(machine: &CompetitionStateMachine, of: EntrantId) -> usize {
    machine.current().phases()[&phase_id()]
        .divisions()
        .iter()
        .position(|division| {
            division
                .data()
                .rankings()
                .values()
                .any(|ranking| ranking.entrants().contains(&of))
        })
        .unwrap()
}

/// Groups of 8 dealt by `draw` to two divisions.
fn groups(draw: impl Draw + 'static) -> PhasePluginsBuilder {
    PhasePluginsBuilder::new().divisions(2).draw(draw)
}

#[test]
fn a_late_entrant_goes_where_the_snake_deals_next() {
    let mut machine = started(8, groups(Snake));

    machine
        .apply_new(join(9, AbsenceKind::Absent), EntryMeta::default())
        .unwrap();
    let second = AddLateEntrant::new(
        Entrant::new(entrant(98)),
        phase_id(),
        None,
        AbsenceKind::Absent,
    );
    machine
        .apply_new(second.into(), EntryMeta::default())
        .unwrap();

    // dealt A B B A A B B A, then A, B
    assert_eq!(division_of(&machine, late()), 0);
    assert_eq!(division_of(&machine, entrant(98)), 1);
}

#[test]
fn a_late_entrant_goes_to_a_smallest_group_by_lot() {
    let mut machine = started(9, groups(Random));
    let smaller = (0..2)
        .min_by_key(|index| {
            machine.current().phases()[&phase_id()].divisions()[*index]
                .data()
                .rankings()
                .len()
        })
        .unwrap();

    machine
        .apply_new(join(1, AbsenceKind::Absent), EntryMeta::default())
        .unwrap();

    assert_eq!(division_of(&machine, late()), smaller);
}

#[test]
fn a_late_entrant_goes_to_the_level_of_their_rating() {
    let in_level = |place: Option<u32>| {
        let mut machine = started(8, groups(Blocks));
        let joining = AddLateEntrant::new(
            Entrant::new(late()),
            phase_id(),
            place.map(round),
            AbsenceKind::Absent,
        );
        machine
            .apply_new(joining.into(), EntryMeta::default())
            .unwrap();
        division_of(&machine, late())
    };

    assert_eq!(in_level(Some(4)), 0, "rated above the fourth");
    assert_eq!(in_level(Some(5)), 1, "rated below the fourth");
    assert_eq!(in_level(None), 1, "without a rating");
}

/// A round robin of `entrants`, a bye scoring a point.
fn round_robin() -> PhasePluginsBuilder {
    PhasePluginsBuilder::new()
        .add_metric(WinsDrawsLossesCalculator)
        .add_metric(PointsCalculator::new(Score::ONE, Score::ONE))
}

#[test]
fn a_late_entrant_plays_everyone_of_a_group() {
    let mut machine = started(4, round_robin());
    play(&mut machine, 4);

    machine
        .apply_new(join(1, AbsenceKind::Absent), EntryMeta::default())
        .unwrap();

    let data = division(&machine).data();
    let late = ranking_of(&machine, late());
    let opponents: Vec<_> = data
        .matches()
        .values()
        .filter(|m| m.rankings().any(|r| *r == late))
        .flat_map(|m| m.rankings().copied().filter(|r| *r != late))
        .collect();
    assert_eq!(opponents.len(), 4);
    assert!(data.missed().is_empty());
    let rounds = data.matches().values().map(|m| m.round().get()).max();
    assert_eq!(rounds, Some(5), "five rankings play five rounds");
}

#[test]
fn a_bye_counted_and_filled_by_a_late_entrant_counts_no_more() {
    let mut machine = started(5, round_robin());
    let data = division(&machine).data();
    let bye = data
        .byes()
        .values()
        .find(|bye| bye.round() == round(1))
        .unwrap();
    let (resting, counted) = (bye.ranking(), bye.is_reached());
    assert!(counted);

    machine
        .apply_new(join(1, AbsenceKind::Absent), EntryMeta::default())
        .unwrap();

    let data = division(&machine).data();
    let points = data.rankings()[&resting].metric::<Points>().unwrap();
    assert_eq!(points.total(), Score::ZERO);
    let late = ranking_of(&machine, late());
    let first = matches_of(&machine, late, 1);
    assert!(first[0].rankings().any(|r| *r == resting));
    assert!(!first[0].is_catch_up());
}

#[test]
fn a_late_entrant_catches_up_in_rounds_under_way() {
    let mut machine = started(6, round_robin());
    play(&mut machine, 15 - 3 * 2 - 1);

    machine
        .apply_new(join(1, AbsenceKind::Absent), EntryMeta::default())
        .unwrap();

    let late = ranking_of(&machine, late());
    let catch_ups: Vec<_> = division(&machine)
        .data()
        .matches()
        .values()
        .filter(|m| m.is_catch_up())
        .collect();
    assert!(!catch_ups.is_empty());
    assert!(catch_ups.iter().all(|m| m.rankings().any(|r| *r == late)));
    assert!(catch_ups.iter().all(|m| m.round() <= round(3)));
}

#[test]
fn a_late_entrant_misses_the_rounds_of_random_rounds_under_way() {
    let mut machine = started(6, round_robin().format(RandomRounds::new(3)));
    play(&mut machine, 6);

    machine
        .apply_new(join(1, AbsenceKind::Absent), EntryMeta::default())
        .unwrap();

    let data = division(&machine).data();
    let late = ranking_of(&machine, late());
    let missed = data.missed();
    assert_eq!(missed.len(), 1);
    assert_eq!(
        (missed[0].from(), missed[0].until()),
        (round(1), Some(round(2)))
    );
    for under_way in [1, 2] {
        assert!(matches_of(&machine, late, under_way).is_empty());
        let bye = data
            .byes()
            .values()
            .find(|bye| bye.ranking() == late && bye.round() == round(under_way));
        assert_eq!(
            bye.map(|bye| bye.kind()),
            Some(ByeKind::Absence(AbsenceKind::Absent))
        );
    }
    assert_eq!(matches_of(&machine, late, 3).len(), 1);
    assert_eq!(
        data.matches().values().map(|m| m.round().get()).max(),
        Some(3)
    );
}

#[test]
fn a_late_entrant_plays_the_byes_of_random_rounds() {
    let mut machine = started(7, round_robin().format(RandomRounds::new(3)));
    play(&mut machine, 6);

    machine
        .apply_new(join(1, AbsenceKind::Absent), EntryMeta::default())
        .unwrap();

    let data = division(&machine).data();
    let late = ranking_of(&machine, late());
    assert!(data.missed().is_empty());
    assert!(data.byes().is_empty(), "eight rankings have no byes");
    for round in 1..=3 {
        assert_eq!(matches_of(&machine, late, round).len(), 1);
    }
}
