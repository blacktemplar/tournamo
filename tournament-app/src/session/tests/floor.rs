use tournament_engine::plugins::phase_format::Dutch;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    form::End,
    view::{Due, Floor, MatchesLeft, Scope},
};

/// The numbers of the matches ready, in the order listed.
fn ready(floor: &Floor) -> Vec<usize> {
    floor
        .ready
        .iter()
        .map(|ready| ready.listed.row.number)
        .collect()
}

/// The numbers of the matches waiting, each with those it waits for.
fn waiting(floor: &Floor) -> Vec<(usize, Vec<usize>)> {
    floor
        .waiting
        .iter()
        .map(|waiting| (waiting.row.number, waiting.after.clone()))
        .collect()
}

/// Reports the result of the ready match numbered `number`, won by side A.
fn win(session: &mut Session, number: usize) {
    let row = session
        .floor(Scope::Competition, "")
        .ready
        .into_iter()
        .map(|ready| ready.listed.row)
        .find(|row| row.number == number)
        .expect("the match is ready");
    session
        .report(row.phase, row.id, MatchResult::AWins)
        .unwrap();
}

#[test]
fn the_floor_has_the_matches_each_entrant_plays_next_and_the_others_wait_for_them() {
    let session = Given::new().started();

    let floor = session.floor(Scope::Competition, "");

    assert_eq!(ready(&floor), [1, 2]);
    assert_eq!(
        waiting(&floor),
        [
            (3, vec![1, 2]),
            (4, vec![1, 2]),
            (5, vec![1, 2]),
            (6, vec![1, 2])
        ]
    );
    assert_eq!(session.ready_count(), 2);
    assert!(floor.due.is_empty());
    assert!(!floor.several_phases);
    assert_eq!(
        floor.ready[0].left, None,
        "every entrant has 3 matches left, which puts no match first"
    );
    assert_eq!(floor.ready[0].listed.next_open, Some(numbered(&session, 2)));
}

/// A group of four, whose entrants have three matches each to play, holds up the end of the phase
/// longer than a group of three, whose entrants have two: its matches come first.
#[test]
fn the_matches_of_the_entrants_with_the_most_left_come_first() {
    let session = Given::new()
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Grace"])
        .divisions(2)
        .started();
    let floor = session.floor(Scope::Competition, "");
    let left: Vec<_> = floor
        .ready
        .iter()
        .map(|ready| {
            (
                ready.listed.row.division,
                ready.left.as_ref().map(|left| left.matches),
            )
        })
        .collect();

    let groups = session.phases()[0].divisions.clone();
    let four = groups.iter().position(|group| group.matches == 6).unwrap();
    let three = 1 - four;
    assert_eq!(
        left,
        [(four, Some(3)), (four, Some(3)), (three, None)],
        "the matches left are said where they put a match first"
    );
    assert_eq!(
        floor.ready[0].left,
        Some(MatchesLeft {
            team: None,
            matches: 3
        })
    );
}

/// Of matches whose entrants have as many left, those whose entrants played longest ago come
/// first: here the second group, whose round was reported first, before the first group, whose
/// matches are numbered before.
#[test]
fn of_equals_the_matches_of_those_who_rested_longest_come_first() {
    let mut session = Given::new()
        .entrants(&[
            "Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Grace", "Heidi",
        ])
        .divisions(2)
        .started();
    let numbers_of = |session: &Session, division: usize| -> Vec<usize> {
        session
            .floor(
                Scope::Division(DivisionRef {
                    phase: session.first(),
                    division,
                }),
                "",
            )
            .ready
            .iter()
            .map(|ready| ready.listed.row.number)
            .collect()
    };
    let first = numbers_of(&session, 0);
    let second = numbers_of(&session, 1);
    for number in second.iter().chain(&first) {
        win(&mut session, *number);
    }

    let floor = session.floor(Scope::Competition, "");

    let (first, second) = (numbers_of(&session, 0), numbers_of(&session, 1));
    assert!(first[0] < second[0], "the first group's are numbered first");
    assert_eq!(ready(&floor), [second, first].concat());
}

#[test]
fn a_division_shows_only_its_own_matches() {
    let session = Given::new()
        .entrants(&[
            "Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Grace", "Heidi",
        ])
        .divisions(2)
        .started();
    let second = DivisionRef {
        phase: session.first(),
        division: 1,
    };

    let floor = session.floor(Scope::Division(second), "");

    assert_eq!(floor.ready.len(), 2);
    assert!(
        floor
            .ready
            .iter()
            .all(|ready| ready.listed.row.division == 1)
    );
    assert!(
        floor
            .waiting
            .iter()
            .all(|waiting| waiting.row.division == 1)
    );
    assert_eq!(session.ready_count(), 4);
}

#[test]
fn a_round_to_pair_is_due() {
    let mut session = Given::new().format(Dutch::ID).started();

    let floor = session.floor(Scope::Competition, "");

    assert!(floor.ready.is_empty());
    assert!(matches!(
        &floor.due[..],
        [Due::Pair(to_pair)] if to_pair.round == round(1)
    ));
    session.pair_round(session.only()).unwrap();
    let floor = session.floor(Scope::Competition, "");
    assert!(floor.due.is_empty());
    assert_eq!(ready(&floor), [1, 2]);
    assert_eq!(
        floor.ready[0].left, None,
        "every entrant has as many matches left"
    );
}

#[test]
fn a_phase_that_can_start_is_due() {
    let mut session = Given::new().added();
    let mut knockout = session.phase_form().unwrap();
    knockout.enter_place(0, End::To, "2");
    session.add_phase(&knockout).unwrap();
    session.start().unwrap();
    let last = session.phases()[1].id;
    while let Some(number) = ready(&session.floor(Scope::Competition, ""))
        .first()
        .copied()
    {
        win(&mut session, number);
    }

    let floor = session.floor(Scope::Competition, "");

    assert_eq!(floor.due, [Due::Start(last)]);
    assert!(
        session
            .floor(Scope::Phase(session.first()), "")
            .due
            .is_empty(),
        "of another phase"
    );
    session.start_phase(last).unwrap();
    let floor = session.floor(Scope::Competition, "");
    assert!(floor.due.is_empty());
    assert_eq!(floor.ready.len(), 1);
}

#[test]
fn the_floor_shows_the_matches_a_typed_result_fits() {
    let session = Given::new().started();

    let floor = session.floor(Scope::Competition, " 3 1 ");

    let entry = floor.entry.as_ref().unwrap();
    assert_eq!(entry.text, "3 1");
    assert_eq!(entry.report.as_ref().unwrap().number, 3);
    let found: Vec<_> = floor.found.iter().map(|listed| listed.row.number).collect();
    assert_eq!(found, [3]);
    assert!(session.floor(Scope::Competition, "  ").entry.is_none());
}
