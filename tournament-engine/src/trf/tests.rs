#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{Decision, MatchResult, ResultReason, Score, Sides};

/// Tournaments bbpPairings generated (`bbpPairings.exe --dutch -g [config] -o <file> -s <seed>`):
/// 60 players and 5 rounds by default (seed 7); 9 players and 5 rounds with forfeits, retirements
/// and half-point byes (seed 117); 12 players and 6 rounds, 3 points for a win, 1 for a draw, 2
/// for a pairing-allocated bye (seed 42).
const BBP: [(&str, &str); 3] = [
    ("bbp-default", include_str!("fixtures/bbp-default.trf")),
    ("bbp-odd", include_str!("fixtures/bbp-odd.trf")),
    ("bbp-points", include_str!("fixtures/bbp-points.trf")),
];

/// A tournament as a tournament program would report it: every header, every field of the
/// players, names beyond ASCII, lines ending in CR LF, and the last round paired but not played.
const OPEN: &str = include_str!("fixtures/open.trf");

/// A file of player lines, each a starting number and its rounds, as in [`round`].
#[derive(Default)]
struct FileBuilder {
    file: TrfFile,
}

impl FileBuilder {
    fn player(mut self, number: u16, rounds: &[&str]) -> Self {
        self.file.lines.push(Line::Player(TrfPlayer {
            number,
            rounds: rounds.iter().map(|text| round(text)).collect(),
            ..TrfPlayer::default()
        }));
        self
    }

    fn line(mut self, line: &str) -> Self {
        self.file.lines.extend(TrfFile::parse(line).unwrap().lines);
        self
    }

    fn build(self) -> TrfFile {
        self.file
    }

    fn history(self) -> History {
        let (history, warnings) = History::from_trf(&self.file).unwrap();
        assert_eq!(warnings, []);
        history
    }

    fn mapping_error(self) -> MappingError {
        History::from_trf(&self.file).unwrap_err()
    }
}

/// A round as `<opponent> <colour> <result>`, each `_` for none, e.g. `2 w 1` or `_ _ U`; empty
/// for a blank one.
fn round(text: &str) -> TrfRound {
    if text.is_empty() {
        return TrfRound::default();
    }
    let [opponent, colour, result] = text.split(' ').collect::<Vec<_>>()[..] else {
        panic!("`{text}` is no round");
    };
    TrfRound {
        opponent: (opponent != "_").then(|| opponent.parse().unwrap()),
        colour: match colour {
            "w" => Some(Colour::White),
            "b" => Some(Colour::Black),
            _ => None,
        },
        result: result.chars().next().and_then(ResultCode::from_code),
    }
}

fn parse_error(text: &str) -> ParseError {
    TrfFile::parse(text).unwrap_err()
}

/// A player line of `number` with `rounds` written from column 92, the other fields blank.
fn player_line(number: u16, rounds: &str) -> String {
    format!("001 {number:>4}{:83}{rounds}", "")
}

#[test]
fn files_of_bbp_pairings_are_written_back_byte_for_byte() {
    for (name, text) in BBP {
        let file = TrfFile::parse(text).unwrap();
        assert_eq!(file.write().unwrap(), text, "{name}");
    }
}

#[test]
fn files_of_bbp_pairings_are_written_back_from_their_history() {
    for (name, text) in BBP {
        let file = TrfFile::parse(text).unwrap();
        let (history, warnings) = History::from_trf(&file).unwrap();
        assert_eq!(warnings, [], "{name}");
        let mut written = file.clone();
        history.write_into(&mut written).unwrap();
        assert_eq!(written, file, "{name}");
    }
}

#[test]
fn a_history_comes_back_from_the_file_it_is_written_as() {
    for (name, text) in BBP.into_iter().chain([("open", OPEN)]) {
        let (history, _) = History::from_trf(&TrfFile::parse(text).unwrap()).unwrap();
        let written = history.to_trf().unwrap().write().unwrap();
        let (read, warnings) = History::from_trf(&TrfFile::parse(&written).unwrap()).unwrap();
        assert_eq!(warnings, [], "{name}");
        assert_eq!(read, history, "{name}");
    }
}

#[test]
fn a_file_parses_into_what_it_is_written_as() {
    let file = TrfFile::parse(OPEN).unwrap();
    let written = file.write().unwrap();
    let again = TrfFile::parse(&written).unwrap();
    assert_eq!(again, file);
    assert_eq!(again.write().unwrap(), written);
}

#[test]
fn every_field_of_a_player_line_is_read_from_its_columns() {
    let file = TrfFile::parse(OPEN).unwrap();
    let player = file.players().nth(4).unwrap();
    assert_eq!(
        *player,
        TrfPlayer {
            number: 5,
            sex: Some('w'),
            title: "WFM".to_owned(),
            name: "Horváth, Zsófia".to_owned(),
            rating: Some(2105),
            federation: "HUN".to_owned(),
            fide_id: "730561".to_owned(),
            birth_date: "2001/05/21".to_owned(),
            points: Some(Score::new(2.0)),
            rank: Some(6),
            rounds: vec![
                round("1 b 0"),
                round("9 w D"),
                round("8 b ="),
                round("_ _ U"),
                round("7 w _"),
            ],
        }
    );
    let unrated = file.players().nth(8).unwrap();
    assert_eq!((unrated.rating, unrated.fide_id.as_str()), (None, ""));
}

#[test]
fn headers_are_read_by_their_code() {
    let file = TrfFile::parse(OPEN).unwrap();
    assert_eq!(
        file.header(codes::TOURNAMENT_NAME),
        Some("Spring Open Musterstadt 2026")
    );
    assert_eq!(file.header(codes::CITY), Some("Musterstadt"));
    assert_eq!(file.header(codes::NUMBER_OF_TEAMS), Some("0"));
    assert_eq!(file.header("999"), None);
}

#[test]
fn extensions_are_read_into_their_lines() {
    let file =
        TrfFile::parse("XXR 7\r142 9\rXXC rank white1\rBBW  3.0\r162  W 3.0    D10.0\r").unwrap();
    assert_eq!(
        file.lines,
        [
            Line::TotalRounds {
                code: RoundsCode::Xxr,
                rounds: 7
            },
            Line::TotalRounds {
                code: RoundsCode::Trf2026,
                rounds: 9
            },
            Line::Configuration(vec!["rank".to_owned(), "white1".to_owned()]),
            Line::PointValue {
                kind: PointKind::Win,
                points: Score::new(3.0)
            },
            Line::PointSystem(vec![('W', Score::new(3.0)), ('D', Score::new(10.0))]),
        ]
    );
}

#[test]
fn unknown_lines_are_kept_as_they_are() {
    let text = "### a comment\r\rXYZ whatever this is\r 012 indented\r";
    let file = TrfFile::parse(text).unwrap();
    assert_eq!(file.lines[0], Line::Other("### a comment".to_owned()));
    assert_eq!(file.lines[1], Line::Other(String::new()));
    assert_eq!(file.lines[3], Line::Other(" 012 indented".to_owned()));
    assert_eq!(file.write().unwrap(), text);
}

#[test]
fn small_differences_of_format_are_tolerated() {
    let tidy = FileBuilder::default()
        .player(1, &["2 w 1", "_ _ H"])
        .player(2, &["1 b 0"])
        .build();
    // lines ending in LF, trailing whitespace, lowercase codes, a blank opponent, a short line
    // and a blank round at the end
    let untidy = format!(
        "{}  \n{}\n",
        player_line(1, "   2 W 1       - h"),
        player_line(2, "   1 b 0          "),
    );
    assert_eq!(TrfFile::parse(&untidy).unwrap(), tidy);
    assert_eq!(
        TrfFile::parse("001    7")
            .unwrap()
            .players()
            .next()
            .unwrap()
            .number,
        7
    );
}

#[test]
fn a_broken_player_line_is_refused_naming_its_line_and_columns() {
    let error = parse_error(&format!("012 x\r{}\r", player_line(1, "   x w 1")));
    assert_eq!(error.line, 2);
    assert_eq!(
        error.kind,
        ParseErrorKind::Invalid {
            columns: (92, 95),
            what: "starting number",
            text: "x".to_owned(),
        }
    );
    assert_eq!(
        error.to_string(),
        "line 2: columns 92-95: `x` is no starting number"
    );

    assert_eq!(
        parse_error(&player_line(1, "   2 g 1")).to_string(),
        "line 1: column 97: `g` is no colour"
    );
    assert!(matches!(
        parse_error(&player_line(1, "   2 w X")).kind,
        ParseErrorKind::Invalid { what: "result", .. }
    ));
    assert!(matches!(
        parse_error("001 abcd").kind,
        ParseErrorKind::Invalid {
            what: "starting number",
            ..
        }
    ));
    assert!(matches!(
        parse_error("001").kind,
        ParseErrorKind::Invalid {
            what: "starting number",
            ..
        }
    ));
}

#[test]
fn text_between_the_columns_is_refused() {
    assert_eq!(
        parse_error(&player_line(1, "   2 w 1 x")).kind,
        ParseErrorKind::OutsideFields {
            column: 101,
            text: "x".to_owned()
        }
    );
    assert_eq!(
        parse_error("001    1xm").kind,
        ParseErrorKind::OutsideFields {
            column: 9,
            text: "x".to_owned()
        }
    );
}

#[test]
fn broken_extensions_are_refused() {
    assert_eq!(
        parse_error("XXR seven").kind,
        ParseErrorKind::InvalidRounds("seven".to_owned())
    );
    assert_eq!(
        parse_error("BBD half").kind,
        ParseErrorKind::InvalidPoints("half".to_owned())
    );
    assert_eq!(
        parse_error("162  W").kind,
        ParseErrorKind::InvalidPointSystem("W".to_owned())
    );
}

#[test]
fn what_does_not_fit_its_columns_is_not_written() {
    let write = |player: TrfPlayer| {
        TrfFile {
            lines: vec![Line::Player(player)],
        }
        .write()
    };
    let error = write(TrfPlayer {
        name: "x".repeat(34),
        ..TrfPlayer::default()
    });
    assert!(matches!(
        error,
        Err(WriteError::DoesNotFit { field: "name", .. })
    ));
    for points in [Score::new(100.0), Score::new(0.25)] {
        let error = write(TrfPlayer {
            points: Some(points),
            ..TrfPlayer::default()
        });
        assert_eq!(error, Err(WriteError::Points(points)));
    }
    let file = TrfFile {
        lines: vec![Line::Other("a\nb".to_owned())],
    };
    assert_eq!(file.write(), Err(WriteError::LineBreak));
}

#[test]
fn points_are_written_with_one_decimal() {
    let file = TrfFile {
        lines: vec![Line::Player(TrfPlayer {
            number: 1,
            points: Some(Score::new(0.1) + Score::new(2.2)),
            ..TrfPlayer::default()
        })],
    };
    assert!(file.write().unwrap().ends_with(" 2.3\r"));
}

#[test]
fn every_result_and_bye_is_read_and_written_back() {
    let file = FileBuilder::default()
        .player(
            1,
            &[
                "2 w 1", "3 b =", "4 w +", "5 b W", "6 w D", "_ _ H", "7 b -",
            ],
        )
        .player(2, &["1 b 0", "_ _ U", "_ _ F", "_ _ Z", "", "7 w L"])
        .player(3, &["_ _ U", "1 w =", "_ _ F", "_ _ Z", "", "6 _ -"])
        .player(4, &["_ _ U", "_ _ U", "1 b -", "_ _ Z", "", "5 _ +"])
        .player(5, &["_ _ U", "_ _ U", "_ _ F", "1 w L", "", "4 _ -"])
        .player(6, &["_ _ U", "_ _ U", "_ _ F", "_ _ Z", "1 b D", "3 _ -"])
        .player(
            7,
            &["_ _ U", "_ _ U", "_ _ F", "_ _ Z", "", "2 b W", "1 w +"],
        )
        .build();
    let (history, _) = History::from_trf(&file).unwrap();
    let mut written = file.clone();
    history.write_into(&mut written).unwrap();
    let rounds = |file: &TrfFile| -> Vec<Vec<TrfRound>> {
        file.players().map(|player| player.rounds.clone()).collect()
    };
    assert_eq!(rounds(&written), rounds(&file));
    assert_eq!(History::from_trf(&written).unwrap().0, history);
}

#[test]
fn results_are_read_into_decisions_for_white() {
    let history = FileBuilder::default()
        .player(1, &["2 b 1", "2 w +", "2 b D", "2 _ -", "2 w _"])
        .player(2, &["1 w 0", "1 b -", "1 w D", "1 _ -", "1 b _"])
        .history();
    let [one, two] = [1, 2].map(entrant_id);
    let game = |round: usize| &history.rounds[round].games[0];
    assert_eq!(
        *game(0),
        Game {
            sides: Sides::new(two, one),
            coloured: true,
            outcome: Some(Outcome::Decided(Decision::new(MatchResult::BWins))),
        }
    );
    assert_eq!(
        game(1).outcome,
        Some(Outcome::Decided(
            Decision::new(MatchResult::AWins).with_reason(ResultReason::FORFEIT)
        ))
    );
    assert_eq!(
        game(2).outcome,
        Some(Outcome::Decided(
            Decision::new(MatchResult::Draw).with_reason(NOT_RATED)
        ))
    );
    assert_eq!(
        *game(3),
        Game {
            sides: Sides::new(one, two),
            coloured: false,
            outcome: Some(Outcome::DoubleForfeit),
        }
    );
    assert_eq!(game(4).outcome, None);
}

#[test]
fn players_without_an_opponent_are_unpaired() {
    let history = FileBuilder::default()
        .player(1, &["_ _ U", "_ _ F", "_ _ H", "_ _ Z", "", "_ _ U"])
        .history();
    let absences: Vec<Absence> = history
        .rounds
        .iter()
        .map(|round| round.unpaired[0].absence)
        .collect();
    assert_eq!(
        absences,
        [
            Absence::PairingAllocatedBye,
            Absence::FullPointBye,
            Absence::HalfPointBye,
            Absence::ZeroPointBye,
            Absence::NotPaired,
            Absence::PairingAllocatedBye,
        ]
    );
}

#[test]
fn a_player_listing_fewer_rounds_is_not_paired_in_the_others() {
    let history = FileBuilder::default()
        .player(1, &["2 w 1", "3 w 1"])
        .player(2, &["1 b 0"])
        .player(3, &["_ _ U", "1 b 0"])
        .history();
    assert_eq!(
        history.rounds[1].unpaired,
        [Unpaired {
            player: entrant_id(2),
            absence: Absence::NotPaired,
        }]
    );
}

#[test]
fn starting_numbers_keep_their_gaps_and_order_the_players() {
    let history = FileBuilder::default()
        .player(7, &["3 b 0"])
        .player(3, &["7 w 1"])
        .history();
    assert_eq!(
        history.players,
        [
            Player {
                id: entrant_id(3),
                number: 3,
            },
            Player {
                id: entrant_id(7),
                number: 7,
            },
        ]
    );
    assert_eq!(
        history.rounds[0].games[0].sides,
        Sides::new(entrant_id(3), entrant_id(7))
    );
    let written = history.to_trf().unwrap();
    let numbers: Vec<u16> = written.players().map(|player| player.number).collect();
    assert_eq!(numbers, [3, 7]);
}

#[test]
fn the_points_of_each_result_come_from_the_scoring() {
    let history = FileBuilder::default()
        .line("BBW  3.0\rBBD  2.0\rBBL  1.0\rBBZ  0.5\rBBF  0.2\rBBU  2.5")
        .player(
            1,
            &[
                "2 w 1", "2 w =", "2 w 0", "2 w -", "_ _ U", "_ _ F", "_ _ H", "_ _ Z", "",
            ],
        )
        .player(2, &["1 b 0", "1 b =", "1 b 1", "1 b +"])
        .build();
    let (history, _) = History::from_trf(&history).unwrap();
    // 3 + 2 + 1 + 0.2 + 2.5 + 3 + 2 + 0.5 + 0.5
    assert_eq!(history.points(entrant_id(1)), Score::new(14.7));
}

#[test]
fn a_point_system_line_gives_the_scoring() {
    let file = FileBuilder::default()
        .line("162  W 3.0    D 1.0    A 0.5")
        .build();
    let (history, _) = History::from_trf(&file).unwrap();
    assert_eq!(
        history.scoring,
        Scoring {
            win: Score::new(3.0),
            draw: Score::ONE,
            loss: Score::ZERO,
            forfeit_loss: Score::new(0.5),
            zero_point_bye: Score::new(0.5),
            pairing_allocated_bye: Score::new(3.0),
        }
    );
}

#[test]
fn a_pairing_allocated_bye_is_worth_a_win_unless_given() {
    let scoring = |lines: &str| {
        let file = FileBuilder::default().line(lines).build();
        History::from_trf(&file).unwrap().0.scoring
    };
    assert_eq!(scoring("BBW  2.0").pairing_allocated_bye, Score::new(2.0));
    assert_eq!(
        scoring("BBU  1.0\rBBW  2.0").pairing_allocated_bye,
        Score::ONE
    );
    assert_eq!(
        scoring("162  P 1.5    W 2.0").pairing_allocated_bye,
        Score::new(1.5)
    );
}

#[test]
fn a_scoring_is_written_as_what_differs_from_the_default() {
    let history = History {
        players: Vec::new(),
        rounds: Vec::new(),
        scoring: Scoring {
            win: Score::new(3.0),
            draw: Score::ONE,
            ..Scoring::default()
        },
        total_rounds: Some(9),
        first_colour: Some(Colour::Black),
    };
    let file = history.to_trf().unwrap();
    assert_eq!(
        file.write().unwrap(),
        "XXR 9\rXXC black1\rBBW  3.0\rBBD  1.0\rBBU  1.0\r"
    );
    assert_eq!(History::from_trf(&file).unwrap().0, history);
}

#[test]
fn an_unknown_kind_of_a_point_system_is_refused() {
    let error = FileBuilder::default().line("162  X 1.0").mapping_error();
    assert_eq!(error, MappingError::UnknownPointKind('X'));
}

#[test]
fn points_that_differ_from_the_results_are_warned_of() {
    let mut file = FileBuilder::default()
        .player(1, &["2 w 1"])
        .player(2, &["1 b 0"])
        .build();
    let Line::Player(player) = &mut file.lines[1] else {
        unreachable!()
    };
    player.points = Some(Score::new(0.5));
    let (_, warnings) = History::from_trf(&file).unwrap();
    assert_eq!(
        warnings,
        [Warning::PointsDiffer {
            number: 2,
            stored: Score::new(0.5),
            calculated: Score::ZERO,
        }]
    );
}

#[test]
fn the_configuration_gives_the_colour_of_the_first_round() {
    let history = FileBuilder::default().line("XXC rank black1").history();
    assert_eq!(history.first_colour, Some(Colour::Black));
    let history = TrfFile::parse(OPEN).map(|file| History::from_trf(&file).unwrap().0);
    assert_eq!(history.unwrap().first_colour, Some(Colour::White));
}

#[test]
fn games_whose_players_disagree_are_refused() {
    let contradiction = MappingError::Contradiction {
        round: 1,
        number: 1,
        opponent: 2,
    };
    for (one, two) in [
        ("2 w 1", "1 b 1"),
        ("2 w 1", "1 w 0"),
        ("2 w 1", "1 _ 0"),
        ("2 w 1", "3 b 0"),
        ("2 w =", "1 b 0"),
        ("2 w 1", "1 b -"),
        ("2 w 1", "1 b _"),
        ("2 w W", "1 b 0"),
    ] {
        let error = FileBuilder::default()
            .player(1, &[one])
            .player(2, &[two])
            .player(3, &["_ _ U"])
            .mapping_error();
        assert_eq!(error, contradiction, "{one} against {two}");
    }
}

#[test]
fn entries_that_make_no_sense_are_refused() {
    let error = |rounds: &[&str]| {
        FileBuilder::default()
            .player(1, rounds)
            .player(2, &["1 b 0"])
            .mapping_error()
    };
    assert_eq!(
        error(&["1 w 1"]),
        MappingError::PlaysThemselves {
            round: 1,
            number: 1
        }
    );
    assert_eq!(
        error(&["9 w 1"]),
        MappingError::UnknownOpponent {
            round: 1,
            number: 1,
            opponent: 9
        }
    );
    assert_eq!(
        error(&["2 w U"]),
        MappingError::ByeWithOpponent {
            round: 1,
            number: 1,
            code: 'U'
        }
    );
    assert_eq!(
        error(&["_ _ 1"]),
        MappingError::ResultWithoutOpponent {
            round: 1,
            number: 1,
            code: '1'
        }
    );
    assert_eq!(
        error(&["_ w U"]),
        MappingError::ColourWithoutOpponent {
            round: 1,
            number: 1
        }
    );
}

#[test]
fn a_starting_number_given_twice_or_0_is_refused() {
    let builder = || FileBuilder::default().player(1, &[]);
    assert_eq!(
        builder().player(1, &[]).mapping_error(),
        MappingError::DuplicateNumber(1)
    );
    assert_eq!(
        builder().player(0, &[]).mapping_error(),
        MappingError::ZeroNumber
    );
}

#[test]
fn more_rounds_than_the_tournament_has_are_refused() {
    let error = FileBuilder::default()
        .line("XXR 1")
        .player(1, &["_ _ U", "_ _ U"])
        .mapping_error();
    assert_eq!(
        error,
        MappingError::MoreRoundsThanTotal {
            played: 2,
            total: 1
        }
    );
}

#[test]
fn a_history_is_written_into_a_file_only_of_the_same_players() {
    let history = FileBuilder::default().player(1, &["_ _ U"]).history();
    let mut other = FileBuilder::default().player(2, &[]).build();
    assert_eq!(
        history.write_into(&mut other),
        Err(MappingError::NotInHistory(2))
    );
    let mut fewer = TrfFile::default();
    assert_eq!(
        history.write_into(&mut fewer),
        Err(MappingError::NotInFile(1))
    );
}

#[test]
fn a_history_that_trf_cannot_hold_is_not_written() {
    let mut history = FileBuilder::default()
        .player(1, &["2 w 1"])
        .player(2, &["1 b 0"])
        .history();
    let game = &mut history.rounds[0].games[0];
    let forfeited_draw = Decision::new(MatchResult::Draw).with_reason(ResultReason::FORFEIT);
    game.outcome = Some(Outcome::Decided(forfeited_draw.clone()));
    assert_eq!(
        history.to_trf(),
        Err(MappingError::NoCode {
            round: 1,
            decision: forfeited_draw,
        })
    );

    history.rounds[0].games[0].outcome = None;
    history.rounds[0].unpaired.push(Unpaired {
        player: entrant_id(1),
        absence: Absence::NotPaired,
    });
    assert_eq!(
        history.to_trf(),
        Err(MappingError::PairedTwice {
            round: 1,
            number: 1
        })
    );

    history.rounds[0].unpaired[0].player = entrant_id(3);
    assert_eq!(
        history.to_trf(),
        Err(MappingError::UnknownPlayer(entrant_id(3)))
    );
}
