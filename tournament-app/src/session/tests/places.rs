use tournament_engine::plugins::phase_format::{Dutch, MonsterDyp};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    error::{
        ChangeRoundError, EditPhaseError, EditReportError, PlacesError, StartMatchError,
        UndoReportError, UnpairError, UnstartPhaseError, WithdrawError,
    },
    view::{Floor, RoundOf, Turn},
};

const NOON: Timestamp = Timestamp::from_unix_millis(1_764_000_000_000);
const A_MINUTE_LATER: Timestamp = Timestamp::from_unix_millis(1_764_000_060_000);

/// `given`, started, with the courts 1 and 2 open.
fn on_courts(given: Given) -> Session {
    let mut session = given.started();
    assert!(session.set_places(&["Court 1", "Court 2"]).unwrap());
    session
}

/// Starts the match numbered `number` of the first phase at `place`.
fn start(session: &mut Session, number: usize, place: &str) -> Result<bool, StartMatchError> {
    let id = numbered(session, number);
    session.start_match(session.first(), id, Some(place))
}

/// Takes back the start of the match numbered `number` of the first phase.
fn take_back(session: &mut Session, number: usize) -> bool {
    let id = numbered(session, number);
    session.take_back_start(session.first(), id)
}

fn floor(session: &Session) -> Floor {
    session.floor(Scope::Competition, "", usize::MAX)
}

/// The matches played, each by its place, empty for none, and its number.
fn playing(session: &Session) -> Vec<(String, usize)> {
    floor(session)
        .playing
        .into_iter()
        .map(|playing| playing.listed.row)
        .map(|row| (row.place.unwrap_or_default(), row.number))
        .collect()
}

fn on(place: &str, number: usize) -> (String, usize) {
    (place.to_owned(), number)
}

/// The matches ready, in the order listed.
fn ready_rows(session: &Session) -> Vec<MatchRow> {
    let upcoming = floor(session).upcoming.into_iter();
    upcoming
        .filter(|next| matches!(next.turn, Turn::Ready { .. }))
        .map(|next| next.row)
        .collect()
}

/// Their numbers.
fn ready(session: &Session) -> Vec<usize> {
    ready_rows(session).iter().map(|row| row.number).collect()
}

fn report(session: &mut Session, number: usize, result: MatchResult) {
    let id = numbered(session, number);
    session.report(session.first(), id, result).unwrap();
}

#[test]
fn a_match_started_leaves_the_ready_and_its_result_frees_the_place() {
    let mut session = on_courts(Given::new());
    assert_eq!(floor(&session).free, ["Court 1", "Court 2"]);
    assert_eq!(ready(&session), [1, 2]);

    session.set_clock(|| NOON);
    assert!(start(&mut session, 1, "Court 2").unwrap());

    assert_eq!(playing(&session), [on("Court 2", 1)]);
    assert_eq!(floor(&session).playing[0].since, Some(NOON));
    assert_eq!(floor(&session).free, ["Court 1"]);
    assert_eq!(ready(&session), [2]);
    assert_eq!(session.ready_count(), 1);
    let upcoming = floor(&session).upcoming;
    assert!(
        matches!(&upcoming[1].turn, Turn::Blocked(by) if by.len() == 1 && by[0].1 == 1),
        "a player of the matches after it plays"
    );

    report(&mut session, 1, MatchResult::AWins);
    assert_eq!(playing(&session), []);
    assert_eq!(floor(&session).free, ["Court 1", "Court 2"]);
}

/// A match needs no place to be started, nor a start to be given a result.
#[test]
fn without_places_matches_are_started_at_none() {
    let mut session = Given::new().started();
    let (phase, first) = (session.first(), numbered(&session, 1));
    assert!(floor(&session).playing.is_empty());
    assert!(floor(&session).free.is_empty());

    session.set_clock(|| NOON);
    assert!(session.start_match(phase, first, None).unwrap());
    assert!(!session.start_match(phase, first, None).unwrap());

    assert_eq!(playing(&session), [on("", 1)]);
    assert!(floor(&session).playing[0].listed.row.playing);
    assert_eq!(floor(&session).playing[0].since, Some(NOON));
    assert_eq!(ready(&session), [2]);
    report(&mut session, 2, MatchResult::AWins);
    report(&mut session, 1, MatchResult::AWins);
    assert_eq!(playing(&session), []);
}

/// Those at no place come last, also after one at a place closed since.
#[test]
fn the_matches_played_are_in_the_order_of_the_places() {
    let mut session = on_courts(Given::new().entrants(&["A", "B", "C", "D", "E", "F", "G", "H"]));
    let [first, second, third, fourth] = ready(&session)[..] else {
        panic!("four are ready")
    };
    let id = numbered(&session, first);
    session.start_match(session.first(), id, None).unwrap();
    start(&mut session, second, "Court 1").unwrap();
    session.set_places(&["Court 2", "Court 3"]).unwrap();
    start(&mut session, third, "Court 3").unwrap();
    start(&mut session, fourth, "Court 2").unwrap();

    assert_eq!(
        playing(&session),
        [
            on("Court 2", fourth),
            on("Court 3", third),
            on("Court 1", second),
            on("", first)
        ]
    );
}

/// Another match may be played at its place by then.
#[test]
fn a_match_reopened_is_played_again_where_it_was_started() {
    let mut session = on_courts(Given::new());
    let (phase, first) = (session.first(), numbered(&session, 1));
    start(&mut session, 1, "Court 1").unwrap();
    report(&mut session, 1, MatchResult::AWins);
    start(&mut session, 2, "Court 1").unwrap();

    session.undo_report(phase, first).unwrap();

    assert_eq!(playing(&session), [on("Court 1", 1), on("Court 1", 2)]);
    assert_eq!(floor(&session).free, ["Court 2"]);
    assert!(start(&mut session, 2, "Court 2").unwrap());
    assert_eq!(playing(&session), [on("Court 1", 1), on("Court 2", 2)]);
}

#[test]
fn a_round_is_unpaired_once_the_starts_of_its_matches_are_taken_back() {
    let mut session = on_courts(Given::new().format(Dutch::ID));
    pair(&mut session);
    start(&mut session, 2, "Court 1").unwrap();
    start(&mut session, 1, "Court 2").unwrap();
    assert!(!session.rounds_to_unpair(session.first()).is_empty());

    let refused = session.unpair_round(session.only()).unwrap_err();
    assert!(matches!(&refused, UnpairError::MatchesStarted(numbers) if *numbers == [1, 2]));
    assert_eq!(
        refused.to_string(),
        "matches 1, 2 have started; take back their starts first"
    );

    assert!(take_back(&mut session, 1));
    assert!(matches!(
        session.unpair_round(session.only()),
        Err(UnpairError::MatchesStarted(numbers)) if numbers == [2]
    ));
    assert!(take_back(&mut session, 2));
    session.unpair_round(session.only()).unwrap();
}

/// Results are named first, as they have to be taken back first.
#[test]
fn a_round_with_a_result_and_a_match_started_is_not_unpaired_for_the_result() {
    let mut session = on_courts(Given::new().format(Dutch::ID));
    pair(&mut session);
    start(&mut session, 1, "Court 1").unwrap();
    report(&mut session, 2, MatchResult::AWins);

    assert!(matches!(
        session.unpair_round(session.only()),
        Err(UnpairError::DependedOnBy(numbers)) if numbers == [2]
    ));
}

#[test]
fn a_round_is_changed_by_hand_but_for_the_matches_started() {
    let mut session = on_courts(Given::new().format(Dutch::ID));
    pair(&mut session);
    let of = RoundOf {
        division: session.only(),
        round: NonZeroU32::MIN,
    };
    let mut pairing = session.round_pairing(of).unwrap();
    let (first, rest) = pairing.matches.split_first_mut().unwrap();
    std::mem::swap(&mut first.a, &mut rest[0].a);
    start(&mut session, 1, "Court 1").unwrap();

    assert!(matches!(
        session.change_round(of, &pairing),
        Err(ChangeRoundError::MatchesStarted(numbers)) if numbers == [1]
    ));

    take_back(&mut session, 1);
    session.change_round(of, &pairing).unwrap();
}

/// The final started keeps the results it was scheduled on, the phase as it is, and its start.
#[test]
fn what_scheduled_a_match_started_is_not_changed() {
    let mut session = on_courts(Given::new().format(SingleElimination::ID));
    let phase = session.first();
    let semifinal = numbered(&session, 1);
    start(&mut session, 1, "Court 2").unwrap();
    assert!(matches!(
        session.unstart_phase_refusal(phase),
        Some(UnstartPhaseError::MatchesStarted(numbers)) if numbers == [1]
    ));
    report(&mut session, 1, MatchResult::AWins);
    report(&mut session, 2, MatchResult::AWins);
    let r#final = ready_rows(&session)[0].clone();
    session.start_match(phase, r#final.id, None).unwrap();

    assert!(matches!(
        session.undo_report(phase, semifinal),
        Err(UndoReportError::MatchesStarted(numbers)) if numbers == [r#final.number]
    ));
    let mut form = session.edit_form(phase, semifinal).unwrap();
    form.choose(&[], Some(MatchResult::BWins));
    assert!(matches!(
        session.edit_report(&form),
        Err(EditReportError::MatchesStarted(numbers)) if numbers == [r#final.number]
    ));

    assert!(session.take_back_start(phase, r#final.id));
    session.edit_report(&form).unwrap();
    assert_eq!(playing(&session), []);
}

/// The withdrawal decided the first semifinal, and the second gave the final.
#[test]
fn a_withdrawal_and_a_phase_a_match_started_depends_on_are_kept() {
    let mut session = Given::new().format(SingleElimination::ID).started();
    let phase = session.first();
    let alice = id_of(&session, "Alice");
    session.withdraw(alice).unwrap();
    let semifinal = ready_rows(&session)[0].clone();
    session
        .report(phase, semifinal.id, MatchResult::AWins)
        .unwrap();
    let r#final = ready_rows(&session)[0].clone();
    session.start_match(phase, r#final.id, None).unwrap();
    assert!(matches!(
        session.reinstate(alice),
        Err(WithdrawError::MatchesStarted(numbers)) if numbers == [r#final.number]
    ));

    // its teams are pairs, so it schedules no match of single entrants
    let mut session = Given::new().started();
    let (phase, first) = (session.first(), numbered(&session, 1));
    session.start_match(phase, first, None).unwrap();
    let draft = session.phase_draft(MonsterDyp::ID).unwrap();
    assert!(matches!(
        session.edit_phase(phase, &form(draft)),
        Err(EditPhaseError::MatchesStarted(numbers)) if numbers == [1]
    ));
}

#[test]
fn a_result_is_corrected_in_place_with_a_later_match_started() {
    let mut session = on_courts(Given::new());
    let phase = session.first();
    report(&mut session, 1, MatchResult::AWins);
    report(&mut session, 2, MatchResult::AWins);
    start(&mut session, 3, "Court 1").unwrap();

    let mut form = session.edit_form(phase, numbered(&session, 1)).unwrap();
    form.choose(&[], Some(MatchResult::BWins));
    session.correct_report(&form).unwrap();

    assert_eq!(playing(&session), [on("Court 1", 3)]);
}

#[test]
fn a_match_moves_to_another_place_and_its_start_is_taken_back() {
    let mut session = on_courts(Given::new());
    let (phase, first) = (session.first(), numbered(&session, 1));
    session.set_clock(|| NOON);
    start(&mut session, 1, "Court 1").unwrap();
    assert!(!start(&mut session, 1, "Court 1").unwrap(), "it is there");

    session.set_clock(|| A_MINUTE_LATER);
    assert!(start(&mut session, 1, "Court 2").unwrap());
    assert_eq!(playing(&session), [on("Court 2", 1)]);
    assert_eq!(floor(&session).playing[0].since, Some(NOON), "it goes on");
    assert_eq!(floor(&session).free, ["Court 1"]);

    assert!(session.take_back_start(phase, first));
    assert_eq!(playing(&session), []);
    assert_eq!(ready(&session), [1, 2]);
    assert!(!session.take_back_start(phase, first), "it is not played");
}

#[test]
fn undo_and_redo_walk_through_the_starts() {
    let mut session = on_courts(Given::new());
    start(&mut session, 1, "Court 1").unwrap();
    start(&mut session, 1, "Court 2").unwrap();
    take_back(&mut session, 1);
    let started = |place: &str| Action::StartMatch {
        number: Some(1),
        place: Some(place.to_owned()),
    };

    assert_eq!(session.undo().unwrap(), Action::TakeBackStart(Some(1)));
    assert_eq!(playing(&session), [on("Court 2", 1)]);
    assert_eq!(session.undo().unwrap(), started("Court 2"));
    assert_eq!(playing(&session), [on("Court 1", 1)]);
    assert_eq!(session.undo().unwrap(), started("Court 1"));
    assert_eq!(playing(&session), []);
    assert_eq!(session.undo().unwrap(), Action::SetPlaces);
    assert!(session.places().is_empty());
    assert_eq!(session.redo().unwrap(), Action::SetPlaces);
    assert_eq!(session.redo().unwrap(), started("Court 1"));
    assert_eq!(playing(&session), [on("Court 1", 1)]);
}

/// Another session may unpair the round of a match whose start was taken back, which the session
/// that did shows as its next to undo.
#[test]
fn a_start_taken_back_of_a_match_no_longer_there_is_named_without_its_number() {
    let storage = MemoryStorage::default();
    let mut session = on_courts(Given::new().format(Dutch::ID));
    pair(&mut session);
    start(&mut session, 1, "Court 1").unwrap();
    take_back(&mut session, 1);
    now(session.save(&storage)).unwrap();
    let mut other = now(Session::load(&storage, session.key())).unwrap();
    other.unpair_round(other.only()).unwrap();
    now(other.save(&storage)).unwrap();
    now(session.catch_up(&storage)).unwrap();

    assert_eq!(session.next_undo(), Some(Action::TakeBackStart(None)));
    assert!(session.undo().is_err());
}

#[test]
fn a_place_closed_keeps_its_match_until_it_is_finished_and_takes_no_other() {
    let mut session = on_courts(Given::new());
    start(&mut session, 1, "Court 1").unwrap();

    assert!(session.set_places(&["Court 2"]).unwrap());

    assert_eq!(playing(&session), [on("Court 1", 1)]);
    assert_eq!(floor(&session).free, ["Court 2"]);
    report(&mut session, 1, MatchResult::AWins);
    assert_eq!(playing(&session), []);
    assert!(matches!(
        start(&mut session, 2, "Court 1"),
        Err(StartMatchError::NoPlace(place)) if place == "Court 1"
    ));
}

#[test]
fn a_match_is_not_started_where_it_cannot_be_played() {
    let mut session = on_courts(Given::new());
    let phase = session.first();
    let elsewhere = numbered(&Given::new().started(), 1);
    start(&mut session, 1, "Court 1").unwrap();

    assert!(matches!(
        start(&mut session, 2, "Court 1"),
        Err(StartMatchError::Taken { place, number: 1 }) if place == "Court 1"
    ));
    assert!(matches!(
        start(&mut session, 3, "Court 2"),
        Err(StartMatchError::Playing(1))
    ));
    assert!(matches!(
        start(&mut session, 2, "Court 3"),
        Err(StartMatchError::NoPlace(_))
    ));
    report(&mut session, 2, MatchResult::AWins);
    assert!(matches!(
        start(&mut session, 2, "Court 2"),
        Err(StartMatchError::Finished)
    ));
    assert!(matches!(
        session.start_match(phase, elsewhere, None),
        Err(StartMatchError::NoMatch)
    ));
    assert_eq!(playing(&session), [on("Court 1", 1)]);
}

/// The order of play is a suggestion: a match of a later round may go on first. It blocks the
/// others of its players then, until its start is taken back.
#[test]
fn a_match_goes_on_ahead_of_its_turn_and_blocks_the_others_of_its_players() {
    let mut session = on_courts(Given::new().entrants(&["A", "B", "C", "D", "E", "F"]));
    let before = ready(&session);
    let last = matches(&session).pop().unwrap();
    let of_last = |row: &MatchRow| {
        let mut entrants = row.a.iter().chain(&row.b);
        entrants.any(|entrant| last.a.contains(entrant) || last.b.contains(entrant))
    };

    assert!(start(&mut session, last.number, "Court 1").unwrap());

    assert_eq!(playing(&session), [on("Court 1", last.number)]);
    let after = floor(&session);
    assert!(after.ready_count < before.len());
    assert_eq!(session.ready_count(), after.ready_count);
    for next in &after.upcoming {
        let blocked = matches!(
            &next.turn,
            Turn::Blocked(by) if by.iter().all(|(_, number)| *number == last.number)
        );
        assert_eq!(blocked, of_last(&next.row), "{:?}", next.turn);
    }
    take_back(&mut session, last.number);
    assert_eq!(ready(&session), before);
}

#[test]
fn places_have_names_of_their_own() {
    let mut session = Session::new("cup");

    assert!(session.set_places(&["  Centre   Court ", "2"]).unwrap());
    assert_eq!(session.places(), ["Centre Court", "2"]);
    assert!(!session.set_places(&["Centre Court", "2"]).unwrap());
    assert!(session.set_places(&["2", "Centre Court"]).unwrap());

    assert!(matches!(
        session.set_places(&["1", " "]),
        Err(PlacesError::EmptyName)
    ));
    assert!(matches!(
        session.set_places(&["court", "Court"]),
        Err(PlacesError::Twice(name)) if name == "Court"
    ));
    assert!(matches!(
        session.set_places(&["x".repeat(MAX_NAME + 1)]),
        Err(PlacesError::NameTooLong)
    ));
    assert_eq!(session.places(), ["2", "Centre Court"]);
}

#[test]
fn a_typed_name_finds_the_match_played_first() {
    let mut session = on_courts(Given::new());
    start(&mut session, 2, "Court 1").unwrap();
    let row = floor(&session).playing[0].listed.row.clone();
    let name = row.a[0].name.clone().unwrap();

    let entered = session.read_entered(Scope::Competition, &name);

    assert_eq!(entered.found[0].id, row.id);
    assert_eq!(entered.found.len(), 3);
}

/// The matches started are saved, and a floor of a group shows only its own.
#[test]
fn the_matches_started_are_saved_and_shown_by_group() {
    let given = Given::new()
        .entrants(&[
            "Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Grace", "Heidi",
        ])
        .divisions(2);
    let mut session = on_courts(given);
    let rows = ready_rows(&session);
    let of = |division| {
        let mut rows = rows.iter();
        rows.find(|row| row.division == division).unwrap().number
    };
    let (a, b) = (of(0), of(1));
    start(&mut session, a, "Court 1").unwrap();
    start(&mut session, b, "Court 2").unwrap();

    let session = Session::import(&session.export(), "", &[]).unwrap();

    assert_eq!(playing(&session), [on("Court 1", a), on("Court 2", b)]);
    let second = Scope::Division(DivisionRef {
        phase: session.first(),
        division: 1,
    });
    let numbers: Vec<_> = session
        .floor(second, "", 0)
        .playing
        .iter()
        .map(|playing| playing.listed.row.number)
        .collect();
    assert_eq!(numbers, [b]);
}

#[test]
fn places_are_added_by_a_word_and_a_number_filling_gaps() {
    let mut session = Given::new().started();

    let added = session.add_places(" Court ", "3").unwrap();
    assert_eq!(added, ["Court 1", "Court 2", "Court 3"]);
    assert!(session.remove_place("Court 2").unwrap());
    assert_eq!(
        session.add_places("court", "2").unwrap(),
        ["court 2", "court 4"]
    );
    assert_eq!(
        session.add_places("Centre Court", " ").unwrap(),
        ["Centre Court"]
    );

    let places = ["Court 1", "Court 3", "court 2", "court 4", "Centre Court"];
    assert_eq!(session.places(), places);
    session.undo().unwrap();
    assert_eq!(
        session.places(),
        places[..4],
        "each time is an action of its own"
    );
}

#[test]
fn places_are_not_added_without_a_name_or_a_number_that_fits() {
    let mut session = on_courts(Given::new());

    assert!(matches!(
        session.add_places(" ", "2"),
        Err(PlacesError::EmptyName)
    ));
    for count in ["0", "101", "-1", "two"] {
        assert!(matches!(
            session.add_places("Court", count),
            Err(PlacesError::Count)
        ));
    }
    assert!(matches!(
        session.add_places("COURT 1", ""),
        Err(PlacesError::Twice(_))
    ));
    assert_eq!(session.places(), ["Court 1", "Court 2"]);
}

/// Every list naming a match names its place, a finished match none.
#[test]
fn the_rows_of_a_match_name_its_place_until_it_has_a_result() {
    let mut session = on_courts(Given::new());
    let place_in_rounds = |session: &Session| {
        let of = MatchesOf {
            phase: session.first(),
            division: None,
        };
        let view = session.rounds_view(of, None, "").unwrap();
        view.matches[0].row.place.clone()
    };
    assert_eq!(place_in_rounds(&session), None);

    start(&mut session, 1, "Court 2").unwrap();
    assert_eq!(place_in_rounds(&session).as_deref(), Some("Court 2"));

    report(&mut session, 1, MatchResult::AWins);
    assert_eq!(place_in_rounds(&session), None);
}
