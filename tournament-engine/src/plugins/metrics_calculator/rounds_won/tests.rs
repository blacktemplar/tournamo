#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    entities::{
        Division, DivisionBuilder, MatchResult,
        details::{Decision, ResultReason},
    },
    plugins::metrics_calculator::{
        PointsByRoundCalculator, WinsDrawsLossesCalculator,
        test_utils::{self, match_id, metric_of},
    },
};

/// A division of two players scoring 3 for a win and 1 for a draw, with a match in each of
/// `rounds` rounds.
fn division(rounds: u32) -> Division {
    test_utils::phase_with(
        DivisionBuilder::new()
            .add_players(2)
            .add_metric(WinsDrawsLossesCalculator)
            .add_metric(PointsCalculator::new(Score::new(3.0), Score::ONE))
            .add_metric(PointsByRoundCalculator)
            .add_metric(RoundsWonCalculator::default()),
        (1..=rounds)
            .map(|round| (round, vec![0], vec![1]))
            .collect(),
    )
}

#[test]
fn a_round_scoring_a_win_counts_also_by_a_forfeit_but_only_as_a_round() {
    let mut division = division(3);

    division.report_match_result(match_id(&division, 1, &[0], &[1]), MatchResult::AWins);
    division.report_match_result(match_id(&division, 2, &[0], &[1]), MatchResult::Draw);
    division.report_match_result(
        match_id(&division, 3, &[0], &[1]),
        Decision::new(MatchResult::AWins).with_reason(ResultReason::FORFEIT),
    );

    assert_eq!(
        metric_of::<RoundsWon>(&division, 0),
        RoundsWon {
            rounds: 2,
            played: 1
        }
    );
    assert_eq!(metric_of::<RoundsWon>(&division, 1), RoundsWon::default());
}

#[test]
fn only_the_matches_played_show_a_column_of_their_own() {
    assert!(MoreRoundsWon::default().column().is_none());
    let column = MoreRoundsWon { only_played: true }.column().unwrap();
    assert_eq!(column.header().to_string(), "matches won");
}
