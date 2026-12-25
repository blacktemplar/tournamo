use tournament_engine::{
    AbsenceKind,
    plugins::phase_format::{Dutch, SingleElimination},
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    error::{AbsenceError, EditReportError},
    result_form::Forfeit,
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

/// A single elimination of `entrants`, started.
fn knockout(entrants: &'static [&'static str]) -> Session {
    Given::new()
        .entrants(entrants)
        .format(SingleElimination::ID)
        .started()
}

#[test]
fn whoever_has_a_bye_is_marked_absent_from_its_round_on() {
    let mut session = knockout(&["Alice", "Bob", "Carol"]);
    let phase = session.first();
    let byes = |session: &Session| session.round(session.all(), round(1)).unwrap().byes;
    let before = byes(&session);
    let name = names(&before[0].entrants)[0].to_owned();
    let from = session.absent_from(phase, id_of(&session, &name)).unwrap();
    assert_eq!(from, round(1));

    let row = absent(&mut session, &name, from.get(), None, AbsenceKind::Absent).unwrap();
    assert_eq!(session.absences(phase), std::slice::from_ref(&row));
    assert_eq!(byes(&session), before);

    session.take_back_absence(phase, &row.absence).unwrap();
    assert!(session.absences(phase).is_empty());
    assert_eq!(byes(&session), before);
}

#[test]
fn a_bye_turns_into_the_absence_until_it_is_taken_back() {
    let mut session = monster_dyp();
    let phase = session.first();
    let bye = |session: &Session| {
        let mut byes = session.round(session.all(), round(1)).unwrap().byes;
        assert_eq!(byes.len(), 1);
        byes.remove(0)
    };
    let before = bye(&session);
    assert_eq!(before.absence, None);
    let name = names(&before.entrants)[0].to_owned();

    let row = absent(&mut session, &name, 1, None, AbsenceKind::Absent).unwrap();
    assert_eq!(bye(&session).absence, Some(AbsenceKind::Absent));

    session.take_back_absence(phase, &row.absence).unwrap();
    assert_eq!(bye(&session), before);
}

/// The names of both sides of the first match: of the one who is absent, and of the opponent.
fn first_pair(session: &Session) -> (String, String) {
    let first = &matches(session)[0];
    (names(&first.a)[0].into(), names(&first.b)[0].into())
}

/// Enters that neither side turned up for the match `id`, which has a result.
fn neither_turned_up(session: &mut Session, id: MatchId) -> Result<Edited, EditReportError> {
    let mut form = session.edit_form(session.first(), id).unwrap();
    form.set_forfeit(Some(Forfeit::Both));
    form.choose(&[], Some(MatchResult::DoubleForfeit));
    session.edit_report(&form)
}

/// Whether the match `row` was lost by both as reported, rather than by an absence.
fn reported_lost_by_both(row: &MatchRow) -> bool {
    row.result == Some(MatchResult::DoubleForfeit) && row.lost_by_either().is_none()
}

#[test]
fn the_second_no_show_of_a_final_is_marked_absent() {
    let mut session = knockout(&["Alice", "Bob"]);
    let (first, second) = first_pair(&session);
    let phase = session.first();
    absent(&mut session, &first, 1, None, AbsenceKind::Absent).unwrap();
    assert!(session.phase(phase).unwrap().is_finished());
    assert!(session.takes_absences(phase));
    assert_eq!(session.playing_in(id_of(&session, &first)), []);
    let second_id = id_of(&session, &second);
    assert_eq!(session.playing_in(second_id), [phase]);
    assert_eq!(session.absent_from(phase, second_id), Some(round(1)));

    let row = absent(&mut session, &second, 1, None, AbsenceKind::Absent).unwrap();

    assert_eq!(names(&row.entrants), [second.as_str()]);
    let decided = matches(&session).remove(0);
    assert!(reported_lost_by_both(&decided));
    assert!(!session.takes_absences(phase));
    assert_eq!(
        session.undo().unwrap(),
        Action::EditResult(Some(decided.clone()))
    );
    assert_eq!(matches(&session)[0].lost_by_either(), Some(LostBy::Absence));
    assert_eq!(session.redo().unwrap(), Action::EditResult(Some(decided)));
}

#[test]
fn a_walkover_is_edited_to_neither_turned_up() {
    let mut session = knockout(&["Alice", "Bob"]);
    let (first, _) = first_pair(&session);
    absent(&mut session, &first, 1, None, AbsenceKind::Absent).unwrap();
    let id = matches(&session)[0].id;

    let edited = neither_turned_up(&mut session, id).unwrap();

    assert!(reported_lost_by_both(&edited.row));
    assert_eq!(
        session.undo().unwrap(),
        Action::EditResult(Some(edited.row))
    );
}

#[test]
fn a_walkover_left_as_it_is_stays_decided_by_the_absence() {
    let mut session = knockout(&["Alice", "Bob"]);
    let (first, _) = first_pair(&session);
    let row = absent(&mut session, &first, 1, None, AbsenceKind::Absent).unwrap();
    let id = matches(&session)[0].id;
    let form = session.edit_form(session.first(), id).unwrap();

    session.edit_report(&form).unwrap();

    assert_eq!(matches(&session)[0].lost_by_either(), Some(LostBy::Absence));
    assert_eq!(session.undo().unwrap(), Action::MarkAbsent(row));
}

#[test]
fn a_walkover_played_on_after_names_the_matches_in_the_way() {
    let mut session = knockout(&["Alice", "Bob", "Carol", "Dave"]);
    let (first, second) = first_pair(&session);
    let phase = session.first();
    let walkover = matches(&session)[0].id;
    let other = matches(&session)[1].id;
    absent(&mut session, &first, 1, None, AbsenceKind::Absent).unwrap();
    session.report(phase, other, MatchResult::AWins).unwrap();
    let last = matches(&session)
        .into_iter()
        .find(|row| row.result.is_none())
        .unwrap();
    session.report(phase, last.id, MatchResult::AWins).unwrap();

    assert!(matches!(
        absent(&mut session, &second, 1, None, AbsenceKind::Absent),
        Err(AbsenceError::PlayedSince(numbers)) if numbers == [last.number]
    ));
    assert!(matches!(
        neither_turned_up(&mut session, walkover),
        Err(EditReportError::DoesNotFit(numbers)) if numbers == [last.number]
    ));

    session.undo_report(phase, last.id).unwrap();
    absent(&mut session, &second, 1, None, AbsenceKind::Absent).unwrap();
    assert!(session.phase(phase).unwrap().is_finished());
}

#[test]
fn a_walkover_by_a_withdrawal_says_to_take_it_back_first() {
    let mut session = knockout(&["Alice", "Bob", "Carol", "Dave"]);
    let (first, second) = first_pair(&session);
    let walkover = matches(&session)[0].clone();
    let withdrawn = id_of(&session, &first);
    session.withdraw(withdrawn).unwrap();

    assert!(matches!(
        absent(&mut session, &second, 1, None, AbsenceKind::Absent),
        Err(AbsenceError::Withdrawn(number)) if number == walkover.number
    ));
    assert!(matches!(
        neither_turned_up(&mut session, walkover.id),
        Err(EditReportError::Withdrawn(number)) if number == walkover.number
    ));
}

#[test]
fn an_absence_starts_by_default_with_the_match_won_by_the_absence_of_the_opponent() {
    let mut session = knockout(&["Alice", "Bob", "Carol", "Dave"]);
    let (first, second) = first_pair(&session);
    let phase = session.first();
    let other = matches(&session)[1].clone();
    absent(&mut session, &first, 1, None, AbsenceKind::Absent).unwrap();
    session.report(phase, other.id, MatchResult::AWins).unwrap();
    let from = |session: &Session, name: &str| session.absent_from(phase, id_of(session, name));

    assert_eq!(session.first_open_round(phase), Some(round(2)));
    assert_eq!(from(&session, &second), Some(round(1)));
    assert_eq!(from(&session, names(&other.a)[0]), Some(round(2)));
}
