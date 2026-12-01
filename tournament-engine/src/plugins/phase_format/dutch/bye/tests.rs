use rand::{RngExt, SeedableRng, rngs::StdRng};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::EntrantId;

/// The players to pair in a round, in the order of their pairing numbers.
struct Field {
    players: Vec<(RankingId, PlayerState)>,
}

impl Field {
    /// Players of `scores`, in this order, without games, eligible for the bye.
    fn of(scores: &[f64]) -> Self {
        let players = (0..)
            .zip(scores)
            .map(|(index, &score)| {
                let ranking = RankingId::derive(&[EntrantId::new(uuid::Uuid::from_u128(index))]);
                (ranking, PlayerState::of_score(Score::new(score)))
            })
            .collect();
        Self { players }
    }

    /// The players `u` and `v` having played each other.
    fn played(mut self, u: usize, v: usize) -> Self {
        let (ranking_u, ranking_v) = (self.players[u].0, self.players[v].0);
        let player_u = self.players[u].1.clone().having_played(ranking_v);
        let player_v = self.players[v].1.clone().having_played(ranking_u);
        self.players[u].1 = player_u;
        self.players[v].1 = player_v;
        self
    }

    /// The player `u` not eligible for the bye.
    fn not_eligible(mut self, u: usize) -> Self {
        self.players[u].1 = self.players[u].1.clone().not_eligible_for_bye();
        self
    }

    fn pairing(&self) -> Option<Pairing> {
        let players: Vec<_> = self
            .players
            .iter()
            .map(|(ranking, state)| (*ranking, state))
            .collect();
        pair(&players)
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
}

#[test]
fn the_bye_goes_to_the_lowest_score() {
    assert_eq!(Field::of(&[2.0, 1.0, 1.0, 0.0, 1.0]).bye(), Some(3));
}

#[test]
fn of_the_lowest_score_the_lowest_ranked_gets_the_bye() {
    assert_eq!(
        Field::of(&[1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0]).bye(),
        Some(4)
    );
    // as in the first round
    assert_eq!(Field::of(&[0.0; 5]).bye(), Some(4));
}

#[test]
fn a_player_after_a_point_without_playing_gets_no_bye() {
    let field = Field::of(&[1.0, 1.0, 0.0, 0.0, 0.0]);
    assert_eq!(field.not_eligible(4).bye(), Some(3));
    let field = Field::of(&[1.0, 1.0, 0.0, 0.0, 0.0]);
    let all_but_the_top = (1..5).fold(field, Field::not_eligible);
    assert_eq!(all_but_the_top.bye(), Some(0));
}

#[test]
fn the_bye_goes_to_a_higher_score_where_the_others_could_not_be_paired_otherwise() {
    // the player of the lowest score is all 3 has left to play
    let field = Field::of(&[2.0, 2.0, 1.0, 2.0, 0.0])
        .played(3, 0)
        .played(3, 1)
        .played(3, 2);
    let pairing = field.pairing().unwrap();
    assert_eq!(pairing.bye, Some(2));
    assert_eq!(pairing.pairs, vec![(0, 1), (3, 4)]);
}

#[test]
fn nobody_meets_an_opponent_again() {
    let field = Field::of(&[0.0; 4]).played(0, 1).played(2, 3).played(0, 2);
    assert_eq!(field.pairing().unwrap().pairs, vec![(0, 3), (1, 2)]);
}

#[test]
fn without_a_pairing_leaving_out_one_eligible_player_there_is_none() {
    let field = Field::of(&[0.0; 3]).played(0, 1);
    assert_eq!(field.bye(), Some(1));
    assert_eq!(field.not_eligible(0).not_eligible(1).pairing(), None);
    let field = Field::of(&[0.0; 4]).played(0, 1).played(0, 2).played(0, 3);
    assert_eq!(field.pairing(), None);
}

/// Whether the players `free` can be paired, nobody meeting an opponent again.
fn pairable(field: &Field, free: &mut [bool]) -> bool {
    let Some(u) = free.iter().position(|&free| free) else {
        return true;
    };
    free[u] = false;
    let (ranking, state) = &field.players[u];
    let pairable = (u + 1..free.len()).any(|v| {
        if !free[v] || state.has_played(field.players[v].0) {
            return false;
        }
        debug_assert!(!field.players[v].1.has_played(*ranking));
        free[v] = false;
        let pairable = pairable(field, free);
        free[v] = true;
        pairable
    });
    free[u] = true;
    pairable
}

/// The bye of `field` by trying the candidates in turn, `Err` without a pairing.
fn brute_force(field: &Field) -> Result<Option<usize>, Incomplete> {
    let len = field.players.len();
    if len.is_multiple_of(2) {
        return if pairable(field, &mut vec![true; len]) {
            Ok(None)
        } else {
            Err(Incomplete)
        };
    }
    let mut candidates: Vec<usize> = (0..len)
        .filter(|&u| field.players[u].1.is_eligible_for_bye())
        .collect();
    candidates.sort_by_key(|&u| (field.players[u].1.score(), std::cmp::Reverse(u)));
    candidates
        .into_iter()
        .find(|&u| {
            let mut free = vec![true; len];
            free[u] = false;
            pairable(field, &mut free)
        })
        .map(Some)
        .ok_or(Incomplete)
}

#[test]
fn the_bye_is_the_one_trying_every_candidate_finds() {
    let mut rng = StdRng::seed_from_u64(122);
    let mut byes = 0;
    for _ in 0..2000 {
        let len = rng.random_range(0..10);
        let scores: Vec<f64> = (0..len)
            .map(|_| f64::from(rng.random_range(0..4u8)) / 2.0)
            .collect();
        let mut field = Field::of(&scores);
        let density = rng.random_range(0.0..0.8);
        for u in 0..len {
            for v in u + 1..len {
                if rng.random_bool(density) {
                    field = field.played(u, v);
                }
            }
            if rng.random_bool(0.2) {
                field = field.not_eligible(u);
            }
        }
        let expected = brute_force(&field);
        let pairing = field.pairing();
        assert_eq!(
            pairing
                .as_ref()
                .map(|pairing| pairing.bye)
                .ok_or(Incomplete),
            expected
        );
        let Some(pairing) = pairing else { continue };
        byes += usize::from(pairing.bye.is_some());
        let mut paired: Vec<usize> = pairing
            .pairs
            .iter()
            .flat_map(|&(u, v)| {
                assert!(u < v && !field.players[u].1.has_played(field.players[v].0));
                [u, v]
            })
            .chain(pairing.bye)
            .collect();
        paired.sort_unstable();
        assert_eq!(paired, (0..len).collect::<Vec<_>>());
    }
    assert!(byes > 500, "{byes}");
}
