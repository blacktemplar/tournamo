//! Places and the matches started, at one or at none: which are played follows from the matches as
//! they are, and a match started stands in the way of a change it would not apply after.

use tournament_engine::{
    AddEntrant, AddPhase, CompetitionStateMachine, CompetitionStateMachineExt,
    CompetitionTransition, Entrant, EntrantId, EntryMeta, MatchId, MatchResult, PhaseId,
    PhasePluginsBuilder, ReportMatchResult, SetPlaces, StartCompetition, StartMatch,
    transitions::{Change, Conflict, Conflicting, StartMatchError, UnstartPhaseError},
    undoable_state_machine::{SessionHistory, Transition, TransitionId},
    uuid::Uuid,
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn phase_id() -> PhaseId {
    PhaseId::new(Uuid::from_u128(1))
}

fn apply(
    machine: &mut CompetitionStateMachine,
    transition: impl Into<CompetitionTransition>,
) -> TransitionId {
    machine
        .apply_new(transition.into(), EntryMeta::default())
        .unwrap()
}

/// Starts `r#match` at `place`.
fn start(machine: &mut CompetitionStateMachine, r#match: MatchId, place: &str) -> TransitionId {
    apply(
        machine,
        StartMatch::new(phase_id(), r#match, Some(place.to_owned())),
    )
}

/// Why `transition` does not apply.
fn refused(machine: &CompetitionStateMachine, transition: &StartMatch) -> StartMatchError {
    let error = transition.check_applicable(machine.current()).unwrap_err();
    *error.downcast().unwrap()
}

/// A round robin of four entrants with the courts 1 and 2, the entry that started it, and its
/// matches.
fn round_robin() -> (CompetitionStateMachine, TransitionId, Vec<MatchId>) {
    let mut machine = CompetitionStateMachine::default();
    for entrant in 0..4 {
        let entrant = Entrant::new(EntrantId::new(Uuid::from_u128(entrant)));
        apply(&mut machine, AddEntrant::new(entrant));
    }
    let plugins = PhasePluginsBuilder::new().build().unwrap();
    apply(&mut machine, AddPhase::new(phase_id(), plugins));
    let start = apply(&mut machine, StartCompetition::default());
    apply(&mut machine, SetPlaces::new(["Court 1", "Court 2"]));
    let phase = &machine.current().phases()[&phase_id()];
    let matches = phase.divisions()[0]
        .data()
        .matches()
        .keys()
        .copied()
        .collect();
    (machine, start, matches)
}

/// The matches played, each with its place.
fn playing(machine: &CompetitionStateMachine) -> Vec<(MatchId, Option<&str>)> {
    machine
        .current()
        .playing()
        .map(|(_, r#match, place)| (r#match.id(), place))
        .collect()
}

#[test]
fn a_match_started_is_played_where_it_was_started_last() {
    let (mut machine, _, matches) = round_robin();
    apply(&mut machine, StartMatch::new(phase_id(), matches[0], None));
    start(&mut machine, matches[1], "Court 1");
    assert_eq!(
        playing(&machine),
        [(matches[0], None), (matches[1], Some("Court 1"))]
    );

    start(&mut machine, matches[0], "Court 2");
    assert_eq!(
        playing(&machine),
        [(matches[0], Some("Court 2")), (matches[1], Some("Court 1"))]
    );
    let competition = machine.current();
    assert_eq!(
        competition.place_of(phase_id(), matches[0]),
        Some("Court 2")
    );
    assert!(competition.is_playing(phase_id(), matches[0]));
    assert!(!competition.is_playing(phase_id(), matches[2]));
}

/// Which places are open, and which free, is for the consumer to check.
#[test]
fn a_match_is_started_at_a_place_taken_or_not_open() {
    let (mut machine, _, matches) = round_robin();
    start(&mut machine, matches[0], "Court 1");
    start(&mut machine, matches[1], "Court 1");
    start(&mut machine, matches[2], "Court 9");
    assert_eq!(playing(&machine).len(), 3);
}

#[test]
fn a_match_is_played_until_it_is_finished_also_once_its_place_is_closed() {
    let (mut machine, _, matches) = round_robin();
    start(&mut machine, matches[0], "Court 1");
    apply(&mut machine, SetPlaces::new(["Court 2"]));
    assert_eq!(playing(&machine), [(matches[0], Some("Court 1"))]);

    apply(
        &mut machine,
        ReportMatchResult::new(phase_id(), matches[0], MatchResult::AWins),
    );
    assert_eq!(playing(&machine), []);
    assert_eq!(machine.current().place_of(phase_id(), matches[0]), None);

    machine
        .undo_match_result(
            &mut SessionHistory::new(),
            phase_id(),
            matches[0],
            EntryMeta::default(),
        )
        .unwrap();
    assert_eq!(playing(&machine), [(matches[0], Some("Court 1"))]);
}

#[test]
fn only_a_match_there_and_without_a_result_is_started() {
    let (mut machine, _, matches) = round_robin();
    let nowhere = PhaseId::new(Uuid::from_u128(2));
    let unknown = serde_json::from_value(serde_json::json!(Uuid::from_u128(3))).unwrap();
    apply(
        &mut machine,
        ReportMatchResult::new(phase_id(), matches[0], MatchResult::AWins),
    );

    assert!(matches!(
        refused(&machine, &StartMatch::new(nowhere, matches[1], None)),
        StartMatchError::PhaseDoesNotExist
    ));
    assert!(matches!(
        refused(&machine, &StartMatch::new(phase_id(), unknown, None)),
        StartMatchError::MatchDoesNotExist
    ));
    assert!(matches!(
        refused(&machine, &StartMatch::new(phase_id(), matches[0], None)),
        StartMatchError::MatchAlreadyFinished
    ));
}

/// Moved in between, all of it goes, and undoing that brings the match back where it was.
#[test]
fn a_start_is_taken_back_as_one_action() {
    let (mut machine, _, matches) = round_robin();
    let mut history = SessionHistory::new();
    let take_back = |machine: &mut CompetitionStateMachine, history: &mut SessionHistory| {
        machine.take_back_start(history, phase_id(), matches[0], EntryMeta::default())
    };
    assert_eq!(take_back(&mut machine, &mut history), None);
    start(&mut machine, matches[1], "Court 3");
    start(&mut machine, matches[0], "Court 1");
    start(&mut machine, matches[0], "Court 2");

    assert!(take_back(&mut machine, &mut history).is_some());
    assert_eq!(playing(&machine), [(matches[1], Some("Court 3"))]);

    history
        .undo_last(&mut machine, EntryMeta::default())
        .unwrap();
    assert_eq!(
        playing(&machine),
        [(matches[1], Some("Court 3")), (matches[0], Some("Court 2"))]
    );
}

#[test]
fn a_match_started_keeps_what_scheduled_it_from_being_undone() {
    let (mut machine, start_entry, matches) = round_robin();
    let mut history = SessionHistory::new();
    let started = start(&mut machine, matches[0], "Court 1");

    assert_eq!(
        machine
            .effects_of(Change::Undo(start_entry))
            .unwrap()
            .conflicts,
        [Conflict {
            entry: started,
            phase_id: phase_id(),
            what: Conflicting::Start(matches[0]),
        }]
    );
    assert!(matches!(
        machine.unstart_phase(&mut history, phase_id(), EntryMeta::default()),
        Err(UnstartPhaseError::MatchesStarted(started)) if started == [(phase_id(), matches[0])]
    ));

    machine.take_back_start(&mut history, phase_id(), matches[0], EntryMeta::default());
    machine
        .unstart_phase(&mut history, phase_id(), EntryMeta::default())
        .unwrap();
}
