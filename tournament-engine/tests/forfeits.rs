//! Matches decided without being played: forfeits by one side or by both.

use std::num::NonZeroU32;

use itertools::Itertools;
use serde::{Deserialize, Serialize};
use tournament_engine::{
    AddEntrant, AddPhase, CompetitionStateMachine, CompetitionTransition, Decision, DivisionView,
    Entrant, EntrantId, EntryMeta, FieldKey, MatchId, MatchResult, NewMatch, PhaseId,
    PhasePluginsBuilder, ReportMatchResult, ResultReason, StartCompetition,
    plugin_factory::{Plugin, register},
    plugins::{
        match_format::Misfit,
        metrics_calculator::{WinsDrawsLosses, WinsDrawsLossesCalculator},
        phase_format::{PhaseFormat, Schedule},
    },
    transitions::ReportMatchResultError,
    undoable_state_machine::Transition,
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
    let mut machine = CompetitionStateMachine::default();
    for entrant in 0..2 {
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
    let open = *machine.current().phases()[&phase_id()].divisions()[0]
        .data()
        .matches()
        .keys()
        .next()
        .unwrap();
    (machine, open)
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
