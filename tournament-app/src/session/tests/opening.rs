//! What a start opens, and what a result is said to have done.

use tournament_engine::plugins::{metrics_calculator::LaterFirstLoss, phase_format::Dutch};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    form::{Editable as _, End},
    view::{Finished, MovedTo, OpeningView, Reported, Started},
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

/// A start says how many matches it scheduled, and whether a first round is to be paired: of every
/// phase starting with the competition, or of the one phase started later.
#[test]
fn a_start_says_what_it_scheduled() {
    let started = |matches, to_pair| Started { matches, to_pair };
    let start = |given: Given| given.added().start().unwrap();
    assert_eq!(start(Given::new()), started(6, false));
    assert_eq!(start(Given::new().divisions(2)), started(2, false));
    assert_eq!(start(Given::new().format(Dutch::ID)), started(0, true));

    // a round robin of the first two and a Swiss of the others, then a Swiss after a round robin
    let mut session = Session::new("cup");
    session
        .add_entrants("Alice\nBob\nCarol\nDave\nErin\nFrank")
        .unwrap();
    for (format, from, to) in [(RoundRobin::ID, "1", "2"), (Dutch::ID, "3", "")] {
        let mut form = session.phase_form().unwrap();
        form.choose(&ConfigPath::ROOT.field("format"), Some(format))
            .unwrap();
        form.take_some_places();
        form.choose_source(0, None);
        form.enter_place(0, End::From, from);
        form.enter_place(0, End::To, to);
        session.add_phase(&form).unwrap();
    }
    assert_eq!(session.start().unwrap(), started(1, true));

    let mut session = Given::new().added();
    let mut swiss = session.phase_form().unwrap();
    swiss
        .choose(&ConfigPath::ROOT.field("format"), Some(Dutch::ID))
        .unwrap();
    session.add_phase(&swiss).unwrap();
    session.start().unwrap();
    let first = session.first();
    play_out(&mut session, first);
    let last = session.phases()[1].id;
    assert_eq!(session.start_phase(last).unwrap(), started(0, true));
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
                MovedTo::Finishes(place) => format!("finishes {place}"),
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

/// Reports `result` for the open match of the stage `stage`, the only one, and says where its
/// teams go: "A" and "B" for its sides, with where each leads as [`moves`] says it.
fn moves_of_stage(
    session: &mut Session,
    stage: &str,
    result: MatchResult,
) -> Vec<(&'static str, String)> {
    let open = session.playable(session.all());
    let [row] = open
        .iter()
        .filter(|row| english(row.stage.clone()).as_deref() == Some(stage))
        .collect::<Vec<_>>()[..]
    else {
        panic!("one open match of the stage {stage}: {open:?}");
    };
    let a = names(&row.a).join(" & ");
    let reported = session.report(row.phase, row.id, result).unwrap();
    moves(&reported)
        .into_iter()
        .map(|(team, to)| (if team == a { "A" } else { "B" }, to))
        .collect()
}

/// A knockout of four with a match for third place, its semifinals played.
fn semifinals_played(given: Given) -> Session {
    let mut session = given
        .configured_format::<SingleElimination>(|format| format.with("third_place_match", true))
        .started();
    for semifinal in [1, 2] {
        report(&mut session, semifinal, MatchResult::AWins);
    }
    session
}

/// The final and the match for third place say the places they decide, whichever is played
/// first; of the final only the second, who won being said of the phase.
#[test]
fn the_last_matches_of_a_knockout_say_the_places_they_decide() {
    let of_final = [("B", "finishes 2".to_owned())];
    let of_third_place = [
        ("B", "finishes 3".to_owned()),
        ("A", "finishes 4".to_owned()),
    ];

    let mut session = semifinals_played(Given::new());
    assert_eq!(
        moves_of_stage(&mut session, "Final", MatchResult::AWins),
        of_final
    );
    assert_eq!(
        moves_of_stage(&mut session, "Third place", MatchResult::BWins),
        of_third_place
    );

    let mut session = semifinals_played(Given::new());
    assert_eq!(
        moves_of_stage(&mut session, "Third place", MatchResult::BWins),
        of_third_place
    );
    assert_eq!(
        moves_of_stage(&mut session, "Final", MatchResult::AWins),
        of_final
    );
}

/// Whose opponent in the match for third place is missing, as in a knockout of three, is third
/// without playing it, rather than said to play it next; whose opponent in the final is missing
/// plays no final.
#[test]
fn a_last_match_never_played_is_not_said_to_be_next() {
    let knockout = |entrants: &[&'static str]| {
        Given::new()
            .entrants(entrants)
            .configured_format::<SingleElimination>(|format| format.with("third_place_match", true))
            .started()
    };

    let mut session = knockout(&["Alice", "Bob", "Carol"]);
    assert_eq!(
        moves_of_stage(&mut session, "Semifinals", MatchResult::AWins),
        [
            ("A", "reaches Final".to_owned()),
            ("B", "finishes 3".to_owned())
        ]
    );

    let mut session = knockout(&["Alice", "Bob", "Carol", "Dave"]);
    report(&mut session, 1, MatchResult::DoubleForfeit);
    let reported = report(&mut session, 2, MatchResult::AWins);
    assert!(reported.finished_phase);
    assert!(
        moves(&reported)
            .iter()
            .all(|(_, to)| !to.starts_with("reaches") && !to.starts_with("plays next")),
        "{reported:?}"
    );
}

/// No place is said that the standings do not give the team, or give to others as well, as where
/// the ranking does not follow the bracket.
#[test]
fn a_place_the_standings_do_not_give_is_not_said() {
    let out = [("B", "out".to_owned())];

    // the match for third place leaves the two tied for third
    let mut session =
        semifinals_played(Given::new().ranking(vec![PluginConfig::of::<LaterFirstLoss>()]));
    assert_eq!(
        moves_of_stage(&mut session, "Third place", MatchResult::AWins),
        out
    );

    // the third has as many wins as the loser of the final
    let mut session = semifinals_played(Given::new().ranking(vec![PluginConfig::of::<MoreWins>()]));
    moves_of_stage(&mut session, "Third place", MatchResult::AWins);
    assert_eq!(
        moves_of_stage(&mut session, "Final", MatchResult::AWins),
        out
    );
}

/// In a double elimination, the last match of the loser bracket decides the third place, and the
/// grand final the second, once it is not played again.
#[test]
fn the_last_matches_of_a_double_elimination_say_the_places_they_decide() {
    let before_the_grand_final = || {
        let mut session = Given::new()
            .configured_format::<DoubleElimination>(|format| format.with("grand_final_reset", true))
            .started();
        for number in [1, 2] {
            report(&mut session, number, MatchResult::AWins);
        }
        assert_eq!(
            moves_of_stage(&mut session, "Losers round 1", MatchResult::AWins),
            [
                ("A", "reaches Losers final".to_owned()),
                ("B", "out".to_owned())
            ],
            "only the last round of the loser bracket decides a place"
        );
        moves_of_stage(&mut session, "Winners final", MatchResult::AWins);
        assert_eq!(
            moves_of_stage(&mut session, "Losers final", MatchResult::AWins),
            [
                ("A", "reaches Grand final".to_owned()),
                ("B", "finishes 3".to_owned())
            ]
        );
        session
    };

    let mut session = before_the_grand_final();
    assert_eq!(
        moves_of_stage(&mut session, "Grand final", MatchResult::AWins),
        [("B", "finishes 2".to_owned())]
    );

    let mut session = before_the_grand_final();
    let again = moves_of_stage(&mut session, "Grand final", MatchResult::BWins);
    assert!(
        again.iter().all(|(_, to)| !to.starts_with("finishes")),
        "{again:?}"
    );
    assert_eq!(
        moves_of_stage(&mut session, "Grand final reset", MatchResult::AWins),
        [("B", "finishes 2".to_owned())]
    );
}

/// A result says whether its phase is one of several, whose places are not the competition's.
#[test]
fn a_result_says_whether_the_competition_has_several_phases() {
    let mut session = Given::new().format(SingleElimination::ID).started();
    assert!(!report(&mut session, 1, MatchResult::AWins).several_phases);

    let mut session = Given::new().format(SingleElimination::ID).added();
    session.add_phase(&session.phase_form().unwrap()).unwrap();
    session.start().unwrap();
    assert!(report(&mut session, 1, MatchResult::AWins).several_phases);
}

/// In a knockout, the winner of a semifinal reaches the final and its loser plays for third
/// place; the loser of the final is second, its winner going nowhere further. Who won the phase is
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
    let finalist = side(&session, 3, 1);
    let reported = report(&mut session, 3, MatchResult::AWins);
    assert_eq!(moves(&reported), [(finalist, "finishes 2".to_owned())]);
    assert_eq!(reported.phase_winners, None, "third place is open");
    let reported = report(&mut session, 4, MatchResult::AWins);
    let won: Option<Vec<String>> = reported
        .phase_winners
        .map(|teams| teams.iter().map(|team| names(team).join(" & ")).collect());
    assert_eq!(won, Some(vec![winner]));
}

/// A group pairing when asked is finished only once its last round is played; until then a result
/// finishes a round and says which to pair next.
#[test]
fn a_result_finishing_a_round_of_a_swiss_group_says_what_to_pair_next() {
    let mut session = Given::new()
        .entrants(&[
            "Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Grace", "Heidi",
        ])
        .configured_format::<Dutch>(|format| format.with("rounds", 2_u32))
        .divisions(2)
        .started();
    let (phase, group) = (session.first(), session.only());
    let mut play_round = || {
        session.pair_round(group).unwrap();
        let open = session.playable(session.all());
        let [first, last] = &open[..] else {
            panic!("a round of a group of four has two matches, not {open:?}");
        };
        session.report(phase, first.id, MatchResult::AWins).unwrap();
        let reported = session.report(phase, last.id, MatchResult::AWins).unwrap();
        (reported.finished, reported.to_pair)
    };

    assert_eq!(
        play_round(),
        (Some(Finished::Round(round(1))), Some(round(2)))
    );
    assert_eq!(play_round(), (Some(Finished::Division), None));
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
