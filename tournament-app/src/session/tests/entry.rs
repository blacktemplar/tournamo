#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    i18n::{Language, Text, Translator},
    result_form::ScoresRefused,
};

#[test]
fn a_result_is_entered_as_the_number_of_its_match_and_1_x_or_2() {
    let mut session = Given::new().started();

    session.report_entered(session.all(), "1 2").unwrap();
    let reported = session.report_entered(session.all(), "  2  x ").unwrap();
    session.report_entered(session.all(), "3-1").unwrap();
    session.report_entered(session.all(), "4X").unwrap();

    let results: Vec<_> = matches(&session).iter().map(|row| row.result).collect();
    assert_eq!(
        results[..5],
        [
            Some(MatchResult::BWins),
            Some(MatchResult::Draw),
            Some(MatchResult::AWins),
            Some(MatchResult::Draw),
            None
        ]
    );
    assert_eq!(reported.row.number, 2);
}

#[test]
fn a_result_entered_for_a_match_that_has_one_names_the_match() {
    let mut session = Given::new().started();
    session.report_entered(session.all(), "2 1").unwrap();

    assert!(matches!(
        session.report_entered(session.all(), "2 2"),
        Err(ReportEnteredError::AlreadyFinished(2))
    ));
}

#[test]
fn a_result_entered_is_refused_unless_it_reads_as_one_of_a_match() {
    let mut session = Given::new().format(SingleElimination::ID).started();

    for entry in ["", " "] {
        assert!(
            matches!(
                session.report_entered(session.all(), entry),
                Err(ReportEnteredError::Unreadable { draws: false })
            ),
            "{entry:?}"
        );
    }
    // "11" could be match 1 won by side A, or match 11, which is read
    let entered = session.read_entered(session.all(), "1");
    assert!(matches!(
        entered.report,
        Err(ReportEnteredError::MissingResult { number: 1, .. })
    ));
    assert_eq!(numbers(&entered.found), [1], "the match is shown");
    // the number of a match followed by what is no result, which no name has either
    for (entry, word) in [("1 3", "3"), ("1 1 1", "1"), ("1 x 1", "x")] {
        assert!(
            matches!(
                session.report_entered(session.all(), entry),
                Err(ReportEnteredError::NotAResult { number: 1, word: w, .. }) if w == word
            ),
            "{entry:?}"
        );
    }
    // read as part of a name, which nobody has
    for entry in ["one 1", "-1 1", "1x1", "1:1"] {
        assert!(
            matches!(
                session.report_entered(session.all(), entry),
                Err(ReportEnteredError::NoNameFound(name)) if name == entry
            ),
            "{entry:?}"
        );
    }
    for (entry, number) in [("0 1", 0), ("9 1", 9), ("11", 11)] {
        assert!(
            matches!(
                session.report_entered(session.all(), entry),
                Err(ReportEnteredError::NoMatch(n)) if n == number
            ),
            "{entry:?}"
        );
    }
    assert!(matches!(
        session.report_entered(session.all(), "1 X"),
        Err(ReportEnteredError::Report(ReportError::DrawNotAllowed))
    ));
    assert!(matches(&session).iter().all(|row| row.result.is_none()));
}

#[test]
fn scores_are_entered_after_the_number_of_a_match_and_say_its_result() {
    let mut session = Given::new()
        .match_format(PluginConfig::of::<BestOf>().with("games", 3))
        .started();

    let entered = session
        .read_entered(session.all(), " 1  21-17 19:21 21–15 ")
        .report
        .unwrap();
    assert_eq!(entered.result, Some(MatchResult::AWins));
    assert_eq!(entered.scores, scores([(21, 17), (19, 21), (21, 15)]));
    let reported = session
        .report_entered(session.all(), "1 21-17 19:21 21–15")
        .unwrap();
    assert_eq!(reported.row.scores, entered.scores);
    assert_eq!(reported.row.result, Some(MatchResult::AWins));
    let reported = session
        .report_entered(session.all(), "2 17-21 21-17 2")
        .unwrap();
    assert_eq!(
        reported.row.result,
        Some(MatchResult::BWins),
        "the result entered decides where the scores do not"
    );
    assert_eq!(reported.row.scores, scores([(17, 21), (21, 17)]));
}

#[test]
fn the_scores_of_a_match_are_turned_the_winners_way() {
    let mut session = Given::new()
        .match_format(PluginConfig::of::<BestOf>().with("games", 3))
        .started();

    let won_by_b = session
        .report_entered(session.all(), "1 17-21 19-21")
        .unwrap();
    assert_eq!(
        won_by_b.row.scores_winner_first(),
        (Some(Sides { a: 2, b: 0 }), scores([(21, 17), (21, 19)]))
    );
    let won_by_a = session
        .report_entered(session.all(), "2 21-17 21-19")
        .unwrap();
    assert_eq!(
        won_by_a.row.scores_winner_first(),
        (won_by_a.row.parts_won, won_by_a.row.scores.clone())
    );
}

#[test]
fn a_draw_typed_for_a_best_of_an_odd_number_of_games_is_questioned_and_reported_anyway() {
    let best_of = |games: u32| PluginConfig::of::<BestOf>().with("games", games);
    let warning = Text::new("warning-draw-of-odd");
    for (match_format, entry, warnings) in [
        (best_of(3), "1 x", vec![warning.clone()]),
        (best_of(3), "1 11-5 5-11 x", vec![warning]),
        (best_of(3), "1 1", vec![]),
        (best_of(2), "1 x", vec![]),
        (PluginConfig::of::<WinnerOnly>(), "1 x", vec![]),
        (PluginConfig::of::<Scored>(), "1 x", vec![]),
    ] {
        let mut session = Given::new().match_format(match_format).started();

        let entered = session.read_entered(session.all(), entry);

        assert_eq!(entered.warnings, warnings, "{entry:?}");
        let result = entered.report.unwrap().result;
        let reported = session.report_entered(session.all(), entry).unwrap();
        assert_eq!(reported.row.result, result, "{entry:?}");
    }
}

#[test]
fn a_result_typed_without_scores_is_not_held_against_those_of_a_result_undone() {
    let mut session = Given::new()
        .match_format(PluginConfig::of::<BestOf>().with("games", 2))
        .started();
    session
        .report_entered(session.all(), "1 21-9 21-9")
        .unwrap();
    session.undo().unwrap();

    let entered = session.read_entered(session.all(), "1 x");

    assert_eq!(entered.warnings, []);
    assert_eq!(entered.report.unwrap().result, Some(MatchResult::Draw));
}

#[test]
fn scores_entered_say_what_looks_wrong_and_are_reported_anyway() {
    let mut session = Given::new()
        .match_format(PluginConfig::of::<BestOf>().with("games", 3))
        .started();

    let entered = session.read_entered(session.all(), "1 9-21 9-21 9-21");
    assert_eq!(
        entered.warnings,
        [Text::new("warning-more-than-decided-at")
            .with("a", 0u32)
            .with("b", 2u32)]
    );
    assert!(entered.report.is_ok());
    assert!(
        session
            .read_entered(session.all(), "1 21-9 21-9")
            .warnings
            .is_empty()
    );
    let reported = session
        .report_entered(session.all(), "1 9-21 9-21 9-21")
        .unwrap();
    assert_eq!(reported.row.result, Some(MatchResult::BWins));
}

#[test]
fn scores_entered_are_refused_unless_they_fit_the_result() {
    let mut session = Given::new()
        .match_format(PluginConfig::of::<BestOf>().with("games", 3))
        .started();

    assert!(matches!(
        session.report_entered(session.all(), "1 21-17"),
        Err(ReportEnteredError::Undecided { number: 1, .. })
    ));
    assert!(matches!(
        session.report_entered(session.all(), "1 21-17 21-19 2"),
        Err(ReportEnteredError::AgainstScores(1))
    ));
    assert!(matches!(
        session.report_entered(session.all(), "1 1-0 1-0 1-0 1-0"),
        Err(ReportEnteredError::ScoresNotTaken {
            number: 1,
            why: ScoresRefused::TooMany(3),
            ..
        })
    ));
    assert!(matches(&session).iter().all(|row| row.result.is_none()));

    let mut session = Given::new()
        .match_format(PluginConfig::of::<Scored>())
        .started();
    assert!(matches!(
        session.report_entered(session.all(), "1 21.5-17"),
        Err(ReportEnteredError::ScoresNotTaken {
            number: 1,
            why: ScoresRefused::NotWhole,
            ..
        })
    ));
    assert_eq!(
        session
            .report_entered(session.all(), "1 21,0-17")
            .unwrap()
            .row
            .scores,
        scores([(21, 17)]),
        "a whole number in a score of counts"
    );

    let mut session = Given::new().started();
    assert!(matches!(
        session.report_entered(session.all(), "1 3-1"),
        Err(ReportEnteredError::ScoresNotTaken {
            number: 1,
            why: ScoresRefused::TooMany(0),
            ..
        })
    ));
    assert!(
        session.report_entered(session.all(), "1-1").is_ok(),
        "a win of side A, as without scores"
    );
}

#[test]
fn scores_entered_after_a_name_are_the_named_sides() {
    let mut session = Given::new()
        .entrants(&["Alice", "Bob"])
        .match_format(PluginConfig::of::<Scored>())
        .started();
    let the_match = &matches(&session)[0];
    let alice = win_of(the_match, "Alice");
    let alices_side = |a, b| {
        if alice == MatchResult::AWins {
            scores([(a, b)])
        } else {
            scores([(b, a)])
        }
    };

    assert!(matches!(
        session.read_entered(session.all(), "ali 17-21").report,
        Err(ReportEnteredError::AgainstScores(1))
    ));
    let won = session
        .read_entered(session.all(), "ali 1 21-17")
        .report
        .unwrap();
    assert_eq!(won.result, Some(alice));
    assert_eq!(won.scores, alices_side(21, 17));
    let reported = session.report_entered(session.all(), "bob 21-19").unwrap();
    assert_eq!(reported.row.scores, alices_side(19, 21));
    assert_ne!(reported.row.result, Some(alice));
}

#[test]
fn a_draw_entered_with_scores_needs_them_to_say_it() {
    let mut session = Given::new()
        .entrants(&["Alice", "Bob"])
        .match_format(PluginConfig::of::<Scored>())
        .started();

    assert!(matches!(
        session.read_entered(session.all(), "ali x 2-1").report,
        Err(ReportEnteredError::AgainstScores(1))
    ));
    let drawn = session
        .report_entered(session.all(), "Alice X 2:2")
        .unwrap();
    assert_eq!(drawn.row.result, Some(MatchResult::Draw));
    assert_eq!(drawn.row.scores, scores([(2, 2)]));
}

/// A drawn score says no result where there are no draws, so the winner is entered with it.
#[test]
fn a_drawn_score_needs_its_winner_where_there_are_no_draws() {
    let mut session = Given::new()
        .format(SingleElimination::ID)
        .match_format(PluginConfig::of::<Scored>())
        .started();

    assert!(matches!(
        session.report_entered(session.all(), "1 2-2"),
        Err(ReportEnteredError::Undecided {
            number: 1,
            draws: false
        })
    ));
    assert!(matches!(
        session.report_entered(session.all(), "1 2-2 x"),
        Err(ReportEnteredError::Report(ReportError::DrawNotAllowed))
    ));

    let entered = session.read_entered(session.all(), "1 2-2 2");
    assert_eq!(entered.warnings, [], "the winner it needs is entered");
    let won = session.report_entered(session.all(), "1 2-2 2").unwrap();
    assert_eq!(won.row.result, Some(MatchResult::BWins));
    assert_eq!(won.row.scores, scores([(2, 2)]));
}

/// The numbers of `rows`, in order.
fn numbers(rows: &[MatchRow]) -> Vec<usize> {
    rows.iter().map(|row| row.number).collect()
}

/// The open matches of `name`, by number.
fn open_matches_of(session: &Session, name: &str) -> Vec<MatchRow> {
    let mut rows: Vec<_> = matches(session)
        .into_iter()
        .filter(|row| {
            row.result.is_none()
                && names(&row.a)
                    .iter()
                    .chain(&names(&row.b))
                    .any(|n| *n == name)
        })
        .collect();
    rows.sort_by_key(|row| row.number);
    rows
}

/// The win of the side of `name` in `row`.
fn win_of(row: &MatchRow, name: &str) -> MatchResult {
    if names(&row.a) == [name] {
        MatchResult::AWins
    } else {
        MatchResult::BWins
    }
}

/// Part of the winner's name fits every open match of the entrant, all of which are shown, and
/// reports nothing while they are several, even if just one is playable now: Alice plays a match
/// in every round of a round robin, so the number of the one meant is needed.
#[test]
fn a_win_is_entered_as_part_of_the_winners_name() {
    let mut session = Given::new().started();
    let alices = open_matches_of(&session, "Alice");

    let entered = session.read_entered(session.all(), " ALI ");

    assert_eq!(numbers(&entered.found), numbers(&alices));
    assert!(matches!(
        entered.report,
        Err(ReportEnteredError::SeveralMatches { name, matches: 3, number })
            if name == "ALI" && number == alices[0].number
    ));
    assert!(session.report_entered(session.all(), "ali").is_err());
    let meant = &alices[1];
    let entry = format!(" ali {} ", meant.number);
    assert_eq!(
        numbers(&session.read_entered(session.all(), &entry).found),
        [meant.number]
    );
    let reported = session.report_entered(session.all(), &entry).unwrap();
    assert_eq!(reported.row.id, meant.id);
    assert_eq!(reported.row.result, Some(win_of(meant, "Alice")));
}

/// A draw is entered as part of a name and an `X`, before or after the number of the match.
#[test]
fn a_draw_is_entered_as_part_of_a_name_and_x() {
    let mut session = Given::new().started();
    let alices = open_matches_of(&session, "Alice");

    let first = session
        .report_entered(session.all(), &format!("ali {} X", alices[0].number))
        .unwrap();
    let second = session
        .report_entered(session.all(), &format!("Ali x {}", alices[1].number))
        .unwrap();
    let third = session.report_entered(session.all(), "ali x").unwrap();

    assert_eq!(
        [first.row.result, second.row.result, third.row.result],
        [Some(MatchResult::Draw); 3]
    );
    assert_eq!(
        numbers(&[first.row, second.row, third.row]),
        numbers(&alices),
        "the last one without a number, being the only one left"
    );
}

/// A number or an `X` at the end is part of the name as long as a name contains it.
#[test]
fn a_name_with_a_number_or_an_x_is_read_as_the_name_first() {
    let mut session = Given::new().entrants(&["Malcolm X", "Team 7"]).started();
    let the_match = &matches(&session)[0];

    let won = session
        .read_entered(session.all(), "malcolm x")
        .report
        .unwrap();
    assert_eq!(won.result, Some(win_of(the_match, "Malcolm X")));
    let won = session
        .read_entered(session.all(), "team 7")
        .report
        .unwrap();
    assert_eq!(won.result, Some(win_of(the_match, "Team 7")));
    let drawn = session
        .read_entered(session.all(), "Malcolm X X")
        .report
        .unwrap();
    assert_eq!(drawn.result, Some(MatchResult::Draw));
    assert!(
        session
            .read_entered(session.all(), "team 7 1")
            .report
            .is_ok(),
        "Team 7 in match 1"
    );
    assert!(matches!(
        session.read_entered(session.all(), "team 7 9").report,
        Err(ReportEnteredError::NotInMatch { name, number: 9 }) if name == "team 7"
    ));
    session.report_entered(session.all(), "team 7 1 x").unwrap();
    assert!(
        matches!(
            session.read_entered(session.all(), "team").report,
            Err(ReportEnteredError::NoNameFound(_))
        ),
        "a match with a result is not open"
    );
}

/// A name found on both sides of a match names no winner, but a draw of it; a name nobody has
/// reports nothing.
#[test]
fn a_name_entered_has_to_fit_one_side() {
    let mut session = Given::new().entrants(&["Anna", "Hannah"]).started();

    assert!(matches!(
        session.report_entered(session.all(), "ANN"),
        Err(ReportEnteredError::BothSides { name, number: 1 }) if name == "ANN"
    ));
    assert!(matches!(
        session.report_entered(session.all(), "Erin"),
        Err(ReportEnteredError::NoNameFound(name)) if name == "Erin"
    ));
    assert!(matches(&session).iter().all(|row| row.result.is_none()));
    let drawn = session.report_entered(session.all(), "ann x").unwrap();
    assert_eq!(drawn.row.result, Some(MatchResult::Draw));
}

/// The number of a match with a result fits it, so that it is shown, but reports nothing.
#[test]
fn a_match_entered_with_a_result_is_shown_but_not_reported() {
    let mut session = Given::new().started();
    session.report_entered(session.all(), "1 1").unwrap();

    let entered = session.read_entered(session.all(), "1 2");

    assert_eq!(numbers(&entered.found), [1]);
    assert!(matches!(
        entered.report,
        Err(ReportEnteredError::AlreadyFinished(1))
    ));
}

/// A match of a bracket that waits for others is no match yet, but says what it waits for, each
/// match once and in ascending order.
#[test]
fn a_match_of_a_bracket_to_come_says_what_it_waits_for() {
    let waiting_for = |session: &Session, number: usize| {
        let entered = session.read_entered(session.all(), &format!("{number} 1"));
        match entered.report {
            Err(ReportEnteredError::NotPlayableYet { waiting, .. }) => waiting,
            other => panic!("match {number} is to come: {other:?}"),
        }
    };
    let session = Given::new().format(SingleElimination::ID).started();

    assert_eq!(waiting_for(&session, 3), [1, 2], "the final");
    assert_eq!(
        waiting_for(&session, 4),
        [1, 2],
        "the match for third place"
    );
    assert!(matches!(
        session.read_entered(session.all(), "9 1").report,
        Err(ReportEnteredError::NoMatch(9))
    ));

    let session = Given::new()
        .configured_format::<DoubleElimination>(|format| format.with("grand_final_reset", true))
        .started();
    assert_eq!(
        waiting_for(&session, 7),
        [6],
        "the grand final played again"
    );
}

/// What follows the number of a match that is neither a result nor a score is named, rather than
/// looked for as a name.
#[test]
fn what_follows_a_number_unreadably_is_named() {
    let session = Given::new()
        .match_format(PluginConfig::of::<Scored>())
        .started();
    let report = |entry| session.read_entered(session.all(), entry).report;

    assert!(matches!(
        report("1 70000-1"),
        Err(ReportEnteredError::ScoreTooLarge { number: 1, value }) if value == "70000"
    ));
    assert!(matches!(
        report("1 3"),
        Err(ReportEnteredError::NotAResult { number: 1, word, .. }) if word == "3"
    ));
    assert!(matches!(
        report("1 draw"),
        Err(ReportEnteredError::NotAResult { number: 1, word, .. }) if word == "draw"
    ));
}

/// What is entered without saying a result, or nothing at all, is hinted at with a draw only where
/// the match, or else any open one, takes one, in every language.
#[test]
fn a_hint_at_the_result_names_a_draw_only_where_one_is_taken() {
    let translators = [
        (Language::English, "1, X or 2", "1 or 2"),
        (Language::German, "1, X oder 2", "1 oder 2"),
    ]
    .map(|(language, draw, no_draw)| (Translator::new(language, &[]), draw, no_draw));
    let best_of = || PluginConfig::of::<BestOf>().with("games", 3);
    let knockout = || Given::new().format(SingleElimination::ID);

    // "1 21-17" is a single score: none of a match that takes none, undecided of a best of
    for (given, draws) in [
        (Given::new(), true),
        (Given::new().match_format(best_of()), true),
        (knockout(), false),
        (knockout().match_format(best_of()), false),
    ] {
        let session = given.started();
        for entry in ["", "1", "1 7", "1 21-17"] {
            let error = session
                .read_entered(session.all(), entry)
                .report
                .unwrap_err();
            for (translator, draw, no_draw) in &translators {
                let hint = translator.message(&error);
                assert_eq!(
                    (hint.contains(draw), hint.contains(no_draw)),
                    (draws, !draws),
                    "{hint}"
                );
            }
        }
    }
}

/// A name beginning with a number is still found, also with what follows it.
#[test]
fn a_name_beginning_with_a_number_is_found() {
    let session = Given::new()
        .entrants(&["3 Musketeers", "Bob", "Carol", "Dave"])
        .started();

    let entered = session.read_entered(session.all(), "3 musk");

    assert_eq!(entered.found.len(), 3, "the matches of 3 Musketeers");
}

/// A match a player cannot play yet, having a match of an earlier round open, is reported with a
/// warning, as the list of its round reports it.
#[test]
fn a_match_of_a_later_round_is_entered_with_a_warning() {
    let mut session = Given::new().started();
    let later = matches(&session)
        .into_iter()
        .find(|row| row.round.get() == 2)
        .unwrap();

    let entered = session.read_entered(session.all(), &format!("{} 1", later.number));

    assert!(entered.report.is_ok());
    assert_eq!(entered.warnings.len(), 1);
    assert_eq!(entered.warnings[0].key(), "warning-earlier-round");
    session
        .report_entered(session.all(), &format!("{} 1", later.number))
        .unwrap();
    let first = matches(&session)
        .into_iter()
        .find(|row| row.round.get() == 1)
        .unwrap();
    assert!(
        session
            .read_entered(session.all(), &format!("{} 1", first.number))
            .warnings
            .is_empty()
    );
}

/// The matches a name fits are listed with those playable now first, in the floor's order of
/// urgency, then those waiting, and the refusal names the first: here "a", in every name, fits
/// every open match, and a match of the second round whose entrants played theirs of the first
/// comes before one of that round waiting for them.
#[test]
fn the_matches_of_a_name_playable_now_come_first() {
    let mut session = Given::new()
        .entrants(&["Anna", "Jan", "Kai", "Mara", "Paul", "Sam"])
        .started();
    // two of the three matches of the first round
    session.report_entered(session.all(), "1 1").unwrap();
    session.report_entered(session.all(), "2 1").unwrap();
    let floor = session.floor(Scope::Competition, "");
    let playable_first: Vec<usize> = floor
        .ready
        .iter()
        .map(|ready| ready.listed.row.number)
        .chain(floor.waiting.iter().map(|waiting| waiting.row.number))
        .collect();

    let entered = session.read_entered(session.all(), "a");

    assert_eq!(numbers(&entered.found), playable_first);
    assert!(!playable_first.is_sorted(), "{playable_first:?}");
    assert!(matches!(
        entered.report,
        Err(ReportEnteredError::SeveralMatches { number, .. }) if number == playable_first[0]
    ));
}
