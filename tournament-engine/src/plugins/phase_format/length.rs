//! How long a phase takes, as its format says before the start.

#[cfg(doc)]
use super::PhaseFormat;

/// How many rounds and matches a division takes, see [`PhaseFormat::length`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Length {
    pub rounds: Extent,
    pub matches: Extent,
    /// Whether the format may find no pairing left before the last of the rounds it is set to
    /// play, and then ends early.
    pub may_end_early: bool,
}

impl Length {
    /// `rounds` rounds and `matches` matches, whatever the results.
    pub const fn exactly(rounds: usize, matches: usize) -> Self {
        Self {
            rounds: Extent::exactly(rounds),
            matches: Extent::exactly(matches),
            may_end_early: false,
        }
    }
}

/// A number that may depend on the results, e.g. the matches of a double elimination, whose grand
/// final is played again if the champion of the winner bracket loses it: from `min` to `max`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Extent {
    pub min: usize,
    pub max: usize,
}

impl Extent {
    /// `count`, whatever the results.
    pub const fn exactly(count: usize) -> Self {
        Self {
            min: count,
            max: count,
        }
    }
}

#[cfg(test)]
mod tests;
