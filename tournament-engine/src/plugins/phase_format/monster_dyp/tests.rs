#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    Seed,
    entities::{Division, DivisionBuilder, DivisionData, Match, MatchResult, RankingId},
    map::Map,
    plugins::metrics_calculator::wins_draws_losses::{WinsDrawsLosses, WinsDrawsLossesCalculator},
};

fn phase(rounds: u32, num_players: u32) -> Division {
    drawn(MonsterDyp::new(rounds), num_players, 0)
}

/// A division of `num_players` playing `format`, its first schedule drawn from the seed `seed`,
/// in the Swiss system its first round, as asked.
fn drawn(format: MonsterDyp, num_players: u32, seed: u8) -> Division {
    let mut phase = started(format, num_players, seed);
    if phase.round_to_pair().is_some() {
        phase.pair_next_round();
    }
    phase
}

/// A division of `num_players` playing `format` started with the seed `seed`, nothing asked for.
fn started(format: MonsterDyp, num_players: u32, seed: u8) -> Division {
    let mut phase = DivisionBuilder::new()
        .format(format)
        .add_metric(WinsDrawsLossesCalculator)
        .add_metric(PointsCalculator::new(Score::ONE, Score::ZERO).with_points_for_bye(Score::ONE))
        .add_players(num_players)
        .seed(Seed::new([seed; 12]))
        .build();
    phase.create_new_matches();
    phase
}

/// How often each pair of rankings was in `pairs_of` a match, the most often first.
fn most_often(phase: &DivisionData, pairs_of: fn(&Match) -> Vec<[RankingId; 2]>) -> u32 {
    let mut counts: Map<[NonZeroU32; 2], u32> = Map::default();
    for [a, b] in phase.matches().values().flat_map(pairs_of) {
        let (a, b) = (
            phase.rankings()[&a].initial_unique_rank(),
            phase.rankings()[&b].initial_unique_rank(),
        );
        let pair = if a < b { [a, b] } else { [b, a] };
        *counts.entry(pair).or_default() += 1;
    }
    counts.into_values().max().unwrap_or(0)
}

fn partners(r#match: &Match) -> Vec<[RankingId; 2]> {
    [r#match.team_a(), r#match.team_b()]
        .map(|team| [team[0], team[1]])
        .to_vec()
}

fn opponents(r#match: &Match) -> Vec<[RankingId; 2]> {
    iproduct!(r#match.team_a(), r#match.team_b())
        .map(|(a, b)| [*a, *b])
        .collect()
}

/// Reports every open match, the team listed first winning.
fn play_round(phase: &mut Division) {
    let open = phase
        .data()
        .matches()
        .values()
        .filter(|r#match| !r#match.is_finished())
        .map(Match::id)
        .collect_vec();
    for match_id in open {
        phase.report_match_result(match_id, MatchResult::AWins);
    }
}

fn rounds(phase: &DivisionData) -> Vec<u32> {
    phase
        .matches()
        .values()
        .map(|r#match| r#match.round().get())
        .unique()
        .collect()
}

fn matches_per_ranking(phase: &DivisionData) -> Map<RankingId, u32> {
    let mut matches_per_ranking: Map<_, _> = phase.rankings().keys().map(|r| (*r, 0)).collect();
    for ranking_id in phase.matches().values().flat_map(Match::rankings) {
        matches_per_ranking[ranking_id] += 1;
    }
    matches_per_ranking
}

#[test]
fn every_ranking_plays_every_round_in_a_team_of_two_if_the_rankings_are_a_multiple_of_four() {
    let phase = phase(3, 8);
    let phase = phase.data();

    assert_eq!(phase.matches().len(), 3 * 2);
    assert!(
        phase
            .matches()
            .values()
            .all(|m| m.team_a().len() == 2 && m.team_b().len() == 2)
    );
    assert!(matches_per_ranking(phase).values().all(|&n| n == 3));
    assert_eq!(
        phase.matches().values().map(Match::round).max(),
        NonZeroU32::new(3)
    );
}

#[test]
fn the_rankings_left_over_take_turns_sitting_out() {
    // 2 of 10 rankings sit out every round, so in 5 rounds every ranking sits out once
    let phase = phase(5, 10);
    let phase = phase.data();

    assert_eq!(phase.matches().len(), 5 * 2);
    assert!(matches_per_ranking(phase).values().all(|&n| n == 4));
    assert_eq!(phase.byes().len(), 5 * 2);
    assert!(phase.byes().values().map(Bye::ranking).all_unique());
}

#[test]
fn the_numbers_of_matches_played_differ_by_at_most_one() {
    // 3 of 7 rankings sit out every round
    let phase = phase(5, 7);
    let phase = phase.data();

    let (min, max) = matches_per_ranking(phase)
        .values()
        .copied()
        .minmax()
        .into_option()
        .unwrap();
    assert_eq!(phase.matches().len(), 5);
    assert!(max - min <= 1, "{min} to {max} matches played");
}

/// Asserts that no ranking has byes in two rounds in a row.
fn assert_nobody_sits_out_twice_in_a_row(phase: &DivisionData, case: &str) {
    let byes: Vec<_> = phase
        .byes()
        .values()
        .map(|bye| (bye.ranking(), bye.round().get()))
        .collect();
    for &(ranking, round) in &byes {
        assert!(
            !byes.contains(&(ranking, round + 1)),
            "{case}: sits out rounds {round} and {}",
            round + 1
        );
    }
}

#[test]
fn nobody_sits_out_two_rounds_in_a_row() {
    for (num_players, seed) in iproduct!([5, 6, 7, 9, 10, 11], 0..10) {
        let phase = drawn(MonsterDyp::new(20), num_players, seed);

        assert_nobody_sits_out_twice_in_a_row(
            phase.data(),
            &format!("{num_players} players, seed {seed}"),
        );
    }
}

#[test]
fn in_the_swiss_system_nobody_sits_out_two_rounds_in_a_row() {
    for (num_players, seed) in iproduct!([5, 6, 7, 9, 10, 11], 0..10) {
        let mut phase = drawn(MonsterDyp::new(20).swiss(), num_players, seed);
        for _ in 1..20 {
            play_round(&mut phase);
            phase.pair_next_round();
        }

        assert_eq!(rounds(phase.data()).len(), 20);
        assert_nobody_sits_out_twice_in_a_row(
            phase.data(),
            &format!("{num_players} players, seed {seed}"),
        );
    }
}

#[test]
fn the_teams_are_drawn_anew_every_round() {
    let phase = phase(5, 8);
    let phase = phase.data();

    let teams = phase
        .matches()
        .values()
        .flat_map(|m| [m.team_a(), m.team_b()])
        .map(|team| {
            team.iter()
                .copied()
                .sorted_by_key(|r| phase.rankings()[r].initial_unique_rank())
                .collect_vec()
        })
        .unique()
        .count();
    assert!(teams > 4, "only {teams} different teams in 5 rounds");
}

#[test]
fn nothing_is_scheduled_for_fewer_than_four_rankings() {
    let phase = phase(5, 3);
    let phase = phase.data();

    assert!(phase.matches().is_empty());
    assert!(phase.byes().is_empty());
}

#[test]
fn nothing_is_scheduled_after_the_first_call() {
    let mut phase = phase(5, 8);
    let num_matches = phase.data().matches().len();

    phase.create_new_matches();

    assert_eq!(phase.data().matches().len(), num_matches);
}

#[test]
fn both_rankings_of_a_team_get_its_result() {
    let mut phase = phase(1, 4);
    let r#match = phase.data().matches().values().next().unwrap();
    let (match_id, winners, losers) = (
        r#match.id(),
        r#match.team_a().clone(),
        r#match.team_b().clone(),
    );

    phase.report_match_result(match_id, MatchResult::AWins);

    for (team, expected) in [
        (
            winners,
            WinsDrawsLosses {
                wins: 1,
                draws: 0,
                losses: 0,
                forfeit_losses: 0,
                byes: 0,
                ..Default::default()
            },
        ),
        (
            losers,
            WinsDrawsLosses {
                wins: 0,
                draws: 0,
                losses: 1,
                forfeit_losses: 0,
                byes: 0,
                ..Default::default()
            },
        ),
    ] {
        for ranking_id in team {
            assert_eq!(
                phase.data().rankings()[&ranking_id].metric::<WinsDrawsLosses>(),
                Some(&expected)
            );
        }
    }
}

#[test]
fn nobody_is_teamed_up_twice_while_partners_are_left() {
    for seed in 0..10 {
        let phase = drawn(MonsterDyp::new(5), 16, seed);

        assert_eq!(most_often(phase.data(), partners), 1, "seed {seed}");
    }
}

#[test]
fn two_are_teamed_up_as_often_as_allowed_but_not_more() {
    // 8 rankings make 28 teams of two, so 10 rounds of 4 teams team up some of them twice
    for seed in 0..10 {
        let phase = drawn(MonsterDyp::new(10).with_max_same_partner(2), 8, seed);

        assert_eq!(most_often(phase.data(), partners), 2, "seed {seed}");
    }
}

#[test]
fn nobody_meets_an_opponent_more_often_than_allowed_while_others_are_left() {
    for seed in 0..10 {
        let phase = drawn(MonsterDyp::new(3).with_max_same_opponent(1), 16, seed);

        assert_eq!(most_often(phase.data(), opponents), 1, "seed {seed}");
    }
}

#[test]
fn in_the_swiss_system_nothing_is_drawn_until_asked() {
    let phase = started(MonsterDyp::new(3).swiss(), 8, 0);

    assert!(!phase.data().has_schedule());
    assert_eq!(phase.round_to_pair(), NonZeroU32::new(1));
}

#[test]
fn in_the_swiss_system_a_round_is_drawn_when_asked_once_the_one_before_is_finished() {
    let mut phase = drawn(MonsterDyp::new(3).swiss(), 8, 0);
    assert_eq!(rounds(phase.data()), [1]);
    let first = phase.data().matches().values().next().unwrap().id();

    phase.report_match_result(first, MatchResult::AWins);
    assert_eq!(
        phase.round_to_pair(),
        None,
        "a match of round 1 is still open"
    );
    play_round(&mut phase);
    assert_eq!(rounds(phase.data()), [1]);
    assert_eq!(phase.round_to_pair(), NonZeroU32::new(2));
    phase.pair_next_round();
    assert_eq!(rounds(phase.data()), [1, 2]);
    play_round(&mut phase);
    phase.pair_next_round();
    play_round(&mut phase);

    assert_eq!(rounds(phase.data()), [1, 2, 3]);
    assert_eq!(phase.round_to_pair(), None);
}

#[test]
fn in_the_swiss_system_a_round_of_byes_alone_is_followed_by_the_next_when_asked() {
    let mut phase = started(MonsterDyp::new(3).swiss(), 4, 0);
    let first = *phase.data().rankings().keys().next().unwrap();
    let absence = crate::Absence::new(
        first,
        NonZeroU32::MIN,
        NonZeroU32::new(1),
        crate::AbsenceKind::Absent,
    );
    let calculators = phase.plugins().metrics().clone();
    phase.mark_absent(absence, calculators, &mut 0);

    phase.pair_next_round();

    assert!(phase.data().matches().is_empty(), "three present sit out");
    assert_eq!(phase.data().byes().len(), 4);
    assert_eq!(phase.round_to_pair(), NonZeroU32::new(2));
}

#[test]
fn in_the_swiss_system_teams_play_teams_of_as_many_points() {
    for seed in 0..10 {
        let mut phase = drawn(MonsterDyp::new(2).swiss(), 16, seed);
        play_round(&mut phase);
        phase.pair_next_round();
        let data = phase.data();
        let points = |team: &[RankingId]| {
            team.iter()
                .map(|r| data.rankings()[r].metric::<Points>().unwrap().total())
                .sum::<Score>()
        };
        let apart = |a: Score, b: Score| a.max(b) - a.min(b);

        let second = data
            .matches()
            .values()
            .filter(|r#match| r#match.round().get() == 2)
            .collect_vec();
        let drawn = second
            .iter()
            .map(|r#match| apart(points(r#match.team_a()), points(r#match.team_b())))
            .max()
            .unwrap();
        // the teams drawn, played against each other as closely as they could be
        let teams = second
            .iter()
            .flat_map(|r#match| [points(r#match.team_a()), points(r#match.team_b())])
            .sorted()
            .collect_vec();
        let closest = teams
            .chunks(2)
            .map(|pair| apart(pair[0], pair[1]))
            .max()
            .unwrap();
        assert_eq!(drawn, closest, "seed {seed}");
    }
}

#[test]
fn in_the_swiss_system_those_of_the_fewest_points_sit_out() {
    for seed in 0..10 {
        // 1 of 5 rankings sits out every round, the others won or lost the round before
        let mut phase = drawn(MonsterDyp::new(2).swiss(), 5, seed);
        play_round(&mut phase);
        phase.pair_next_round();
        let data = phase.data();
        let first_bye = data.byes().values().next().unwrap().ranking();
        let losers = data.matches().values().next().unwrap().team_b().clone();

        let second_bye = data.byes().values().nth(1).unwrap().ranking();

        assert_ne!(second_bye, first_bye, "seed {seed}");
        assert!(losers.contains(&second_bye), "seed {seed}");
    }
}

#[test]
fn only_in_the_swiss_system_are_matches_to_come() {
    assert_eq!(phase(3, 9).matches_to_come(), 0);

    let mut phase = started(MonsterDyp::new(3).swiss(), 9, 0);
    assert_eq!(phase.matches_to_come(), 6);
    phase.pair_next_round();
    assert_eq!(phase.matches_to_come(), 4);

    let too_few = started(MonsterDyp::new(3).swiss(), 3, 0);
    assert_eq!(too_few.matches_to_come(), 0);
}
