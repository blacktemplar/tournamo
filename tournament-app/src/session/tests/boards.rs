use tournament_engine::plugins::phase_format::{Dutch, MonsterDyp};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    form::End,
    view::{Board, ListedMatch, RoundOf, Scope},
};

const EIGHT: [&str; 8] = [
    "Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Grace", "Heidi",
];

/// `given`, started, playing a round at once.
fn at_once(given: Given) -> Session {
    let mut session = given.started();
    assert!(session.set_round_at_once(true));
    session
}

/// The board, if numbered, and the number of each of `matches`.
fn boards<'a>(
    matches: impl IntoIterator<Item = (&'a Option<Board>, &'a MatchRow)>,
) -> Vec<(usize, usize)> {
    let board = |board: &Option<Board>| match board {
        Some(Board::Number(number)) => *number,
        other => panic!("not a numbered board: {other:?}"),
    };
    matches
        .into_iter()
        .map(|(at, row)| (board(at), row.number))
        .collect()
}

fn listed(matches: &[ListedMatch]) -> Vec<(usize, usize)> {
    boards(matches.iter().map(|listed| (&listed.board, &listed.row)))
}

/// The board and the number of each match upcoming in `scope`.
fn upcoming(session: &Session, scope: Scope) -> Vec<(usize, usize)> {
    let floor = session.floor(scope, "", usize::MAX);
    boards(floor.upcoming.iter().map(|next| (&next.board, &next.row)))
}

/// Reports the matches numbered `numbers`, each won by side A.
fn win(session: &mut Session, numbers: impl IntoIterator<Item = usize>) {
    for number in numbers {
        let id = numbered(session, number);
        session
            .report(session.first(), id, MatchResult::AWins)
            .unwrap();
    }
}

fn division(session: &Session, division: usize) -> DivisionRef {
    DivisionRef {
        phase: session.first(),
        division,
    }
}

/// Each match is at its board, by round and board, whatever is more urgent.
#[test]
fn the_floor_orders_the_matches_by_round_then_board() {
    let mut session = at_once(Given::new());
    let all = [(1, 1), (2, 2), (1, 3), (2, 4), (1, 5), (2, 6)];
    assert_eq!(upcoming(&session, Scope::Competition), all);

    win(&mut session, [1]);

    assert_eq!(upcoming(&session, Scope::Competition), all[1..]);
    let shown = session.floor(Scope::Competition, "", 2).upcoming;
    assert_eq!(
        boards(shown.iter().map(|next| (&next.board, &next.row))),
        all[1..3]
    );
}

#[test]
fn one_match_after_another_is_the_default_and_the_setting_is_undone_and_saved() {
    let mut session = Given::new().started();
    assert!(!session.plays_round_at_once());
    let floor = session.floor(Scope::Competition, "", usize::MAX);
    assert!(floor.upcoming.iter().all(|next| next.board.is_none()));
    assert!(!session.set_round_at_once(false));

    session.set_places(&["Table 1"]).unwrap();
    session.set_round_at_once(true);
    assert_eq!(session.places(), ["Table 1"], "the places stay");
    session.set_places(&["Table 1", "Table 2"]).unwrap();
    assert!(session.plays_round_at_once(), "and so does the setting");

    let storage = MemoryStorage::default();
    now(session.save(&storage)).unwrap();
    let loaded = now(Session::load(&storage, session.key())).unwrap();
    assert!(loaded.plays_round_at_once());
    session.undo().unwrap();
    assert_eq!(session.undo().unwrap(), Action::SetPlaces);
    assert!(!session.plays_round_at_once());
}

#[test]
fn boards_take_the_names_of_the_places_listed_in_order() {
    let mut session = at_once(Given::new().entrants(&EIGHT));
    session.set_places(&["Stage", "Table 7"]).unwrap();

    let floor = session.floor(Scope::Competition, "", 4);

    let boards: Vec<_> = floor.upcoming.into_iter().map(|next| next.board).collect();
    assert_eq!(
        boards,
        [
            Some(Board::Place("Stage".to_owned())),
            Some(Board::Place("Table 7".to_owned())),
            Some(Board::Number(3)),
            Some(Board::Number(4)),
        ]
    );
}

#[test]
fn a_match_started_before_stays_started_and_is_at_its_place_once_changed_back() {
    let mut session = Given::new().started();
    let phase = session.first();
    session.set_places(&["Court 1"]).unwrap();
    let first = numbered(&session, 1);
    session.start_match(phase, first, Some("Court 1")).unwrap();

    session.set_round_at_once(true);
    let floor = session.floor(Scope::Competition, "", usize::MAX);
    let [playing] = &floor.playing[..] else {
        panic!("one match is played: {:?}", floor.playing)
    };
    assert_eq!(playing.listed.row.id, first);
    assert_eq!(playing.listed.row.place, None, "its board says where");
    let board = Board::Place("Court 1".to_owned());
    assert_eq!(playing.listed.board, Some(board));

    session.set_round_at_once(false);
    let floor = session.floor(Scope::Competition, "", usize::MAX);
    assert_eq!(floor.playing[0].listed.row.id, first);
    assert_eq!(floor.playing[0].listed.board, None);
}

/// Each group keeps its boards, whichever pairs first and whatever round the others are at.
#[test]
fn the_boards_are_counted_through_the_groups_of_a_phase() {
    let mut session = at_once(Given::new().entrants(&EIGHT).divisions(2).format(Dutch::ID));
    let second = division(&session, 1);

    session.pair_round(second).unwrap();
    let all = Scope::Competition;
    assert_eq!(upcoming(&session, all), [(3, 1), (4, 2)]);
    session.pair_round(division(&session, 0)).unwrap();
    assert_eq!(upcoming(&session, all), [(1, 3), (2, 4), (3, 1), (4, 2)]);

    win(&mut session, [1, 2]);
    session.pair_round(second).unwrap();
    assert_eq!(upcoming(&session, all), [(1, 3), (2, 4), (3, 5), (4, 6)]);
    let alone = Scope::Division(second);
    assert_eq!(upcoming(&session, alone), [(3, 5), (4, 6)]);
    let all = session.round(session.all(), round(1)).unwrap().matches;
    let numbers: Vec<_> = all.iter().map(|row| row.number).collect();
    assert_eq!(
        numbers,
        [3, 4, 1, 2],
        "the groups' boards one after the other"
    );
}

/// A match of two against two seats four, also where the group before has paired nothing yet.
#[test]
fn a_group_keeps_its_boards_while_the_one_before_pairs_teams_of_two() {
    let given = Given::new()
        .entrants(&EIGHT)
        .divisions(2)
        .configured_format::<MonsterDyp>(|format| format.with("swiss", true));
    let mut session = at_once(given);
    session.pair_round(division(&session, 1)).unwrap();
    assert_eq!(upcoming(&session, Scope::Competition), [(2, 1)]);

    session.pair_round(division(&session, 0)).unwrap();

    assert_eq!(upcoming(&session, Scope::Competition), [(1, 2), (2, 1)]);
}

/// Two phases side by side each count their boards from 1.
#[test]
fn two_phases_count_their_boards_each() {
    let mut session = Given::new().entrants(&EIGHT).added();
    let mut first = session.phase_form_to_edit(session.first()).unwrap();
    first.enter_place(0, End::To, "4");
    session.edit_phase(session.first(), &first).unwrap();
    let mut second = session.phase_form().unwrap();
    second.choose_source(0, None);
    second.enter_place(0, End::From, "5");
    session.add_phase(&second).unwrap();
    session.start().unwrap();
    session.set_round_at_once(true);

    let first_round: Vec<_> = upcoming(&session, Scope::Competition)[..4].to_vec();

    let boards: Vec<_> = first_round.iter().map(|(board, _)| *board).collect();
    assert_eq!(boards, [1, 1, 2, 2]);
}

/// Two swapped by hand change their opponents, and nobody else their board.
#[test]
fn a_match_changed_by_hand_keeps_its_board() {
    let mut session = at_once(Given::new().entrants(&EIGHT).format(Dutch::ID));
    pair(&mut session);
    let of = RoundOf {
        division: session.only(),
        round: round(1),
    };
    let mut pairing = session.round_pairing(of).unwrap();
    let (first, third) = (pairing.matches[0].b.clone(), pairing.matches[2].b.clone());
    pairing.matches[0].b = third;
    pairing.matches[2].b = first;

    session.change_round(of, &pairing).unwrap();

    let expected = [(1, 5), (2, 2), (3, 6), (4, 4)];
    assert_eq!(upcoming(&session, Scope::Competition), expected);
    let view = session.rounds_view(session.all(), None, "").unwrap();
    assert_eq!(listed(&view.matches), expected);
    let card = session.division_rounds(session.only()).unwrap();
    assert_eq!(listed(&card.rounds[0].matches), expected);
}

#[test]
fn a_round_unpaired_and_paired_again_has_its_boards_from_the_first() {
    let mut session = at_once(Given::new().entrants(&EIGHT).format(Dutch::ID));
    pair(&mut session);
    let before = upcoming(&session, Scope::Competition);

    session.unpair_round(session.only()).unwrap();
    assert_eq!(upcoming(&session, Scope::Competition), []);
    pair(&mut session);

    let after = upcoming(&session, Scope::Competition);
    let only_boards = |boards: &[(usize, usize)]| boards.iter().map(|b| b.0).collect::<Vec<_>>();
    assert_eq!(only_boards(&after), only_boards(&before));
}

/// A bracket's boards follow the numbers of its matches, whichever sides are known first.
#[test]
fn a_bracket_is_played_by_the_numbers_of_its_matches() {
    let mut session = at_once(Given::new().entrants(&EIGHT).format(SingleElimination::ID));
    win(&mut session, [3, 4, 1, 2]);

    assert_eq!(upcoming(&session, Scope::Competition), [(1, 5), (2, 6)]);
}

#[test]
fn the_matches_a_typed_result_finds_have_their_boards() {
    let session = at_once(Given::new());

    let floor = session.floor(Scope::Competition, "2 1", 0);

    assert_eq!(listed(&floor.found), [(2, 2)]);
}
