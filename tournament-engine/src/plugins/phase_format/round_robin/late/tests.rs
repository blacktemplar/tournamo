use itertools::{Itertools, iproduct};
use rand::{RngExt as _, SeedableRng, rngs::StdRng, seq::SliceRandom};
use uuid::Uuid;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    Absence, AbsenceKind, EntrantId, Match, MatchResult,
    entities::{Division, DivisionBuilder},
    plugins::phase_format::{RoundRobin, round_robin::sides::test_util::greatest_difference},
};

/// A round robin of `size` rankings, scheduled.
fn group(size: u32) -> Division {
    let mut division = DivisionBuilder::new()
        .format(RoundRobin)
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

/// The last round under way: the last with a result, or the first with an open match but a
/// catch-up if that is later.
fn under_way(data: &DivisionData) -> u32 {
    let first_open = data
        .matches()
        .values()
        .filter(|r#match| !r#match.is_finished() && !r#match.is_catch_up())
        .map(|r#match| r#match.round().get())
        .min()
        .unwrap_or(rounds(data));
    let last_played = data
        .matches()
        .values()
        .filter(|r#match| r#match.is_finished())
        .map(|r#match| r#match.round().get())
        .max()
        .unwrap_or(0);
    first_open.max(last_played)
}

/// Reports every open match of the rounds before `round`, some of `round` but one that is no
/// catch-up, and, if `ahead`, some of the later rounds.
fn play_until(division: &mut Division, round: u32, ahead: bool, rng: &mut StdRng) {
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
    // one match of the round open keeps it under way, a catch-up does not
    let mut current = open(division, &|r#match| {
        r#match.round().get() == round && !r#match.is_catch_up()
    });
    current.shuffle(rng);
    current.pop();
    for id in current.into_iter().filter(|_| rng.random_bool(0.5)) {
        division.report_match_result(id, MatchResult::BWins);
    }
    if ahead {
        for id in open(division, &|r#match| r#match.round().get() > round) {
            if rng.random_bool(0.1) {
                division.report_match_result(id, MatchResult::Draw);
            }
        }
    }
}

/// Checks the rounds of `data`: everyone plays everyone once, every ranking has one match or bye
/// in each round, or a catch-up alone, and at most one catch-up, and no round is empty.
fn check(data: &DivisionData) {
    let pairs = data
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
    let size = data.rankings().len();
    assert_eq!(pairs.len(), size * (size - 1) / 2, "a pair never meets");
    for round in 1..=rounds(data) {
        let in_round = |r#match: &&Match| r#match.round().get() == round;
        assert!(
            data.matches().values().any(|r#match| in_round(&r#match)),
            "round {round} empty"
        );
        for ranking in data.rankings().keys() {
            let of = |catch_up: bool| {
                data.matches()
                    .values()
                    .filter(in_round)
                    .filter(|r#match| r#match.is_catch_up() == catch_up)
                    .filter(|r#match| r#match.rankings().contains(ranking))
                    .count()
            };
            let byes = data
                .byes()
                .values()
                .filter(|bye| bye.round().get() == round && bye.ranking() == *ranking)
                .count();
            assert!(
                of(false) + byes <= 1,
                "two matches or byes in round {round}"
            );
            assert!(of(true) <= 1, "two catch-ups in round {round}");
            assert!(of(false) + byes + of(true) >= 1, "nothing in round {round}");
        }
    }
}

/// How a join went: whether it needed more rounds than the new number of rankings needs, and how
/// many catch-ups it added.
struct Joined {
    extra: bool,
    catch_ups: usize,
}

/// Adds a newcomer to `division`, checking that the rounds stay sound, that the finished matches
/// stay as they were, and that the catch-ups are in rounds under way.
fn join(division: &mut Division, entrant: u128) -> Joined {
    let before = division.data();
    let finished = before
        .matches()
        .values()
        .filter(|r#match| r#match.is_finished())
        .map(|r#match| (r#match.id(), r#match.round()))
        .collect_vec();
    let scheduled = before.matches().keys().copied().collect_vec();
    let rounds_before = rounds(before);
    let fixed = under_way(before);
    division.join_late(EntrantId::new(Uuid::from_u128(entrant)));
    let after = division.data();
    check(after);
    let last = division.last_round().map(NonZeroU32::get);
    assert_eq!(last, Some(rounds(after)));
    for (id, round) in finished {
        assert_eq!(
            after.matches()[&id].round(),
            round,
            "a finished match moved"
        );
    }
    let new_catch_ups = after
        .matches()
        .values()
        .filter(|r#match| r#match.is_catch_up() && !scheduled.contains(&r#match.id()))
        .collect_vec();
    assert!(
        new_catch_ups
            .iter()
            .all(|r#match| r#match.round().get() <= fixed),
        "a catch-up in a planned round"
    );
    let size = after.rankings().len() as u32;
    let needed = if size % 2 == 1 { size } else { size - 1 };
    Joined {
        extra: rounds(after) > needed.max(rounds_before),
        catch_ups: new_catch_ups.len(),
    }
}

/// Joining an odd number of rankings in the first round, the newcomer takes the byes and has
/// catch-ups only for the rounds under way without a bye to fill.
#[test]
fn a_newcomer_to_an_odd_group_plays_the_byes() {
    let mut division = group(5);
    play_until(&mut division, 1, false, &mut StdRng::seed_from_u64(1));

    let joined = join(&mut division, 100);

    assert!(!joined.extra);
    assert_eq!(rounds(division.data()), 5);
    assert!(
        division.data().byes().is_empty(),
        "six rankings have no byes"
    );
    assert_eq!(joined.catch_ups, 0, "round 1 under way had a bye to fill");
}

/// Joining an even number of rankings, two rounds are added for the matches moved and the
/// newcomer's own.
#[test]
fn a_newcomer_to_an_even_group_adds_two_rounds() {
    let mut division = group(4);
    play_until(&mut division, 2, false, &mut StdRng::seed_from_u64(2));

    let joined = join(&mut division, 100);

    assert!(!joined.extra);
    assert_eq!(rounds(division.data()), 5);
}

/// A newcomer before any result fits in without a catch-up but where round 1 has no bye.
#[test]
fn a_newcomer_before_any_result_needs_a_catch_up_at_most() {
    for size in 2..12 {
        let mut division = group(size);

        let joined = join(&mut division, 100);

        assert!(!joined.extra, "{size} rankings");
        assert!(joined.catch_ups <= 1, "{size} rankings");
    }
}

/// A newcomer to a finished group plays two in the rounds added, the others in catch-ups.
#[test]
fn a_newcomer_to_a_finished_group_plays_in_new_rounds() {
    let mut division = group(4);
    play_until(&mut division, 4, false, &mut StdRng::seed_from_u64(3));

    let joined = join(&mut division, 100);

    assert!(!joined.extra);
    assert_eq!(rounds(division.data()), 5);
    assert_eq!(joined.catch_ups, 2, "the rounds played are under way");
}

/// A ranking whose last open match before a bye moves to a later round reaches the bye.
#[test]
fn a_bye_whose_earlier_open_match_moves_is_reached() {
    let mut division = group(4);
    let ranking = *division.data().rankings().keys().next().unwrap();
    let absent_in = |division: &mut Division, round: u32| {
        let round = NonZeroU32::new(round).unwrap();
        let absence = Absence::new(ranking, round, Some(round), AbsenceKind::Absent);
        let calculators = division.plugins().metrics().clone();
        division.mark_absent(absence, calculators, &mut 100);
    };
    absent_in(&mut division, 4);
    join(&mut division, 100);
    absent_in(&mut division, 2);
    join(&mut division, 101);
    let open_before_bye = |division: &Division| {
        let data = division.data();
        let bye = data
            .byes()
            .values()
            .find(|bye| bye.ranking() == ranking && bye.round().get() == 4);
        let bye = bye.expect("the absence is a bye");
        let open = data.matches().values().filter(|r#match| {
            !r#match.is_finished()
                && r#match.round() < bye.round()
                && r#match.rankings().contains(&ranking)
        });
        (open.map(Match::id).collect_vec(), bye.is_reached())
    };
    let (open, _) = open_before_bye(&division);
    division.report_match_result(open[0], MatchResult::AWins);
    let (open, reached) = open_before_bye(&division);
    assert_eq!((open.len(), reached), (1, false), "one match holds it back");

    join(&mut division, 102);

    assert_eq!(open_before_bye(&division), (vec![], true));
}

/// Groups of every size up to 16 taking up to four newcomers one by one, each at a random point
/// of the phase: the rounds stay sound, and the first two newcomers of a group never need more
/// rounds than the new number of rankings does.
#[test]
fn newcomers_fit_into_groups_of_any_size() {
    let mut rng = StdRng::seed_from_u64(65);
    let (mut joins, mut extra) = (0, 0);
    for _ in 0..150 {
        let mut division = group(rng.random_range(3..=16));
        for newcomer in 0..rng.random_range(1..=4) {
            let rounds = rounds(division.data());
            let round = rng.random_range(1..=rounds.max(1));
            play_until(&mut division, round, false, &mut rng);
            let joined = join(&mut division, 100 + newcomer);
            joins += 1;
            if joined.extra {
                assert!(
                    newcomer >= 2,
                    "newcomer {newcomer} needed another round: {} rankings, round {round}, \
                     {rounds} rounds",
                    division.data().rankings().len()
                );
                extra += 1;
            }
        }
    }
    assert!(
        extra * 50 <= joins,
        "{extra} of {joins} joins needed another round"
    );
}

/// Everyone has both sides about equally often once newcomers joined, who have them too.
#[test]
fn the_sides_stay_balanced_with_newcomers() {
    for (size, first_round) in iproduct!(3..=16, 1..=4) {
        let mut division = group(size);
        for (newcomer, round) in (first_round..).take(3).enumerate() {
            for id in division.data().matches().keys().copied().collect_vec() {
                let r#match = &division.data().matches()[&id];
                if r#match.round().get() < round && !r#match.is_finished() {
                    division.report_match_result(id, MatchResult::Draw);
                }
            }

            join(&mut division, 100 + newcomer as u128);

            assert!(
                greatest_difference(division.data()) <= 2,
                "{size} rankings, newcomer {newcomer} in round {round}"
            );
        }
    }
}

/// Matches played ahead of their round stay where they are.
#[test]
fn newcomers_leave_matches_played_ahead_in_place() {
    let mut rng = StdRng::seed_from_u64(66);
    for _ in 0..60 {
        let mut division = group(rng.random_range(3..=12));
        for newcomer in 0..rng.random_range(1..=3) {
            let rounds = rounds(division.data());
            let round = rng.random_range(1..=rounds.max(1));
            play_until(&mut division, round, true, &mut rng);
            join(&mut division, 100 + newcomer);
        }
    }
}

/// The numbers of the prototype runs, in release: `cargo test --release -p tournament-engine --lib
/// late::tests::survey -- --ignored --nocapture`.
#[test]
#[ignore = "a survey, not a test"]
fn survey() {
    for (sizes, by, newcomers, groups) in [
        (17..=30_u32, None, 2_u128, 500),
        (17..=30, None, 4, 500),
        (3..=30, Some(2_u32), 3, 1000),
        (17..=30, Some(3), 4, 500),
        (17..=30, Some(4), 6, 300),
        (3..=16, Some(4), 6, 1000),
    ] {
        let mut rng = StdRng::seed_from_u64(65);
        let (mut joins, mut extra, mut catch_ups, mut slowest) = (0, Vec::new(), 0, 0_u128);
        for _ in 0..groups {
            let size = rng.random_range(sizes.clone());
            let mut division = group(size);
            let mut round = 1;
            for newcomer in 0..newcomers {
                let rounds = rounds(division.data());
                let last = by.unwrap_or(rounds).min(rounds).max(round);
                round = rng.random_range(round..=last);
                play_until(&mut division, round, false, &mut rng);
                let start = std::time::Instant::now();
                let joined = join(&mut division, 100 + newcomer);
                slowest = slowest.max(start.elapsed().as_millis());
                joins += 1;
                catch_ups += joined.catch_ups;
                if joined.extra {
                    extra.push(newcomer + 1);
                }
            }
        }
        let extra = extra.into_iter().counts();
        println!(
            "sizes {sizes:?}, by round {by:?}, {newcomers} newcomers: {joins} joins, extra rounds \
             by newcomer {extra:?}, {catch_ups} catch-ups, slowest {slowest} ms"
        );
    }
}
