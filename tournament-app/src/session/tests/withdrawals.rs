use tournament_engine::{
    AbsenceKind, Sides, Source, SourceOf,
    plugins::teams::{BestWithWorst, Keep},
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{error::WithdrawError, form::Editable as _, view::LostBy};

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
    assert!(
        matches_of(&session, "Alice")
            .iter()
            .all(|row| row.forfeit && row.lost_by_either() == Some(LostBy::Withdrawal))
    );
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
fn each_side_of_a_match_says_whether_it_is_absent_or_withdrew() {
    let mut session = Given::new().started();
    let alice = id_of(&session, "Alice");
    let last = matches_of(&session, "Alice").pop().unwrap();
    let (opponent, expected) = if last.a[0].id == alice {
        let expected = Sides::new(Some(LostBy::Withdrawal), Some(LostBy::Absence));
        (last.b[0].id, expected)
    } else {
        let expected = Sides::new(Some(LostBy::Absence), Some(LostBy::Withdrawal));
        (last.a[0].id, expected)
    };
    session
        .mark_absent(
            session.first(),
            opponent,
            last.round,
            None,
            AbsenceKind::Absent,
        )
        .unwrap();

    session.withdraw(alice).unwrap();

    let last = matches_of(&session, "Alice").pop().unwrap();
    assert_eq!(last.result, Some(MatchResult::DoubleForfeit));
    assert_eq!(last.lost_by, expected);
    assert_eq!(last.lost_by_either(), Some(LostBy::Absence));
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
        Err(EditPhaseError::FieldDoesNotFit(does_not_fit)) if does_not_fit.entrants == 3
    ));
}

/// The places `from..=to` of `of`.
fn places(of: SourceOf, from: u32, to: u32) -> Source {
    let place = |place| NonZeroU32::new(place).unwrap();
    Source::new(of, place(from), Some(place(to)))
}

/// Adds a phase of the places `sources`.
fn add_phase_of(session: &mut Session, sources: Vec<Source>) -> PhaseId {
    let mut form = session.phase_form().unwrap();
    form.set_sources(sources);
    session.add_phase(&form).unwrap()
}

/// The number of entrants the form of the phase `phase` says it takes, which is that of the field
/// it would start with.
#[track_caller]
fn taken(session: &Session, phase: PhaseId) -> usize {
    let taken = session.entrants_taken(&session.phase_form_to_edit(phase).unwrap());
    assert_eq!(taken, session.competition().field_of(&phase).len());
    taken
}

#[test]
fn a_phase_not_started_counts_nobody_withdrawn_from_the_registration() {
    let mut session = Given::new()
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Erin", "Frank"])
        .added();
    let first = session.first();
    let mut form = session.phase_form_to_edit(first).unwrap();
    form.set_sources(vec![places(SourceOf::Registration, 1, 4)]);
    session.edit_phase(first, &form).unwrap();
    let second = add_phase_of(
        &mut session,
        vec![
            places(SourceOf::Phase(first), 1, 2),
            places(SourceOf::Registration, 5, 6),
        ],
    );
    session.start().unwrap();
    assert_eq!(taken(&session, second), 4);

    let fifth = session.competition().registration()[4];
    session.withdraw(fifth).unwrap();

    assert_eq!(taken(&session, second), 3);
    let form = session.phase_form_to_edit(second).unwrap();
    assert_eq!(session.scale(&form).map(|scale| scale.teams), Some(3));
    let mut pairs = session.phase_form_to_edit(second).unwrap();
    pairs
        .choose(&ConfigPath::ROOT.field("teams"), Some(BestWithWorst::ID))
        .unwrap();
    assert_eq!(session.unfit(&pairs).unwrap().key(), "warning-teams-unfit");
}

#[test]
fn a_phase_not_started_counts_no_place_a_withdrawn_entrant_holds() {
    let mut session = Given::new().added();
    let first = session.first();
    let of_first = |from, to| places(SourceOf::Phase(first), from, to);
    let started = add_phase_of(&mut session, vec![of_first(2, 3)]);
    let waiting = add_phase_of(&mut session, vec![of_first(1, 1), of_first(4, 4)]);
    session.start().unwrap();
    play_out(&mut session, first);
    session.start_phase(started).unwrap();
    assert_eq!(taken(&session, waiting), 2);

    let winner = session.competition().field_of(&waiting)[0].entrants[0];
    session.withdraw(winner).unwrap();

    assert_eq!(taken(&session, waiting), 1);
}
