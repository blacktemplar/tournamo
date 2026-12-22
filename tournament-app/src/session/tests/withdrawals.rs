use tournament_engine::plugins::teams::{BestWithWorst, Keep};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{error::WithdrawError, form::Editable as _};

/// The matches of the entrant named `name`, round by round.
fn matches_of(session: &Session, name: &str) -> Vec<MatchRow> {
    matches(session)
        .into_iter()
        .filter(|row| names(&row.a).contains(&name) || names(&row.b).contains(&name))
        .collect()
}

#[test]
fn a_withdrawn_entrant_loses_the_matches_left_and_is_marked_in_the_standings() {
    let mut session = Given::new().started();
    let alice = id_of(&session, "Alice");

    let row = session.withdraw(alice).unwrap();

    assert_eq!(row.name.as_deref(), Some("Alice"));
    assert!(session.is_withdrawn(alice));
    assert_eq!(names(&session.withdrawn()), ["Alice"]);
    assert!(matches_of(&session, "Alice").iter().all(|row| row.forfeit));
    let standings = session.standings(session.only()).unwrap();
    let withdrawn: Vec<_> = standings
        .rows
        .iter()
        .filter(|row| row.withdrawn)
        .map(|row| names(&row.entrants)[0])
        .collect();
    assert_eq!(withdrawn, ["Alice"]);
    let last = standings.rows.last().unwrap();
    assert_eq!((names(&last.entrants)[0], last.withdrawn), ("Alice", true));
}

#[test]
fn a_withdrawal_is_undone_and_taken_back_as_an_action() {
    let mut session = Given::new().started();
    let alice = id_of(&session, "Alice");
    let row = session.withdraw(alice).unwrap();

    assert_eq!(session.undo().unwrap(), Action::Withdraw(row.clone()));
    assert!(!session.is_withdrawn(alice));
    session.redo().unwrap();

    session.reinstate(alice).unwrap();
    assert!(
        matches_of(&session, "Alice")
            .iter()
            .all(|row| row.result.is_none())
    );
    assert_eq!(session.undo().unwrap(), Action::Reinstate(row));
    assert!(session.is_withdrawn(alice));
}

#[test]
fn a_refused_withdrawal_says_why() {
    let mut session = Given::new().added();
    let alice = id_of(&session, "Alice");
    assert!(matches!(
        session.withdraw(alice),
        Err(WithdrawError::NotStarted)
    ));

    session.start().unwrap();
    session.withdraw(alice).unwrap();
    assert!(matches!(
        session.withdraw(alice),
        Err(WithdrawError::AlreadyWithdrawn)
    ));
    let bob = id_of(&session, "Bob");
    assert!(matches!(
        session.reinstate(bob),
        Err(WithdrawError::NotWithdrawn)
    ));
}

#[test]
fn a_withdrawal_a_later_result_depends_on_names_its_match() {
    let mut session = Given::new().format(SingleElimination::ID).started();
    let alice = id_of(&session, "Alice");
    session.withdraw(alice).unwrap();
    let phase = session.first();
    let semifinal = matches(&session)
        .into_iter()
        .find(|row| row.result.is_none())
        .unwrap();
    session
        .report(phase, semifinal.id, MatchResult::AWins)
        .unwrap();
    let r#final = matches(&session)
        .into_iter()
        .find(|row| row.result.is_none())
        .unwrap();
    session
        .report(phase, r#final.id, MatchResult::AWins)
        .unwrap();

    let refused = session.reinstate(alice);

    assert!(matches!(
        refused,
        Err(WithdrawError::DependedOnBy(numbers)) if numbers == [r#final.number]
    ));
}

/// A round robin of `entrants`, one of them withdrawn, played out, and a phase of everyone of it
/// in the teams `T`, not started.
fn withdrawn_before_a_phase<T: PluginType>(entrants: &[&'static str]) -> (Session, PhaseId) {
    let mut session = Given::new().entrants(entrants).added();
    let mut form = session.phase_form().unwrap();
    form.choose(&ConfigPath::ROOT.field("teams"), Some(T::ID))
        .unwrap();
    let second = session.add_phase(&form).unwrap();
    session.start().unwrap();
    let withdrawn = id_of(&session, entrants[0]);
    session.withdraw(withdrawn).unwrap();
    let first = session.first();
    play_out(&mut session, first);
    (session, second)
}

#[test]
fn a_phase_of_pairs_starts_with_the_even_field_a_withdrawal_leaves() {
    let (mut session, second) =
        withdrawn_before_a_phase::<BestWithWorst>(&["Alice", "Bob", "Carol", "Dave", "Erin"]);

    session.start_phase(second).unwrap();

    let standings = session.standings(DivisionRef::first(second)).unwrap();
    let mut playing: Vec<_> = standings
        .rows
        .iter()
        .flat_map(|row| names(&row.entrants))
        .collect();
    playing.sort_unstable();
    assert_eq!(playing, ["Bob", "Carol", "Dave", "Erin"]);
}

#[test]
fn a_started_phase_is_not_edited_to_pairs_its_field_does_not_form() {
    let (mut session, second) =
        withdrawn_before_a_phase::<Keep>(&["Alice", "Bob", "Carol", "Dave"]);
    session.start_phase(second).unwrap();
    let mut form = session.phase_form_to_edit(second).unwrap();
    form.choose(&ConfigPath::ROOT.field("teams"), Some(BestWithWorst::ID))
        .unwrap();

    assert!(matches!(
        session.edit_phase(second, &form),
        Err(EditPhaseError::PhaseStarted(_))
    ));
}
