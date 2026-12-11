//! The colours bbpPairings gave the pairs of a tournament, against those the colour allocation of
//! the Dutch system ([`colour_of`]) gives them from the pairing state before their round.

use std::num::NonZeroU32;

use tournament_engine::{
    EntrantId,
    plugins::phase_format::dutch::{Colour, Paired, colour_of},
    trf::{self, Absence, History},
};

use crate::{request::initial_colour, state::states_of};

/// Checks that each coloured game of `history` has the colours [`colour_of`] gives its players,
/// with the initial colour bbpPairings infers and the pairing numbers it gives, and returns how
/// many it checked.
///
/// # Panics
/// If a game has other colours, naming `name`.
pub fn check_colours(name: &str, history: &History) -> usize {
    let initial = match initial_colour(history) {
        Some(trf::Colour::Black) => Colour::Black,
        _ => Colour::White,
    };
    let states = states_of(history);
    let mut checked = 0;
    for (round, (played, (state, numbers))) in (1..).zip(history.rounds.iter().zip(&states)) {
        let pairing_numbers = pairing_numbers(history, round);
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
            let (_, pairing_number) = pairing_numbers
                .iter()
                .find(|(player, _)| *player == entrant)
                .expect("a pairing number of every player paired");
            Paired {
                state: state.player(*ranking).expect("a player of the division"),
                number: *pairing_number,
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

/// The pairing number of each player of round `round` of `history` (from 1), as bbpPairings
/// numbers them: by starting number, a player absent from the round only if they took part in a
/// pairing before, with a game or the pairing-allocated bye.
fn pairing_numbers(history: &History, round: usize) -> Vec<(EntrantId, NonZeroU32)> {
    let before = &history.rounds[..round - 1];
    let took_part = |player: EntrantId| {
        before.iter().any(|played| {
            played
                .games
                .iter()
                .any(|game| game.sides.a == player || game.sides.b == player)
                || played.unpaired.iter().any(|unpaired| {
                    unpaired.player == player && unpaired.absence == Absence::PairingAllocatedBye
                })
        })
    };
    let absent = |player: EntrantId| {
        history.rounds[round - 1].unpaired.iter().any(|unpaired| {
            unpaired.player == player && unpaired.absence != Absence::PairingAllocatedBye
        })
    };
    let mut players: Vec<_> = history.players.iter().collect();
    players.sort_by_key(|player| player.number);
    players
        .into_iter()
        .map(|player| player.id)
        .filter(|&player| !absent(player) || took_part(player))
        .zip(NonZeroU32::MIN..)
        .collect()
}
