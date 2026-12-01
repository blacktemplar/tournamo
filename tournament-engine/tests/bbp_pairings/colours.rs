//! The colours bbpPairings gave the pairs of a tournament, against those the colour allocation of
//! the Dutch system ([`colour_of`]) gives them from the pairing state before their round.

use std::num::NonZeroU32;

use tournament_engine::{
    plugins::phase_format::dutch::{Colour, Paired, colour_of},
    trf::{self, Absence, History},
};

use crate::{request::initial_colour, state::states_of};

/// Checks that each coloured game of `history` has the colours [`colour_of`] gives its players,
/// with the initial colour bbpPairings infers, and returns how many it checked.
///
/// # Panics
/// If a game has other colours, naming `name`, or if a player of `history` is not paired in a
/// round other than with the pairing-allocated bye: the pairing numbers are then the starting
/// numbers.
pub fn check_colours(name: &str, history: &History) -> usize {
    let initial = match initial_colour(history) {
        Some(trf::Colour::Black) => Colour::Black,
        _ => Colour::White,
    };
    let states = states_of(history);
    let mut checked = 0;
    for (round, (played, (state, numbers))) in (1..).zip(history.rounds.iter().zip(&states)) {
        assert!(
            played
                .unpaired
                .iter()
                .all(|unpaired| unpaired.absence == Absence::PairingAllocatedBye),
            "{name}: everyone paired in round {round}"
        );
        let paired = |entrant| {
            let number = history
                .players
                .iter()
                .find(|player| player.id == entrant)
                .expect("a player")
                .number;
            let (ranking, _) = numbers
                .iter()
                .find(|(_, of)| *of == number)
                .expect("a ranking of every player");
            Paired {
                state: state.player(*ranking).expect("a player of the division"),
                number: NonZeroU32::new(u32::from(number)).expect("numbered from 1"),
            }
        };
        for game in played.games.iter().filter(|game| game.coloured) {
            let (white, black) = (game.sides.a, game.sides.b);
            assert_eq!(
                colour_of(paired(white), paired(black), initial),
                Colour::White,
                "{name}, round {round}: {} against {}",
                paired(white).number,
                paired(black).number
            );
            checked += 1;
        }
    }
    checked
}
