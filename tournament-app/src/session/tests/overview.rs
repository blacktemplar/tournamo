#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::view::Scope;

/// Reports every match of the first phase, each won by the entrant first by name.
fn play_out(session: &mut Session) {
    while let Some(open) = session.playable(session.all()).first().cloned() {
        let result = if names(&open.a) < names(&open.b) {
            MatchResult::AWins
        } else {
            MatchResult::BWins
        };
        session.report(session.first(), open.id, result).unwrap();
    }
}

#[test]
fn the_checklist_follows_what_is_set_up() {
    let mut session = Session::new("cup");
    let checklist = session.checklist();
    assert_eq!((checklist.entrants, checklist.rated), (0, 0));
    assert!(!checklist.has_entrants() && !checklist.is_played());
    assert!(matches!(checklist.refusal, Some(StartError::NoPhase(_))));

    session.add_entrants("Alice;1800\nBob").unwrap();
    let checklist = session.checklist();
    assert_eq!((checklist.entrants, checklist.rated), (2, 1));
    assert!(checklist.has_entrants() && !checklist.is_played());

    let draft = session.phase_draft(RoundRobin::ID).unwrap();
    session.add_phase(&form(draft)).unwrap();
    let checklist = session.checklist();
    assert!(checklist.has_entrants() && checklist.is_played());
    assert!(checklist.refusal.is_none());
}

#[test]
fn the_checklist_says_why_the_start_waits_for_entrants() {
    let session = Given::new().entrants(&["Alice"]).added();

    let checklist = session.checklist();

    assert!(checklist.is_played() && !checklist.has_entrants());
    assert!(matches!(
        checklist.refusal,
        Some(StartError::TooFewEntrants)
    ));
}

#[test]
fn the_current_round_is_the_earliest_with_a_match_to_play() {
    let mut session = Given::new().added();
    assert_eq!(session.current_round(session.first()), None, "not started");
    session.start().unwrap();
    let current = |session: &Session| {
        session
            .current_round(session.first())
            .map(|summary| (summary.round.get(), summary.open))
    };
    assert_eq!(current(&session), Some((1, 2)));

    session
        .report(session.first(), numbered(&session, 1), MatchResult::AWins)
        .unwrap();
    assert_eq!(current(&session), Some((1, 1)));
    session
        .report(session.first(), numbered(&session, 2), MatchResult::AWins)
        .unwrap();
    assert_eq!(current(&session), Some((2, 2)));

    play_out(&mut session);
    assert_eq!(current(&session), None, "finished");
}

#[test]
fn the_podium_stands_once_the_ranking_is_final() {
    let mut session = Given::new().started();
    assert_eq!(session.podium(), None);

    play_out(&mut session);

    let podium = session.podium().unwrap();
    let places: Vec<_> = podium
        .iter()
        .map(|row| (row.place.get(), names(&row.entrants)[0], row.medal))
        .collect();
    assert_eq!(
        places,
        [
            (1, "Alice", Some(Medal::Gold)),
            (2, "Bob", Some(Medal::Silver)),
            (3, "Carol", Some(Medal::Bronze))
        ]
    );
    assert!(session.due(Scope::Competition).is_empty());
}
