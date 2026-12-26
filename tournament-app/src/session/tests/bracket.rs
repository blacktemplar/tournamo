#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;

/// Who `entry` is, as a test reads it: the names of a team, `bye`, or where a side not decided
/// yet comes from, by the number of the match.
fn entry(entry: &BracketEntry) -> String {
    match entry {
        BracketEntry::Team(team) => names(team).join(" & "),
        BracketEntry::Bye => "bye".to_owned(),
        BracketEntry::WinnerOf(from) => format!("winner of #{from}"),
        BracketEntry::LoserOf(from) => format!("loser of #{from}"),
    }
}

/// `column` as its stage in English and its pairings, each as its two sides.
fn column(column: &BracketColumn) -> (String, Vec<[String; 2]>) {
    (
        english(column.stage.clone()).unwrap(),
        column
            .pairings
            .iter()
            .map(|pairing| pairing.sides.each_ref().map(entry))
            .collect(),
    )
}

/// Every column of `section`, see [`column`].
fn columns(section: &BracketSection) -> Vec<(String, Vec<[String; 2]>)> {
    section.columns.iter().map(column).collect()
}

#[test]
fn only_a_started_knockout_has_a_bracket() {
    let round_robin = Given::new().started();
    assert_eq!(
        round_robin.bracket(round_robin.only()),
        None,
        "a round robin"
    );
    let added = Given::new().format(SingleElimination::ID).added();
    assert_eq!(added.bracket(added.only()), None);
    let started = Given::new().format(SingleElimination::ID).started();
    assert!(started.bracket(started.only()).is_some());
}

/// The final and the match for third place, below it, are in the bracket before they are
/// scheduled, waiting for the semifinals, and take the entrants as those are decided.
#[test]
fn the_bracket_of_a_knockout_shows_who_meets_whom() {
    let mut session = Given::new().format(SingleElimination::ID).started();
    let first = matches(&session)[0].clone();

    let bracket = session.bracket(session.only()).unwrap();

    let parts = bracket.sections.iter().map(|section| section.part);
    assert_eq!(parts.collect::<Vec<_>>(), [BracketPart::Knockout]);
    let [semifinals, the_final] = &columns(&bracket.sections[0])[..] else {
        panic!("expected the semifinals and the final");
    };
    assert_eq!(semifinals.0, "Semifinals");
    assert_eq!(
        semifinals.1[0],
        [names(&first.a).join(""), names(&first.b).join("")]
    );
    assert_eq!(
        *the_final,
        (
            "Final".to_owned(),
            vec![["winner of #1".to_owned(), "winner of #2".to_owned()]]
        )
    );
    let knockout = &bracket.sections[0].columns;
    assert_eq!(knockout[0].below, None);
    assert_eq!(
        knockout[1].below.as_deref().map(column),
        Some((
            "Third place".to_owned(),
            vec![["loser of #2".to_owned(), "loser of #1".to_owned()]]
        ))
    );
    let lines = |column: &BracketColumn| -> Vec<_> {
        column
            .pairings
            .iter()
            .map(|pairing| (pairing.line_in, pairing.line_out))
            .collect()
    };
    assert_eq!(
        lines(&knockout[0]),
        [
            (false, Some(BracketLine::Down)),
            (false, Some(BracketLine::Up))
        ]
    );
    assert_eq!(lines(&knockout[1]), [(true, None)]);

    session
        .report(session.first(), first.id, MatchResult::AWins)
        .unwrap();

    let bracket = session.bracket(session.only()).unwrap();
    let the_final = &bracket.sections[0].columns[1].pairings[0];
    assert_eq!(entry(&the_final.sides[0]), names(&first.a).join(""));
    assert_eq!(
        the_final.r#match, None,
        "it still waits for the other semifinal"
    );
    let first_row = bracket.sections[0].columns[0].pairings[0].r#match.as_ref();
    assert_eq!(
        first_row.map(|row| row.result),
        Some(Some(MatchResult::AWins))
    );
}

/// A knockout's matches have the numbers of their places in the bracket, whichever is scheduled
/// first, and a result is entered by them.
#[test]
fn a_knockout_numbers_its_matches_by_the_bracket() {
    let mut session = Given::new()
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Erin", "Frank"])
        .format(SingleElimination::ID)
        .started();

    session.report_entered(session.all(), "2 1").unwrap();

    let second_round = session.round(session.all(), round(2)).unwrap();
    let scheduled: Vec<_> = second_round.matches.iter().map(|row| row.number).collect();
    assert_eq!(
        scheduled,
        [4],
        "the second semifinal, though scheduled first"
    );
    session.report_entered(session.all(), "4 1").unwrap();
    assert_eq!(
        session.round(session.all(), round(2)).unwrap().matches[0].result,
        Some(MatchResult::AWins)
    );
}

/// Of six entrants, the best two have byes in the quarterfinals, so neither semifinal is scheduled
/// at the start; the final names them by the numbers their matches will have, which they show.
#[test]
fn a_side_waiting_for_a_pairing_not_scheduled_yet_names_the_number_of_its_match() {
    let session = Given::new()
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Erin", "Frank"])
        .format(SingleElimination::ID)
        .started();

    let bracket = session.bracket(session.only()).unwrap();

    let semifinals = &bracket.sections[0].columns[1].pairings;
    assert_eq!(
        semifinals
            .iter()
            .map(|pairing| (pairing.number, pairing.r#match.is_some()))
            .collect::<Vec<_>>(),
        [(Some(3), false), (Some(4), false)]
    );

    let knockout = columns(&bracket.sections[0]);
    assert_eq!(
        knockout[1].1[0][1], "winner of #1",
        "a quarterfinal is scheduled"
    );
    assert_eq!(
        knockout[2],
        (
            "Final".to_owned(),
            vec![["winner of #3".to_owned(), "winner of #4".to_owned()]]
        )
    );
}

/// The losers of the winner bracket drop into the loser bracket, and the reset of the grand final
/// is only played if the champion of the loser bracket wins it.
#[test]
fn the_bracket_of_a_double_elimination_shows_where_the_losers_drop() {
    let session = Given::new().format(DoubleElimination::ID).started();

    let bracket = session.bracket(session.only()).unwrap();

    let parts = bracket.sections.iter().map(|section| section.part);
    assert_eq!(
        parts.collect::<Vec<_>>(),
        [
            BracketPart::Winners,
            BracketPart::Losers,
            BracketPart::GrandFinal
        ]
    );
    let stages = |section: &BracketSection| -> Vec<String> {
        columns(section)
            .into_iter()
            .map(|(stage, _)| stage)
            .collect()
    };
    assert_eq!(
        stages(&bracket.sections[1]),
        ["Losers round 1", "Losers final"]
    );
    assert_eq!(
        columns(&bracket.sections[1])[1].1,
        [["winner of #4".to_owned(), "loser of #3".to_owned()]]
    );
    let losers = &bracket.sections[1].columns;
    assert_eq!(
        losers[0].pairings[0].line_out,
        Some(BracketLine::Straight),
        "the survivor meets one dropping down"
    );
    let grand_final = &bracket.sections[2].columns;
    assert_eq!(
        stages(&bracket.sections[2]),
        ["Grand final", "Grand final reset"]
    );
    assert!(!grand_final[0].pairings[0].only_if_needed);
    assert!(grand_final[1].pairings[0].only_if_needed);
}

/// After a double forfeit in the winner bracket, the one going on later drops into the loser
/// bracket without playing the final of the winner bracket, whose other side moves on as by a bye.
#[test]
fn a_side_dropping_in_later_after_a_double_forfeit_shows_as_a_bye() {
    let mut session = Given::new().format(DoubleElimination::ID).started();
    let first = numbered(&session, 1);

    session
        .report(session.first(), first, MatchResult::DoubleForfeit)
        .unwrap();

    let bracket = session.bracket(session.only()).unwrap();
    let winners = columns(&bracket.sections[0]);
    assert_eq!(
        winners[1].1,
        [["bye".to_owned(), "winner of #2".to_owned()]]
    );
    play_out(&mut session, "");
    assert!(session.bracket(session.only()).is_some());
}

/// After a double forfeit in the winner bracket, nobody plays the match the one going on later
/// forfeits too, so the bracket names who goes on from it: the winner of the match beside, and the
/// one going on later, whom the loser bracket already names.
#[test]
fn a_pairing_forfeited_before_is_passed_through() {
    let mut session = Given::new()
        .entrants(&[
            "Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Grace", "Heidi",
        ])
        .format(DoubleElimination::ID)
        .started();
    let first = matches(&session)[0].clone();

    session
        .report(session.first(), first.id, MatchResult::DoubleForfeit)
        .unwrap();

    let bracket = session.bracket(session.only()).unwrap();
    let winners = columns(&bracket.sections[0]);
    let forfeited = &bracket.sections[0].columns[1].pairings[0];
    assert_eq!(winners[1].1[0], ["bye", "winner of #2"]);
    assert_eq!(winners[2].1[0][0], "winner of #2");
    let never_played = forfeited.number.unwrap();
    let sides: Vec<String> = bracket
        .sections
        .iter()
        .flat_map(columns)
        .flat_map(|(_, pairings)| pairings.into_iter().flatten())
        .collect();
    assert!(
        !sides
            .iter()
            .any(|side| side.ends_with(&format!(" of #{never_played}"))),
        "{sides:?}"
    );
    let later = columns(&bracket.sections[1])[1]
        .1
        .iter()
        .flatten()
        .filter(|side| {
            [&first.a, &first.b]
                .map(|team| names(team).join(""))
                .contains(side)
        })
        .count();
    assert_eq!(later, 1, "{sides:?}");
}

/// Once both sides lost the final of the winner bracket, or the final of the loser bracket, the
/// grand final is not played again whoever wins it, which the bracket says at once.
#[test]
fn a_grand_final_no_longer_played_again_says_so_before_it_is_played() {
    for forfeited in ["Winners final", "Losers final"] {
        let mut session = Given::new().format(DoubleElimination::ID).started();
        loop {
            let row = session.playable(session.all()).remove(0);
            let decides = english(row.stage.clone()).as_deref() == Some(forfeited);
            let result = if decides {
                MatchResult::DoubleForfeit
            } else {
                MatchResult::AWins
            };
            session.report(session.first(), row.id, result).unwrap();
            if decides {
                break;
            }
        }

        let bracket = session.bracket(session.only()).unwrap();

        let reset = &bracket.sections[2].columns[1].pairings[0];
        assert_eq!(reset.unplayed, Some(Unplayed::NotNeeded), "{forfeited}");
    }
}

/// Of five entrants, three have byes in the quarterfinals: each of them is a pairing of its own,
/// against a bye, never a match, whose line leads on to the semifinal, which names who moved on.
#[test]
fn a_pairing_against_a_bye_has_its_place_in_the_tree() {
    let session = Given::new()
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Erin"])
        .format(SingleElimination::ID)
        .started();

    let bracket = session.bracket(session.only()).unwrap();

    let knockout = &bracket.sections[0].columns;
    let stages = knockout
        .iter()
        .map(|column| english(column.stage.clone()).unwrap());
    assert_eq!(
        stages.collect::<Vec<_>>(),
        ["Quarterfinals", "Semifinals", "Final"]
    );
    let quarterfinals = &knockout[0].pairings;
    let against_byes: Vec<_> = quarterfinals
        .iter()
        .filter(|pairing| pairing.sides.contains(&BracketEntry::Bye))
        .collect();
    assert_eq!((quarterfinals.len(), against_byes.len()), (4, 3));
    for pairing in &against_byes {
        assert_eq!((pairing.number, &pairing.r#match), (None, &None));
        assert!(matches!(pairing.sides[0], BracketEntry::Team(_)));
        assert!(pairing.line_out.is_some());
    }
    let lines: Vec<_> = quarterfinals
        .iter()
        .map(|pairing| pairing.line_out)
        .collect();
    assert_eq!(
        lines,
        [Some(BracketLine::Down), Some(BracketLine::Up)].repeat(2)
    );
    // each semifinal takes the winners of two quarterfinals, in order, those of byes by name
    for (index, semifinal) in knockout[1].pairings.iter().enumerate() {
        assert!(semifinal.line_in);
        for (side, entry) in semifinal.sides.iter().enumerate() {
            let quarterfinal = &quarterfinals[2 * index + side];
            match quarterfinal.number {
                Some(number) => assert_eq!(*entry, BracketEntry::WinnerOf(number)),
                None => assert_eq!(*entry, quarterfinal.sides[0]),
            }
        }
    }
}

/// Of three entrants, the loser of the one semifinal is third without a match for third place,
/// which the bracket shows as its pairing against a bye.
#[test]
fn a_match_for_third_place_against_nobody_is_against_a_bye() {
    let session = Given::new()
        .entrants(&["Alice", "Bob", "Carol"])
        .format(SingleElimination::ID)
        .started();

    let bracket = session.bracket(session.only()).unwrap();

    let last = bracket.sections[0].columns.last().unwrap();
    assert_eq!(english(last.stage.clone()).unwrap(), "Final");
    let (stage, pairings) = column(last.below.as_deref().unwrap());
    assert_eq!(stage, "Third place");
    let [sides] = &pairings[..] else {
        panic!("expected one pairing for third place");
    };
    let mut sides = sides.clone();
    sides.sort();
    assert_eq!(sides, ["bye", "loser of #1"]);
    let third = &last.below.as_ref().unwrap().pairings[0];
    assert_eq!(third.number, None);
}

/// Of twenty entrants, twelve have byes in the round of 32, which has its sixteen pairings all the
/// same, four of them matches.
#[test]
fn a_knockout_with_many_byes_draws_every_pairing() {
    let names: Vec<&'static str> = (1..=20)
        .map(|number| &*format!("Entrant {number}").leak())
        .collect();
    let session = Given::new()
        .entrants(&names)
        .format(SingleElimination::ID)
        .started();

    let bracket = session.bracket(session.only()).unwrap();

    let first = &bracket.sections[0].columns[0].pairings;
    let matches = first.iter().filter(|pairing| pairing.number.is_some());
    assert_eq!((first.len(), matches.count()), (16, 4));
    assert_eq!(bracket.sections[0].columns[1].pairings.len(), 8);
}

/// Of five entrants, the loser bracket starts with two pairings of the losers of the winner
/// bracket's first round, only one of whom plays it: a pairing of a bye and that loser, and one of
/// two byes, which is drawn as such. A side waiting for the winner of a pairing against a bye
/// waits for whoever plays the bye.
#[test]
fn a_bye_is_passed_through_to_whoever_plays_it() {
    let session = Given::new()
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Erin"])
        .format(DoubleElimination::ID)
        .started();

    let bracket = session.bracket(session.only()).unwrap();

    let losers = &bracket.sections[1].columns;
    let stages = losers
        .iter()
        .map(|column| english(column.stage.clone()).unwrap());
    assert_eq!(
        stages.collect::<Vec<_>>(),
        [
            "Losers round 1",
            "Losers round 2",
            "Losers round 3",
            "Losers final"
        ]
    );
    let sides = |column: &BracketColumn| -> Vec<Vec<String>> {
        // whichever side the draw put the bye on
        self::column(column)
            .1
            .into_iter()
            .map(|sides| {
                let mut sides = sides.to_vec();
                sides.sort();
                sides
            })
            .collect()
    };
    assert_eq!(
        sides(&losers[0]),
        [vec!["bye", "loser of #1"], vec!["bye", "bye"]]
    );
    assert!(
        losers[0]
            .pairings
            .iter()
            .all(|pairing| pairing.number.is_none())
    );
    assert_eq!(
        sides(&losers[1]),
        [
            vec!["loser of #1", "loser of #3"],
            vec!["bye", "loser of #2"]
        ],
        "the losers of the winner bracket, rather than the winners of the byes they get first"
    );
    assert_eq!(
        sides(&losers[2]),
        [vec!["loser of #2", "winner of #4"]],
        "whoever gets the bye of the pairing of a bye and the loser of #2"
    );
}

/// Reports side A as the winner of every match playable, as long as there is one, except
/// `exception`, a stage in English whose match side B wins.
fn play_out(session: &mut Session, exception: &str) {
    while let Some(row) = session.playable(session.all()).into_iter().next() {
        let result = if english(row.stage.clone()).as_deref() == Some(exception) {
            MatchResult::BWins
        } else {
            MatchResult::AWins
        };
        session.report(session.first(), row.id, result).unwrap();
    }
}

/// The reset of the grand final is "if needed" until it is scheduled, or until the champion of the
/// winner bracket won the grand final, which leaves it unplayed.
#[test]
fn the_reset_of_the_grand_final_is_only_if_needed_until_that_is_decided() {
    let reset = |session: &Session| {
        let bracket = session.bracket(session.only()).unwrap();
        bracket.sections[2].columns[1].pairings[0].clone()
    };
    let mut session = Given::new().format(DoubleElimination::ID).started();
    assert!(reset(&session).only_if_needed);

    play_out(&mut session, "none");

    let not_needed = reset(&session);
    assert!(!not_needed.only_if_needed);
    assert_eq!(not_needed.unplayed, Some(Unplayed::NotNeeded));
    let grand_final = &session.bracket(session.only()).unwrap().sections[2].columns[0].pairings[0];
    assert_eq!(grand_final.line_out, None);

    let mut session = Given::new().format(DoubleElimination::ID).started();
    play_out(&mut session, "Grand final");
    let played = reset(&session);
    assert!(!played.only_if_needed && played.unplayed.is_none());
    assert!(played.r#match.is_some());
}

/// The round of the final is named by it, though the match for third place is played in it too.
#[test]
fn the_round_of_the_final_is_named_the_final() {
    let mut session = Given::new().format(SingleElimination::ID).started();
    while session.rounds(session.all()).len() < 2 {
        let row = session.playable(session.all()).remove(0);
        session
            .report(session.first(), row.id, MatchResult::AWins)
            .unwrap();
    }
    for row in session.playable(session.all()) {
        session
            .report(session.first(), row.id, MatchResult::AWins)
            .unwrap();
    }

    let rounds = session.rounds(session.all());

    let last = rounds.last().unwrap();
    assert_eq!(english(last.stage.clone()).as_deref(), Some("Final"));
    assert_eq!(last.matches, 2, "the final and the match for third place");
}
