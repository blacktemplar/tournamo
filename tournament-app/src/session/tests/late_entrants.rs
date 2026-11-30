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
    assert_eq!(
        (entry.divisions, entry.smallest),
        (1, 0),
        "one division to join"
    );
    assert!(entry.kinds.contains(&AbsenceKind::HalfPointBye));

    let row = session
        .add_late_entrant(phase, 0, " Zoe ", "1600", AbsenceKind::Absent)
        .unwrap();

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
        .add_late_entrant(phase, 0, "Zoe", "", AbsenceKind::Absent)
        .unwrap();

    assert_eq!(by_pairing_number(&session).last().unwrap(), "Zoe");
}

#[test]
fn a_late_entrant_is_undone_as_an_action() {
    let mut session = monster_dyp();
    let phase = session.first();
    let row = session
        .add_late_entrant(phase, 0, "Zoe", "", AbsenceKind::Absent)
        .unwrap();

    assert_eq!(session.undo().unwrap(), Action::AddLateEntrant(row));
    assert!(!names(&session.entrants()).contains(&"Zoe"));
}

#[test]
fn a_late_entrant_is_refused_as_an_entrant_of_the_registration_is() {
    let mut session = monster_dyp();
    let phase = session.first();

    assert!(matches!(
        session.add_late_entrant(phase, 0, "alice", "", AbsenceKind::Absent),
        Err(LateEntrantError::Entrant(AddEntrantError::DuplicateName(name))) if name == "Alice"
    ));
    assert!(matches!(
        session.add_late_entrant(phase, 0, "Zoe", "lots", AbsenceKind::Absent),
        Err(LateEntrantError::Entrant(AddEntrantError::NoRating(_)))
    ));
}

#[test]
fn only_a_phase_drawn_round_by_round_takes_a_late_entrant() {
    let mut session = Given::new().started();
    let phase = session.first();

    assert_eq!(session.late_entry(phase), None);
    assert!(matches!(
        session.add_late_entrant(phase, 0, "Zoe", "", AbsenceKind::Absent),
        Err(LateEntrantError::NotTaken)
    ));
}
