use std::num::NonZeroU32;

use itertools::Itertools;
use rand::{RngExt as _, SeedableRng, rngs::StdRng, seq::SliceRandom};
use uuid::Uuid;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use crate::{
    ByeKind, EntrantId, Match, MatchResult, RankingId,
    entities::{Division, DivisionBuilder, DivisionData},
    plugins::phase_format::round_robin::{
        random_rounds::RandomRounds,
        sides::test_util::{difference, sides_of},
    },
};

/// Random rounds of `size` rankings, `rounds` of them, scheduled.
fn rounds_of(size: u32, rounds: u32) -> Division {
    let mut division = DivisionBuilder::new()
        .format(RandomRounds::new(rounds))
        .add_players(size)
        .build();
    division.create_new_matches();
    division
}

/// The rounds of `data`, the highest round of a match or a bye.
fn rounds(data: &DivisionData) -> u32 {
    data.matches()
        .values()
        .map(|r#match| r#match.round().get())
        .chain(data.byes().values().map(|bye| bye.round().get()))
        .max()
        .unwrap_or(0)
}

/// The last round under way: the last with a result, or the first with an open match if that is
/// later.
fn under_way(data: &DivisionData) -> u32 {
    let first_open = data
        .matches()
        .values()
        .filter(|r#match| !r#match.is_finished())
        .map(|r#match| r#match.round().get())
        .min()
        .unwrap_or(rounds(data));
    let last_played = data
        .matches()
        .values()
        .filter(|r#match| r#match.is_finished() && !data.is_decided_by_absence(r#match))
        .map(|r#match| r#match.round().get())
        .max()
        .unwrap_or(0);
    first_open.max(last_played)
}

/// Reports every open match of the rounds before `round` and some of `round`, one left open.
fn play_until(division: &mut Division, round: u32, rng: &mut StdRng) {
    let open = |division: &Division, filter: &dyn Fn(&Match) -> bool| {
        division
            .data()
            .matches()
            .values()
            .filter(|r#match| !r#match.is_finished() && filter(r#match))
            .map(Match::id)
            .collect_vec()
    };
    for id in open(division, &|r#match| r#match.round().get() < round) {
        division.report_match_result(id, MatchResult::AWins);
    }
    let mut current = open(division, &|r#match| r#match.round().get() == round);
    current.shuffle(rng);
    current.pop();
    for id in current.into_iter().filter(|_| rng.random_bool(0.5)) {
        division.report_match_result(id, MatchResult::BWins);
    }
}

/// The rounds of `ranking` in `data` in which it has neither a match nor a bye.
fn without_slot(data: &DivisionData, ranking: RankingId) -> Vec<u32> {
    (1..=rounds(data))
        .filter(|round| {
            !data.matches().values().any(|r#match| {
                r#match.round().get() == *round && r#match.rankings().contains(&ranking)
            }) && !data
                .byes()
                .values()
                .any(|bye| bye.round().get() == *round && bye.ranking() == ranking)
        })
        .collect()
}

/// How a join went: the rounds the newcomer missed, and in how many planned rounds it has a bye.
struct Joined {
    missed: Vec<u32>,
    byes: usize,
}

/// Adds a newcomer to `division`, checking that nobody meets anyone twice, that every ranking has
/// one match or bye in each round but the newcomer in the rounds under way it misses, which are
/// marked as missed, that nobody else has two byes, that the rounds stay as many and that the
/// finished matches stay as they were.
fn join(division: &mut Division, entrant: u128) -> Joined {
    let before = division.data();
    let finished = before
        .matches()
        .values()
        .filter(|r#match| r#match.is_finished())
        .map(Match::id)
        .collect_vec();
    let rounds_before = rounds(before);
    let fixed = under_way(before);
    let had_two_byes = before
        .rankings()
        .keys()
        .filter(|ranking| allocated_byes(before, **ranking) > 1)
        .copied()
        .collect_vec();
    let newcomer = division.join_late(EntrantId::new(Uuid::from_u128(entrant)));
    let after = division.data();
    assert_eq!(rounds(after), rounds_before, "the rounds changed");
    for id in finished {
        assert!(after.matches()[&id].is_finished(), "a finished match moved");
    }
    let pairs = after
        .matches()
        .values()
        .map(|r#match| {
            r#match
                .rankings()
                .copied()
                .sorted_by_key(|id| format!("{id:?}"))
                .collect_vec()
        })
        .collect_vec();
    assert!(pairs.iter().all_unique(), "a pair meets twice");
    for round in 1..=rounds(after) {
        for ranking in after.rankings().keys() {
            let slots = after
                .matches()
                .values()
                .filter(|r#match| {
                    r#match.round().get() == round && r#match.rankings().contains(ranking)
                })
                .count()
                + after
                    .byes()
                    .values()
                    .filter(|bye| bye.round().get() == round && bye.ranking() == *ranking)
                    .count();
            assert!(slots <= 1, "two matches or byes in round {round}");
        }
    }
    for ranking in after.rankings().keys().filter(|id| **id != newcomer) {
        assert!(
            without_slot(after, *ranking).is_empty(),
            "nothing in a round"
        );
        assert!(
            allocated_byes(after, *ranking) <= 1 || had_two_byes.contains(ranking),
            "two byes"
        );
    }
    let missed = without_slot(after, newcomer);
    assert!(
        missed.is_empty(),
        "the missed rounds have the byes of an absence"
    );
    let missed = after
        .byes()
        .values()
        .filter(|bye| bye.ranking() == newcomer && matches!(bye.kind(), ByeKind::Absence(_)))
        .map(|bye| bye.round().get())
        .sorted()
        .collect_vec();
    assert!(
        missed.iter().all(|round| *round <= fixed),
        "a planned round missed"
    );
    assert_eq!(
        missed.len(),
        after
            .missed()
            .iter()
            .filter(|absence| absence.ranking() == newcomer)
            .map(|absence| absence.until().unwrap().get() - absence.from().get() + 1)
            .sum::<u32>() as usize,
        "the rounds missed are marked"
    );
    let byes = after
        .byes()
        .values()
        .filter(|bye| {
            bye.ranking() == newcomer
                && bye.kind() == ByeKind::Allocated
                && bye.round().get() > fixed
        })
        .count();
    Joined { missed, byes }
}

/// How many byes the format gave `ranking` in `data`, not of an absence.
fn allocated_byes(data: &DivisionData, ranking: RankingId) -> usize {
    data.byes()
        .values()
        .filter(|bye| bye.ranking() == ranking && bye.kind() == ByeKind::Allocated)
        .count()
}

/// Joining an odd number of rankings, the newcomer plays the byes, also of the rounds under way.
#[test]
fn a_newcomer_to_an_odd_group_plays_the_byes() {
    let mut division = rounds_of(9, 4);
    play_until(&mut division, 2, &mut StdRng::seed_from_u64(1));

    let joined = join(&mut division, 100);

    assert!(joined.missed.is_empty());
    assert!(
        division.data().byes().is_empty(),
        "ten rankings have no byes"
    );
}

/// Joining an even number of rankings, the newcomer misses the rounds under way and plays in the
/// others.
#[test]
fn a_newcomer_to_an_even_group_misses_the_rounds_under_way() {
    let mut division = rounds_of(10, 5);
    play_until(&mut division, 2, &mut StdRng::seed_from_u64(2));

    let joined = join(&mut division, 100);

    assert_eq!(joined.missed, [1, 2]);
    assert_eq!(joined.byes, 0);
    assert_eq!(
        division.data().byes().len(),
        3 + 2,
        "a bye per split, two missed"
    );
}

/// A group small enough to play a full round robin keeps its rounds; the first, under way before
/// any result, the newcomer misses.
#[test]
fn a_small_group_keeps_its_rounds() {
    let mut division = rounds_of(4, 4);
    assert_eq!(rounds(division.data()), 3);

    let joined = join(&mut division, 100);

    assert_eq!(joined.missed, [1]);
    assert_eq!(joined.byes, 0);
    assert_eq!(division.last_round(), NonZeroU32::new(3));
}

/// Groups of every size up to 30 taking up to four newcomers one by one, each at a random point
/// of the phase: the rounds stay sound, and no newcomer has a bye in a planned round.
#[test]
fn newcomers_fit_into_groups_of_any_size() {
    let mut rng = StdRng::seed_from_u64(65);
    let (mut joins, mut byes) = (0, 0);
    for _ in 0..200 {
        let mut division = rounds_of(rng.random_range(3..=30), rng.random_range(1..=10));
        let mut round = 1;
        for newcomer in 0..rng.random_range(1..=4) {
            round = rng.random_range(round..=rounds(division.data()).max(round));
            play_until(&mut division, round, &mut rng);
            let joined = join(&mut division, 100 + newcomer);
            joins += 1;
            byes += joined.byes;
        }
    }
    assert_eq!(byes, 0, "byes in planned rounds in {joins} joins");
}

#[test]
fn a_newcomer_has_both_sides_about_equally_often() {
    for size in 5..=16 {
        let mut division = rounds_of(size, 6);

        join(&mut division, 100);

        let newcomer = *division.data().rankings().keys().last().unwrap();
        let sides = sides_of(division.data(), newcomer);
        assert!(difference(&sides) <= 2, "{size} rankings: {sides:?}");
    }
}

/// More rounds keep the matches of a newcomer in the rounds drawn before, sides included, so that
/// the number of rounds can still be raised once some have a result.
#[test]
fn more_rounds_keep_the_matches_of_a_newcomer() {
    let joined = |rounds, size| {
        let mut division = rounds_of(size, rounds);
        join(&mut division, 100);
        division
    };
    for size in 5..=16 {
        let (fewer, more) = (joined(4, size), joined(5, size));

        let more = more.data().matches();
        assert!(
            fewer
                .data()
                .matches()
                .keys()
                .all(|id| more.contains_key(id)),
            "{size} rankings"
        );
    }
}
