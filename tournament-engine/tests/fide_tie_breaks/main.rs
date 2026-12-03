//! The tie-breaks of FIDE's regulations (C.07 in force since 1 March 2026) on tournaments whose
//! values are known: those of `fixtures/` (see its `README.md`), read into a competition as the
//! comparisons with bbpPairings read theirs, with the plugins of the tie-break added, and the
//! values compared with those Gacrux, FIDE's checker of tie-breaks, gives.

#[path = "../bbp_pairings/chess.rs"]
mod chess;
// the converters of the comparisons with bbpPairings, which use more of them
#[path = "../bbp_pairings/convert.rs"]
#[allow(dead_code, reason = "shared with the comparisons with bbpPairings")]
mod convert;

use convert::{competition_with, division};
use tournament_engine::{
    CompetitionStateMachine, PhasePluginsBuilder, Score,
    plugins::{
        metrics_calculator::{Buchholz, BuchholzCalculator},
        phase_format::Dutch,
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

/// The competition of the tournament `trf`, its phase with the plugins `more` adds.
fn competition(
    trf: &str,
    more: impl FnOnce(PhasePluginsBuilder) -> PhasePluginsBuilder,
) -> CompetitionStateMachine {
    let (history, _) = History::from_trf(&TrfFile::parse(trf).unwrap()).unwrap();
    let rounds = u32::try_from(history.rounds.len()).unwrap();
    competition_with(&history, Box::new(Dutch::new(rounds, None)), more)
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
