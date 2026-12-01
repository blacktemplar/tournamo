#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    Division, DivisionBuilder, MatchResult, RankingId, Score, Seed,
    plugins::metrics_calculator::{
        PointsByRoundCalculator, PointsCalculator, WinsDrawsLossesCalculator,
    },
};

/// A division of `players` started with `format`, with a seed of `seed`.
fn started(format: Dutch, players: u32, seed: u8) -> Division {
    let mut division = DivisionBuilder::new()
        .format(format)
        .add_metric(WinsDrawsLossesCalculator)
        .add_metric(
            PointsCalculator::new(Score::ONE, Score::new(0.5)).with_points_for_bye(Score::ONE),
        )
        .add_metric(PointsByRoundCalculator)
        .add_players(players)
        .seed(Seed::new([seed; 12]))
        .build();
    division.create_new_matches();
    division
}

/// The matches of `division`, each as the pairing numbers of side A (white) and side B, and the
/// pairing numbers of its byes.
fn pairings(division: &Division) -> (Vec<(u32, u32)>, Vec<u32>) {
    let data = division.data();
    let number = |ranking: &RankingId| data.rankings()[ranking].initial_unique_rank().get();
    let matches = data
        .matches()
        .values()
        .map(|r#match| {
            assert_eq!(r#match.round(), NonZeroU32::MIN);
            (number(&r#match.team_a()[0]), number(&r#match.team_b()[0]))
        })
        .collect();
    let byes = data
        .byes()
        .values()
        .map(|bye| {
            assert_eq!(bye.round(), NonZeroU32::MIN);
            number(&bye.ranking())
        })
        .collect();
    (matches, byes)
}

#[test]
fn the_first_round_pairs_the_top_half_against_the_bottom_half_alternating_colours() {
    let division = started(Dutch::new(Some(true)), 8, 0);
    assert_eq!(
        pairings(&division),
        (vec![(1, 5), (6, 2), (3, 7), (8, 4)], vec![])
    );
    let division = started(Dutch::new(Some(false)), 8, 0);
    assert_eq!(
        pairings(&division),
        (vec![(5, 1), (2, 6), (7, 3), (4, 8)], vec![])
    );
}

#[test]
fn the_last_of_an_odd_number_has_the_bye_in_the_first_round() {
    let division = started(Dutch::new(Some(true)), 5, 0);
    assert_eq!(pairings(&division), (vec![(1, 3), (4, 2)], vec![5]));
}

#[test]
fn the_colour_of_the_top_player_is_drawn_by_lot_from_the_seed() {
    let top_white = |seed: u8| {
        let (matches, _) = pairings(&started(Dutch::new(None), 4, seed));
        matches[0].0 == 1
    };
    let drawn: Vec<bool> = (0..16).map(top_white).collect();
    assert!(drawn.contains(&true) && drawn.contains(&false), "{drawn:?}");
    assert_eq!((0..16).map(top_white).collect::<Vec<_>>(), drawn);
}

#[test]
fn nothing_is_paired_after_the_first_round_yet() {
    let mut division = started(Dutch::new(Some(true)), 4, 0);
    let open: Vec<_> = division.data().matches().keys().copied().collect();
    for id in open {
        division.report_match_result(id, MatchResult::AWins);
    }
    assert_eq!(division.data().matches().len(), 2);
}
