use DoubleEliminationRound::{GrandFinal, GrandFinalReset, Losers, Winners};
use itertools::Itertools;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    entities::{
        Annotated, Division, DivisionBuilder, Match, MatchId, MatchResult, RankingId,
        details::Sides,
    },
    plugins::{
        metrics_calculator::{
            round_of_elimination::{
                LaterElimination, RoundOfElimination, RoundOfEliminationCalculator,
            },
            wins_draws_losses::{FewerLosses, WinsDrawsLosses, WinsDrawsLossesCalculator},
        },
        phase_format::Advance,
    },
};

#[test]
fn double_elimination_rounds_are_named_by_their_bracket_the_winners_as_a_knockout() {
    let names = [
        Winners {
            round: 1,
            rounds: 5,
        },
        Winners {
            round: 3,
            rounds: 5,
        },
        Winners {
            round: 4,
            rounds: 5,
        },
        Winners {
            round: 5,
            rounds: 5,
        },
        Losers {
            round: 2,
            rounds: 4,
        },
        Losers {
            round: 4,
            rounds: 4,
        },
        GrandFinal,
        GrandFinalReset,
    ]
    .map(|round| round.to_string());

    assert_eq!(
        names,
        [
            "Winners round of 32",
            "Winners quarterfinals",
            "Winners semifinals",
            "Winners final",
            "Losers round 2",
            "Losers final",
            "Grand final",
            "Grand final reset"
        ]
    );
}

#[test]
fn a_stage_is_keyed_by_its_bracket_and_whether_it_is_the_final() {
    let stages = [
        Winners {
            round: 1,
            rounds: 3,
        },
        Winners {
            round: 3,
            rounds: 3,
        },
        Losers {
            round: 2,
            rounds: 4,
        },
        Losers {
            round: 4,
            rounds: 4,
        },
        GrandFinal,
        GrandFinalReset,
    ]
    .map(Stage::from);

    assert_eq!(
        stages
            .each_ref()
            .map(|stage| (stage.key(), stage.numbers())),
        [
            ("winners-quarterfinals", &[][..]),
            ("winners-final", &[]),
            ("losers-round", &[("round", 2)]),
            ("losers-final", &[]),
            ("grand-final", &[]),
            ("grand-final-reset", &[]),
        ]
    );
    assert_eq!(stages[0].to_string(), "Winners quarterfinals");
}

/// A double elimination between `num_players` entrants with its first matches scheduled,
/// ranked by the round of elimination and then by the losses.
pub(crate) fn bracket(format: impl PhaseFormat, num_players: u32) -> Division {
    let mut phase = DivisionBuilder::new()
        .format(format)
        .add_players(num_players)
        .add_ranking(LaterElimination)
        .add_ranking(FewerLosses)
        .add_metric(RoundOfEliminationCalculator)
        .add_metric(WinsDrawsLossesCalculator)
        .build();
    phase.create_new_matches();
    phase
}

fn seed_of(phase: &Division, ranking_id: &RankingId) -> u32 {
    phase.data().rankings()[ranking_id]
        .initial_unique_rank()
        .get()
}

/// Every match as its round, its stage and the seeds of its two sides, in the order the
/// matches were scheduled in.
pub(crate) fn schedule(phase: &Division) -> Vec<(u32, DoubleEliminationRound, (u32, u32))> {
    phase
        .data()
        .matches()
        .values()
        .map(|r#match| {
            (
                r#match.round().get(),
                *r#match.annotation::<DoubleEliminationRound>().unwrap(),
                (
                    seed_of(phase, &r#match.team_a()[0]),
                    seed_of(phase, &r#match.team_b()[0]),
                ),
            )
        })
        .collect()
}

/// Reports the open matches one at a time, in the order they were scheduled in, as won by the
/// side `winner` picks given the match and the seeds of its sides, until none is left.
pub(crate) fn play_out(phase: &mut Division, winner: impl Fn(&Match, u32, u32) -> Team) {
    while let Some(r#match) = phase.data().matches().values().find(|m| !m.is_finished()) {
        let seeds = (
            seed_of(phase, &r#match.team_a()[0]),
            seed_of(phase, &r#match.team_b()[0]),
        );
        let result = match winner(r#match, seeds.0, seeds.1) {
            Team::A => MatchResult::AWins,
            Team::B => MatchResult::BWins,
        };
        phase.report_match_result(r#match.id(), result);
    }
}

fn favourite(_: &Match, seed_a: u32, seed_b: u32) -> Team {
    if seed_a < seed_b { Team::A } else { Team::B }
}

/// The favourites win everything but the grand final.
fn underdog_wins_the_grand_final(r#match: &Match, seed_a: u32, seed_b: u32) -> Team {
    match r#match.annotation::<DoubleEliminationRound>() {
        Some(GrandFinal) => Team::B,
        _ => favourite(r#match, seed_a, seed_b),
    }
}

/// The rank and the round of elimination of every entrant, ordered by seed.
fn standings(phase: &Division) -> Vec<(u32, Option<u32>)> {
    phase
        .standings()
        .iter()
        .sorted_by_key(|standing| standing.ranking().initial_unique_rank())
        .map(|standing| {
            let eliminated = standing.ranking().metric::<RoundOfElimination>().unwrap().0;
            (standing.rank().get(), eliminated.map(NonZeroU32::get))
        })
        .collect()
}

#[test]
fn four_entrants_play_through_both_brackets_into_the_grand_final() {
    let mut phase = bracket(DoubleElimination::new(), 4);

    play_out(&mut phase, favourite);

    let winners = |round| Winners { round, rounds: 2 };
    let losers = |round| Losers { round, rounds: 2 };
    assert_eq!(
        schedule(&phase),
        [
            (1, winners(1), (1, 4)),
            (1, winners(1), (2, 3)),
            (2, winners(2), (1, 2)),
            (2, losers(1), (4, 3)),
            (3, losers(2), (3, 2)),
            (4, GrandFinal, (1, 2)),
        ]
    );
    assert_eq!(
        standings(&phase),
        [(1, None), (2, Some(4)), (3, Some(3)), (4, Some(2))]
    );
}

/// The loser bracket knocks out two entrants per round of the winner bracket, which ties the
/// two knocked out in the same round.
#[test]
fn entrants_knocked_out_in_the_same_round_share_their_rank() {
    let mut phase = bracket(DoubleElimination::new(), 8);

    play_out(&mut phase, favourite);

    assert_eq!(
        standings(&phase),
        [
            (1, None),
            (2, Some(6)),
            (3, Some(5)),
            (4, Some(4)),
            (5, Some(3)),
            (5, Some(3)),
            (7, Some(2)),
            (7, Some(2)),
        ]
    );
}

#[test]
fn without_a_reset_the_grand_final_knocks_out_its_loser() {
    let mut phase = bracket(DoubleElimination::new(), 4);

    play_out(&mut phase, underdog_wins_the_grand_final);

    assert_eq!(
        phase.data().matches().len(),
        6,
        "nothing follows the grand final"
    );
    assert_eq!(
        standings(&phase)[..2],
        [(2, Some(4)), (1, None)],
        "the champion of the winner bracket is out after its first loss"
    );
}

#[test]
fn with_a_reset_the_champion_of_the_winner_bracket_needs_to_lose_twice() {
    let mut phase = bracket(DoubleElimination::new().with_grand_final_reset(), 4);

    play_out(&mut phase, underdog_wins_the_grand_final);

    assert_eq!(
        schedule(&phase)[5..],
        [(4, GrandFinal, (1, 2)), (5, GrandFinalReset, (1, 2))]
    );
    assert_eq!(
        standings(&phase)[..2],
        [(1, None), (2, Some(5))],
        "the favourite lost the grand final but won the reset"
    );
}

#[test]
fn a_reset_is_not_played_if_the_champion_of_the_winner_bracket_wins_the_grand_final() {
    let mut phase = bracket(DoubleElimination::new().with_grand_final_reset(), 4);

    play_out(&mut phase, favourite);

    assert_eq!(phase.data().matches().len(), 6);
}

/// With a reset to come, losing the grand final only knocks out the champion of the loser
/// bracket, which is side B.
#[test]
fn the_grand_final_eliminates_according_to_the_reset() {
    for (format, eliminates) in [
        (DoubleElimination::new(), Eliminates::Loser),
        (
            DoubleElimination::new().with_grand_final_reset(),
            Eliminates::Only(Team::B),
        ),
    ] {
        let mut phase = bracket(format, 2);
        let first = *phase.data().matches().keys().next().unwrap();
        phase.report_match_result(first, MatchResult::AWins);

        let grand_final = phase.data().matches().values().last().unwrap();

        assert_eq!(grand_final.annotation(), Some(&GrandFinal));
        assert_eq!(grand_final.annotation(), Some(&eliminates));
    }
}

/// A match of the next round is scheduled as soon as the two matches it follows from are
/// decided, while the rest of the round is still being played.
#[test]
fn a_match_is_scheduled_as_soon_as_both_of_its_entrants_are_known() {
    let mut phase = bracket(DoubleElimination::new(), 8);
    let first_two: Vec<MatchId> = phase.data().matches().keys().take(2).copied().collect();

    for match_id in first_two {
        phase.report_match_result(match_id, MatchResult::AWins);
    }

    assert_eq!(
        schedule(&phase)[4..],
        [
            (
                2,
                Winners {
                    round: 2,
                    rounds: 3
                },
                (1, 4)
            ),
            (
                2,
                Losers {
                    round: 1,
                    rounds: 4
                },
                (8, 5)
            ),
        ]
    );
}

/// Where the bracket is not full, the best seeds advance without a match, and two of them that
/// meet next can play right away.
#[test]
fn the_best_seeds_get_the_byes() {
    let phase = bracket(DoubleElimination::new(), 5);

    let winners = |round| Winners { round, rounds: 3 };
    assert_eq!(
        schedule(&phase),
        [(1, winners(1), (4, 5)), (2, winners(2), (2, 3))]
    );
}

/// The bye of the winner bracket leaves nobody to drop down, so whoever drops down to meet
/// nobody has a bye in the loser bracket as well.
#[test]
fn a_bye_of_the_winner_bracket_leads_to_one_in_the_loser_bracket() {
    let mut phase = bracket(DoubleElimination::new(), 3);

    play_out(&mut phase, favourite);

    let byes = phase
        .data()
        .byes()
        .values()
        .map(|bye| {
            (
                bye.round().get(),
                *bye.annotation::<DoubleEliminationRound>().unwrap(),
                seed_of(&phase, &bye.ranking()),
            )
        })
        .collect_vec();
    assert_eq!(
        byes,
        [
            (
                1,
                Winners {
                    round: 1,
                    rounds: 2
                },
                1
            ),
            (
                2,
                Losers {
                    round: 1,
                    rounds: 2
                },
                3
            ),
        ]
    );
}

/// Whatever the results, every entrant but the champion is knocked out, after its second loss
/// unless it lost a grand final that is not reset, and plays its matches in the order of
/// their rounds.
#[test]
fn every_bracket_size_plays_out_to_one_champion() {
    // an arbitrary but fixed mix of favourites and underdogs winning
    let mixed = |r#match: &Match, seed_a: u32, seed_b: u32| {
        if (seed_a * 7 + seed_b * 13 + r#match.round().get()).is_multiple_of(3) {
            Team::B
        } else {
            Team::A
        }
    };
    for (reset, num_players) in [false, true].into_iter().cartesian_product(2..=20) {
        let format = if reset {
            DoubleElimination::new().with_grand_final_reset()
        } else {
            DoubleElimination::new()
        };
        let mut phase = bracket(format, num_players);

        play_out(&mut phase, mixed);

        let context = format!("{num_players} entrants, reset: {reset}");
        let phase = phase.data();
        let reset_played = phase
            .matches()
            .values()
            .any(|r#match| r#match.annotation() == Some(&GrandFinalReset));
        assert_eq!(
            phase.matches().len() as u32,
            2 * num_players - 2 + u32::from(reset_played),
            "{context}"
        );
        let (still_in, knocked_out): (Vec<_>, Vec<_>) = phase
            .rankings()
            .values()
            .partition(|ranking| ranking.metric::<RoundOfElimination>().unwrap().0.is_none());
        assert_eq!(still_in.len(), 1, "{context}");
        let losses: Vec<u32> = knocked_out
            .iter()
            .map(|ranking| ranking.metric::<WinsDrawsLosses>().unwrap().losses)
            .sorted()
            .collect();
        let out_after_one_loss = losses.iter().filter(|losses| **losses == 1).count();
        assert!(
            losses.iter().all(|losses| (1..=2).contains(losses))
                && out_after_one_loss <= usize::from(!reset),
            "{context}: {losses:?}"
        );
        for ranking_id in phase.rankings().keys() {
            let rounds: Vec<_> = phase
                .matches()
                .values()
                .filter(|r#match| r#match.rankings().contains(ranking_id))
                .map(Match::round)
                .collect();
            assert!(
                rounds.is_sorted() && rounds.iter().all_unique(),
                "{context}"
            );
        }
    }
}

/// The losers round of the first match in which two entrants meet again who met before, if any,
/// with the results `winner` picks.
pub(crate) fn first_rematch(
    mut phase: Division,
    winner: impl Fn(&Match, u32, u32) -> Team,
) -> Option<u32> {
    play_out(&mut phase, winner);
    let mut met = Vec::new();
    phase.data().matches().values().find_map(|r#match| {
        let pair = [r#match.team_a()[0], r#match.team_b()[0]];
        let again = met.contains(&pair) || met.contains(&[pair[1], pair[0]]);
        met.push(pair);
        match r#match.annotation() {
            Some(&Losers { round, .. }) if again => Some(round),
            _ => None,
        }
    })
}

/// Results that differ with `variant`: one of the sides wins by a hash of the seeds, the round
/// and `variant`.
pub(crate) fn varied(variant: u32) -> impl Fn(&Match, u32, u32) -> Team {
    move |r#match, seed_a, seed_b| {
        let hash = (seed_a * 31 + seed_b * 17 + r#match.round().get() * 7 + variant)
            .wrapping_mul(2_654_435_761);
        if hash >> 16 & 1 == 0 {
            Team::A
        } else {
            Team::B
        }
    }
}

/// No wiring keeps two entrants apart longer: from 17 to 32 entrants they meet again in round 5 of
/// the loser bracket at the earliest, from 33 to 64 in round 7.
#[test]
fn entrants_who_met_meet_again_as_late_as_possible() {
    for (num_players, earliest) in [(24, 5), (32, 5), (48, 7), (64, 7)] {
        let rematches: Vec<_> = (0..12)
            .filter_map(|variant| {
                first_rematch(
                    bracket(DoubleElimination::new(), num_players),
                    varied(variant),
                )
            })
            .collect();
        assert!(
            rematches.iter().all(|round| *round >= earliest),
            "{num_players} entrants: {rematches:?}"
        );
    }
}

/// The worse seed wins every match.
pub(crate) fn underdog(_: &Match, seed_a: u32, seed_b: u32) -> Team {
    if seed_a > seed_b { Team::A } else { Team::B }
}

/// As a report found with 24 entrants of whom the worse seed always won: nobody meets again before
/// round 5 of the loser bracket (here, before its final).
#[test]
fn with_24_entrants_and_underdogs_winning_nobody_meets_again_early() {
    let rematch = first_rematch(bracket(DoubleElimination::new(), 24), underdog);

    assert!(rematch.is_none_or(|round| round >= 5), "{rematch:?}");
}

/// The loser bracket takes in the losers of the winner bracket, and the reset follows the
/// grand final only if the champion of the loser bracket wins it.
#[test]
fn the_bracket_tells_where_the_losers_drop_and_when_the_reset_is_played() {
    let phase = bracket(DoubleElimination::new().with_grand_final_reset(), 4);
    let pairings = phase
        .format()
        .bracket()
        .expect("a started double elimination has a bracket")
        .pairings();
    let stages = pairings
        .iter()
        .map(|pairing| *pairing.annotations.get::<DoubleEliminationRound>().unwrap())
        .collect_vec();
    let winners = |round| Winners { round, rounds: 2 };
    let losers = |round| Losers { round, rounds: 2 };
    assert_eq!(
        stages,
        [
            winners(1),
            winners(1),
            winners(2),
            losers(1),
            losers(2),
            GrandFinal,
            GrandFinalReset
        ]
    );
    let from = |index: usize| pairings[index].sides.map(|side| side.from);
    let id = |index: usize| pairings[index].id;
    assert_eq!(
        from(3),
        Sides::new(Some(Advance::LoserOf(id(0))), Some(Advance::LoserOf(id(1))))
    );
    assert_eq!(
        from(4),
        Sides::new(
            Some(Advance::WinnerOf(id(3))),
            Some(Advance::LoserOf(id(2)))
        )
    );
    assert_eq!(pairings[5].advances_only_if_won_by, Some(Team::B));
    assert_eq!(
        from(6),
        Sides::new(
            Some(Advance::LoserOf(id(5))),
            Some(Advance::WinnerOf(id(5)))
        )
    );
}

#[test]
fn the_stage_is_serialized_under_its_explicitly_chosen_tag() {
    let phase = bracket(DoubleElimination::new(), 2);
    let first = phase.data().matches().values().next().unwrap();

    let value = serde_json::to_value(first).expect("serializing must not fail");

    assert_eq!(
        value["contest"]["annotations"],
        serde_json::json!([{
            "type": "tournament_engine::double_elimination_round",
            "value": { "Winners": { "round": 1, "rounds": 1 } }
        }])
    );
}

/// The open match between the entrants seeded `a` and `b`.
fn open_match(phase: &Division, a: u32, b: u32) -> MatchId {
    phase
        .data()
        .matches()
        .values()
        .find(|r#match| {
            !r#match.is_finished()
                && (
                    seed_of(phase, &r#match.team_a()[0]),
                    seed_of(phase, &r#match.team_b()[0]),
                ) == (a, b)
        })
        .map(Match::id)
        .unwrap()
}

/// The seeds that play a match of the loser bracket, in the order they first do.
fn in_loser_bracket(phase: &Division) -> Vec<u32> {
    let mut seeds = Vec::new();
    for (_, stage, (a, b)) in schedule(phase) {
        if matches!(stage, Losers { .. }) {
            for seed in [a, b] {
                if !seeds.contains(&seed) {
                    seeds.push(seed);
                }
            }
        }
    }
    seeds
}

/// A match of the winner bracket lost by both sides is a loss for both, who each keep their second
/// life: a coin flip sends one into the loser bracket as its loser, the other where the loser of
/// the next match of the winner bracket goes, whose other side moves on without a match.
#[test]
fn a_double_forfeit_in_the_winner_bracket_sends_both_into_the_loser_bracket() {
    let mut phase = bracket(DoubleElimination::new(), 4);

    phase.report_match_result(open_match(&phase, 1, 4), MatchResult::DoubleForfeit);
    play_out(&mut phase, favourite);

    let schedule = schedule(&phase);
    let rounds_of = |seed| -> Vec<_> {
        schedule
            .iter()
            .filter(|(_, stage, (a, b))| matches!(stage, Losers { .. }) && [*a, *b].contains(&seed))
            .map(|(round, ..)| *round)
            .collect()
    };
    let (first, second) = (rounds_of(1), rounds_of(4));
    assert!(
        (first.first() == Some(&2)) != (second.first() == Some(&2)),
        "one of them drops in at once, the other later: {schedule:?}"
    );
    assert!(
        !schedule.iter().any(|(_, stage, _)| *stage
            == Winners {
                round: 2,
                rounds: 2
            }),
        "the final of the winner bracket is not played"
    );
    assert_eq!(
        standings(&phase),
        [(1, None), (2, Some(4)), (4, Some(2)), (3, Some(3))],
        "1 comes back through the loser bracket and wins the grand final"
    );
}

/// In the final of the winner bracket, a coin flip sends one of the two into the loser bracket
/// and the other into the grand final, which then knocks out its loser, without a reset: both have
/// lost once.
#[test]
fn a_final_of_the_winner_bracket_lost_by_both_leads_to_a_grand_final_without_reset() {
    let mut phase = bracket(DoubleElimination::new().with_grand_final_reset(), 4);
    for (a, b) in [(1, 4), (2, 3)] {
        phase.report_match_result(open_match(&phase, a, b), MatchResult::AWins);
    }
    phase.create_new_matches();

    phase.report_match_result(open_match(&phase, 1, 2), MatchResult::DoubleForfeit);
    play_out(&mut phase, favourite);

    let grand_finals: Vec<_> = phase
        .data()
        .matches()
        .values()
        .filter(|r#match| {
            matches!(
                r#match.annotation::<DoubleEliminationRound>(),
                Some(GrandFinal | GrandFinalReset)
            )
        })
        .collect();
    assert_eq!(grand_finals.len(), 1, "no reset");
    assert_eq!(
        grand_finals[0].annotation::<Eliminates>(),
        Some(&Eliminates::Loser)
    );
    assert_eq!(in_loser_bracket(&phase).len(), 3);
    assert_eq!(
        standings(&phase),
        [(1, None), (2, Some(4)), (3, Some(3)), (4, Some(2))]
    );
}

/// Two who each lost a match of the winner bracket by a double forfeit and meet as the ones going
/// on later go on as if they forfeited that match too: every one of them plays in the loser
/// bracket, and the bracket plays out to one champion.
#[test]
fn those_going_on_later_from_two_double_forfeits_both_drop_in() {
    let mut phase = bracket(DoubleElimination::new(), 8);

    for (a, b) in [(1, 8), (4, 5)] {
        phase.report_match_result(open_match(&phase, a, b), MatchResult::DoubleForfeit);
    }
    play_out(&mut phase, favourite);

    let mut dropped = in_loser_bracket(&phase);
    dropped.retain(|seed| [1, 4, 5, 8].contains(seed));
    dropped.sort_unstable();
    assert_eq!(dropped, [1, 4, 5, 8]);
    let still_in = standings(&phase)
        .into_iter()
        .filter(|(_, out)| out.is_none())
        .count();
    assert_eq!(still_in, 1);
}

/// A grand final lost by both sides is not played again: the champion of the loser bracket, who
/// lost twice now, is out, and the champion of the winner bracket, who lost once, is the only one
/// left.
#[test]
fn a_grand_final_lost_by_both_sides_is_won_by_the_champion_of_the_winner_bracket() {
    let mut phase = bracket(DoubleElimination::new().with_grand_final_reset(), 4);
    let grand_final =
        |r#match: &Match| r#match.annotation::<DoubleEliminationRound>() == Some(&GrandFinal);
    while let Some(r#match) = phase
        .data()
        .matches()
        .values()
        .find(|m| !m.is_finished() && !grand_final(m))
    {
        let result =
            if seed_of(&phase, &r#match.team_a()[0]) < seed_of(&phase, &r#match.team_b()[0]) {
                MatchResult::AWins
            } else {
                MatchResult::BWins
            };
        phase.report_match_result(r#match.id(), result);
    }

    phase.report_match_result(open_match(&phase, 1, 2), MatchResult::DoubleForfeit);
    phase.create_new_matches();

    assert!(phase.data().matches().values().all(Match::is_finished));
    assert_eq!(
        standings(&phase),
        [(1, None), (2, Some(4)), (3, Some(3)), (4, Some(2))]
    );
}

/// The coin flip after a double forfeit comes from the seed of the division, so the same results
/// give the same bracket every time, as replaying the log of a competition does.
#[test]
fn the_coin_flip_of_a_double_forfeit_falls_the_same_every_time() {
    let played = || {
        let mut phase = bracket(DoubleElimination::new(), 8);
        for (a, b) in [(1, 8), (3, 6)] {
            phase.report_match_result(open_match(&phase, a, b), MatchResult::DoubleForfeit);
        }
        play_out(&mut phase, favourite);
        schedule(&phase)
    };

    assert_eq!(played(), played());
}

/// Reports the open match of each of `results`, a winner's seed and a loser's, as won by the
/// winner, whichever side either is on.
fn won(phase: &mut Division, results: &[(u32, u32)]) {
    for &(winner, loser) in results {
        let (id, result) = match open_match_of(phase, winner, loser) {
            (id, Team::A) => (id, MatchResult::AWins),
            (id, Team::B) => (id, MatchResult::BWins),
        };
        phase.report_match_result(id, result);
    }
    phase.create_new_matches();
}

/// The open match between the seeds `a` and `b`, whichever side either is on, and the side of `a`.
fn open_match_of(phase: &Division, a: u32, b: u32) -> (MatchId, Team) {
    phase
        .data()
        .matches()
        .values()
        .filter(|r#match| !r#match.is_finished())
        .find_map(|r#match| {
            let seeds = (
                seed_of(phase, &r#match.team_a()[0]),
                seed_of(phase, &r#match.team_b()[0]),
            );
            match seeds {
                _ if seeds == (a, b) => Some((r#match.id(), Team::A)),
                _ if seeds == (b, a) => Some((r#match.id(), Team::B)),
                _ => None,
            }
        })
        .unwrap()
}

/// A match of the loser bracket lost by both sides knocks out both, who have lost twice, and
/// whoever would have met them moves on without a match.
#[test]
fn a_double_forfeit_in_the_loser_bracket_knocks_out_both() {
    let mut phase = bracket(DoubleElimination::new(), 4);
    won(&mut phase, &[(1, 4), (2, 3)]);

    phase.report_match_result(open_match_of(&phase, 3, 4).0, MatchResult::DoubleForfeit);
    play_out(&mut phase, favourite);

    assert!(
        !schedule(&phase).iter().any(|(_, stage, _)| *stage
            == Losers {
                round: 2,
                rounds: 2
            }),
        "2 moves on from the final of the loser bracket without a match"
    );
    assert_eq!(
        standings(&phase),
        [(1, None), (2, Some(4)), (3, Some(2)), (3, Some(2))]
    );
}

/// The final of the loser bracket lost by both knocks out both, so the champion of the winner
/// bracket wins the grand final without a match, which is not played again.
#[test]
fn a_final_of_the_loser_bracket_lost_by_both_leaves_the_grand_final_to_the_winner_bracket() {
    let mut phase = bracket(DoubleElimination::new().with_grand_final_reset(), 4);
    won(&mut phase, &[(1, 4), (2, 3)]);
    won(&mut phase, &[(1, 2), (3, 4)]);

    phase.report_match_result(open_match_of(&phase, 2, 3).0, MatchResult::DoubleForfeit);
    phase.create_new_matches();

    assert!(phase.data().matches().values().all(Match::is_finished));
    assert!(
        !schedule(&phase)
            .iter()
            .any(|(_, stage, _)| matches!(stage, GrandFinal | GrandFinalReset))
    );
    assert_eq!(
        standings(&phase),
        [(1, None), (2, Some(3)), (2, Some(3)), (4, Some(2))]
    );
}

/// A grand final without a reset lost by both knocks out both in it, so that the further criteria
/// tell them apart, as after a draw: the champion of the winner bracket lost once fewer.
#[test]
fn a_grand_final_without_a_reset_lost_by_both_knocks_out_both() {
    let mut phase = bracket(DoubleElimination::new(), 4);
    won(&mut phase, &[(1, 4), (2, 3)]);
    won(&mut phase, &[(1, 2), (3, 4)]);
    won(&mut phase, &[(3, 2)]);

    phase.report_match_result(open_match_of(&phase, 1, 3).0, MatchResult::DoubleForfeit);
    phase.create_new_matches();

    assert_eq!(
        standings(&phase),
        [(1, Some(4)), (3, Some(3)), (2, Some(4)), (4, Some(2))]
    );
}

/// Of three entrants, the best has a bye in the first round: after a double forfeit of the other
/// two, the one dropping in later meets the best in the final of the winner bracket, who moves on
/// without a match, and the other meets the bye of the loser bracket, so the two play each other
/// in the final of the loser bracket.
#[test]
fn a_double_forfeit_among_byes_still_lets_both_play_on() {
    let mut phase = bracket(DoubleElimination::new(), 3);

    phase.report_match_result(open_match(&phase, 2, 3), MatchResult::DoubleForfeit);
    play_out(&mut phase, favourite);

    let played: Vec<_> = schedule(&phase)
        .into_iter()
        .map(|(round, stage, (a, b))| (round, stage, [a.min(b), a.max(b)]))
        .collect();
    assert_eq!(
        played,
        [
            (
                1,
                Winners {
                    round: 1,
                    rounds: 2
                },
                [2, 3]
            ),
            (
                3,
                Losers {
                    round: 2,
                    rounds: 2
                },
                [2, 3]
            ),
            (4, GrandFinal, [1, 2]),
        ]
    );
    assert_eq!(standings(&phase), [(1, None), (2, Some(4)), (3, Some(3))]);
}

/// Two who each lost a match of the first round by a double forfeit and go on later meet in the
/// final of the winner bracket: as if they forfeited it too, one drops into the loser bracket, the
/// other goes into the grand final, which then knocks out its loser.
#[test]
fn those_going_on_later_meeting_in_the_final_of_the_winner_bracket_both_play_on() {
    let mut phase = bracket(DoubleElimination::new().with_grand_final_reset(), 4);

    for (a, b) in [(1, 4), (2, 3)] {
        phase.report_match_result(open_match(&phase, a, b), MatchResult::DoubleForfeit);
    }
    play_out(&mut phase, favourite);

    let schedule = schedule(&phase);
    assert!(
        !schedule
            .iter()
            .any(|(_, stage, _)| matches!(stage, Winners { round: 2, .. } | GrandFinalReset)),
        "{schedule:?}"
    );
    let mut played_on: Vec<_> = schedule
        .iter()
        .filter(|(round, ..)| *round > 1)
        .flat_map(|(_, _, (a, b))| [*a, *b])
        .collect();
    played_on.sort_unstable();
    played_on.dedup();
    assert_eq!(played_on, [1, 2, 3, 4], "everyone plays on");
    let still_in = standings(&phase)
        .into_iter()
        .filter(|(_, out)| out.is_none())
        .count();
    assert_eq!(still_in, 1);
}

#[test]
fn the_matches_to_come_are_those_of_both_brackets() {
    let phase = bracket(DoubleElimination::new(), 4);

    assert_eq!(phase.data().matches().len(), 2);
    assert_eq!(phase.matches_to_come(), 4);
}

#[test]
fn a_reset_is_to_come_until_the_grand_final_makes_it_needless() {
    for (last_match, winner) in [
        (GrandFinal, favourite as fn(&Match, u32, u32) -> Team),
        (GrandFinalReset, underdog_wins_the_grand_final),
    ] {
        let mut phase = bracket(DoubleElimination::new().with_grand_final_reset(), 4);
        assert_eq!(phase.matches_to_come(), 5);
        play_out(&mut phase, winner);
        assert_eq!(schedule(&phase).last().unwrap().1, last_match);
        assert_eq!(phase.matches_to_come(), 0);
    }
}

/// Of two double forfeits in the first round, one side each goes on to the next match of the
/// winner bracket without playing it.
#[test]
fn a_match_those_going_on_later_do_not_play_is_not_to_come() {
    let mut phase = bracket(DoubleElimination::new(), 8);
    assert_eq!(phase.data().matches().len() + phase.matches_to_come(), 14);

    phase.report_match_result(open_match(&phase, 1, 8), MatchResult::DoubleForfeit);
    phase.create_new_matches();
    let expected = phase.data().matches().len() + phase.matches_to_come();
    assert_eq!(expected, 13, "the opponent moves on without a match");

    play_out(&mut phase, favourite);
    assert_eq!(phase.data().matches().len(), expected);
}
