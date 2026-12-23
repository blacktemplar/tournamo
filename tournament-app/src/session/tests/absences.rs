use tournament_engine::{AbsenceKind, plugins::phase_format::Dutch};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    error::AbsenceError,
    view::{AbsenceRow, LostBy},
};

/// The matches of the entrant named `name`, round by round.
fn matches_of(session: &Session, name: &str) -> Vec<MatchRow> {
    matches(session)
        .into_iter()
        .filter(|row| names(&row.a).contains(&name) || names(&row.b).contains(&name))
        .collect()
}

/// Marks the entrant named `name` absent from the round `from` on, as `kind`.
fn absent(
    session: &mut Session,
    name: &str,
    from: u32,
    until: Option<u32>,
    kind: AbsenceKind,
) -> Result<AbsenceRow, AbsenceError> {
    let entrant = id_of(session, name);
    let phase = session.first();
    session.mark_absent(phase, entrant, round(from), until.map(round), kind)
}

/// A Monster DYP of five drawn by points, round by round.
fn monster_dyp() -> Session {
    let mut session = Given::new()
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Eve"])
        .configured_format::<MonsterDyp>(|format| format.with("swiss", true))
        .started();
    pair(&mut session);
    session
}

#[test]
fn an_entrant_absent_loses_their_open_matches_of_those_rounds_by_forfeit() {
    let mut session = Given::new().started();

    let row = absent(&mut session, "Alice", 2, None, AbsenceKind::Absent).unwrap();

    assert_eq!(names(&row.entrants), ["Alice"]);
    assert_eq!(session.absences(session.first()), [row]);
    let decided: Vec<_> = matches_of(&session, "Alice")
        .iter()
        .map(|row| (row.round.get(), row.forfeit, row.lost_by_either()))
        .collect();
    assert_eq!(
        decided,
        [
            (1, false, None),
            (2, true, Some(LostBy::Absence)),
            (3, true, Some(LostBy::Absence))
        ]
    );
}

#[test]
fn an_absence_is_undone_and_taken_back_as_an_action() {
    let mut session = Given::new().started();
    let row = absent(&mut session, "Alice", 2, Some(2), AbsenceKind::Absent).unwrap();

    assert_eq!(session.undo().unwrap(), Action::MarkAbsent(row.clone()));
    assert!(session.absences(session.first()).is_empty());
    assert_eq!(session.redo().unwrap(), Action::MarkAbsent(row.clone()));

    session
        .take_back_absence(session.first(), &row.absence)
        .unwrap();
    assert!(
        matches_of(&session, "Alice")
            .iter()
            .all(|row| row.result.is_none())
    );
    assert_eq!(session.undo().unwrap(), Action::TakeBackAbsence(row));
    assert_eq!(
        matches_of(&session, "Alice")[1].lost_by_either(),
        Some(LostBy::Absence)
    );
}

#[test]
fn an_absence_ended_earlier_opens_the_rounds_after_it() {
    let mut session = Given::new().started();
    let row = absent(&mut session, "Alice", 2, None, AbsenceKind::Absent).unwrap();

    let changed = session
        .change_absence(session.first(), &row.absence, Some(round(2)))
        .unwrap();

    assert_eq!(changed.until, Some(round(2)));
    let results: Vec<_> = matches_of(&session, "Alice")
        .iter()
        .map(|row| row.forfeit)
        .collect();
    assert_eq!(results, [false, true, false]);
    assert_eq!(session.undo().unwrap(), Action::ChangeAbsence(changed));
}

#[test]
fn a_bye_is_asked_for_only_where_the_format_gives_one() {
    let session = Given::new().started();
    let swiss = monster_dyp();

    assert_eq!(
        session.absence_kinds(session.first()),
        [AbsenceKind::Absent]
    );
    assert_eq!(swiss.absence_kinds(swiss.first()), AbsenceKind::ALL);
}

#[test]
fn a_refused_absence_says_why() {
    let mut session = Given::new().started();
    let phase = session.first();
    let alice_first = matches_of(&session, "Alice")[0].id;
    session
        .report(phase, alice_first, MatchResult::AWins)
        .unwrap();

    assert!(matches!(
        absent(&mut session, "Alice", 1, None, AbsenceKind::Absent),
        Err(AbsenceError::Played(r)) if r == round(1)
    ));
    assert!(matches!(
        absent(&mut session, "Alice", 2, None, AbsenceKind::HalfPointBye),
        Err(AbsenceError::ByesNotTaken)
    ));
    assert!(matches!(
        absent(&mut session, "Alice", 3, Some(2), AbsenceKind::Absent),
        Err(AbsenceError::NoRounds)
    ));
}

#[test]
fn a_bye_asked_for_shows_in_its_round_with_its_kind() {
    let mut session = monster_dyp();
    absent(&mut session, "Alice", 2, Some(2), AbsenceKind::HalfPointBye).unwrap();
    let phase = session.first();
    for row in matches(&session) {
        session.report(phase, row.id, MatchResult::AWins).unwrap();
    }
    pair(&mut session);

    let second = session.round(session.all(), round(2)).unwrap();

    assert!(
        second
            .matches
            .iter()
            .all(|row| { !names(&row.a).contains(&"Alice") && !names(&row.b).contains(&"Alice") })
    );
    let alice = second
        .byes
        .iter()
        .find(|bye| names(&bye.entrants) == ["Alice"])
        .unwrap();
    assert_eq!(alice.absence, Some(AbsenceKind::HalfPointBye));
}

#[test]
fn an_absence_a_later_result_depends_on_names_its_match() {
    let mut session = monster_dyp();
    let row = absent(&mut session, "Alice", 2, Some(2), AbsenceKind::FullPointBye).unwrap();
    let phase = session.first();
    // Alice wins round 1 (unless she sits it out), so that she would play round 2: else the lot
    // could have her sit it out anyway, and taking back her absence would change nothing
    for row in matches(&session) {
        let result = if names(&row.b).contains(&"Alice") {
            MatchResult::BWins
        } else {
            MatchResult::AWins
        };
        session.report(phase, row.id, result).unwrap();
    }
    pair(&mut session);
    let second = session.round(session.all(), round(2)).unwrap().matches[0].clone();
    session
        .report(phase, second.id, MatchResult::AWins)
        .unwrap();

    let refused = session.take_back_absence(phase, &row.absence);

    assert!(matches!(
        refused,
        Err(AbsenceError::DependedOnBy(numbers)) if numbers == [second.number]
    ));
}

/// A match lost by forfeit for an absence is open again without it, so the round after it would not
/// be paired yet.
#[test]
fn an_absence_the_next_round_was_paired_after_names_that_round() {
    let mut session = Given::new().format(Dutch::ID).started();
    let phase = session.first();
    pair(&mut session);
    let row = absent(&mut session, "Alice", 1, Some(1), AbsenceKind::Absent).unwrap();
    let open = session.playable(session.all())[0].id;
    session.report(phase, open, MatchResult::AWins).unwrap();
    pair(&mut session);

    let refused = session.take_back_absence(phase, &row.absence);

    assert!(
        matches!(
            &refused,
            Err(AbsenceError::PairedAfter(paired)) if paired.rounds == [(0, round(2))]
        ),
        "{refused:?}"
    );
}

#[test]
fn an_absence_starts_by_default_with_the_first_round_not_played() {
    let mut session = Given::new().started();
    let phase = session.first();
    assert_eq!(session.first_open_round(phase), Some(round(1)));
    assert_eq!(session.phase_teams(phase).len(), 4);

    for row in matches(&session)
        .into_iter()
        .filter(|row| row.round == round(1))
    {
        session.report(phase, row.id, MatchResult::AWins).unwrap();
    }

    assert_eq!(session.first_open_round(phase), Some(round(2)));
}
