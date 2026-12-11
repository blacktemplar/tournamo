//! The Dutch system played through the log: withdrawals, late entrants, corrections and undoing.

use std::{collections::HashSet, num::NonZeroU32};

use tournament_engine::{
    AbsenceKind, AddEntrant, AddLateEntrant, AddPhase, ByeKind, CompetitionStateMachine,
    CompetitionStateMachineExt, CorrectMatchResult, Division, Entrant, EntrantId, EntryMeta, Match,
    MatchId, MatchResult, PairRound, PhaseId, PhasePluginsBuilder, RankingId, ReportMatchResult,
    Score, StartCompetition, WithdrawEntrant,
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

/// The plugins of a Swiss of `rounds` rounds by colours, the top player white in round 1.
fn swiss(rounds: u32) -> PhasePluginsBuilder {
    PhasePluginsBuilder::new()
        .format(Dutch::new(rounds, Some(true)))
        .sides_have_roles(true)
        .add_ranking(MorePoints)
        .add_metric(WinsDrawsLossesCalculator)
        .add_metric(PointsCalculator::new(Score::ONE, Score::new(0.5)))
        .add_metric(PointsByRoundCalculator)
}

/// A competition of `plugins` started among `entrants` entrants, ordered by their ids, its first
/// round paired.
fn started(plugins: PhasePluginsBuilder, entrants: u128) -> CompetitionStateMachine {
    let mut machine = CompetitionStateMachine::default();
    for id in 0..entrants {
        machine
            .apply_new(
                AddEntrant::new(Entrant::new(entrant(id))).into(),
                EntryMeta::default(),
            )
            .unwrap();
    }
    let plugins = plugins.build().unwrap();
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
    pair(&mut machine);
    machine
}

/// Pairs the round the division pairs next, if there is one.
fn pair(machine: &mut CompetitionStateMachine) {
    if let Some(round) = division(machine).round_to_pair() {
        machine
            .apply_new(
                PairRound::new(phase_id(), 0, round).into(),
                EntryMeta::default(),
            )
            .unwrap();
    }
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

/// Reports side A winning every open match, then pairs the next round.
fn play_round(machine: &mut CompetitionStateMachine) {
    for id in open_matches(machine) {
        report(machine, id);
    }
    pair(machine);
}

#[test]
fn a_withdrawn_player_is_not_paired_again() {
    let mut machine = started(swiss(3), 8);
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
    let mut machine = started(swiss(3), 7);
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
    let mut machine = started(swiss(3), 8);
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
    let mut machine = started(swiss(3), 8);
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
    // by colours, and for a sport without them
    for plugins in [swiss(7), swiss(7).sides_have_roles(false)] {
        played_without_rematches(plugins);
    }
}

/// Plays all 7 rounds of `plugins` among 31 entrants and checks that nobody met twice.
fn played_without_rematches(plugins: PhasePluginsBuilder) {
    let mut machine = started(plugins, 31);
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

/// The sides of every match of all 7 rounds of `plugins` among 31 entrants, in the order they
/// were paired.
fn paired_all(plugins: PhasePluginsBuilder) -> Vec<(RankingId, RankingId)> {
    let mut machine = started(plugins, 31);
    for _ in 0..7 {
        play_round(&mut machine);
    }
    division(&machine)
        .data()
        .matches()
        .values()
        .map(|m| (m.team_a()[0], m.team_b()[0]))
        .collect()
}

#[test]
fn colours_count_as_the_roles_of_the_sides_say_unless_the_format_says_otherwise() {
    let by_colours = paired_all(swiss(7));
    let without = paired_all(swiss(7).sides_have_roles(false));
    assert_ne!(by_colours, without);

    let dutch = Dutch::new(7, Some(true));
    assert_eq!(
        paired_all(swiss(7).format(dutch.clone().by_colours(false))),
        without
    );
    assert_eq!(
        paired_all(
            swiss(7)
                .sides_have_roles(false)
                .format(dutch.by_colours(true))
        ),
        by_colours
    );
}
