use std::{hash::Hash, num::NonZeroU32};

use rand::rngs::StdRng;
use rand_seeder::Seeder;
use serde::{Deserialize, Serialize};

use super::{EntrantId, MatchId, RankingId};

/// The source of all randomness of a competition, or of one of its phases.
///
/// Every random stream is derived from a seed and some entropy, so replaying the same transitions
/// gives the same results.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Seed([u8; 12]);

impl Seed {
    pub const fn new(bytes: [u8; 12]) -> Self {
        Self(bytes)
    }

    /// The random stream of this seed mixed with `entropy`: different values give independent
    /// streams, the same value always gives the same one.
    pub(crate) fn rng(self, entropy: impl Hash) -> StdRng {
        Seeder::from((self.0, entropy)).into_rng()
    }
}

/// What the random streams of a competition are told apart by, see [`Seed::rng`].
// the discriminants are hashed, so reordering the variants changes every random stream
#[derive(Debug, PartialEq, Eq, Hash)]
pub(crate) enum Entropy {
    CompetitionStart,
    PhaseFormat,
    /// The draw dealing the field of a phase to its divisions.
    Draw,
    /// The seed of a division of a phase other than the first, with its index.
    Division(usize),
    /// The seeding ordering a division of a phase.
    Seeding,
    /// The teams formed from the field of a phase.
    Teams,
    /// A round of the format of a division, see [`DivisionData::rng_of_round`].
    ///
    /// [`DivisionData::rng_of_round`]: crate::DivisionData::rng_of_round
    PhaseFormatRound(NonZeroU32),
    /// The coin flip after a double forfeit of a match, see [`DivisionData::coin_flip`].
    ///
    /// [`DivisionData::coin_flip`]: crate::DivisionData::coin_flip
    DoubleForfeit(MatchId),
    /// The division an entrant joining late is drawn to, see [`Draw::late_division`].
    ///
    /// [`Draw::late_division`]: crate::plugins::draw::Draw::late_division
    LateDraw(EntrantId),
    /// The place in its division an entrant joining late is seeded at, see
    /// [`Seeding::late_position`].
    ///
    /// [`Seeding::late_position`]: crate::plugins::seeding::Seeding::late_position
    LateSeeding(EntrantId),
    /// The format of a division fitting in a ranking joining late, see
    /// [`DivisionData::rng_of_late`].
    ///
    /// [`DivisionData::rng_of_late`]: crate::DivisionData::rng_of_late
    LateEntrant(RankingId),
}
