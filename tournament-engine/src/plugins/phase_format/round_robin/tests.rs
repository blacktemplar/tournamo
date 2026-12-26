use std::num::NonZero;

use itertools::Itertools;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::{
    sides::test_util::{greatest_difference, sides_of},
    *,
};
use crate::{
    Seed,
    entities::{Bye, DivisionBuilder, DivisionData, Match},
};

/// A format asking for no numbers gets its matches numbered in the order it scheduled them.
#[test]
fn matches_are_numbered_as_scheduled_unless_the_format_numbers_them() {
    let mut phase = DivisionBuilder::new()
        .format(RoundRobin)
        .add_players(4)
        .build();

    phase.create_new_matches();

    let numbers = phase
        .data()
        .matches()
        .values()
        .map(|r#match| r#match.number().get())
        .collect_vec();
    assert_eq!(numbers, [1, 2, 3, 4, 5, 6]);
}

/// Asserts that every unordered pair of ranking ids in the phase played against each other
/// in exactly one scheduled match.
fn assert_every_pair_played_exactly_once(phase: &DivisionData) {
    let mut expected_pairs = phase
        .rankings()
        .keys()
        .copied()
        .array_combinations::<2>()
        .collect_vec();
    for r#match in phase.matches().values() {
        let team_a_id = r#match.team_a()[0];
        let team_b_id = r#match.team_b()[0];
        let position = expected_pairs
            .iter()
            .position(|&[a, b]| {
                (a, b) == (team_a_id, team_b_id) || (a, b) == (team_b_id, team_a_id)
            })
            .expect("every scheduled match must be an expected pair that wasn't played yet");
        expected_pairs.remove(position);
    }
    assert!(
        expected_pairs.is_empty(),
        "not all pairs got scheduled, missing: {expected_pairs:?}"
    );
}

#[test]
fn round_robin_schedules_every_pair_exactly_once_for_even_number_of_players() {
    let mut phase = DivisionBuilder::new().add_players(6).build();

    phase.create_new_matches();

    assert_every_pair_played_exactly_once(phase.data());
    assert_eq!(
        phase.data().matches().values().map(Match::round).max(),
        Some(NonZero::new(5).unwrap())
    );
}

#[test]
fn round_robin_schedules_every_pair_exactly_once_for_odd_number_of_players() {
    let mut phase = DivisionBuilder::new().add_players(7).build();

    phase.create_new_matches();

    assert_every_pair_played_exactly_once(phase.data());
    assert_eq!(
        phase.data().matches().values().map(Match::round).max(),
        Some(NonZero::new(7).unwrap())
    );
}

#[test]
fn every_ranking_has_one_bye_in_a_round_robin_of_an_odd_number_of_players() {
    let mut phase = DivisionBuilder::new().add_players(7).build();

    phase.create_new_matches();

    let byes = phase.data().byes();
    assert_eq!(byes.len(), 7);
    assert!(byes.values().map(Bye::ranking).all_unique());
    assert!(byes.values().map(Bye::round).all_unique());
}

#[test]
fn nobody_has_a_bye_in_a_round_robin_of_an_even_number_of_players() {
    let mut phase = DivisionBuilder::new().add_players(6).build();

    phase.create_new_matches();

    assert!(phase.data().byes().is_empty());
}

/// A round robin of one entrant has no one to play, so it schedules nothing, as with none.
#[test]
fn fewer_than_two_schedule_nothing() {
    for players in [0, 1] {
        let mut phase = DivisionBuilder::new()
            .format(RoundRobin)
            .add_players(players)
            .build();

        phase.create_new_matches();

        assert!(!phase.data().has_schedule());
    }
}

/// The numbers of the players of each match of `format` for `players`, by round.
pub(in crate::plugins) fn meetings(
    format: impl PhaseFormat,
    players: u32,
) -> Vec<Vec<(usize, usize)>> {
    let mut phase = DivisionBuilder::new()
        .format(format)
        .add_players(players)
        .build();
    phase.create_new_matches();
    let data = phase.data();
    let seed = |ranking| data.rankings().get_index_of(&ranking).unwrap() + 1;
    let mut rounds = vec![Vec::new(); full_rounds(players as usize)];
    for r#match in data.matches().values() {
        let (a, b) = (seed(r#match.team_a()[0]), seed(r#match.team_b()[0]));
        rounds[r#match.round().get() as usize - 1].push((a.min(b), a.max(b)));
    }
    for round in &mut rounds {
        round.sort_unstable();
    }
    rounds
}

#[test]
fn the_top_two_seeds_meet_in_the_last_round() {
    for players in 2..=33 {
        let rounds = meetings(RoundRobin, players);

        assert!(rounds.last().unwrap().contains(&(1, 2)), "{players}");
    }
}

/// The numbers are drawn from the seed: the same field plays other matches with another.
#[test]
fn who_meets_whom_when_is_drawn_from_the_seed() {
    let drawn = |seed: &[u8; 12]| {
        let mut division = DivisionBuilder::new()
            .add_players(8)
            .seed(Seed::new(*seed))
            .build();
        division.create_new_matches();
        let matches = division.data().matches().keys().copied();
        matches.collect_vec()
    };

    assert_ne!(drawn(b"one draw!!!!"), drawn(b"another draw"));
}

/// With an odd number of rankings everyone alternates; with an even one that cannot be, but nobody
/// has the same side three times in a row.
#[test]
fn everyone_has_both_sides_equally_often_but_for_one_match() {
    for players in 2..=17 {
        let mut phase = DivisionBuilder::new()
            .format(RoundRobin)
            .add_players(players)
            .build();

        phase.create_new_matches();

        let data = phase.data();
        assert!(greatest_difference(data) <= 1, "{players} rankings");
        let longest_run = if players % 2 == 1 { 1 } else { 2 };
        for ranking in data.rankings().keys() {
            let sides = sides_of(data, *ranking);
            assert!(
                sides
                    .iter()
                    .dedup_with_count()
                    .all(|(run, _)| run <= longest_run),
                "{players} rankings: {sides:?}"
            );
        }
    }
}
