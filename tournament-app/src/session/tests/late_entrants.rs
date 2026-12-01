use std::collections::HashSet;

use tournament_engine::AbsenceKind;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{error::LateEntrantError, people::Rating};

/// A Monster DYP of eight drawn by points, round by round, its entrants rated 1800 down to 1100
/// in steps of 100, in the order of their names.
fn monster_dyp() -> Session {
    let names = [
        "Alice", "Bob", "Carol", "Dave", "Eve", "Frank", "Grace", "Heidi",
    ];
    let mut session = Given::new()
        .entrants(&names)
        .configured_format::<MonsterDyp>(|format| format.with("swiss", true))
        .added();
    for (name, rating) in names.iter().zip((11..=18).rev()) {
        let id = id_of(&session, name);
        session.enter_rating(id, &format!("{rating}00")).unwrap();
    }
    session.start().unwrap();
    session
}

/// The names of the entrants of the only division of the first phase, by pairing number.
fn by_pairing_number(session: &Session) -> Vec<String> {
    let phase = &session.competition().phases()[&session.first()];
    phase.divisions()[0]
        .data()
        .rankings()
        .values()
        .map(|ranking| session.entrant_row(&ranking.entrants()[0]).name.unwrap())
        .collect()
}

#[test]
fn a_late_entrant_joins_at_the_pairing_number_their_rating_gives() {
    let mut session = monster_dyp();
    let phase = session.first();
    let entry = session.late_entry(phase).unwrap();
    assert!(entry.kinds.contains(&AbsenceKind::HalfPointBye));

    let joined = session
        .add_late_entrant(phase, " Zoe ", "1600", AbsenceKind::Absent)
        .unwrap();

    assert_eq!(joined.division, None, "one division");
    let row = joined.entrant;

    assert_eq!(row.name.as_deref(), Some("Zoe"));
    assert_eq!(row.rating.map(Rating::get), Some(1600.0));
    assert_eq!(
        by_pairing_number(&session),
        [
            "Alice", "Bob", "Carol", "Zoe", "Dave", "Eve", "Frank", "Grace", "Heidi"
        ]
    );
    assert!(names(&session.entrants()).contains(&"Zoe"));
}

#[test]
fn a_late_entrant_without_a_rating_joins_last() {
    let mut session = monster_dyp();
    let phase = session.first();

    session
        .add_late_entrant(phase, "Zoe", "", AbsenceKind::Absent)
        .unwrap();

    assert_eq!(by_pairing_number(&session).last().unwrap(), "Zoe");
}

#[test]
fn a_late_entrant_is_undone_as_an_action() {
    let mut session = monster_dyp();
    let phase = session.first();
    let joined = session
        .add_late_entrant(phase, "Zoe", "", AbsenceKind::Absent)
        .unwrap();

    assert_eq!(
        session.undo().unwrap(),
        Action::AddLateEntrant(joined.entrant)
    );
    assert!(!names(&session.entrants()).contains(&"Zoe"));
}

#[test]
fn a_late_entrant_is_refused_as_an_entrant_of_the_registration_is() {
    let mut session = monster_dyp();
    let phase = session.first();

    assert!(matches!(
        session.add_late_entrant(phase, "alice", "", AbsenceKind::Absent),
        Err(LateEntrantError::Entrant(AddEntrantError::DuplicateName(name))) if name == "Alice"
    ));
    assert!(matches!(
        session.add_late_entrant(phase, "Zoe", "lots", AbsenceKind::Absent),
        Err(LateEntrantError::Entrant(AddEntrantError::NoRating(_)))
    ));
}

#[test]
fn a_knockout_takes_no_late_entrant() {
    let mut session = Given::new().format(SingleElimination::ID).started();
    let phase = session.first();

    assert_eq!(session.late_entry(phase), None);
    assert!(matches!(
        session.add_late_entrant(phase, "Zoe", "", AbsenceKind::Absent),
        Err(LateEntrantError::NotTaken)
    ));
}

#[test]
fn a_late_entrant_joins_a_group_by_the_draw() {
    let mut session = Given::new()
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Eve", "Frank"])
        .divisions(2)
        .started();
    let phase = session.first();
    assert_eq!(
        session.late_entry(phase).map(|entry| entry.kinds),
        Some(vec![AbsenceKind::Absent]),
        "a round robin leaves no round out"
    );

    let joined = session
        .add_late_entrant(phase, "Zoe", "", AbsenceKind::Absent)
        .unwrap();

    let division = joined.division.expect("one of two groups").division;
    let group = session.rounds(MatchesOf {
        phase,
        division: Some(division),
    });
    assert_eq!(group.len(), 3, "four play three rounds, as three did");
}

#[test]
fn random_rounds_take_a_late_entrant_absent_from_the_rounds_under_way() {
    let mut session = Given::new()
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Eve", "Frank"])
        .configured_format::<RandomRounds>(|format| format.with("rounds", 3))
        .started();
    let phase = session.first();
    assert_eq!(
        session.late_entry(phase).map(|entry| entry.kinds),
        Some(vec![AbsenceKind::Absent]),
        "random rounds give no bye asked for"
    );

    session
        .add_late_entrant(phase, "Zoe", "", AbsenceKind::Absent)
        .unwrap();

    assert_eq!(session.rounds(session.all()).len(), 3, "the rounds stay");
    let zoe = id_of(&session, "Zoe");
    let played: Vec<_> = matches(&session)
        .into_iter()
        .filter(|row| row.a.iter().chain(&row.b).any(|entrant| entrant.id == zoe))
        .collect();
    assert_eq!(played.len(), 2, "round 1 is under way");
}

#[test]
fn an_entrant_with_a_catch_up_plays_one_match_at_a_time() {
    let mut session = Given::new()
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Eve", "Frank"])
        .started();
    let phase = session.first();
    // the first two rounds and one match of the third
    for row in matches(&session).into_iter().take(7) {
        session.report(phase, row.id, MatchResult::AWins).unwrap();
    }

    session
        .add_late_entrant(phase, "Zoe", "", AbsenceKind::Absent)
        .unwrap();

    let all = matches(&session);
    assert!(
        all.iter().any(|row| row.catch_up),
        "a catch-up in the rounds played"
    );
    let playable = session.playable(session.all());
    let entrants: Vec<_> = playable
        .iter()
        .flat_map(|row| row.a.iter().chain(&row.b))
        .map(|entrant| entrant.id)
        .collect();
    let distinct: HashSet<_> = entrants.iter().collect();
    assert_eq!(
        distinct.len(),
        entrants.len(),
        "one match of each entrant at a time"
    );
    assert!(names(&session.entrants()).contains(&"Zoe"));
}
