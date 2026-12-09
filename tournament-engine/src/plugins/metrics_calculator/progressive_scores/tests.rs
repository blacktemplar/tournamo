#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    entities::{Division, DivisionBuilder, MatchResult},
    plugins::metrics_calculator::{
        PointsByRoundCalculator, PointsCalculator, WinsDrawsLossesCalculator,
        test_utils::{self, MatchSpec, match_id, metric_ref_of},
    },
    type_map::TypeMap,
};

/// A division of `players` scoring 1 for a win and ½ for a draw, with `matches` scheduled.
fn division_with(players: u32, matches: Vec<MatchSpec>) -> Division {
    let matches = matches
        .into_iter()
        .map(|r#match| (r#match, TypeMap::new()))
        .collect();
    test_utils::phase_with_annotated_matches(
        DivisionBuilder::new()
            .add_players(players)
            .add_metric(WinsDrawsLossesCalculator)
            .add_metric(PointsCalculator::new(Score::ONE, Score::new(0.5)))
            .add_metric(PointsByRoundCalculator)
            .add_metric(ProgressiveScoresCalculator::default()),
        matches,
        vec![],
    )
}

/// The progressive scores of the ranking `ranking`, each round's.
fn of(division: &Division, ranking: usize) -> Vec<f64> {
    metric_ref_of::<ProgressiveScores>(division, ranking)
        .0
        .iter()
        .map(|score| score.get())
        .collect()
}

/// Reports `result` for the match of `round` between the single rankings `a` and `b`.
fn report(division: &mut Division, round: u32, a: usize, b: usize, result: MatchResult) {
    division.report_match_result(match_id(division, round, &[a], &[b]), result);
}

#[test]
fn the_points_after_each_round_are_added_up() {
    let mut division = division_with(2, vec![(1, vec![0], vec![1]), (2, vec![0], vec![1])]);

    report(&mut division, 1, 0, 1, MatchResult::AWins);
    report(&mut division, 2, 0, 1, MatchResult::Draw);

    assert_eq!(of(&division, 0), [1.0, 1.5]);
    assert_eq!(of(&division, 1), [0.0, 0.5]);
    let scores = metric_ref_of::<ProgressiveScores>(&division, 0);
    assert_eq!(scores.total(), Score::new(2.5));
    assert_eq!(scores.without_first(1), Score::new(1.5));
}

#[test]
fn a_later_round_reaches_every_ranking_with_its_points_so_far() {
    let mut division = division_with(
        4,
        vec![
            (1, vec![0], vec![1]),
            (1, vec![2], vec![3]),
            (2, vec![0], vec![2]),
            (2, vec![1], vec![3]),
        ],
    );
    report(&mut division, 1, 0, 1, MatchResult::AWins);
    report(&mut division, 1, 2, 3, MatchResult::AWins);

    report(&mut division, 2, 0, 2, MatchResult::Draw);

    assert_eq!(of(&division, 0), [1.0, 1.5]);
    // not played in round 2 yet: the points so far
    assert_eq!(of(&division, 1), [0.0, 0.0]);
    assert_eq!(of(&division, 3), [0.0, 0.0]);

    report(&mut division, 2, 1, 3, MatchResult::AWins);

    assert_eq!(of(&division, 1), [0.0, 1.0]);
}

#[test]
fn only_a_cut_shows_a_column_of_its_own() {
    assert!(MoreProgressiveScores::default().column().is_none());
    let column = MoreProgressiveScores { first: 1 }.column().unwrap();
    assert_eq!(column.header().to_string(), "progressive C1");
    assert_eq!(
        column.label().to_string(),
        "progressive scores cut 1, the first round left out"
    );
}
