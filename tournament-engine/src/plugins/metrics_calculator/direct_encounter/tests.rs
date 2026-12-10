#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    entities::{
        Division, DivisionBuilder, MatchResult,
        details::{Decision, ResultReason},
    },
    plugins::metrics_calculator::{
        MorePoints, WinsDrawsLossesCalculator,
        test_utils::{self, MatchSpec, match_id, metric_ref_of},
    },
};

/// A division of `players` scoring `points`, ranked by more points and then by `direct_encounter`,
/// with `matches` scheduled.
fn division_with(
    players: u32,
    points: PointsCalculator,
    direct_encounter: MorePointsInDirectEncounters,
    matches: &[(u32, usize, usize)],
) -> Division {
    let matches: Vec<MatchSpec> = matches
        .iter()
        .map(|&(round, a, b)| (round, vec![a], vec![b]))
        .collect();
    test_utils::phase_with(
        DivisionBuilder::new()
            .add_players(players)
            .add_metric(WinsDrawsLossesCalculator)
            .add_metric(points)
            .add_metric(PointsAgainstOpponentsCalculator::default())
            .add_ranking(MorePoints)
            .add_ranking(direct_encounter),
        matches,
    )
}

/// The scoring of chess.
fn chess() -> PointsCalculator {
    PointsCalculator::new(Score::ONE, Score::new(0.5))
}

/// Plays `results`, each the round, the two players and the result for the first.
fn play(players: u32, results: &[(u32, usize, usize, MatchResult)]) -> Division {
    let schedule: Vec<_> = results
        .iter()
        .map(|&(round, a, b, _)| (round, a, b))
        .collect();
    let mut division = division_with(
        players,
        chess(),
        MorePointsInDirectEncounters::default(),
        &schedule,
    );
    for &(round, a, b, result) in results {
        division.report_match_result(match_id(&division, round, &[a], &[b]), result);
    }
    division
}

/// The rank of each player, by its index.
fn ranks(division: &Division, players: usize) -> Vec<u32> {
    (0..players)
        .map(|index| {
            let id = test_utils::ranking_id(division, index);
            division
                .standings()
                .iter()
                .find(|standing| standing.ranking().id() == id)
                .expect("a standing of every ranking")
                .rank()
                .get()
        })
        .collect()
}

#[test]
fn the_points_against_an_opponent_met_twice_are_their_average() {
    let three_one = PointsCalculator::new(Score::new(3.0), Score::ONE);
    let mut division = division_with(
        2,
        three_one,
        MorePointsInDirectEncounters::default(),
        &[(1, 0, 1), (2, 0, 1)],
    );

    division.report_match_result(match_id(&division, 1, &[0], &[1]), MatchResult::AWins);
    division.report_match_result(match_id(&division, 2, &[0], &[1]), MatchResult::Draw);

    let second = test_utils::ranking_id(&division, 1);
    let first = test_utils::ranking_id(&division, 0);
    let of = |ranking| metric_ref_of::<PointsAgainstOpponents>(&division, ranking);
    assert_eq!(of(0).against(&second, false), Some(Score::new(2.0)));
    assert_eq!(of(1).against(&first, false), Some(Score::new(0.5)));
    assert_eq!(of(0).win, Score::new(3.0));
}

#[test]
fn a_forfeit_is_an_encounter_only_where_forfeits_count() {
    let mut division = division_with(
        2,
        chess(),
        MorePointsInDirectEncounters::default(),
        &[(1, 0, 1), (2, 0, 1)],
    );

    division.report_match_result(
        match_id(&division, 1, &[0], &[1]),
        Decision::new(MatchResult::AWins).with_reason(ResultReason::FORFEIT),
    );
    division.report_match_result(match_id(&division, 2, &[0], &[1]), MatchResult::Draw);

    let second = test_utils::ranking_id(&division, 1);
    let of = metric_ref_of::<PointsAgainstOpponents>(&division, 0);
    assert_eq!(of.against(&second, false), Some(Score::new(0.5)));
    assert_eq!(of.against(&second, true), Some(Score::new(0.75)));
}

#[test]
fn a_tie_a_forfeit_breaks_stays_unless_forfeits_count() {
    use MatchResult::{AWins, Draw};
    // 0, 1 and 2 score 1.5 points each: 0 beat 1 by forfeit and drew with 2, whom 1 beat
    let matches = [
        (1, 0, 1),
        (2, 0, 2),
        (3, 1, 2),
        (4, 1, 3),
        (5, 2, 4),
        (6, 5, 0),
    ];
    let ranks_where = |direct_encounter| {
        let mut division = division_with(6, chess(), direct_encounter, &matches);
        let forfeit = Decision::new(AWins).with_reason(ResultReason::FORFEIT);
        division.report_match_result(match_id(&division, 1, &[0], &[1]), forfeit);
        for (&(round, a, b), result) in matches[1..].iter().zip([Draw, AWins, Draw, AWins, AWins]) {
            division.report_match_result(match_id(&division, round, &[a], &[b]), result);
        }
        ranks(&division, 3)
    };

    assert_eq!(
        ranks_where(MorePointsInDirectEncounters::new(false)),
        [1, 1, 1]
    );
    assert_eq!(
        ranks_where(MorePointsInDirectEncounters::new(true)),
        [1, 2, 3]
    );
}

#[test]
fn tied_entrants_who_all_met_rank_by_their_points_against_each_other_then_again() {
    use MatchResult::{AWins, Draw};
    // 0, 1 and 2 score 2 points each: 0 beat 1 and 2, who drew; 3 and 4 score 1.5 and never met
    let division = play(
        5,
        &[
            (1, 0, 1, AWins),
            (1, 2, 3, Draw),
            (2, 0, 2, AWins),
            (2, 1, 3, AWins),
            (3, 1, 2, Draw),
            (3, 3, 0, AWins),
            (4, 4, 0, AWins),
            (5, 1, 4, Draw),
            (6, 2, 4, AWins),
        ],
    );

    assert_eq!(ranks(&division, 5), [1, 2, 2, 4, 4]);
}

#[test]
fn in_a_swiss_tournament_a_tied_entrant_ranks_ahead_only_once_nobody_can_catch_up() {
    use MatchResult::AWins;
    // 0, 1 and 2 score 2 points each; 0 beat 1 and 2, who did not meet
    let won_against_both = play(
        5,
        &[
            (1, 0, 1, AWins),
            (1, 2, 3, AWins),
            (2, 0, 2, AWins),
            (2, 1, 3, AWins),
            (3, 1, 4, AWins),
            (4, 2, 4, AWins),
        ],
    );
    // 0 beat 1, but did not meet 2, who could still score as much against both
    let won_against_one = play(
        5,
        &[
            (1, 0, 1, AWins),
            (1, 2, 3, AWins),
            (2, 0, 3, AWins),
            (2, 1, 4, AWins),
            (3, 1, 3, AWins),
            (3, 2, 4, AWins),
        ],
    );

    assert_eq!(ranks(&won_against_both, 5)[..3], [1, 2, 2]);
    assert_eq!(ranks(&won_against_one, 5)[..3], [1, 1, 1]);
}
