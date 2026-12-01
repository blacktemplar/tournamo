use Colour::{Black, White};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::Score;

/// A player of no points who played `colours`, in this order.
fn played(colours: &[Colour]) -> PlayerState {
    PlayerState::with_colours(Score::ZERO, colours)
}

/// A player of `points` who played `colours`, in this order.
fn scored(points: f64, colours: &[Colour]) -> PlayerState {
    PlayerState::with_colours(Score::new(points), colours)
}

fn number(number: u32) -> NonZeroU32 {
    NonZeroU32::new(number).unwrap()
}

/// The colour of `player` of pairing number `mine` against `opponent` of `theirs`, the top player
/// having had white in round 1; checked to be the other colour than that of `opponent`.
fn colour(player: &PlayerState, mine: u32, opponent: &PlayerState, theirs: u32) -> Colour {
    let player = Paired {
        state: player,
        number: number(mine),
    };
    let opponent = Paired {
        state: opponent,
        number: number(theirs),
    };
    let colour = colour_of(player, opponent, White);
    assert_eq!(colour_of(opponent, player, White), colour.opposite());
    colour
}

#[test]
fn both_preferences_are_granted() {
    // white strongly against black strongly, and absolutely against strongly
    assert_eq!(colour(&played(&[Black]), 1, &played(&[White]), 2), White);
    assert_eq!(
        colour(&played(&[White, Black, Black]), 2, &played(&[White]), 1),
        White
    );
}

#[test]
fn the_only_preference_is_granted() {
    assert_eq!(colour(&played(&[]), 1, &played(&[Black]), 2), Black);
    assert_eq!(colour(&played(&[White, White]), 2, &played(&[]), 1), Black);
}

#[test]
fn the_stronger_preference_is_granted() {
    // strong (one more black) over mild (the other colour than last)
    assert_eq!(
        colour(&played(&[Black]), 2, &played(&[White, Black]), 1),
        White
    );
    // absolute (two of a colour last) over strong
    assert_eq!(
        colour(&played(&[Black]), 1, &played(&[White, Black, Black]), 2),
        Black
    );
    // absolute (two more of a colour) over strong
    assert_eq!(
        colour(
            &played(&[White]),
            1,
            &played(&[White, Black, White, White]),
            2
        ),
        White
    );
}

#[test]
fn of_two_absolute_preferences_that_of_the_wider_colour_difference_is_granted() {
    // two more white against two of white last, one more white
    let wider = scored(3.0, &[White, White, Black, White]);
    let narrower = scored(3.0, &[Black, White, White]);
    assert_eq!(colour(&wider, 2, &narrower, 1), Black);
    // three more white against two more
    let wider = scored(3.0, &[White, White, White]);
    let narrower = scored(3.0, &[White, Black, White, White]);
    assert_eq!(colour(&wider, 2, &narrower, 1), Black);
}

#[test]
fn the_colours_alternate_from_the_last_game_they_differ_in() {
    // both prefer white mildly; counted back from the last game, the third differs
    let player = played(&[White, Black, White, Black]);
    let opponent = played(&[Black, White, White, Black]);
    // the player gets the colour the opponent had then, though ranking lower
    assert_eq!(colour(&player, 2, &opponent, 1), White);
    // aligned at the last game, however many games each played
    let player = played(&[Black, Black, White, White, White, Black]);
    assert_eq!(colour(&player, 2, &opponent, 1), Black);
}

#[test]
fn the_preference_of_the_player_ranking_higher_is_granted() {
    // the same colours every game: no game in which they differ
    let player = played(&[Black, White, White, Black]);
    let opponent = played(&[Black, White, White, Black]);
    assert_eq!(colour(&player, 1, &opponent, 2), White);
    assert_eq!(colour(&player, 2, &opponent, 1), Black);
    // one ran out of games first
    let player = played(&[White, Black]);
    assert_eq!(colour(&player, 1, &opponent, 2), White);
    // the higher score ranks higher, whatever the pairing numbers
    let player = scored(2.5, &[Black, White, White, Black]);
    assert_eq!(colour(&player, 2, &opponent, 1), White);
}

#[test]
fn without_games_the_player_ranking_higher_gets_the_initial_colour_with_an_odd_number() {
    assert_eq!(colour(&played(&[]), 1, &played(&[]), 2), White);
    assert_eq!(colour(&played(&[]), 3, &played(&[]), 7), White);
    assert_eq!(colour(&played(&[]), 2, &played(&[]), 1), Black);
    assert_eq!(colour(&played(&[]), 4, &played(&[]), 5), Black);
    // the higher score ranks higher
    assert_eq!(colour(&scored(1.0, &[]), 4, &played(&[]), 1), Black);
    assert_eq!(colour(&scored(1.0, &[]), 5, &played(&[]), 2), White);
    // black as the initial colour
    let player = played(&[]);
    let paired = |pairing_number: u32| Paired {
        state: &player,
        number: number(pairing_number),
    };
    assert_eq!(colour_of(paired(1), paired(2), Black), Black);
    assert_eq!(colour_of(paired(2), paired(3), Black), White);
}

#[test]
fn the_colours_of_a_pair_are_the_same_whichever_player_is_asked_about() {
    // every history of up to four games, the scores and pairing numbers ranking either way
    let histories: Vec<Vec<Colour>> = (0..=4u32)
        .flat_map(|games| {
            (0..1u32 << games).map(move |bits| {
                (0..games)
                    .map(|game| {
                        if (bits >> game) & 1 == 1 {
                            White
                        } else {
                            Black
                        }
                    })
                    .collect()
            })
        })
        .collect();
    for a in &histories {
        for b in &histories {
            for (points, numbers) in [(0.0, (1, 2)), (0.0, (4, 3)), (1.0, (2, 1))] {
                // checks both ways
                colour(&scored(points, a), numbers.0, &played(b), numbers.1);
            }
        }
    }
}
