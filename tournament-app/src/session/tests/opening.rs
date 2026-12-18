//! What a start opens, and what a result is said to have done.

use tournament_engine::plugins::phase_format::Dutch;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    form::{Editable as _, End},
    view::{Finished, MovedTo, OpeningView, Reported},
};

/// A started phase opens on what shows its draw: a knockout's bracket, the rounds of a format
/// pairing round by round, the cross table of a round robin, of groups too.
#[test]
fn a_started_phase_opens_on_the_view_showing_its_draw() {
    let opening = |given: Given| {
        let session = given.started();
        session.opening_view(session.first())
    };
    assert_eq!(
        opening(Given::new().format(SingleElimination::ID)),
        Some(OpeningView::Bracket)
    );
    assert_eq!(
        opening(Given::new().format(DoubleElimination::ID)),
        Some(OpeningView::Bracket)
    );
    assert_eq!(
        opening(Given::new().format(Dutch::ID)),
        Some(OpeningView::Rounds)
    );
    assert_eq!(opening(Given::new()), Some(OpeningView::CrossTable));
    assert_eq!(
        opening(Given::new().divisions(2)),
        Some(OpeningView::CrossTable),
        "groups"
    );
    let added = Given::new().added();
    assert_eq!(added.opening_view(added.first()), None, "before the start");
}

/// A phase whose teams are drawn anew each round has no cross table, and opens on its rounds,
/// whose first is what was drawn, also where it draws them on its own.
#[test]
fn a_phase_of_teams_drawn_anew_opens_on_its_rounds() {
    let session = Given::new()
        .entrants(&[
            "Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Grace", "Heidi",
        ])
        .format(MonsterDyp::ID)
        .started();

    assert_eq!(
        session.opening_view(session.first()),
        Some(OpeningView::Rounds)
    );
}

/// The start opens the one phase it started, also where a later phase waits for it, and nothing
/// where it started several, which the overview shows side by side.
#[test]
fn the_start_opens_its_one_phase_or_else_the_overview() {
    let mut session = Given::new().added();
    assert_eq!(session.opening_after_start(), None, "before the start");
    let mut knockout = session.phase_form().unwrap();
    knockout
        .choose(
            &ConfigPath::ROOT.field("format"),
            Some(SingleElimination::ID),
        )
        .unwrap();
    knockout.enter_place(0, End::To, "2");
    session.add_phase(&knockout).unwrap();

    session.start().unwrap();

    assert_eq!(
        session.opening_after_start(),
        Some((session.first(), OpeningView::CrossTable))
    );

    let mut session = Session::new("cup");
    session.add_entrants("Alice\nBob\nCarol\nDave").unwrap();
    for (from, to) in [("1", "2"), ("3", "")] {
        let mut form = session.phase_form().unwrap();
        form.take_some_places();
        form.choose_source(0, None);
        form.enter_place(0, End::From, from);
        form.enter_place(0, End::To, to);
        session.add_phase(&form).unwrap();
    }
    session.start().unwrap();
    assert_eq!(session.opening_after_start(), None, "two phases started");
}

/// Reports `result` for the open match of the first phase numbered `number`.
fn report(session: &mut Session, number: usize, result: MatchResult) -> Reported {
    let id = numbered(session, number);
    session.report(session.first(), id, result).unwrap()
}

/// Each move of `reported`, by the names of its team and where it leads, its stage in English.
fn moves(reported: &Reported) -> Vec<(String, String)> {
    reported
        .moves
        .iter()
        .map(|moved| {
            let to = match &moved.to {
                MovedTo::Reaches(stage) => format!("reaches {}", english(stage.clone()).unwrap()),
                MovedTo::PlaysNext(stage) => {
                    format!("plays next {}", english(stage.clone()).unwrap())
                }
                MovedTo::DropsToLosers => "drops".to_owned(),
                MovedTo::Out => "out".to_owned(),
            };
            (names(&moved.team).join(" & "), to)
        })
        .collect()
}

/// The names of the side `side` (0 for A) of the match numbered `number`.
fn side(session: &Session, number: usize, side: usize) -> String {
    let row = session
        .rounds(session.all())
        .iter()
        .flat_map(|summary| session.round(session.all(), summary.round).unwrap().matches)
        .find(|row| row.number == number)
        .unwrap();
    names(if side == 0 { &row.a } else { &row.b }).join(" & ")
}

/// In a knockout, the winner of a semifinal reaches the final and its loser plays for third
/// place; the loser of the final is out, its winner going nowhere further. Who won the phase is
/// said once it is finished, whichever match finished it.
#[test]
fn a_result_in_a_knockout_says_where_its_teams_go() {
    let mut session = Given::new().format(SingleElimination::ID).started();
    let (winner, loser) = (side(&session, 1, 0), side(&session, 1, 1));

    let reported = report(&mut session, 1, MatchResult::AWins);

    assert_eq!(
        moves(&reported),
        [
            (winner.clone(), "reaches Final".to_owned()),
            (loser, "plays next Third place".to_owned())
        ]
    );
    assert_eq!(reported.finished, None, "a bracket says nothing of rounds");
    report(&mut session, 2, MatchResult::AWins);
    let finalist = side(&session, 4, 1);
    let reported = report(&mut session, 4, MatchResult::AWins);
    assert_eq!(moves(&reported), [(finalist, "out".to_owned())]);
    assert_eq!(reported.phase_winners, None, "third place is open");
    let reported = report(&mut session, 3, MatchResult::AWins);
    let won: Option<Vec<String>> = reported
        .phase_winners
        .map(|teams| teams.iter().map(|team| names(team).join(" & ")).collect());
    assert_eq!(won, Some(vec![winner]));
}

/// In a double elimination, the loser of the winner bracket drops into the loser bracket, past
/// a bye there, and the loser of the loser bracket is out.
#[test]
fn a_result_in_a_double_elimination_says_who_drops_and_who_is_out() {
    let mut session = Given::new()
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Erin"])
        .format(DoubleElimination::ID)
        .started();
    let (winner, loser) = (side(&session, 1, 0), side(&session, 1, 1));

    let reported = report(&mut session, 1, MatchResult::AWins);

    assert_eq!(
        moves(&reported),
        [
            (winner, "reaches Winners semifinals".to_owned()),
            (loser.clone(), "drops".to_owned())
        ]
    );
    report(&mut session, 2, MatchResult::AWins);
    report(&mut session, 3, MatchResult::AWins);
    let dropped = side(&session, 4, 1);
    let reported = report(&mut session, 4, MatchResult::AWins);
    assert_eq!(
        moves(&reported),
        [
            (loser, "reaches Losers round 3".to_owned()),
            (dropped, "out".to_owned())
        ]
    );
}

/// Without a bracket, a result finishing its round says so, and one finishing a group of
/// several; finishing the phase is said as such.
#[test]
fn a_result_finishing_a_round_or_a_group_says_so() {
    let mut session = Given::new().started();
    let first_round = session.round(session.all(), round(1)).unwrap().matches;

    let reported = session
        .report(session.first(), first_round[0].id, MatchResult::AWins)
        .unwrap();
    assert_eq!(reported.finished, None);
    let reported = session
        .report(session.first(), first_round[1].id, MatchResult::AWins)
        .unwrap();
    assert_eq!(reported.finished, Some(Finished::Round(round(1))));
    assert_eq!(reported.moves, []);

    let mut groups = Given::new().divisions(2).started();
    let open = groups.playable(groups.all());
    let reported = groups
        .report(groups.first(), open[0].id, MatchResult::AWins)
        .unwrap();
    assert_eq!(reported.finished, Some(Finished::Division));
    let reported = groups
        .report(groups.first(), open[1].id, MatchResult::AWins)
        .unwrap();
    assert!(reported.finished_phase);
    assert_eq!(
        reported.finished, None,
        "the phase is said finished instead"
    );
    assert_eq!(
        reported.phase_winners, None,
        "each group has its own winners"
    );
}
