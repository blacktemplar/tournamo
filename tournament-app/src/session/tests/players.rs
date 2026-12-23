use tournament_engine::{AbsenceKind, plugins::phase_format::Dutch};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::view::{PlayerStatus, Players};

const SIX: [&str; 6] = ["Alice", "Bob", "Carol", "Dave", "Eve", "Frank"];

/// What each row of the first phase of `session` is, by name.
fn statuses(session: &Session) -> Vec<(String, PlayerStatus)> {
    let players = session.players(session.first()).unwrap();
    rows(&players)
        .into_iter()
        .zip(players.rows.iter().map(|row| row.status))
        .collect()
}

/// The names of those `status` in the first phase of `session`, sorted.
fn those(session: &Session, status: PlayerStatus) -> Vec<String> {
    let mut those: Vec<_> = statuses(session)
        .into_iter()
        .filter(|(_, of)| *of == status)
        .map(|(name, _)| name)
        .collect();
    those.sort();
    those
}

/// Reports the matches of the round `number` of the first phase, each won by side A, and returns
/// the names of the losers, sorted.
fn play_round(session: &mut Session, number: u32) -> Vec<String> {
    let phase = session.first();
    let mut losers = Vec::new();
    for row in matches(session) {
        if row.round == round(number) {
            session.report(phase, row.id, MatchResult::AWins).unwrap();
            losers.push(names(&row.b).join(" & "));
        }
    }
    losers.sort();
    losers
}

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

    assert_eq!(players.round, Some(round(1)));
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
    assert!(
        players
            .rows
            .iter()
            .all(|row| !row.joined_late && row.missed.is_empty())
    );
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

    let absent = PlayerStatus::Absent(AbsenceKind::Absent);
    assert_eq!(those(&session, absent), ["Alice"]);
    assert_eq!(
        those(&session, PlayerStatus::Plays),
        ["Bob", "Carol", "Dave"]
    );
    assert_eq!(players.round, Some(round(1)));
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
    assert_eq!(those(&session, PlayerStatus::Withdrawn), ["Bob"]);
}

/// Of five in a knockout, three have a bye in the first round and one is out after it.
#[test]
fn the_players_of_a_knockout_say_who_has_a_bye_and_who_is_out() {
    let mut session = Given::new()
        .entrants(&SIX[..5])
        .format(SingleElimination::ID)
        .started();
    assert_eq!(those(&session, PlayerStatus::Bye).len(), 3);
    assert_eq!(those(&session, PlayerStatus::Plays).len(), 2);

    let out = play_round(&mut session, 1);

    assert_eq!(those(&session, PlayerStatus::NoMoreMatches), out);
    assert_eq!(those(&session, PlayerStatus::Plays).len(), 4);
}

/// Of eight in a double elimination, the third round is of the loser bracket alone: the two left
/// in the winner bracket wait, and only those who lost twice are out.
#[test]
fn the_players_of_a_double_elimination_say_who_waits() {
    let mut session = Given::new()
        .entrants(&["A", "B", "C", "D", "E", "F", "G", "H"])
        .format(DoubleElimination::ID)
        .started();

    let dropped = play_round(&mut session, 1);
    assert_eq!(dropped.len(), 4);
    assert_eq!(those(&session, PlayerStatus::Plays).len(), 8);

    let lost = play_round(&mut session, 2);
    let out = those(&session, PlayerStatus::NoMoreMatches);
    assert_eq!(out.len(), 2);
    assert!(
        out.iter()
            .all(|name| dropped.contains(name) && lost.contains(name))
    );
    assert_eq!(those(&session, PlayerStatus::Plays).len(), 4);
    let waiting = those(&session, PlayerStatus::Waits);
    assert_eq!(waiting.len(), 2);
    assert!(
        waiting
            .iter()
            .all(|name| !dropped.contains(name) && !lost.contains(name))
    );
}

/// Both sides of a match lost by forfeit play on in the loser bracket, one of them only after
/// taking its place in the winner bracket without playing there.
#[test]
fn a_double_forfeit_in_the_winner_bracket_leaves_both_sides_in() {
    let mut session = Given::new().format(DoubleElimination::ID).started();
    let phase = session.first();
    let first = matches(&session)[0].id;

    session
        .report(phase, first, MatchResult::DoubleForfeit)
        .unwrap();

    assert_eq!(those(&session, PlayerStatus::NoMoreMatches), [""; 0]);
}

#[test]
fn the_players_of_an_odd_round_robin_say_who_has_a_bye() {
    let session = Given::new().entrants(&SIX[..5]).started();

    assert_eq!(those(&session, PlayerStatus::Bye).len(), 1);
    assert_eq!(those(&session, PlayerStatus::Plays).len(), 4);
}

#[test]
fn the_players_of_a_finished_division_have_no_more_matches() {
    let mut session = Given::new().entrants(&SIX).divisions(2).started();
    let phase = session.first();
    let first = DivisionRef::first(phase);
    let of_first = MatchesOf {
        division: Some(first.division),
        ..MatchesOf::phase(phase)
    };
    while let Some(open) = session.playable(of_first).first().cloned() {
        session.report(phase, open.id, MatchResult::AWins).unwrap();
    }

    let players = session.players(phase).unwrap();
    assert_eq!(players.round, Some(round(1)));
    for row in &players.rows {
        assert_eq!(
            row.status == PlayerStatus::NoMoreMatches,
            row.division == Some(first),
            "{row:?}"
        );
    }
}

/// Before a round of a Swiss system is paired, nobody has a match or a bye in it yet.
#[test]
fn everyone_plays_in_a_round_not_paired_yet() {
    let mut session = Given::new().format(Dutch::ID).started();
    assert_eq!(those(&session, PlayerStatus::Plays).len(), 4);
    pair(&mut session);
    play_round(&mut session, 1);

    let players = session.players(session.first()).unwrap();

    assert_eq!(players.round, Some(round(2)));
    assert_eq!(those(&session, PlayerStatus::Plays).len(), 4);
}

/// A group that played a round does not hide that another has yet to pair it.
#[test]
fn the_round_to_come_is_the_first_a_group_has_yet_to_pair() {
    let mut session = Given::new()
        .entrants(&["A", "B", "C", "D", "E", "F", "G", "H"])
        .format(Dutch::ID)
        .divisions(2)
        .started();
    let phase = session.first();
    pair(&mut session);
    play_round(&mut session, 1);
    let ahead = session.rounds_to_pair(phase)[0].division;
    session.pair_round(ahead).unwrap();
    play_round(&mut session, 2);

    assert_eq!(session.players(phase).unwrap().round, Some(round(2)));
}

#[test]
fn a_finished_phase_has_no_round_to_come() {
    let mut session = Given::new().started();
    let phase = session.first();
    play_out(&mut session, phase);

    assert_eq!(session.players(phase).unwrap().round, None);
    assert_eq!(those(&session, PlayerStatus::NoMoreMatches).len(), 4);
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
