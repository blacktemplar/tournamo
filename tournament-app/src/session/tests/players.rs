use tournament_engine::AbsenceKind;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::view::Players;

const SIX: [&str; 6] = ["Alice", "Bob", "Carol", "Dave", "Eve", "Frank"];

/// The names of the rows of `players`, a team a string.
fn rows(players: &Players) -> Vec<String> {
    players
        .rows
        .iter()
        .map(|row| names(&row.entrants).join(" & "))
        .collect()
}

#[test]
fn the_players_of_a_phase_are_its_teams_by_division() {
    let session = Given::new().entrants(&SIX).divisions(2).started();
    let phase = session.first();

    let players = session.players(phase).unwrap();

    assert_eq!(players.round, round(1));
    assert_eq!(players.rows.len(), 6);
    let divisions: Vec<_> = players
        .rows
        .iter()
        .map(|row| row.division.unwrap().division)
        .collect();
    assert_eq!(divisions, [0, 0, 0, 1, 1, 1]);
    let mut all = rows(&players);
    all.sort();
    assert_eq!(all, SIX);
    assert!(players.rows.iter().all(|row| row.absent.is_none()
        && !row.withdrawn
        && !row.joined_late
        && row.missed.is_empty()));
}

#[test]
fn a_phase_not_started_has_no_players() {
    let session = Given::new().added();

    assert_eq!(session.players(session.first()), None);
}

#[test]
fn the_players_say_who_is_absent_from_the_round_to_come() {
    let mut session = Given::new().started();
    let phase = session.first();
    let alice = id_of(&session, "Alice");
    session
        .mark_absent(phase, alice, round(1), Some(round(1)), AbsenceKind::Absent)
        .unwrap();

    let players = session.players(phase).unwrap();

    let absent: Vec<_> = players
        .rows
        .iter()
        .filter(|row| row.absent.is_some())
        .map(|row| names(&row.entrants)[0])
        .collect();
    assert_eq!(absent, ["Alice"]);
    assert_eq!(players.round, round(1));
    assert_eq!(division_of(&players, "Alice"), None, "one division");
}

/// The division the row of `name` names.
fn division_of(players: &Players, name: &str) -> Option<DivisionRef> {
    players
        .rows
        .iter()
        .find(|row| names(&row.entrants) == [name])
        .unwrap()
        .division
}

#[test]
fn the_players_say_who_joined_late_and_who_withdrew() {
    let mut session = Given::new().started();
    let phase = session.first();
    session
        .add_late_entrant(phase, "Zoe", "", AbsenceKind::Absent)
        .unwrap();
    session.withdraw(id_of(&session, "Bob")).unwrap();

    let players = session.players(phase).unwrap();

    let late: Vec<_> = players
        .rows
        .iter()
        .filter(|row| row.joined_late)
        .map(|row| names(&row.entrants)[0])
        .collect();
    assert_eq!(late, ["Zoe"]);
    let withdrawn: Vec<_> = players
        .rows
        .iter()
        .filter(|row| row.withdrawn)
        .map(|row| names(&row.entrants)[0])
        .collect();
    assert_eq!(withdrawn, ["Bob"]);
}

#[test]
fn an_entrant_has_the_absences_of_every_phase() {
    let mut session = Given::new().started();
    let phase = session.first();
    let alice = id_of(&session, "Alice");
    let row = session
        .mark_absent(phase, alice, round(2), None, AbsenceKind::Absent)
        .unwrap();

    assert_eq!(session.absences_of(alice), [row]);
    assert_eq!(session.absences_of(id_of(&session, "Bob")), []);
}

#[test]
fn an_entrant_plays_in_the_running_phases_that_have_them() {
    let mut session = Given::new().added();
    let alice = id_of(&session, "Alice");
    assert_eq!(session.playing_in(alice), []);

    session.start().unwrap();

    assert_eq!(session.playing_in(alice), [session.first()]);
}

#[test]
fn late_entrants_join_the_running_phases_that_take_them() {
    let mut session = Given::new().added();
    assert!(session.late_entries().is_empty());

    session.start().unwrap();

    let phases: Vec<_> = session
        .late_entries()
        .into_iter()
        .map(|(phase, _)| phase)
        .collect();
    assert_eq!(phases, [session.first()]);
}
