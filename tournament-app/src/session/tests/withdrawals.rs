#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::error::WithdrawError;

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
