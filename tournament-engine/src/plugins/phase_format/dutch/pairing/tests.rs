use rand::{RngExt, SeedableRng, rngs::StdRng};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    EntrantId,
    plugins::phase_format::dutch::{
        Colour::{self, Black as B, White as W},
        Float,
    },
};

/// The ranking of the player `index`.
fn ranking(index: usize) -> RankingId {
    RankingId::derive(&[EntrantId::new(uuid::Uuid::from_u128(index as u128 + 1))])
}

/// The players to pair in a round, in the order of their pairing numbers, each named by their
/// index.
struct Field {
    players: Vec<(RankingId, PlayerState)>,
    round: u32,
    topscorers_above: Option<Score>,
    colours: bool,
}

impl Field {
    /// Players of `scores`, in this order, without games, eligible for the bye, to pair in round 1.
    fn of(scores: &[f64]) -> Self {
        let players = scores
            .iter()
            .enumerate()
            .map(|(index, &score)| (ranking(index), PlayerState::of_score(Score::new(score))))
            .collect();
        Self {
            players,
            round: 1,
            topscorers_above: None,
            colours: true,
        }
    }

    /// The field, to pair in `round`.
    fn in_round(mut self, round: u32) -> Self {
        self.round = round;
        self
    }

    /// The field in the last round, in which the players of more than `score` are topscorers.
    fn last_round(mut self, score: f64) -> Self {
        self.topscorers_above = Some(Score::new(score));
        self
    }

    /// The field paired without regard to colours.
    fn without_colours(mut self) -> Self {
        self.colours = false;
        self
    }

    fn change(mut self, u: usize, change: impl FnOnce(PlayerState) -> PlayerState) -> Self {
        let state = std::mem::replace(&mut self.players[u].1, PlayerState::of_score(Score::ZERO));
        self.players[u].1 = change(state);
        self
    }

    /// The players `white` and `black` having played each other with these colours.
    fn game(self, white: usize, black: usize) -> Self {
        self.change(white, |state| state.having_played(ranking(black), W))
            .change(black, |state| state.having_played(ranking(white), B))
    }

    /// The player `u` having played games of `colours` against someone not in the field, from
    /// round 1, and nothing else.
    fn colours(self, u: usize, colours: &[Colour]) -> Self {
        self.change(u, |state| PlayerState::with_colours(state.score(), colours))
    }

    /// The player `u` having floated `way` in `round`.
    fn floated(self, u: usize, round: u32, way: Float) -> Self {
        let round = NonZeroU32::new(round).unwrap();
        self.change(u, |state| state.having_floated(round, way))
    }

    /// The player `u` not eligible for the bye.
    fn not_eligible(self, u: usize) -> Self {
        self.change(u, PlayerState::not_eligible_for_bye)
    }

    fn pairing(&self) -> Option<Pairing> {
        let players: Vec<_> = self
            .players
            .iter()
            .map(|(ranking, state)| (*ranking, state))
            .collect();
        pair(
            &players,
            Round {
                number: NonZeroU32::new(self.round).unwrap(),
                topscorers_above: self.topscorers_above,
                colours: self.colours,
            },
        )
    }

    fn pairs(&self) -> Vec<(usize, usize)> {
        self.pairing().expect("a pairing").pairs
    }

    fn bye(&self) -> Option<usize> {
        self.pairing().expect("a pairing").bye
    }
}

#[test]
fn an_even_number_of_players_is_paired_without_a_bye() {
    let pairing = Field::of(&[1.0, 1.0, 0.0, 0.0]).pairing().unwrap();
    assert_eq!(pairing.pairs.len(), 2);
    assert_eq!(pairing.bye, None);
    assert_eq!(Field::of(&[]).pairing().unwrap().pairs, []);
}

/// The top board first: by the higher score, then by the sum of both, then by pairing number.
#[test]
fn the_pairs_are_in_the_order_of_the_boards() {
    let field = Field::of(&[0.0, 0.0, 1.0, 1.0, 2.0, 1.0, 2.0, 2.0]);
    assert_eq!(field.pairs(), [(4, 6), (2, 7), (3, 5), (0, 1)]);
}

#[test]
fn a_score_group_pairs_its_top_half_against_its_bottom_half() {
    assert_eq!(
        Field::of(&[0.0; 8]).pairs(),
        [(0, 4), (1, 5), (2, 6), (3, 7)]
    );
    let field = Field::of(&[1.0, 0.0, 1.0, 0.0, 1.0, 1.0]).in_round(2);
    assert_eq!(field.pairs(), [(0, 4), (2, 5), (1, 3)]);
}

// the absolute criteria

#[test]
fn nobody_meets_an_opponent_again() {
    let field = Field::of(&[1.0; 4]).in_round(2).game(0, 2);
    assert_eq!(field.pairs(), [(0, 3), (1, 2)]);
}

#[test]
fn players_of_the_same_absolute_colour_preference_do_not_meet() {
    // 0 and 1 had white twice: both must have black, so each floats down
    let field = Field::of(&[2.0, 2.0, 0.0, 0.0])
        .in_round(3)
        .colours(0, &[W, W])
        .colours(1, &[W, W]);
    assert_eq!(field.pairs(), [(0, 2), (1, 3)]);
}

#[test]
fn topscorers_of_the_same_absolute_colour_preference_meet_in_the_last_round() {
    let field = Field::of(&[2.0, 2.0, 0.0, 0.0])
        .in_round(3)
        .colours(0, &[W, W])
        .colours(1, &[W, W]);
    assert_eq!(field.last_round(1.0).pairs(), [(0, 1), (2, 3)]);
    // nobody above 2.0 is a topscorer
    let field = Field::of(&[2.0, 2.0, 0.0, 0.0])
        .in_round(3)
        .colours(0, &[W, W])
        .colours(1, &[W, W]);
    assert_eq!(field.last_round(2.0).pairs(), [(0, 2), (1, 3)]);
}

#[test]
fn without_colours_players_of_the_same_absolute_colour_preference_meet() {
    let field = Field::of(&[2.0, 2.0, 0.0, 0.0])
        .in_round(3)
        .colours(0, &[W, W])
        .colours(1, &[W, W]);
    assert_eq!(field.without_colours().pairs(), [(0, 1), (2, 3)]);
}

#[test]
fn without_a_pairing_leaving_out_at_most_one_eligible_player_there_is_none() {
    let field = Field::of(&[0.0; 3]).in_round(2).game(0, 1);
    assert_eq!(field.bye(), Some(1));
    assert_eq!(field.not_eligible(0).not_eligible(1).pairing(), None);
    let field = Field::of(&[0.0; 4]).game(0, 1).game(0, 2).game(3, 0);
    assert_eq!(field.pairing(), None);
}

// the bye

#[test]
fn the_bye_goes_to_the_lowest_score() {
    assert_eq!(Field::of(&[2.0, 1.0, 1.0, 0.0, 1.0]).bye(), Some(3));
    // as in the first round, the lowest ranked
    assert_eq!(Field::of(&[0.0; 5]).bye(), Some(4));
}

#[test]
fn a_player_after_a_point_without_playing_gets_no_bye() {
    let field = Field::of(&[1.0, 1.0, 0.0, 0.0, 0.0]).in_round(2);
    assert_eq!(field.not_eligible(4).bye(), Some(3));
    let field = Field::of(&[1.0, 1.0, 0.0, 0.0, 0.0]).in_round(2);
    let all_but_the_top = (1..5).fold(field, Field::not_eligible);
    assert_eq!(all_but_the_top.bye(), Some(0));
}

/// The completion of the round comes before the score of the bye.
#[test]
fn the_bye_goes_to_a_higher_score_where_the_others_could_not_be_paired_otherwise() {
    // the player of the lowest score is all 3 has left to play
    let field = Field::of(&[2.0, 2.0, 1.0, 2.0, 0.0])
        .in_round(4)
        .game(3, 0)
        .game(1, 3)
        .game(3, 2);
    let pairing = field.pairing().unwrap();
    assert_eq!(pairing.bye, Some(2));
    assert_eq!(pairing.pairs, [(0, 1), (3, 4)]);
}

/// The score of the bye comes before the pairs of a higher bracket (bbpPairings' test
/// `dutch_2025_C5`).
#[test]
fn the_bye_goes_to_the_lowest_score_whatever_it_costs_the_brackets_above() {
    // pairing numbers 1, 2, 3, 5 and 6 of a round 3 that number 4 is absent from
    let absent = |colour| move |state: PlayerState| state.having_played(ranking(100), colour);
    let field = Field::of(&[2.0, 1.0, 2.0, 1.0, 0.0])
        .in_round(3)
        .change(0, absent(W))
        .game(3, 1)
        .game(2, 4)
        .game(1, 0)
        .change(2, absent(B))
        .game(4, 3);
    // 0 and 2 could meet, but the rest could then only be paired leaving out 1 or 3
    let pairing = field.pairing().unwrap();
    assert_eq!(pairing.bye, Some(4));
    assert_eq!(pairing.pairs, [(0, 3), (1, 2)]);
}

/// C9 comes before the pairing numbers (bbpPairings' test `dutch_2025_C9`).
#[test]
fn of_the_lowest_score_the_bye_goes_to_a_player_with_the_fewest_games_not_played() {
    // 4 did not play round 1
    let field = Field::of(&[1.0, 1.0, 0.0, 0.0, 0.0])
        .in_round(2)
        .game(0, 2)
        .game(3, 1);
    let pairing = field.pairing().unwrap();
    assert_eq!(pairing.bye, Some(3));
    assert_eq!(pairing.pairs, [(0, 1), (2, 4)]);
}

// the quality criteria

/// The colour preferences come before the order of the pairs.
#[test]
fn as_many_players_as_possible_get_their_colour() {
    let field = Field::of(&[1.0; 4])
        .in_round(2)
        .colours(0, &[W])
        .colours(1, &[B])
        .colours(2, &[W])
        .colours(3, &[B]);
    assert_eq!(field.pairs(), [(0, 3), (1, 2)]);
}

/// The strong colour preferences come before the order of the pairs.
#[test]
fn strong_colour_preferences_are_granted_before_mild_ones() {
    // 0 and 2 prefer black strongly, 1 mildly, and 3 prefers white mildly: one pair shares a
    // preference, better not two strong ones
    let field = Field::of(&[1.0; 4])
        .in_round(4)
        .colours(0, &[W, B, W])
        .colours(1, &[B, W])
        .colours(2, &[W, B, W])
        .colours(3, &[W, B]);
    assert_eq!(field.pairs(), [(0, 3), (1, 2)]);
}

/// Not floating down twice in a row comes before the order of the pairs.
#[test]
fn nobody_floats_down_again_where_another_can() {
    // the last of the group of 1.0 would float down, as they did in round 2
    let field = Field::of(&[1.0, 1.0, 1.0, 0.0]).in_round(3);
    assert_eq!(field.pairs(), [(0, 1), (2, 3)]);
    let field = field.floated(2, 2, Float::Down);
    assert_eq!(field.pairs(), [(0, 2), (1, 3)]);
}

/// Not floating up twice in a row comes before the order of the pairs.
#[test]
fn nobody_floats_up_again_where_another_can() {
    // the player moved down meets the highest of the group below, who floated up in round 2
    let field = Field::of(&[2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0]).in_round(3);
    assert_eq!(field.pairs()[0], (0, 1));
    let field = field.floated(1, 2, Float::Up);
    assert_eq!(field.pairs()[0], (0, 2));
}

/// The colour preferences come before the floats.
#[test]
fn colours_come_before_floats() {
    // 2 floated down in round 2 and has played 1: 2 meets 0, who prefers white, and 1 floats
    let field = Field::of(&[1.0, 1.0, 1.0, 0.0])
        .in_round(3)
        .colours(0, &[B])
        .game(2, 1)
        .floated(2, 2, Float::Down);
    assert_eq!(field.pairs(), [(0, 2), (1, 3)]);
    // unless 0 prefers black as 2 does: then 2 floats again
    let field = Field::of(&[1.0, 1.0, 1.0, 0.0])
        .in_round(3)
        .colours(0, &[W])
        .game(2, 1)
        .floated(2, 2, Float::Down);
    assert_eq!(field.pairs(), [(0, 1), (2, 3)]);
    // unless colours do not count: then 2 does not float again
    assert_eq!(field.without_colours().pairs(), [(0, 2), (1, 3)]);
}

/// Whether the players `free` can be paired by the absolute criteria.
fn pairable(field: &Field, free: &mut [bool]) -> bool {
    let Some(u) = free.iter().position(|&free| free) else {
        return true;
    };
    free[u] = false;
    let player = |u: usize| {
        let (ranking, state) = &field.players[u];
        Player::new(
            *ranking,
            state,
            u,
            NonZeroU32::new(field.round).unwrap(),
            field.colours,
        )
    };
    let pairable = (u + 1..free.len()).any(|v| {
        if !free[v] || !player(u).may_meet(&player(v), field.topscorers_above) {
            return false;
        }
        free[v] = false;
        let pairable = pairable(field, free);
        free[v] = true;
        pairable
    });
    free[u] = true;
    pairable
}

/// The score of the bye of `field` by trying every candidate, `Err` without a pairing.
fn bye_score(field: &Field) -> Result<Option<Score>, ()> {
    let len = field.players.len();
    if len.is_multiple_of(2) {
        return if pairable(field, &mut vec![true; len]) {
            Ok(None)
        } else {
            Err(())
        };
    }
    let mut candidates: Vec<usize> = (0..len)
        .filter(|&u| field.players[u].1.is_eligible_for_bye())
        .collect();
    candidates.sort_by_key(|&u| field.players[u].1.score());
    candidates
        .into_iter()
        .find(|&u| {
            let mut free = vec![true; len];
            free[u] = false;
            pairable(field, &mut free)
        })
        .map(|u| Some(field.players[u].1.score()))
        .ok_or(())
}

#[test]
fn pairs_whenever_the_absolute_criteria_allow_with_the_bye_to_the_lowest_score() {
    let mut rng = StdRng::seed_from_u64(124);
    let mut byes = 0;
    for _ in 0..1000 {
        let len = rng.random_range(0..10);
        let scores: Vec<f64> = (0..len)
            .map(|_| f64::from(rng.random_range(0..4u8)) / 2.0)
            .collect();
        let mut field = Field::of(&scores).in_round(rng.random_range(1..5));
        let density = rng.random_range(0.0..0.6);
        for u in 0..len {
            for v in u + 1..len {
                if rng.random_bool(density) {
                    field = if rng.random_bool(0.5) {
                        field.game(u, v)
                    } else {
                        field.game(v, u)
                    };
                }
            }
            if rng.random_bool(0.2) {
                field = field.not_eligible(u);
            }
        }
        if rng.random_bool(0.3) {
            field = field.last_round(1.0);
        }
        let expected = bye_score(&field);
        let pairing = field.pairing();
        assert_eq!(
            pairing
                .as_ref()
                .map(|pairing| pairing.bye.map(|bye| field.players[bye].1.score()))
                .ok_or(()),
            expected
        );
        let Some(pairing) = pairing else { continue };
        byes += usize::from(pairing.bye.is_some());
        let mut paired: Vec<usize> = pairing
            .pairs
            .iter()
            .flat_map(|&(u, v)| [u, v])
            .chain(pairing.bye)
            .collect();
        paired.sort_unstable();
        assert_eq!(paired, (0..len).collect::<Vec<_>>());
    }
    assert!(byes > 200, "{byes}");
}
