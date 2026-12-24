use tournament_engine::plugins::phase_format::Dutch;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{form::Editable as _, view::Scope};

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

/// The numbers of the last round of the first phase, and of each of its `groups`.
fn last_rounds(session: &Session, groups: usize) -> (Option<u32>, Vec<Option<u32>>) {
    let phase = session.first();
    let last = |of| session.last_round(of).map(NonZeroU32::get);
    let of_group = |division| last(MatchesOf::from(DivisionRef { phase, division }));
    (
        last(MatchesOf::phase(phase)),
        (0..groups).map(of_group).collect(),
    )
}

#[test]
fn the_last_round_of_a_phase_is_that_of_its_largest_group() {
    let mut session = Given::new()
        .entrants(&["A", "B", "C", "D", "E", "F", "G", "H", "I"])
        .divisions(2)
        .added();
    assert_eq!(last_rounds(&session, 0).0, None, "not started");
    session.start().unwrap();

    let (last, mut of_groups) = last_rounds(&session, 2);
    of_groups.sort();
    assert_eq!((last, of_groups), (Some(5), vec![Some(3), Some(5)]));
}

#[test]
fn the_last_round_follows_the_rounds_set_while_a_swiss_runs() {
    let mut session = Given::new()
        .entrants(&["A", "B", "C", "D", "E", "F", "G", "H"])
        .configured_format::<Dutch>(|config| config.with("rounds", 3_u32))
        .started();
    let phase = session.first();
    assert_eq!(
        last_rounds(&session, 0).0,
        Some(3),
        "before round 1 is paired"
    );
    session.pair_round(DivisionRef::first(phase)).unwrap();

    let mut form = session.phase_form_to_edit(phase).unwrap();
    form.enter(&ConfigPath::ROOT.field("format").field("rounds"), "5")
        .unwrap();
    session.edit_phase(phase, &form).unwrap();

    assert_eq!(last_rounds(&session, 0).0, Some(5));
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
