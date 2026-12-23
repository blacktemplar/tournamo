//! The tie-breaks of FIDE's regulations (C.07 in force since 1 March 2026) on tournaments whose
//! values are known: those of `fixtures/` (see its `README.md`), read into a competition as the
//! comparisons with bbpPairings read theirs, with the plugins of the tie-break added, and the
//! values compared with those Gacrux, FIDE's checker of tie-breaks, gives. Besides, the ranks of
//! the tournaments of Gacrux' corpus whose tie-breaks we offer are compared with those the corpus
//! gives them, where `GACRUX_CORPUS` names it (see `tests/bbp_pairings`).

#[path = "../bbp_pairings/chess.rs"]
mod chess;
#[cfg(not(target_arch = "wasm32"))]
#[path = "../bbp_pairings/corpus.rs"]
mod corpus;
// the converters of the comparisons with bbpPairings, which use more of them
#[path = "../bbp_pairings/convert.rs"]
#[allow(dead_code, reason = "shared with the comparisons with bbpPairings")]
mod convert;

use convert::{competition_with, division};
use serde::{Deserialize, Serialize};
use tournament_engine::{
    CompetitionStateMachine, DivisionView, PhasePluginsBuilder, Score,
    plugin_factory::{Plugin, PluginType},
    plugins::{
        metrics_calculator::{
            Buchholz, BuchholzCalculator, Cell, EarlierStartingPlace,
            HigherAverageBuchholzOfOpponents, MatchesAsSideB, MatchesAsSideBCalculator,
            MoreKoyaPoints, MorePointsInDirectEncounters, PointsAgainstOpponentsCalculator,
            ProgressiveScores, ProgressiveScoresCalculator, RoundsWon, RoundsWonCalculator,
            SonnebornBerger, SonnebornBergerCalculator, WinsDrawsLosses,
        },
        phase_format::{PhaseFormat, Schedule},
        ranker::SliceRanker as _,
    },
    trf::{History, TrfFile, entrant_id},
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// A tournament of Mario Held's exercises in tie-breaking: five rounds of sixteen players, with
/// half-point and zero-point byes, pairing-allocated byes and forfeits.
const HELD_SWISS_5: &str = include_str!("fixtures/held_swiss_5.trf");

/// What Gacrux gives for [`HELD_SWISS_5`] under the rules of 2026, as
/// [`MANY_UNPLAYED_VALUES`] lists them.
const HELD_SWISS_5_VALUES: &str = include_str!("fixtures/held_swiss_5.2026-03-01.txt");

/// A tournament of seven rounds of fifteen players with every kind of round not played.
const MANY_UNPLAYED: &str = include_str!("fixtures/swiss_with_many_unplayed_rounds.trf");

/// What Gacrux gives for [`MANY_UNPLAYED`] under the rules of 2026: a row per player, a column
/// per tie-break, by its acronym, separated by tabs.
const MANY_UNPLAYED_VALUES: &str =
    include_str!("fixtures/swiss_with_many_unplayed_rounds.2026-03-01.all.txt");

/// A format that pairs nothing when asked: only the rounds given count here, not what a format
/// would pair instead.
#[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
#[plugin(id = "test::pairs_nothing", label = "pairs nothing")]
struct PairsNothing;

#[typetag::serde(name = <PairsNothing as PluginType>::ID)]
impl PhaseFormat for PairsNothing {
    fn pairs_when_asked(&self) -> bool {
        true
    }

    fn create_new_matches(&mut self, _: &DivisionView<'_>) -> Schedule {
        Schedule::default()
    }
}

/// The competition of the tournament `trf`, its phase with the plugins `more` adds.
fn competition(
    trf: &str,
    more: impl FnOnce(PhasePluginsBuilder) -> PhasePluginsBuilder,
) -> CompetitionStateMachine {
    let (history, _) = History::from_trf(&TrfFile::parse(trf).unwrap()).unwrap();
    competition_with(&history, Box::new(PairsNothing), more)
}

/// The metric `M` of the player of the starting number `number` in `machine`, as a score.
fn value_of<M>(machine: &CompetitionStateMachine, number: u16) -> Score
where
    M: tournament_engine::TypeMapValue + AsRef<Score>,
{
    let data = division(machine.current()).data();
    let ranking = data
        .rankings()
        .values()
        .find(|ranking| ranking.entrants()[0] == entrant_id(number))
        .expect("a ranking of every player");
    *ranking
        .metric::<M>()
        .expect("the phase calculates it")
        .as_ref()
}

/// The values of the tie-break `acronym` in `table`, a table of Gacrux, by starting number.
fn column(table: &str, acronym: &str) -> Vec<(u16, Score)> {
    let mut lines = table.lines();
    let header: Vec<&str> = lines.next().unwrap().split('\t').collect();
    let index = header.iter().position(|name| *name == acronym).unwrap();
    lines
        .filter(|line| line.contains('\t'))
        .map(|line| {
            let cells: Vec<&str> = line.split('\t').collect();
            (cells[0].parse().unwrap(), cells[index].parse().unwrap())
        })
        .collect()
}

#[test]
fn the_buchholz_of_many_unplayed_rounds_is_that_of_gacrux() {
    let machine = competition(MANY_UNPLAYED, |plugins| {
        plugins.add_metric(BuchholzCalculator::new())
    });
    for (number, expected) in column(MANY_UNPLAYED_VALUES, "BH") {
        assert_eq!(
            value_of::<Buchholz>(&machine, number),
            expected,
            "player {number}"
        );
    }
}

#[test]
fn the_buchholz_of_held_s_exercises_is_that_of_gacrux() {
    let machine = competition(HELD_SWISS_5, |plugins| {
        plugins.add_metric(BuchholzCalculator::new())
    });
    for (number, expected) in column(HELD_SWISS_5_VALUES, "BH") {
        assert_eq!(
            value_of::<Buchholz>(&machine, number),
            expected,
            "player {number}"
        );
    }
}

/// FIDE's modifiers, by their suffix of Gacrux' acronyms, each with how many of the lowest and of
/// the highest values it leaves out.
const MODIFIERS: [(&str, u32, u32); 5] = [
    ("", 0, 0),
    ("/C1", 1, 0),
    ("/C2", 2, 0),
    ("/M1", 1, 1),
    ("/M2", 2, 2),
];

/// The value of the player of the starting number `number` in `machine` of the metric `M`,
/// leaving out as `cut` does with a number of lowest and of highest values.
fn cut_of<M: tournament_engine::TypeMapValue>(
    machine: &CompetitionStateMachine,
    number: u16,
    cut: impl Fn(&M) -> Score,
) -> Score {
    let data = division(machine.current()).data();
    let ranking = data
        .rankings()
        .values()
        .find(|ranking| ranking.entrants()[0] == entrant_id(number))
        .expect("a ranking of every player");
    cut(ranking.metric::<M>().expect("the phase calculates it"))
}

#[test]
fn every_modifier_of_the_buchholz_gives_what_gacrux_does() {
    for (trf, values) in [
        (MANY_UNPLAYED, MANY_UNPLAYED_VALUES),
        (HELD_SWISS_5, HELD_SWISS_5_VALUES),
    ] {
        let machine = competition(trf, |plugins| plugins.add_metric(BuchholzCalculator::new()));
        for (suffix, lowest, highest) in MODIFIERS {
            for (number, expected) in column(values, &format!("BH{suffix}")) {
                assert_eq!(
                    cut_of(&machine, number, |buchholz: &Buchholz| buchholz
                        .cut(lowest, highest)),
                    expected,
                    "BH{suffix} of player {number}"
                );
            }
        }
    }
}

#[test]
fn every_modifier_of_the_sonneborn_berger_gives_what_gacrux_does() {
    for (trf, values) in [
        (MANY_UNPLAYED, MANY_UNPLAYED_VALUES),
        (HELD_SWISS_5, HELD_SWISS_5_VALUES),
    ] {
        let machine = competition(trf, |plugins| plugins.add_metric(sonneborn_berger()));
        for (suffix, lowest, highest) in MODIFIERS {
            for (number, expected) in column(values, &format!("SB{suffix}")) {
                assert_eq!(
                    cut_of(&machine, number, |sonneborn_berger: &SonnebornBerger| {
                        sonneborn_berger.cut(lowest, highest)
                    }),
                    expected,
                    "SB{suffix} of player {number}"
                );
            }
        }
    }
}

/// FIDE's Sonneborn-Berger: the points of a beaten opponent count fully, those of one played to a
/// draw half.
fn sonneborn_berger() -> SonnebornBergerCalculator {
    SonnebornBergerCalculator::new(Score::ONE, Score::new(0.5))
}

#[test]
fn the_sonneborn_berger_of_many_unplayed_rounds_is_that_of_gacrux() {
    let machine = competition(MANY_UNPLAYED, |plugins| {
        plugins.add_metric(sonneborn_berger())
    });
    for (number, expected) in column(MANY_UNPLAYED_VALUES, "SB") {
        assert_eq!(
            value_of::<SonnebornBerger>(&machine, number),
            expected,
            "player {number}"
        );
    }
}

#[test]
fn the_sonneborn_berger_of_held_s_exercises_is_that_of_gacrux() {
    let machine = competition(HELD_SWISS_5, |plugins| {
        plugins.add_metric(sonneborn_berger())
    });
    for (number, expected) in column(HELD_SWISS_5_VALUES, "SB") {
        assert_eq!(
            value_of::<SonnebornBerger>(&machine, number),
            expected,
            "player {number}"
        );
    }
}

#[test]
fn the_progressive_scores_and_their_cut_are_those_of_gacrux() {
    for (trf, values) in [
        (MANY_UNPLAYED, MANY_UNPLAYED_VALUES),
        (HELD_SWISS_5, HELD_SWISS_5_VALUES),
    ] {
        let machine = competition(trf, |plugins| {
            plugins.add_metric(ProgressiveScoresCalculator::default())
        });
        for (acronym, first) in [("PS", 0), ("PS/C1", 1)] {
            for (number, expected) in column(values, acronym) {
                assert_eq!(
                    cut_of(&machine, number, |scores: &ProgressiveScores| scores
                        .without_first(first)),
                    expected,
                    "{acronym} of player {number}"
                );
            }
        }
    }
}

#[test]
fn the_wins_and_the_games_won_are_those_of_gacrux() {
    for (trf, values) in [
        (MANY_UNPLAYED, MANY_UNPLAYED_VALUES),
        (HELD_SWISS_5, HELD_SWISS_5_VALUES),
    ] {
        let machine = competition(trf, |plugins| {
            plugins.add_metric(RoundsWonCalculator::default())
        });
        for (acronym, count) in [
            ("WIN", (|won| won.rounds) as fn(&RoundsWon) -> u32),
            ("WON", |won| won.played),
        ] {
            for (number, expected) in column(values, acronym) {
                assert_eq!(
                    cut_of(&machine, number, |won: &RoundsWon| Score::from(count(won))),
                    expected,
                    "{acronym} of player {number}"
                );
            }
        }
    }
}

#[test]
fn the_games_played_and_won_with_black_are_those_of_gacrux() {
    for (trf, values) in [
        (MANY_UNPLAYED, MANY_UNPLAYED_VALUES),
        (HELD_SWISS_5, HELD_SWISS_5_VALUES),
    ] {
        let machine = competition(trf, |plugins| plugins.add_metric(MatchesAsSideBCalculator));
        for (acronym, count) in [
            (
                "BPG",
                (|matches| matches.played) as fn(&MatchesAsSideB) -> u32,
            ),
            ("BWG", |matches| matches.won),
        ] {
            for (number, expected) in column(values, acronym) {
                assert_eq!(
                    cut_of(&machine, number, |matches: &MatchesAsSideB| {
                        Score::from(count(matches))
                    }),
                    expected,
                    "{acronym} of player {number}"
                );
            }
        }
    }
}

#[test]
fn the_koya_points_are_those_of_gacrux() {
    for (trf, values) in [
        (MANY_UNPLAYED, MANY_UNPLAYED_VALUES),
        (HELD_SWISS_5, HELD_SWISS_5_VALUES),
    ] {
        let machine = competition(trf, |plugins| {
            plugins.add_metric(PointsAgainstOpponentsCalculator::default())
        });
        let koya = MoreKoyaPoints::default()
            .column()
            .expect("a column of Koya points");
        let data = division(machine.current()).data();
        for (number, expected) in column(values, "KS") {
            let ranking = data
                .rankings()
                .values()
                .find(|ranking| ranking.entrants()[0] == entrant_id(number))
                .expect("a ranking of every player");
            assert_eq!(
                koya.cell(ranking, data),
                Some(Cell::Number(expected)),
                "KS of player {number}"
            );
        }
    }
}

#[test]
fn the_average_buchholz_of_opponents_is_that_of_gacrux_to_two_decimals() {
    for (trf, values) in [
        (MANY_UNPLAYED, MANY_UNPLAYED_VALUES),
        (HELD_SWISS_5, HELD_SWISS_5_VALUES),
    ] {
        let machine = competition(trf, |plugins| plugins.add_metric(BuchholzCalculator::new()));
        let average = HigherAverageBuchholzOfOpponents
            .column()
            .expect("a column of the average");
        let data = division(machine.current()).data();
        for (number, expected) in column(values, "AOB") {
            let ranking = data
                .rankings()
                .values()
                .find(|ranking| ranking.entrants()[0] == entrant_id(number))
                .expect("a ranking of every player");
            // Gacrux rounds half up to two decimals in a tournament of fewer than nine rounds
            assert_eq!(
                average.cell(ranking, data),
                Some(Cell::Number(expected)),
                "AOB of player {number}"
            );
        }
    }
}

#[test]
fn the_rounds_elected_to_play_are_those_of_gacrux() {
    for (trf, values) in [
        (
            MANY_UNPLAYED,
            include_str!("fixtures/swiss_with_many_unplayed_rounds.rep.2026-03-01.txt"),
        ),
        (
            HELD_SWISS_5,
            include_str!("fixtures/held_swiss_5.rep.2026-03-01.txt"),
        ),
    ] {
        let machine = competition(trf, |plugins| plugins);
        for (number, expected) in column(values, "REP") {
            assert_eq!(
                cut_of(&machine, number, |record: &WinsDrawsLosses| {
                    Score::from(record.rounds_elected_to_play())
                }),
                expected,
                "REP of player {number}"
            );
        }
    }
}

#[test]
fn the_ranks_by_the_starting_place_are_those_of_gacrux() {
    let machine = competition(HELD_SWISS_5, |plugins| {
        plugins.add_ranking(EarlierStartingPlace::new(false))
    });
    let values = include_str!("fixtures/held_swiss_5.pts-tpn.2026-03-01.txt");
    let standings = division(machine.current()).standings();
    for (number, expected) in column(values, "Rank") {
        let standing = standings
            .iter()
            .find(|standing| standing.ranking().entrants()[0] == entrant_id(number))
            .expect("a ranking of every player");
        assert_eq!(
            Score::from(standing.rank().get()),
            expected,
            "the rank of player {number}"
        );
    }
}

/// Held's tournament of nine rounds of sixteen players, of his exercises in direct encounter.
const HELD_SWISS_9: &str = include_str!("fixtures/held_swiss_9.trf");

/// Held's round robin of six players, of his exercise in direct encounter with a forfeit.
const HELD_ROUND_ROBIN: &str = include_str!("fixtures/held_round_robin.trf");

/// The ranks Gacrux gives the players of each tournament ranked by points and then by direct
/// encounter, in a table as [`MANY_UNPLAYED_VALUES`] is, with whether forfeits count: as Gacrux
/// counts them, in a round robin but not in a Swiss tournament.
const DIRECT_ENCOUNTERS: [(&str, &str, bool); 4] = [
    (
        HELD_SWISS_5,
        include_str!("fixtures/held_swiss_5.pts-de.2026-03-01.txt"),
        false,
    ),
    (
        HELD_SWISS_9,
        include_str!("fixtures/held_swiss_9.pts-de.2026-03-01.txt"),
        false,
    ),
    (
        MANY_UNPLAYED,
        include_str!("fixtures/swiss_with_many_unplayed_rounds.pts-de.2026-03-01.txt"),
        false,
    ),
    (
        HELD_ROUND_ROBIN,
        include_str!("fixtures/held_round_robin.pts-de.2026-03-01.txt"),
        true,
    ),
];

#[test]
fn the_ranks_by_direct_encounter_are_those_of_gacrux() {
    for (trf, values, forfeits_count) in DIRECT_ENCOUNTERS {
        let machine = competition(trf, |plugins| {
            plugins
                .add_ranking(MorePointsInDirectEncounters::new(forfeits_count))
                .add_metric(PointsAgainstOpponentsCalculator::default())
        });
        let standings = division(machine.current()).standings();
        for (number, expected) in column(values, "Rank") {
            let standing = standings
                .iter()
                .find(|standing| standing.ranking().entrants()[0] == entrant_id(number))
                .expect("a ranking of every player");
            assert_eq!(
                Score::from(standing.rank().get()),
                expected,
                "the rank of player {number}"
            );
        }
    }
}

/// The tournaments of the corpus of Gacrux, ranked by their tie-breaks.
#[cfg(not(target_arch = "wasm32"))]
mod with_corpus {
    use tournament_engine::{
        plugin_factory,
        plugins::metrics_calculator::{
            MetricsCalculator, MoreBuchholz, MoreMatchesAsSideB, MoreProgressiveScores,
            MoreRoundsWon, MoreSonnebornBerger, MoreWinsAsSideB,
        },
        trf::Line,
    };

    use super::*;
    use crate::corpus::Tournament;

    /// `plugins` calculating with `calculator` too, unless `calculated`, the ids of the
    /// calculators added so far, has it.
    fn calculating(
        plugins: PhasePluginsBuilder,
        calculator: impl MetricsCalculator,
        calculated: &mut Vec<&'static str>,
    ) -> PhasePluginsBuilder {
        let id = plugin_factory::id_of(&calculator);
        if calculated.contains(&id) {
            plugins
        } else {
            calculated.push(id);
            plugins.add_metric(calculator)
        }
    }

    /// `plugins` ranking by the tie-break of FIDE's acronym `acronym` too, a modifier of
    /// [`MODIFIERS`] included, each calculator once, see [`calculating`], or `None` if we do not
    /// offer it. The points rank first in every phase of the converters.
    fn ranked_by(
        acronym: &str,
        plugins: PhasePluginsBuilder,
        calculated: &mut Vec<&'static str>,
    ) -> Option<PhasePluginsBuilder> {
        let (tie_break, suffix) = acronym
            .find('/')
            .map_or((acronym, ""), |slash| acronym.split_at(slash));
        if tie_break == "DE" {
            // FIDE's modifier P counts forfeits as played
            let forfeits_count = match suffix {
                "" => false,
                "/P" => true,
                _ => return None,
            };
            return Some(calculating(
                plugins.add_ranking(MorePointsInDirectEncounters::new(forfeits_count)),
                PointsAgainstOpponentsCalculator::default(),
                calculated,
            ));
        }
        if tie_break == "KS" {
            // the limit in percent, FIDE's modifier L
            let limit = match suffix.strip_prefix("/L") {
                Some(limit) => limit.parse().ok()?,
                None if suffix.is_empty() => 50,
                None => return None,
            };
            return Some(calculating(
                plugins.add_ranking(MoreKoyaPoints::new(limit)),
                PointsAgainstOpponentsCalculator::default(),
                calculated,
            ));
        }
        let &(_, lowest, highest) = MODIFIERS.iter().find(|(of, ..)| *of == suffix)?;
        match tie_break {
            "BH" => Some(calculating(
                plugins.add_ranking(MoreBuchholz::cut(lowest, highest)),
                BuchholzCalculator::new(),
                calculated,
            )),
            "SB" => Some(calculating(
                plugins.add_ranking(MoreSonnebornBerger::cut(lowest, highest)),
                sonneborn_berger(),
                calculated,
            )),
            "WIN" | "WON" if suffix.is_empty() => Some(calculating(
                plugins.add_ranking(MoreRoundsWon::new(tie_break == "WON")),
                RoundsWonCalculator::default(),
                calculated,
            )),
            "BPG" if suffix.is_empty() => Some(calculating(
                plugins.add_ranking(MoreMatchesAsSideB),
                MatchesAsSideBCalculator,
                calculated,
            )),
            "BWG" if suffix.is_empty() => Some(calculating(
                plugins.add_ranking(MoreWinsAsSideB),
                MatchesAsSideBCalculator,
                calculated,
            )),
            "AOB" if suffix.is_empty() => Some(calculating(
                plugins.add_ranking(HigherAverageBuchholzOfOpponents),
                BuchholzCalculator::new(),
                calculated,
            )),
            "PS" if highest == 0 => Some(calculating(
                plugins.add_ranking(MoreProgressiveScores::cut(lowest)),
                ProgressiveScoresCalculator::default(),
                calculated,
            )),
            _ => None,
        }
    }

    /// The tie-breaks of `tournament` after the points, as its record `212` lists them, if it has
    /// one listing the points first.
    fn tie_breaks(tournament: &Tournament) -> Option<Vec<&str>> {
        let list = tournament
            .trf
            .lines()
            .find_map(|line| line.strip_prefix("212 "))?;
        let mut acronyms = list.trim().split(',');
        (acronyms.next()? == "PTS").then(|| acronyms.collect())
    }

    /// Ranks the tournaments of the corpus that are ours and whose tie-breaks we offer, ties by
    /// lot, and checks that each player's rank in the corpus is one of the ranks its tie in our
    /// standings takes up.
    #[test]
    #[ignore = "the corpus of Gacrux: half a minute"]
    fn the_ranks_of_the_corpus_are_those_its_tie_breaks_give() {
        let Some(corpus) = corpus::from_env("the ranks of the corpus") else {
            return;
        };
        let mut compared = 0;
        for tournament in corpus.iter().filter(|tournament| tournament.is_ours()) {
            let Some(acronyms) = tie_breaks(tournament) else {
                continue;
            };
            if acronyms.iter().any(|acronym| {
                ranked_by(acronym, PhasePluginsBuilder::new(), &mut Vec::new()).is_none()
            }) {
                continue;
            }
            let mut calculated = Vec::new();
            let machine = competition(&tournament.trf, |plugins| {
                acronyms.iter().fold(plugins, |plugins, acronym| {
                    ranked_by(acronym, plugins, &mut calculated).unwrap()
                })
            });
            let file = TrfFile::parse(&tournament.trf).unwrap();
            let standings = division(machine.current()).standings();
            for standing in standings.iter() {
                let tied = standings
                    .iter()
                    .filter(|other| other.rank() == standing.rank())
                    .count();
                let (number, rank) = file
                    .lines
                    .iter()
                    .find_map(|line| match line {
                        Line::Player(player)
                            if entrant_id(player.number) == standing.ranking().entrants()[0] =>
                        {
                            Some((player.number, player.rank.expect("a rank")))
                        }
                        _ => None,
                    })
                    .expect("a player of every ranking");
                let first = standing.rank().get();
                assert!(
                    (first..first + tied as u32).contains(&u32::from(rank)),
                    "{}: player {number} ranks {rank} in the corpus, {first} of {tied} tied here",
                    tournament.name
                );
            }
            compared += 1;
        }
        eprintln!("the ranks of the corpus: {compared} tournaments");
        assert!(compared > 500, "{compared} tournaments");
    }
}
