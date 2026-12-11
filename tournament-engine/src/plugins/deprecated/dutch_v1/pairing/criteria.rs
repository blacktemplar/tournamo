//! The criteria of the Dutch system as weights of the edges of a matching, see [`Criteria`].

use std::{collections::HashMap, num::NonZeroU32, ops::Shl};

use super::super::{Colour, Float, PlayerState, Strength, matching::Weight};
use crate::{RankingId, Score};

/// A player to pair, with what the criteria read of them.
#[derive(Debug, Clone)]
pub(super) struct Player<'a> {
    pub ranking: RankingId,
    pub state: &'a PlayerState,
    /// The index among the players as given.
    pub index: usize,
    pub score: Score,
    preference: Option<Colour>,
    strength: Option<Strength>,
    /// The colour difference, without its sign.
    imbalance: u32,
    /// The colour of the last two games, if they had the same one.
    repeated: Option<Colour>,
    /// The number of games played.
    pub played: usize,
    /// The floats of the round before and of the one before that.
    floats: [Option<Float>; 2],
}

impl<'a> Player<'a> {
    pub fn new(
        ranking: RankingId,
        state: &'a PlayerState,
        index: usize,
        round: NonZeroU32,
        colours: bool,
    ) -> Self {
        // where colours do not count, no preference keeps two players apart
        let preference = state.colour_preference().filter(|_| colours);
        let last_two: Vec<Colour> = state
            .games()
            .iter()
            .rev()
            .take(2)
            .map(|game| game.colour)
            .collect();
        let float = |back: u32| {
            round
                .get()
                .checked_sub(back)
                .and_then(NonZeroU32::new)
                .and_then(|of| state.float_in(of))
        };
        Self {
            ranking,
            state,
            index,
            score: state.score(),
            preference: preference.map(|preference| preference.colour),
            strength: preference.map(|preference| preference.strength),
            imbalance: state.colour_difference().unsigned_abs(),
            repeated: match last_two[..] {
                [last, before] if last == before => Some(last),
                _ => None,
            },
            played: state.games().len(),
            floats: [float(1), float(2)],
        }
    }

    pub fn is_eligible_for_bye(&self) -> bool {
        self.state.is_eligible_for_bye()
    }

    fn is_absolute(&self) -> bool {
        self.strength == Some(Strength::Absolute)
    }

    fn is_strong(&self) -> bool {
        self.strength == Some(Strength::Strong)
    }

    /// Whether the player floated `way` in the round `back` rounds before this one.
    fn floated(&self, back: usize, way: Float) -> bool {
        self.floats[back - 1] == Some(way)
    }

    /// Whether the player and `other` may meet by the absolute criteria: not again, and not if
    /// both prefer the same colour absolutely, unless one of them is a topscorer.
    pub fn may_meet(&self, other: &Self, topscorers_above: Option<Score>) -> bool {
        !self.state.has_played(other.ranking)
            && !other.state.has_played(self.ranking)
            && (!self.is_absolute()
                || !other.is_absolute()
                || self.preference != other.preference
                || topscorers_above.is_some_and(|above| self.score > above || other.score > above))
    }
}

/// The criteria of the Dutch system for the players of a round, as weights of the edges between
/// them: an edge weighs more the better the pair meets each criterion, each outweighing all those
/// below it combined, in fields of bits laid out as bbpPairings lays them out (`dutch.cpp`,
/// `computeEdgeWeight`), the most significant first:
///
/// 1. Completion and the bye: 1, plus 1 for each player not a candidate for the bye (not eligible,
///    or of a score above that of the bye).
/// 2. The pairs of the current bracket, and their scores, by the score of the higher player: what
///    pairs the most players, the highest first.
/// 3. The same for the next bracket, so that the players moved down leave it pairable.
/// 4. The fewest games not played of the player with the bye, where the bye goes to the only
///    player left over by the top bracket (C9).
/// 5. Colours, where they count: the fewest pairs of players with the same absolute colour
///    difference, with the same absolute preference, with the same preference, with the same
///    strong preference.
/// 6. Floats: the fewest players floating down again, and up again, from the round before and the
///    one before that (C14 to C17); then their scores (C18 to C21).
/// 7. Room for the procedure choosing among pairings equal so far (the exchanges, the opponents of
///    each player), which it adds itself.
///
/// The criteria of a bracket (2, 5, 6) count only edges to a player of the current bracket, the
/// lower player of an edge being of the current bracket or of the next.
pub(super) struct Criteria {
    /// The number of rounds before the one paired.
    played_rounds: u32,
    topscorers_above: Option<Score>,
    /// Whether the criteria of colours count.
    colours: bool,
    /// The bits holding the number of a score group's players, at most.
    group_bits: u32,
    /// The bits holding a count of each score group, each in a field of its own.
    scores_bits: u32,
    /// Where each score group's field starts, the lowest score's at 0.
    shifts: HashMap<Score, u32>,
    /// The score of the player with the bye, zero with an even number of players.
    pub bye_score: Score,
    /// Whether the bye goes to the only player the top bracket leaves over (C9 applies).
    pub single_downfloater_bye: bool,
    /// The rank of each number of games played among the candidates for the bye, by the most
    /// games played first: what C9 minimises.
    pub unplayed_ranks: HashMap<usize, u64>,
}

/// The number of bits needed to write `value`.
pub(super) fn bits(value: usize) -> u32 {
    usize::BITS - value.leading_zeros()
}

/// `1 << shift`, as a weight.
fn one_at<W: Wide>(shift: u32) -> W {
    W::from(1) << shift
}

/// What the criteria compute their weights in: an unsigned integer of a fixed width.
pub(super) trait Wide: Weight + From<u64> + Shl<u32, Output = Self> {}

impl<T: Weight + From<u64> + Shl<u32, Output = Self>> Wide for T {}

impl Criteria {
    /// The criteria for `players`, those to pair, ordered by score, the highest first, in a round
    /// after `played_rounds` rounds, with those of colours if `colours`.
    pub fn new(
        players: &[Player<'_>],
        played_rounds: u32,
        topscorers_above: Option<Score>,
        colours: bool,
    ) -> Self {
        let mut shifts = HashMap::new();
        let mut scores_bits = 0;
        let mut largest = 0;
        // from the lowest score up
        for group in players.chunk_by(|a, b| a.score == b.score).rev() {
            shifts.insert(group[0].score, scores_bits);
            scores_bits += bits(group.len());
            largest = largest.max(group.len());
        }
        Self {
            played_rounds,
            topscorers_above,
            colours,
            group_bits: bits(largest),
            scores_bits,
            shifts,
            bye_score: Score::ZERO,
            single_downfloater_bye: false,
            unplayed_ranks: HashMap::new(),
        }
    }

    pub fn topscorers_above(&self) -> Option<Score> {
        self.topscorers_above
    }

    pub fn group_bits(&self) -> u32 {
        self.group_bits
    }

    pub fn scores_bits(&self) -> u32 {
        self.scores_bits
    }

    /// Where the field of the score group of `score` starts.
    pub fn shift(&self, score: Score) -> u32 {
        self.shifts[&score]
    }

    /// The number of bits of an edge's weight, at most.
    pub fn bits(&self) -> u32 {
        let (group, scores) = (self.group_bits, self.scores_bits);
        let rounds_back = self.played_rounds.min(2);
        2 + 2 * (group + scores)
            + 2 * group
            + if self.colours { 4 * group } else { 0 }
            + rounds_back * 2 * group
            + rounds_back * 2 * scores
            + 3 * group
            + 1
    }

    /// Whether `player` may get the bye by its score.
    fn is_bye_candidate(&self, player: &Player<'_>) -> bool {
        player.is_eligible_for_bye() && player.score <= self.bye_score
    }

    /// The weight of the edge between `higher` and `lower`, the latter ordered after the former,
    /// of the current bracket if `in_current` and of the next one if `in_next`; zero if they may
    /// not meet.
    pub fn weight<W: Wide>(
        &self,
        higher: &Player<'_>,
        lower: &Player<'_>,
        in_current: bool,
        in_next: bool,
    ) -> W {
        if !higher.may_meet(lower, self.topscorers_above) {
            return W::ZERO;
        }
        let (group, scores) = (self.group_bits, self.scores_bits);
        let flag = |condition: bool| W::from(u64::from(condition));
        let at_score = |condition: bool, score: Score| {
            if condition {
                one_at(self.shift(score))
            } else {
                W::ZERO
            }
        };

        // completion and the bye
        let mut weight = W::from(
            1 + u64::from(!self.is_bye_candidate(higher))
                + u64::from(!self.is_bye_candidate(lower)),
        );

        // the pairs and the scores of the current bracket, then of the next one
        weight = (weight << group) + flag(in_current);
        weight = (weight << scores) + at_score(in_current, higher.score);
        weight = (weight << group) + flag(in_next);
        weight = (weight << scores) + at_score(in_next, higher.score);

        // C9: the games not played of the player with the bye
        weight = weight << (2 * group);
        if self.single_downfloater_bye {
            for player in [higher, lower] {
                if player.score == self.bye_score {
                    weight = weight + W::from(self.unplayed_ranks[&player.played]);
                }
            }
        }

        if self.colours {
            // colours, as bbpPairings words them (`insertColorBits`)
            let same = lower.preference == higher.preference;
            let absolute_imbalance = |player: &Player<'_>| player.imbalance > 1;
            let colours = [
                !absolute_imbalance(lower) || !absolute_imbalance(higher) || !same,
                !lower.is_absolute()
                    || !higher.is_absolute()
                    || !same
                    || if lower.imbalance == higher.imbalance {
                        lower.repeated.is_none() || lower.repeated != higher.repeated
                    } else {
                        let narrower = if lower.imbalance > higher.imbalance {
                            higher
                        } else {
                            lower
                        };
                        narrower.repeated != lower.preference.map(Colour::opposite)
                    },
                !same || lower.preference.is_none() || higher.preference.is_none(),
                (!lower.is_strong() && !lower.is_absolute())
                    || (!higher.is_strong() && !higher.is_absolute())
                    || (lower.is_absolute() && higher.is_absolute())
                    || !same,
            ];
            for colour in colours {
                weight = (weight << group) + flag(in_current && colour);
            }
        }

        // floats: how many players float again, then their scores
        let rounds_back = (self.played_rounds.min(2)) as usize;
        let above = higher.score > lower.score;
        for back in 1..=rounds_back {
            weight = weight << group;
            if in_current {
                weight = weight
                    + flag(lower.floated(back, Float::Down))
                    + flag(!above && higher.floated(back, Float::Down));
            }
            weight =
                (weight << group) + flag(in_current && !(above && lower.floated(back, Float::Up)));
        }
        for back in 1..=rounds_back {
            weight = weight << scores;
            if in_current {
                weight = weight
                    + at_score(lower.floated(back, Float::Down), lower.score)
                    + at_score(higher.floated(back, Float::Down), higher.score);
            }
            weight = (weight << scores)
                + at_score(
                    in_current && !(lower.floated(back, Float::Up) && above),
                    higher.score,
                );
        }

        // room for the procedure
        weight << (3 * group + 1)
    }
}
