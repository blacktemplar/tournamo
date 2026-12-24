//! Every format's [`PhaseFormat::length`] and [`PhaseFormat::last_round`] against phases played out
//! with random results.

use std::{collections::BTreeSet, num::NonZeroU32};

use itertools::iproduct;
use plugin_factory::{PluginType as _, catalog::AnyAxis};
use rand::{RngExt as _, SeedableRng as _, rngs::StdRng};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    Division, DivisionBuilder, Match, MatchResult, Score, Seed,
    plugins::{
        metrics_calculator::{
            PointsByRoundCalculator, PointsCalculator, WinsDrawsLossesCalculator,
        },
        phase_format::{
            DoubleElimination, Dutch, MonsterDyp, PhaseFormat, RandomRounds, RoundRobin,
            SingleElimination,
        },
    },
};

/// The rounds and matches a division of `teams` teams in `format` takes, every match drawn with
/// probability `draws` where the format allows it, everything random drawn from `seed`.
///
/// # Panics
/// If the division names another last round at any time than the one it ends with, but for one
/// further on while a round is left to pair, which may find no pairing.
fn play_out(
    format: &(impl PhaseFormat + Clone),
    teams: u32,
    draws: f64,
    seed: u64,
) -> (usize, usize) {
    let mut rng = StdRng::seed_from_u64(seed);
    let allowed = (format as &dyn PhaseFormat).allows_draws();
    let draws = if allowed { draws } else { 0.0 };
    let mut division = DivisionBuilder::new()
        .format(format.clone())
        .add_metric(WinsDrawsLossesCalculator)
        .add_metric(
            PointsCalculator::new(Score::ONE, Score::new(0.5)).with_points_for_bye(Score::ONE),
        )
        .add_metric(PointsByRoundCalculator)
        .add_players(teams)
        .seed(Seed::new(rng.random()))
        .build();
    division.create_new_matches();
    let mut named = vec![division.last_round()];
    loop {
        let open: Vec<_> = division
            .data()
            .matches()
            .values()
            .filter(|r#match| !r#match.is_finished())
            .map(Match::id)
            .collect();
        if open.is_empty() {
            if division.round_to_pair().is_none() {
                break;
            }
            division.pair_next_round();
        }
        for id in open {
            let result = if rng.random_bool(draws) {
                MatchResult::Draw
            } else if rng.random_bool(0.5) {
                MatchResult::AWins
            } else {
                MatchResult::BWins
            };
            division.report_match_result(id, result);
        }
        named.push(division.last_round());
    }
    let matches = division.data().matches();
    let last = matches.values().map(Match::round).max();
    let ended_early = named.last() == Some(&last) && named.first() != Some(&last);
    for named in named.into_iter().flatten() {
        assert!(
            Some(named) == last || ended_early && Some(named) > last,
            "{format:?} of {teams} named round {named} as its last, not {last:?}"
        );
    }
    (last.map_or(0, |round| round.get() as usize), matches.len())
}

/// How often [`check`] plays each number of teams with each share of draws.
const RUNS: u64 = 4;

/// Plays `format` out with each number of `teams`, with up to half of the matches drawn, never for
/// longer than it says, and returns how many runs there were and how many were shorter than it
/// says.
#[track_caller]
fn check(format: impl PhaseFormat + Clone, teams: impl IntoIterator<Item = u32>) -> (usize, usize) {
    let (mut runs, mut shorter) = (0, 0);
    for teams in teams {
        let Length {
            rounds, matches, ..
        } = format.length(teams as usize).unwrap();
        for (draws, seed) in iproduct!([0.0, 0.25, 0.5], 0..RUNS) {
            let (played_rounds, played) = play_out(&format, teams, draws, seed);
            assert!(
                played_rounds <= rounds.max && played <= matches.max,
                "{format:?} of {teams}: {played} matches in {played_rounds} rounds"
            );
            runs += 1;
            shorter += usize::from(played_rounds < rounds.min || played < matches.min);
        }
    }
    (runs, shorter)
}

/// Like [`check`], never shorter than `format` says either.
#[track_caller]
fn check_exact(format: impl PhaseFormat + Clone, teams: impl IntoIterator<Item = u32>) {
    let (_, shorter) = check(format.clone(), teams);
    assert_eq!(shorter, 0, "{format:?}");
}

/// The formats whose lengths the tests below play out.
const TESTED: [&str; 6] = [
    DoubleElimination::ID,
    Dutch::ID,
    MonsterDyp::ID,
    RandomRounds::ID,
    RoundRobin::ID,
    SingleElimination::ID,
];

#[test]
fn every_format_offered_is_tested() {
    let offered: BTreeSet<_> = AnyAxis::of::<dyn PhaseFormat>()
        .entries()
        .map(|entry| entry.id())
        .filter(|id| !id.starts_with("tournament_engine::test_utils::"))
        .collect();
    assert_eq!(offered, BTreeSet::from(TESTED));
}

#[test]
fn round_robins_take_as_long_as_they_say() {
    check_exact(RoundRobin, 2..=11);
    check_exact(RandomRounds::new(5), 2..=11);
}

#[test]
fn knockouts_take_as_long_as_they_say() {
    let teams = || (2..=17).chain([32, 33]);
    check_exact(SingleElimination::new(), teams());
    check_exact(SingleElimination::new().with_third_place_match(), teams());
    check_exact(DoubleElimination::new(), teams());
    check_exact(DoubleElimination::new().with_grand_final_reset(), teams());
}

#[test]
fn monster_dyps_take_as_long_as_they_say() {
    check_exact(MonsterDyp::new(7), 4..=13);
    check_exact(MonsterDyp::new(7).swiss(), 4..=13);
}

/// Plays Dutch systems by colours if `colours` of as many rounds as are relied on, and of more: at
/// least 99 % of them are as long as they say.
fn check_dutch(colours: bool) {
    let (mut runs, mut shorter) = (0, 0);
    for teams in 2..=16 {
        let all = Dutch::new(100, None).by_colours(colours);
        let relied_on = all.length(teams as usize).unwrap().rounds.min;
        let relied_on = Dutch::new(relied_on as u32, None).by_colours(colours);
        assert!(!relied_on.length(teams as usize).unwrap().may_end_early);
        for format in [relied_on, all] {
            let checked = check(format, [teams]);
            runs += checked.0;
            shorter += checked.1;
        }
    }
    assert!(100 * shorter <= runs, "{shorter} of {runs} were shorter");
}

#[test]
fn dutch_systems_by_colours_take_as_long_as_they_say() {
    check_dutch(true);
}

#[test]
fn dutch_systems_without_colours_take_as_long_as_they_say() {
    check_dutch(false);
}

#[test]
fn a_dutch_system_of_more_rounds_than_relied_on_may_end_early() {
    let length = |rounds, teams| {
        let length = Dutch::new(rounds, None).length(teams).unwrap();
        (length.rounds.min, length.rounds.max, length.may_end_early)
    };
    assert_eq!(length(1, 2), (1, 1, false));
    assert_eq!(length(2, 2), (1, 1, true));
    assert_eq!([3, 4].map(|teams| length(3, teams)), [(3, 3, false); 2]);
    assert_eq!([3, 4].map(|teams| length(4, teams)), [(3, 3, true); 2]);
    assert_eq!([5, 6].map(|teams| length(7, teams)), [(3, 5, true); 2]);
    assert_eq!([7, 8].map(|teams| length(7, teams)), [(5, 7, true); 2]);
    assert_eq!([9, 10].map(|teams| length(7, teams)), [(7, 7, false); 2]);
    assert_eq!(length(7, 500), (7, 7, false));
}

/// A division of `teams` teams in `format`, started.
fn started(format: impl PhaseFormat, teams: u32) -> Division {
    let mut division = DivisionBuilder::new()
        .format(format)
        .add_metric(PointsCalculator::new(Score::ONE, Score::new(0.5)))
        .add_metric(PointsByRoundCalculator)
        .add_players(teams)
        .build();
    division.create_new_matches();
    division
}

/// The number of the last round `division` names, if any.
fn last_round(division: &Division) -> Option<u32> {
    division.last_round().map(NonZeroU32::get)
}

#[test]
fn the_last_round_is_known_from_the_start_unless_it_depends_on_the_results() {
    assert_eq!(last_round(&started(RoundRobin, 5)), Some(5));
    assert_eq!(last_round(&started(RandomRounds::new(3), 8)), Some(3));
    assert_eq!(last_round(&started(MonsterDyp::new(6).swiss(), 8)), Some(6));
    assert_eq!(last_round(&started(SingleElimination::new(), 6)), Some(3));
    let double = DoubleElimination::new();
    assert_eq!(last_round(&started(double.clone(), 8)), Some(6));
    assert_eq!(
        last_round(&started(double.with_grand_final_reset(), 8)),
        None
    );
}

#[test]
fn a_dutch_system_names_the_rounds_it_is_set_to_but_no_more_than_can_be_paired() {
    assert_eq!(last_round(&started(Dutch::new(5, None), 8)), Some(5));
    let mut of_two = started(Dutch::new(5, None), 2);
    assert_eq!(last_round(&of_two), Some(1));

    of_two.pair_next_round();

    assert_eq!(last_round(&of_two), Some(1));
}

#[test]
fn too_few_entrants_have_no_last_round() {
    for teams in 0..2 {
        assert_eq!(last_round(&started(RoundRobin, teams)), None);
        assert_eq!(last_round(&started(RandomRounds::new(3), teams)), None);
        assert_eq!(last_round(&started(SingleElimination::new(), teams)), None);
        assert_eq!(last_round(&started(Dutch::new(3, None), teams)), None);
    }
    assert_eq!(last_round(&started(MonsterDyp::new(3).swiss(), 3)), None);
}
