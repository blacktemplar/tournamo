#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    Absence, AbsenceKind, ByeKind, Division, DivisionBuilder, MatchResult, RankingId, Score, Seed,
    plugins::metrics_calculator::{
        PointsByRoundCalculator, PointsCalculator, WinsDrawsLossesCalculator,
    },
};

/// A division of `players` started with `format` by colours, with a seed of `seed`, its first
/// round paired.
fn started(format: Dutch, players: u32, seed: u8) -> Division {
    let mut division = unpaired(format, players, seed);
    division.pair_next_round();
    division
}

/// A division of `players` started with `format` by colours, with a seed of `seed`, nothing
/// paired yet.
fn unpaired(format: Dutch, players: u32, seed: u8) -> Division {
    let mut division = DivisionBuilder::new()
        .format(format)
        .sides_have_roles(true)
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

/// The matches of round `round` of `division`, each as the pairing numbers of side A (white) and
/// side B, and the pairing numbers of its pairing-allocated byes.
fn round(division: &Division, round: u32) -> (Vec<(u32, u32)>, Vec<u32>) {
    let data = division.data();
    let round = NonZeroU32::new(round).unwrap();
    let number = |ranking: &RankingId| data.rankings()[ranking].initial_unique_rank().get();
    let matches = data
        .matches()
        .values()
        .filter(|r#match| r#match.round() == round)
        .map(|r#match| (number(&r#match.team_a()[0]), number(&r#match.team_b()[0])))
        .collect();
    let byes = data
        .byes()
        .values()
        .filter(|bye| bye.round() == round && bye.kind() == ByeKind::Allocated)
        .map(|bye| number(&bye.ranking()))
        .collect();
    (matches, byes)
}

/// The matches and the byes of the first round of `division`, see [`round`].
fn pairings(division: &Division) -> (Vec<(u32, u32)>, Vec<u32>) {
    round(division, 1)
}

/// Reports a win of side A (white) in the open matches of `division`, all but `left_open` of them.
fn finish(division: &mut Division, left_open: usize) {
    let open: Vec<_> = division
        .data()
        .matches()
        .values()
        .filter(|r#match| !r#match.is_finished())
        .map(Match::id)
        .collect();
    for id in &open[..open.len() - left_open] {
        division.report_match_result(*id, MatchResult::AWins);
    }
}

#[test]
fn the_first_round_pairs_the_top_half_against_the_bottom_half_alternating_colours() {
    let division = started(Dutch::new(7, Some(true)), 8, 0);
    assert_eq!(
        pairings(&division),
        (vec![(1, 5), (6, 2), (3, 7), (8, 4)], vec![])
    );
    let division = started(Dutch::new(7, Some(false)), 8, 0);
    assert_eq!(
        pairings(&division),
        (vec![(5, 1), (2, 6), (7, 3), (4, 8)], vec![])
    );
}

#[test]
fn the_last_of_an_odd_number_has_the_bye_in_the_first_round() {
    let division = started(Dutch::new(7, Some(true)), 5, 0);
    assert_eq!(pairings(&division), (vec![(1, 3), (4, 2)], vec![5]));
}

#[test]
fn the_colour_of_the_top_player_is_drawn_by_lot_from_the_seed() {
    let top_white = |seed: u8| {
        let format = Dutch::new(7, None);
        let division = started(format.clone(), 4, seed);
        let (matches, _) = pairings(&division);
        let white = matches[0].0 == 1;
        assert_eq!(format.top_white_in(division.data()), white, "seed {seed}");
        white
    };
    let drawn: Vec<bool> = (0..16).map(top_white).collect();
    assert!(drawn.contains(&true) && drawn.contains(&false), "{drawn:?}");
    assert_eq!((0..16).map(top_white).collect::<Vec<_>>(), drawn);
}

#[test]
fn nothing_is_paired_until_asked() {
    let division = unpaired(Dutch::new(3, Some(true)), 4, 0);

    assert!(!division.data().has_schedule());
    assert_eq!(division.round_to_pair(), NonZeroU32::new(1));
}

#[test]
fn each_round_is_paired_when_asked_once_the_round_before_is_finished() {
    let mut division = started(Dutch::new(3, Some(true)), 4, 0);
    assert_eq!(pairings(&division), (vec![(1, 3), (4, 2)], vec![]));
    finish(&mut division, 1);
    assert_eq!(division.round_to_pair(), None, "a match is left to play");
    finish(&mut division, 0);
    assert_eq!(round(&division, 2), (vec![], vec![]));
    assert_eq!(division.round_to_pair(), NonZeroU32::new(2));
    division.pair_next_round();
    // the winners 1 and 4 meet, both had white: the higher ranked gets their preference first
    assert_eq!(round(&division, 2), (vec![(4, 1), (2, 3)], vec![]));
}

#[test]
fn nothing_is_paired_after_the_last_round() {
    let mut division = started(Dutch::new(2, Some(true)), 4, 0);
    finish(&mut division, 0);
    division.pair_next_round();
    finish(&mut division, 0);

    assert_eq!(division.data().matches().len(), 4);
    assert_eq!(division.round_to_pair(), None);
}

#[test]
fn a_player_absent_from_a_round_is_left_out_of_it() {
    let mut division = started(Dutch::new(3, Some(true)), 4, 0);
    let fourth = *division.data().rankings().keys().nth(3).unwrap();
    let round_2 = NonZeroU32::new(2).unwrap();
    let absence = Absence::new(fourth, round_2, Some(round_2), AbsenceKind::HalfPointBye);
    let calculators = division.plugins().metrics().clone();
    division.mark_absent(absence, calculators, &mut 2);
    finish(&mut division, 0);
    division.pair_next_round();
    // of the losers 2 and 3, the lower ranked gets the bye
    assert_eq!(round(&division, 2), (vec![(2, 1)], vec![3]));
    finish(&mut division, 0);
    division.pair_next_round();
    assert_eq!(round(&division, 3).0.len(), 2);
}

#[test]
fn a_player_absent_from_the_first_round_is_left_out_of_it() {
    let mut division = unpaired(Dutch::new(3, Some(true)), 5, 0);
    let second = *division.data().rankings().keys().nth(1).unwrap();
    let absence = Absence::new(second, NonZeroU32::MIN, None, AbsenceKind::HalfPointBye);
    let calculators = division.plugins().metrics().clone();
    division.mark_absent(absence, calculators, &mut 0);

    division.pair_next_round();

    // numbered 1, 3, 4, 5 in the order of their ranks, the top half against the bottom half
    assert_eq!(pairings(&division), (vec![(1, 4), (5, 3)], vec![]));
    let bye = division.data().byes().values().next().unwrap();
    assert_eq!(
        (bye.ranking(), bye.kind()),
        (second, ByeKind::Absence(AbsenceKind::HalfPointBye))
    );
}

#[test]
fn a_round_no_pairing_fits_ends_the_phase() {
    // two players meet in round 1 and may not meet again
    let mut division = started(Dutch::new(3, Some(true)), 2, 0);
    finish(&mut division, 0);

    division.pair_next_round();

    assert_eq!(division.data().matches().len(), 1);
    assert_eq!(division.round_to_pair(), None);
}

#[test]
fn a_dutch_system_saved_without_pairing_by_colours_follows_the_roles_of_the_sides() {
    let saved = serde_json::json!({ "rounds": 7, "top_white": null });
    let format: Dutch = serde_json::from_value(saved).unwrap();
    assert_eq!(format.colours, None);
}

#[test]
fn the_matches_to_come_are_those_of_the_rounds_left() {
    let mut division = unpaired(Dutch::new(5, Some(true)), 8, 0);
    assert_eq!(division.matches_to_come(), 20);

    division.pair_next_round();
    assert_eq!(division.matches_to_come(), 16);
    finish(&mut division, 0);
    assert_eq!(division.matches_to_come(), 16);
}

#[test]
fn who_withdrew_plays_none_of_the_matches_to_come() {
    let mut division = started(Dutch::new(3, Some(true)), 6, 0);
    finish(&mut division, 0);
    assert_eq!(division.matches_to_come(), 6);

    let last = *division.data().rankings().keys().last().unwrap();
    let calculators = division.plugins().metrics().clone();
    division.withdraw(last, true, calculators, &mut 3);

    assert_eq!(division.matches_to_come(), 4);
}

#[test]
fn no_round_after_everyone_met_is_to_come() {
    // the two may meet once, and nothing fits once round 2 is asked for
    let mut division = unpaired(Dutch::new(u32::MAX, Some(true)), 2, 0);
    assert_eq!(division.matches_to_come(), 1);

    division.pair_next_round();
    finish(&mut division, 0);
    division.pair_next_round();

    assert_eq!(division.matches_to_come(), 0);
}
