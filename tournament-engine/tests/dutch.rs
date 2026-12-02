//! The Dutch system played through the log: withdrawals, late entrants, corrections and undoing.

use std::{collections::HashSet, num::NonZeroU32};

use tournament_engine::{
    AbsenceKind, AddEntrant, AddLateEntrant, AddPhase, ByeKind, CompetitionStateMachine,
    CompetitionStateMachineExt, CorrectMatchResult, Division, Entrant, EntrantId, EntryMeta, Match,
    MatchId, MatchResult, PhaseId, PhasePluginsBuilder, RankingId, ReportMatchResult, Score,
    StartCompetition, WithdrawEntrant,
    plugins::{
        metrics_calculator::{
            MorePoints, PointsByRoundCalculator, WinsDrawsLossesCalculator,
            points::PointsCalculator,
        },
        phase_format::Dutch,
    },
    transitions::UndoMatchResultError,
    undoable_state_machine::SessionHistory,
    uuid::Uuid,
};
use vec1::vec1;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn phase_id() -> PhaseId {
    PhaseId::new(Uuid::from_u128(0xd07c))
}

fn entrant(id: u128) -> EntrantId {
    EntrantId::new(Uuid::from_u128(id))
}

/// A started Swiss of `format` among `entrants` entrants, ordered by their ids.
fn started(format: Dutch, entrants: u128) -> CompetitionStateMachine {
    let mut machine = CompetitionStateMachine::default();
    for id in 0..entrants {
        machine
            .apply_new(
                AddEntrant::new(Entrant::new(entrant(id))).into(),
                EntryMeta::default(),
            )
            .unwrap();
    }
    let plugins = PhasePluginsBuilder::new()
        .format(format)
        .add_ranking(MorePoints)
        .add_metric(WinsDrawsLossesCalculator)
        .add_metric(PointsCalculator::new(Score::ONE, Score::new(0.5)))
        .add_metric(PointsByRoundCalculator)
        .build()
        .unwrap();
    machine
        .apply_new(
            AddPhase::new(phase_id(), plugins).into(),
            EntryMeta::default(),
        )
        .unwrap();
    let order = (0..entrants).map(|id| vec1![entrant(id)]).collect();
    machine
        .apply_new(StartCompetition::new(order).into(), EntryMeta::default())
        .unwrap();
    machine
}

fn division(machine: &CompetitionStateMachine) -> &Division {
    &machine.current().phases()[&phase_id()].divisions()[0]
}

fn ranking_of(machine: &CompetitionStateMachine, of: EntrantId) -> RankingId {
    division(machine)
        .data()
        .rankings()
        .values()
        .find(|ranking| ranking.entrants().contains(&of))
        .unwrap()
        .id()
}

/// The rankings paired in `round`: with a match or the pairing-allocated bye.
fn paired_in(machine: &CompetitionStateMachine, round: u32) -> HashSet<RankingId> {
    let data = division(machine).data();
    let matches = data.matches().values().filter(|m| m.round().get() == round);
    let byes = data
        .byes()
        .values()
        .filter(|bye| bye.round().get() == round && bye.kind() == ByeKind::Allocated);
    matches
        .flat_map(|m| m.rankings().copied().collect::<Vec<_>>())
        .chain(byes.map(|bye| bye.ranking()))
        .collect()
}

fn open_matches(machine: &CompetitionStateMachine) -> Vec<MatchId> {
    division(machine)
        .data()
        .matches()
        .values()
        .filter(|m| !m.is_finished())
        .map(Match::id)
        .collect()
}

fn report(machine: &mut CompetitionStateMachine, id: MatchId) {
    let report = ReportMatchResult::new(phase_id(), id, MatchResult::AWins);
    machine
        .apply_new(report.into(), EntryMeta::default())
        .unwrap();
}

/// Reports side A winning every open match, which pairs the next round.
fn play_round(machine: &mut CompetitionStateMachine) {
    for id in open_matches(machine) {
        report(machine, id);
    }
}

#[test]
fn a_withdrawn_player_is_not_paired_again() {
    let mut machine = started(Dutch::new(3, Some(true)), 8);
    let withdrawn = ranking_of(&machine, entrant(3));
    play_round(&mut machine);
    assert!(paired_in(&machine, 2).contains(&withdrawn));
    machine
        .apply_new(
            WithdrawEntrant::new(entrant(3)).into(),
            EntryMeta::default(),
        )
        .unwrap();

    play_round(&mut machine);

    let third = paired_in(&machine, 3);
    assert_eq!(third.len(), 7);
    assert!(!third.contains(&withdrawn));
}

#[test]
fn a_late_entrant_is_paired_from_the_next_round_paired() {
    let mut machine = started(Dutch::new(3, Some(true)), 7);
    machine
        .apply_new(
            AddLateEntrant::new(
                Entrant::new(entrant(99)),
                phase_id(),
                Some(NonZeroU32::new(8).unwrap()),
                AbsenceKind::ZeroPointBye,
            )
            .into(),
            EntryMeta::default(),
        )
        .unwrap();
    let late = ranking_of(&machine, entrant(99));
    assert!(!paired_in(&machine, 1).contains(&late));

    play_round(&mut machine);

    let second = paired_in(&machine, 2);
    assert_eq!(second.len(), 8);
    assert!(second.contains(&late));
}

#[test]
fn a_correction_keeps_the_rounds_paired_after_it() {
    let mut machine = started(Dutch::new(3, Some(true)), 8);
    let first = open_matches(&machine)[0];
    play_round(&mut machine);
    let second_round = open_matches(&machine);

    let correction = ReportMatchResult::new(phase_id(), first, MatchResult::BWins);
    machine
        .apply_new(
            CorrectMatchResult::new(correction).into(),
            EntryMeta::default(),
        )
        .unwrap();

    let data = division(&machine).data();
    assert_eq!(data.matches()[&first].result(), Some(MatchResult::BWins));
    assert_eq!(open_matches(&machine), second_round);
}

#[test]
fn a_result_is_not_undone_once_the_round_after_it_has_results() {
    let mut machine = started(Dutch::new(3, Some(true)), 8);
    let first = open_matches(&machine)[0];
    play_round(&mut machine);
    let next = open_matches(&machine)[0];
    report(&mut machine, next);

    let undone = machine.undo_match_result(
        &mut SessionHistory::new(),
        phase_id(),
        first,
        EntryMeta::default(),
    );

    assert!(matches!(undone, Err(UndoMatchResultError::Rejected(_))));
}

#[test]
fn a_whole_tournament_pairs_nobody_twice_against_the_same_opponent() {
    for format in [
        Dutch::new(7, Some(true)),
        Dutch::new(7, Some(true)).without_colours(),
    ] {
        played_without_rematches(format);
    }
}

/// Plays all 7 rounds of `format` among 31 entrants and checks that nobody met twice.
fn played_without_rematches(format: Dutch) {
    let mut machine = started(format, 31);
    for _ in 0..7 {
        play_round(&mut machine);
    }

    let data = division(&machine).data();
    assert_eq!(data.matches().len(), 7 * 15);
    let pairs: HashSet<_> = data
        .matches()
        .values()
        .flat_map(|m| {
            [
                (m.team_a()[0], m.team_b()[0]),
                (m.team_b()[0], m.team_a()[0]),
            ]
        })
        .collect();
    assert_eq!(pairs.len(), 2 * 7 * 15);
    let byes: HashSet<_> = data.byes().values().map(|bye| bye.ranking()).collect();
    assert_eq!(byes.len(), 7);
}
