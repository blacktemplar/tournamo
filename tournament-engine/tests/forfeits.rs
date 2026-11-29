//! Matches decided without being played: forfeits by one side or by both.

use std::num::NonZeroU32;

use itertools::Itertools;
use serde::{Deserialize, Serialize};
use tournament_engine::{
    AddEntrant, AddPhase, Competition, CompetitionStateMachine, CompetitionTransition, Decision,
    DivisionView, Entrant, EntrantId, EntryMeta, FieldKey, Match, MatchId, MatchResult, NewMatch,
    PhaseId, PhasePluginsBuilder, ReportMatchResult, ResultReason, StartCompetition,
    plugin_factory::{Plugin, register},
    plugins::{
        match_format::Misfit,
        metrics_calculator::{
            LaterElimination, RoundOfEliminationCalculator, WinsDrawsLosses,
            WinsDrawsLossesCalculator,
        },
        phase_format::{DoubleElimination, PhaseFormat, Schedule},
    },
    transitions::ReportMatchResultError,
    undoable_state_machine::{SessionHistory, Transition},
    uuid::Uuid,
};
use vec1::vec1;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use crate::common::games;

mod common;

/// Pairs the entrants once, two by two, saying nothing of double forfeits.
#[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
#[plugin(id = "forfeits_test::one_round", label = "one round")]
struct OneRound;

#[register]
impl PhaseFormat for OneRound {
    fn create_new_matches(&mut self, phase: &DivisionView<'_>) -> Schedule {
        if !phase.data().matches().is_empty() {
            return Schedule::default();
        }
        phase
            .data()
            .rankings()
            .keys()
            .tuples()
            .map(|(a, b)| NewMatch::new(vec1![*a], vec1![*b], NonZeroU32::MIN))
            .collect_vec()
            .into()
    }
}

fn phase_id() -> PhaseId {
    PhaseId::new(Uuid::from_u128(0xf0f))
}

/// A started competition of two entrants playing `plugins`, and its one open match.
fn started(plugins: PhasePluginsBuilder) -> (CompetitionStateMachine, MatchId) {
    let machine = started_with(2, plugins);
    let open = open_matches(&machine)[0];
    (machine, open)
}

/// A started competition of `entrants` entrants playing `plugins`.
fn started_with(entrants: u128, plugins: PhasePluginsBuilder) -> CompetitionStateMachine {
    let mut machine = CompetitionStateMachine::default();
    for entrant in 0..entrants {
        let entrant = Entrant::new(EntrantId::new(Uuid::from_u128(entrant)));
        machine
            .apply_new(AddEntrant::new(entrant).into(), EntryMeta::default())
            .unwrap();
    }
    machine
        .apply_new(
            AddPhase::new(phase_id(), plugins.build().unwrap()).into(),
            EntryMeta::default(),
        )
        .unwrap();
    machine
        .apply_new(StartCompetition::default().into(), EntryMeta::default())
        .unwrap();
    machine
}

/// The open matches of the phase, in the order they were scheduled in.
fn open_matches(machine: &CompetitionStateMachine) -> Vec<MatchId> {
    machine.current().phases()[&phase_id()].divisions()[0]
        .data()
        .matches()
        .values()
        .filter(|r#match| !r#match.is_finished())
        .map(Match::id)
        .collect()
}

/// The report of `result` for the first open match of the phase.
fn first_open(machine: &CompetitionStateMachine, result: MatchResult) -> CompetitionTransition {
    ReportMatchResult::new(phase_id(), open_matches(machine)[0], result).into()
}

/// Reports side A as the winner of every open match, until none is left.
fn play_out(machine: &mut CompetitionStateMachine) {
    while !open_matches(machine).is_empty() {
        let report = first_open(machine, MatchResult::AWins);
        machine.apply_new(report, EntryMeta::default()).unwrap();
    }
}

/// The competition as it is saved.
fn saved(machine: &CompetitionStateMachine) -> serde_json::Value {
    serde_json::to_value(machine.current()).unwrap()
}

/// Why `report` is refused.
#[track_caller]
fn refusal(machine: &CompetitionStateMachine, report: ReportMatchResult) -> ReportMatchResultError {
    let error = CompetitionTransition::from(report)
        .check_applicable(machine.current())
        .expect_err("the report is refused");
    match error.downcast::<ReportMatchResultError>() {
        Ok(error) => *error,
        Err(error) => panic!("refused for another reason: {error}"),
    }
}

/// A format has to say that it takes a match lost by both sides, since it may need a winner.
#[test]
fn a_double_forfeit_is_refused_by_a_format_not_accepting_one() {
    let (machine, open) = started(PhasePluginsBuilder::new().format(OneRound));

    let refused = refusal(
        &machine,
        ReportMatchResult::new(phase_id(), open, MatchResult::DoubleForfeit),
    );

    assert!(matches!(
        refused,
        ReportMatchResultError::DoubleForfeitNotAllowed
    ));
}

/// Both sides of a double forfeit lose a match not played.
#[test]
fn a_double_forfeit_is_lost_by_both_sides() {
    let (mut machine, open) =
        started(PhasePluginsBuilder::new().add_metric(WinsDrawsLossesCalculator));

    machine
        .apply_new(
            ReportMatchResult::new(phase_id(), open, MatchResult::DoubleForfeit).into(),
            EntryMeta::default(),
        )
        .unwrap();

    let data = machine.current().phases()[&phase_id()].divisions()[0].data();
    assert!(!data.matches()[&open].was_played());
    for ranking in data.rankings().values() {
        let record = ranking.metric::<WinsDrawsLosses>().unwrap();
        assert_eq!((record.wins, record.draws, record.losses), (0, 0, 1));
    }
}

/// A double forfeit is one already, so it takes no reason, and like any forfeit no values.
#[test]
fn a_double_forfeit_takes_neither_a_reason_nor_values() {
    let (machine, open) = games::competition_entering_games();
    let double_forfeit = |decision| ReportMatchResult::new(games::phase_id(), open, decision);

    let with_reason = refusal(
        &machine,
        double_forfeit(
            Decision::new(MatchResult::DoubleForfeit).with_reason(ResultReason::FORFEIT),
        ),
    );
    let with_values = refusal(
        &machine,
        double_forfeit(Decision::new(MatchResult::DoubleForfeit))
            .with_value(FieldKey::new("games"), games::count(0, 0)),
    );

    assert!(matches!(
        with_reason,
        ReportMatchResultError::Misfit(Misfit::UnknownReason(_))
    ));
    assert!(matches!(
        with_values,
        ReportMatchResultError::Misfit(Misfit::ValuesOfForfeit)
    ));
}

/// A double elimination of four, with a reset of the grand final.
fn double_elimination() -> CompetitionStateMachine {
    started_with(
        4,
        PhasePluginsBuilder::new()
            .format(DoubleElimination::new().with_grand_final_reset())
            .add_ranking(LaterElimination)
            .add_metric(RoundOfEliminationCalculator),
    )
}

/// What a double forfeit leaves in a bracket, a side dropping into the loser bracket later or a
/// grand final that knocks out its loser, is saved with the competition and replayed by its log,
/// through any format, and plays on the same from there.
#[test]
fn a_bracket_after_a_double_forfeit_round_trips() {
    let after_the_first_round = [MatchResult::DoubleForfeit];
    let after_the_final_of_the_winners = [
        MatchResult::AWins,
        MatchResult::AWins,
        MatchResult::DoubleForfeit,
    ];
    for (results, left) in [
        (&after_the_first_round[..], r#""Forfeited""#),
        (&after_the_final_of_the_winners, r#""decisive":true"#),
    ] {
        let mut machine = double_elimination();
        for result in results {
            let report = first_open(&machine, *result);
            machine.apply_new(report, EntryMeta::default()).unwrap();
        }
        assert!(saved(&machine).to_string().contains(left), "{left}");

        let json: Competition = serde_json::from_value(saved(&machine)).unwrap();
        let bytes = postcard::to_stdvec(machine.current()).unwrap();
        let binary: Competition = postcard::from_bytes(&bytes).unwrap();
        for competition in [json, binary] {
            assert_eq!(serde_json::to_value(&competition).unwrap(), saved(&machine));
        }
        let mut replayed: CompetitionStateMachine =
            serde_json::from_str(&serde_json::to_string(&machine).unwrap()).unwrap();
        assert_eq!(saved(&replayed), saved(&machine));
        play_out(&mut machine);
        play_out(&mut replayed);
        assert_eq!(saved(&replayed), saved(&machine));
    }
}

/// A double forfeit is undone and redone like any result, its coin flip falling the same way.
#[test]
fn a_double_forfeit_is_undone_and_redone() {
    let mut machine = double_elimination();
    let mut history = SessionHistory::new();
    let before = saved(&machine);
    let report = first_open(&machine, MatchResult::DoubleForfeit);
    history
        .apply_new(&mut machine, report, EntryMeta::default())
        .unwrap();
    let forfeited = saved(&machine);

    history
        .undo_last(&mut machine, EntryMeta::default())
        .unwrap();
    assert_eq!(saved(&machine), before);
    history
        .redo_last(&mut machine, EntryMeta::default())
        .unwrap();
    assert_eq!(saved(&machine), forfeited);
}
