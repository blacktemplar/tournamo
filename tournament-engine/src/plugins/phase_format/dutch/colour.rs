//! The colours of a pair once it is made (C.04.3, E), see [`colour_of`].

use std::{
    cmp::{Ordering, Reverse},
    num::NonZeroU32,
};

use super::{Colour, PlayerState, Strength};

/// A player of a pair, as the colour allocation sees them.
#[derive(Debug, Clone, Copy)]
pub struct Paired<'a> {
    pub state: &'a PlayerState,
    /// The pairing number among the players paired, from 1, in their initial order.
    pub number: NonZeroU32,
}

impl Paired<'_> {
    /// Whether this player ranks above `other`: a higher score, else a lower pairing number.
    fn ranks_above(self, other: Self) -> bool {
        (self.state.score(), Reverse(self.number)) > (other.state.score(), Reverse(other.number))
    }

    /// How strongly this player prefers a colour, as rule E.2 compares players asking for the same
    /// one: by strength, two absolute ones by the wider colour difference.
    fn claim(self) -> Option<(Strength, u32)> {
        self.state.colour_preference().map(|preference| {
            let width = match preference.strength {
                Strength::Absolute => self.state.colour_difference().unsigned_abs(),
                Strength::Strong | Strength::Mild => 0,
            };
            (preference.strength, width)
        })
    }
}

/// The colour `player` plays against `opponent` (C.04.3, E), where `initial` is the colour the top
/// player had in round 1. The first of these rules that decides:
///
/// 1. Both preferences are granted, or the only one.
/// 2. The stronger preference is granted; of two absolute ones, that of the wider colour
///    difference.
/// 3. The colours alternate from the most recent game in which they had different colours, the
///    games of each counted back from their last (C.04.2, D.5: games not played are left out).
/// 4. The preference of the player ranking higher is granted.
/// 5. The player ranking higher gets `initial` with an odd pairing number, else the other colour.
///
/// A player ranks higher by score, then by a lower pairing number. Rule 2 does not ask whether
/// absolute preferences are those of topscorers: players of the same absolute preference who are
/// not may not be paired at all (C.04.3, C.3).
///
/// `colour_of(opponent, player, initial)` is always the other colour.
pub fn colour_of(player: Paired<'_>, opponent: Paired<'_>, initial: Colour) -> Colour {
    let preference = player.state.colour_preference();
    let other = opponent.state.colour_preference();
    // E.1, and E.5 where neither has played, so that neither has a preference
    let wanted = match (preference, other) {
        (Some(preference), Some(other)) if preference.colour == other.colour => preference.colour,
        (Some(preference), _) => return preference.colour,
        (None, Some(other)) => return other.colour.opposite(),
        (None, None) => {
            let (higher, colour) = if player.ranks_above(opponent) {
                (player, initial)
            } else {
                (opponent, initial.opposite())
            };
            return if higher.number.get() % 2 == 1 {
                colour
            } else {
                colour.opposite()
            };
        }
    };
    // E.2
    match player.claim().cmp(&opponent.claim()) {
        Ordering::Greater => return wanted,
        Ordering::Less => return wanted.opposite(),
        Ordering::Equal => {}
    }
    // E.3
    fn last(state: &PlayerState) -> impl Iterator<Item = Colour> + '_ {
        state.games().iter().rev().map(|game| game.colour)
    }
    if let Some((_, colour)) = last(player.state)
        .zip(last(opponent.state))
        .find(|(mine, theirs)| mine != theirs)
    {
        return colour;
    }
    // E.4
    if player.ranks_above(opponent) {
        wanted
    } else {
        wanted.opposite()
    }
}

#[cfg(test)]
mod tests;
