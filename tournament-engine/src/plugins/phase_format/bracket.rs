use std::{mem, num::NonZeroU32};

use serde::{Deserialize, Serialize};
use vec1::vec1;

use crate::{
    entities::{
        Annotated, Bye, DivisionData, MatchId, MatchResult, NewMatch, RankingId, Team,
        details::Sides,
    },
    plugins::phase_format::Schedule,
    type_map::TypeMap,
};

/// The bracket of a knockout format: a fixed tree of pairings, in which the winner and the loser of
/// a pairing move on to given sides of later pairings. Built from the seeds when the phase starts.
///
/// A pairing is scheduled as a match as soon as both of its sides are taken, without waiting for
/// the rest of its round. A pairing with a bye on one side is decided without a match, for the
/// other side, which is scheduled a [`Bye`] if it is a ranking. What a pairing lost by both sides
/// ([`MatchResult::DoubleForfeit`]) does is the format's: both out, or both going on, one of them
/// as a [`Seat::Forfeited`] or into the next pairing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bracket {
    pairings: Vec<Pairing>,
    /// The pairings whose seats are both taken but which are not decided yet, i.e. those that
    /// [`Bracket::create_new_matches`] has to look at.
    in_play: Vec<PairingId>,
}

/// Identifies a pairing within its [`Bracket`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PairingId(usize);

/// A pairing of a [`Bracket`], as [`Bracket::pairings`] lists it.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct BracketPairing<'a> {
    pub id: PairingId,
    /// The round of the phase its match or bye is played in.
    pub round: NonZeroU32,
    pub sides: Sides<BracketSide>,
    /// What its match or bye is annotated with, e.g. its stage.
    pub annotations: &'a TypeMap,
    /// Its match, once scheduled. A pairing decided by a bye has none.
    pub r#match: Option<MatchId>,
    /// If set, its winner and its loser only move on if this side wins it, e.g. into a grand final
    /// reset.
    pub advances_only_if_won_by: Option<Team>,
    /// Whether nobody moves on from it, whoever wins it, e.g. from a grand final that is not played
    /// again since a double forfeit before it.
    pub decisive: bool,
    /// The number its match has once scheduled (see
    /// [`Match::number`](crate::entities::Match::number)), from the start; `None` if
    /// it is never a match, since a side of it can only be a bye. The pairings that can be matches
    /// are numbered by round, and within a round in the order they were added.
    pub number: Option<NonZeroU32>,
}

/// A side of a [`BracketPairing`]: who takes it, and where they come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct BracketSide {
    /// The pairing whose winner or loser takes the side, or `None` if the side was taken when the
    /// bracket was built.
    pub from: Option<Advance>,
    /// Who took it, or `None` while [`Self::from`] is not decided.
    pub seat: Option<Seat>,
    /// Whether only a bye can take it: a bye seated when the bracket was built, the loser of a
    /// pairing with such a side, or the winner of a pairing of two.
    pub bye: bool,
}

/// Who moves on from a pairing of a [`Bracket`] to a side of a later one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Advance {
    WinnerOf(PairingId),
    LoserOf(PairingId),
}

/// Who takes a seat of a pairing.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Source {
    Ranking(RankingId),
    /// Nobody, so whoever is paired with it advances without a match.
    Bye,
    WinnerOf(PairingId),
    LoserOf(PairingId),
}

/// Who takes a side of a pairing of a [`Bracket`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Seat {
    Ranking(RankingId),
    /// Nobody, so the other side moves on without a match.
    Bye,
    /// A ranking that lost a pairing before by a double forfeit and goes on as this pairing's
    /// loser without playing it, e.g. into the loser bracket of a double elimination; the other
    /// side moves on without a match.
    Forfeited(RankingId),
}

/// What a pairing of a [`Bracket`] lost by both sides ([`MatchResult::DoubleForfeit`]) does, as
/// its format decides when building the bracket.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) enum OnDoubleForfeit {
    /// Both are out: byes move on in place of its winner and its loser, so that whoever they meet
    /// moves on without a match. Nobody moves on from a pairing whose winner and loser only move
    /// on if one of its sides wins it.
    #[default]
    BothOut,
    /// A coin flip decides: one side moves on as its loser, the other as the loser of the pairing
    /// its winner moves on to, without playing it ([`Seat::Forfeited`]), e.g. both dropping into
    /// the loser bracket of a double elimination, one of them later.
    DropLater,
    /// A coin flip decides: one side moves on as its loser, the other as its winner, to the
    /// pairing it moves on to, which then moves nobody on and is annotated with the annotations
    /// given, e.g. a grand final knocking out its loser rather than played again.
    OnToDecider(TypeMap),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Slot {
    pairing: PairingId,
    side: Team,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Pairing {
    round: NonZeroU32,
    /// Copied onto the match or the bye once it is scheduled.
    annotations: TypeMap,
    /// `None` while the source of the seat is not decided yet.
    #[serde(with = "pair")]
    seats: Sides<Option<Seat>>,
    r#match: Option<MatchId>,
    winner_to: Option<Slot>,
    loser_to: Option<Slot>,
    /// If set, the winner and the loser only move on if this side wins.
    advances_only_if_won_by: Option<Team>,
    /// The number of its match, see [`BracketPairing::number`].
    number: Option<NonZeroU32>,
    #[serde(default)]
    on_double_forfeit: OnDoubleForfeit,
    /// Whether nobody moves on from it, as a double forfeit before it decided, see
    /// [`OnDoubleForfeit::OnToDecider`].
    #[serde(default)]
    decisive: bool,
}

/// A [`Bracket`] being built: its pairings are added, then [`BracketBuilder::build`] numbers them.
#[derive(Debug)]
pub(crate) struct BracketBuilder(Bracket);

/// A bracket without pairings.
impl Default for BracketBuilder {
    fn default() -> Self {
        Self(Bracket {
            pairings: Vec::new(),
            in_play: Vec::new(),
        })
    }
}

impl Bracket {
    /// The highest number of a pairing, see [`BracketPairing::number`]; `None` if no pairing can
    /// be a match.
    pub fn highest_number(&self) -> Option<NonZeroU32> {
        self.pairings
            .iter()
            .filter_map(|pairing| pairing.number)
            .max()
    }

    /// How many pairings can still become a match: not scheduled yet, and neither side taken, or
    /// only to be taken, by a bye or by a ranking not playing it.
    pub(crate) fn matches_to_come(&self) -> usize {
        self.pairings()
            .iter()
            .filter(|pairing| {
                pairing.r#match.is_none()
                    && !pairing
                        .sides
                        .into_iter()
                        .any(|side| side.bye || matches!(side.seat, Some(Seat::Forfeited(_))))
            })
            .count()
    }

    /// Its pairings, in the order the format added them, each after those its sides come from. The
    /// pairings of a round of a knockout are in bracket order: the winners of two neighbours meet
    /// in the same pairing of the next round.
    pub fn pairings(&self) -> Vec<BracketPairing<'_>> {
        let from = self.sources();
        let byes = self.byes(&from);
        self.pairings
            .iter()
            .enumerate()
            .map(|(id, pairing)| BracketPairing {
                id: PairingId(id),
                round: pairing.round,
                sides: Sides::from_fn(|side| BracketSide {
                    from: *from[id].of(side),
                    seat: *pairing.seats.of(side),
                    bye: *byes[id].of(side),
                }),
                annotations: &pairing.annotations,
                r#match: pairing.r#match,
                advances_only_if_won_by: pairing.advances_only_if_won_by,
                decisive: pairing.decisive,
                number: pairing.number,
            })
            .collect()
    }

    /// Where each side of each pairing comes from, by the position of the pairing: the pairing
    /// whose winner or loser takes it, if any.
    fn sources(&self) -> Vec<Sides<Option<Advance>>> {
        let mut from = vec![Sides::default(); self.pairings.len()];
        for (id, pairing) in self.pairings.iter().enumerate() {
            let advances = [
                (pairing.winner_to, Advance::WinnerOf(PairingId(id))),
                (pairing.loser_to, Advance::LoserOf(PairingId(id))),
            ];
            for (to, advance) in advances {
                if let Some(Slot { pairing, side }) = to {
                    *from[pairing.0].of_mut(side) = Some(advance);
                }
            }
        }
        from
    }

    /// Whether only a bye can take each side of each pairing, see [`BracketSide::bye`]. Byes are
    /// only seated when the bracket is built, so this follows from the tree; a pairing takes only
    /// the winners and losers of pairings added before it.
    fn byes(&self, from: &[Sides<Option<Advance>>]) -> Vec<Sides<bool>> {
        let mut byes: Vec<Sides<bool>> = Vec::with_capacity(self.pairings.len());
        for (pairing, from) in self.pairings.iter().zip(from) {
            let sides = Sides::from_fn(|side| match (*pairing.seats.of(side), *from.of(side)) {
                (Some(seat), _) => seat == Seat::Bye,
                (None, Some(Advance::LoserOf(before))) => byes[before.0].into_iter().any(|bye| bye),
                (None, Some(Advance::WinnerOf(before))) => {
                    byes[before.0].into_iter().all(|bye| bye)
                }
                (None, None) => false,
            });
            byes.push(sides);
        }
        byes
    }

    /// Decides every pairing in play whose match got a result, moves its winner and its loser on,
    /// and returns the matches and the byes of the pairings that got both of their seats taken by
    /// that, each ordered by round and then by the order their pairings were added in.
    pub(crate) fn create_new_matches(&mut self, phase_data: &DivisionData) -> Schedule {
        let mut new_matches = Vec::new();
        let mut new_byes = Vec::new();
        let mut to_check = mem::take(&mut self.in_play);
        while let Some(id) = to_check.pop() {
            let pairing = &mut self.pairings[id.0];
            let Sides {
                a: Some(a),
                b: Some(b),
            } = pairing.seats
            else {
                unreachable!("only pairings with both seats taken are in play")
            };
            let winner = match (a, b) {
                (Seat::Ranking(a), Seat::Ranking(b)) => {
                    let Some(match_id) = pairing.r#match else {
                        let number = pairing
                            .number
                            .expect("a pairing of two rankings can be a match");
                        let r#match = NewMatch::new(vec1![a], vec1![b], pairing.round)
                            .with_number(number)
                            .with_annotations(pairing.annotations.clone());
                        pairing.r#match = Some(r#match.id());
                        new_matches.push((id, r#match));
                        self.in_play.push(id);
                        continue;
                    };
                    let Some(result) = phase_data.matches()[&match_id].result() else {
                        self.in_play.push(id);
                        continue;
                    };
                    if result == MatchResult::DoubleForfeit {
                        self.forfeit(id, Sides::new(a, b), phase_data, &mut to_check);
                        continue;
                    }
                    result
                        .winner()
                        .expect("draws are rejected since knockouts do not allow them")
                }
                (Seat::Ranking(a), Seat::Bye | Seat::Forfeited(_)) => {
                    let bye =
                        Bye::new(a, pairing.round).with_annotations(pairing.annotations.clone());
                    new_byes.push((id, bye));
                    Team::A
                }
                (Seat::Bye | Seat::Forfeited(_), Seat::Ranking(b)) => {
                    let bye =
                        Bye::new(b, pairing.round).with_annotations(pairing.annotations.clone());
                    new_byes.push((id, bye));
                    Team::B
                }
                (Seat::Bye, Seat::Bye | Seat::Forfeited(_)) => Team::A,
                (Seat::Forfeited(_), Seat::Bye) => Team::B,
                // two lost before by double forfeits meet: as if they forfeited this one too
                (Seat::Forfeited(a), Seat::Forfeited(b)) => {
                    self.forfeit(id, Sides::new(a, b), phase_data, &mut to_check);
                    continue;
                }
            };
            self.decide(id, winner, &mut to_check);
        }
        new_matches.sort_by_key(|(id, r#match)| (r#match.round(), *id));
        new_byes.sort_by_key(|(id, bye)| (bye.round(), *id));
        Schedule {
            matches: new_matches
                .into_iter()
                .map(|(_, r#match)| r#match)
                .collect(),
            byes: new_byes.into_iter().map(|(_, bye)| bye).collect(),
        }
    }

    /// Moves the winner and the loser of `id`, which side `winner` won, on to their next pairings,
    /// and pushes those whose seats are both taken now to `to_check`.
    fn decide(&mut self, id: PairingId, winner: Team, to_check: &mut Vec<PairingId>) {
        let pairing = &self.pairings[id.0];
        if pairing.decisive
            || pairing
                .advances_only_if_won_by
                .is_some_and(|side| side != winner)
        {
            return;
        }
        let seats = pairing
            .seats
            .map(|seat| seat.expect("a decided pairing has both seats"));
        // a ranking lost before goes on as the loser, now with a ranking's seat
        let loser = match *seats.of(winner.opponent()) {
            Seat::Forfeited(ranking) => Seat::Ranking(ranking),
            seat => seat,
        };
        self.seat(id, [*seats.of(winner), loser], to_check);
    }

    /// Moves the rankings of `sides` on from `id`, which both lost, as its [`OnDoubleForfeit`]
    /// says, a coin flip of `phase_data` deciding between them where it takes one, and pushes the
    /// pairings whose seats are both taken now to `to_check`.
    fn forfeit(
        &mut self,
        id: PairingId,
        sides: Sides<RankingId>,
        phase_data: &DivisionData,
        to_check: &mut Vec<PairingId>,
    ) {
        let pairing = &self.pairings[id.0];
        let rule = pairing.on_double_forfeit.clone();
        let stays = pairing.decisive || pairing.advances_only_if_won_by.is_some();
        let (winner_to, round) = (pairing.winner_to, pairing.round);
        let flipped = || {
            let on = phase_data.coin_flip(sides, round);
            (*sides.of(on), *sides.of(on.opponent()))
        };
        match rule {
            OnDoubleForfeit::BothOut => {
                if !stays {
                    self.seat(id, [Seat::Bye, Seat::Bye], to_check);
                }
            }
            OnDoubleForfeit::DropLater => {
                let (later, now) = flipped();
                self.seat(id, [Seat::Forfeited(later), Seat::Ranking(now)], to_check);
            }
            OnDoubleForfeit::OnToDecider(annotations) => {
                let (on, now) = flipped();
                let to = winner_to
                    .expect("a pairing whose winner moves on to its decider")
                    .pairing;
                let decider = &mut self.pairings[to.0];
                decider.decisive = true;
                decider.annotations = annotations;
                self.seat(id, [Seat::Ranking(on), Seat::Ranking(now)], to_check);
            }
        }
    }

    /// Seats `winner` and `loser` of `id` in their next pairings, and pushes those whose seats are
    /// both taken now to `to_check`.
    fn seat(&mut self, id: PairingId, [winner, loser]: [Seat; 2], to_check: &mut Vec<PairingId>) {
        let pairing = &self.pairings[id.0];
        let moves = [(pairing.winner_to, winner), (pairing.loser_to, loser)];
        for (to, seat) in moves {
            let Some(Slot { pairing, side }) = to else {
                continue;
            };
            let next = &mut self.pairings[pairing.0];
            *next.seats.of_mut(side) = Some(seat);
            if next.seats.into_iter().all(|seat| seat.is_some()) {
                to_check.push(pairing);
            }
        }
    }
}

impl BracketBuilder {
    /// Adds a pairing to be played in phase round `round` between the two `sources`, as sides A
    /// and B. The match or the bye it schedules is annotated with `annotations`.
    ///
    /// A pairing can only take the winner and the loser of a pairing added before it, each at most
    /// once.
    pub(crate) fn add_pairing(
        &mut self,
        round: NonZeroU32,
        sources: [Source; 2],
        annotations: TypeMap,
    ) -> PairingId {
        let id = PairingId(self.0.pairings.len());
        let mut seats = Sides::default();
        for (side, source) in [Team::A, Team::B].into_iter().zip(sources) {
            let slot = Some(Slot { pairing: id, side });
            match source {
                Source::Ranking(ranking_id) => {
                    *seats.of_mut(side) = Some(Seat::Ranking(ranking_id))
                }
                Source::Bye => *seats.of_mut(side) = Some(Seat::Bye),
                Source::WinnerOf(from) => {
                    let winner_to = &mut self.0.pairings[from.0].winner_to;
                    debug_assert!(winner_to.is_none(), "a winner can only move on once");
                    *winner_to = slot;
                }
                Source::LoserOf(from) => {
                    let loser_to = &mut self.0.pairings[from.0].loser_to;
                    debug_assert!(loser_to.is_none(), "a loser can only move on once");
                    *loser_to = slot;
                }
            }
        }
        if seats.into_iter().all(|seat| seat.is_some()) {
            self.0.in_play.push(id);
        }
        self.0.pairings.push(Pairing {
            round,
            annotations,
            seats,
            r#match: None,
            winner_to: None,
            loser_to: None,
            advances_only_if_won_by: None,
            number: None,
            on_double_forfeit: OnDoubleForfeit::BothOut,
            decisive: false,
        });
        id
    }

    /// Lets a double forfeit of `pairing` do as `rule` says, rather than knock out both sides.
    pub(crate) fn on_double_forfeit(&mut self, pairing: PairingId, rule: OnDoubleForfeit) {
        self.0.pairings[pairing.0].on_double_forfeit = rule;
    }

    /// Lets the winner and the loser of `pairing` only move on if `side` wins it.
    pub(crate) fn advance_only_if_won_by(&mut self, pairing: PairingId, side: Team) {
        self.0.pairings[pairing.0].advances_only_if_won_by = Some(side);
    }

    /// Adds a knockout between the rankings of `phase_data`, as many rounds as it takes to leave
    /// one of them, round `r` played in phase round `phase_round(r)` and its matches annotated with
    /// `annotations(r, rounds)`.
    ///
    /// Returns the pairings of every round, each in bracket order, i.e. the winners of the pairings
    /// `2i` and `2i + 1` of a round meet in pairing `i` of the next. The first round pairs the best
    /// seed with the worst, the best two seeds can meet in the final at the earliest, and where the
    /// field is not a power of two the best seeds get the byes.
    pub(crate) fn add_knockout(
        &mut self,
        phase_data: &DivisionData,
        phase_round: impl Fn(u32) -> NonZeroU32,
        annotations: impl Fn(u32, u32) -> TypeMap,
    ) -> Vec<Vec<PairingId>> {
        let rounds = phase_data
            .rankings()
            .len()
            .next_power_of_two()
            .trailing_zeros();
        let mut seeds: Vec<_> = phase_data
            .rankings()
            .keys()
            .copied()
            .map(Source::Ranking)
            .collect();
        seeds.resize(1 << rounds, Source::Bye);
        let mut sources: Vec<_> = seeding_order(rounds)
            .into_iter()
            .map(|seed| seeds[seed])
            .collect();
        (1..=rounds)
            .map(|round| {
                let pairings: Vec<_> = sources
                    .as_chunks()
                    .0
                    .iter()
                    .map(|&sides| {
                        self.add_pairing(phase_round(round), sides, annotations(round, rounds))
                    })
                    .collect();
                sources = pairings.iter().copied().map(Source::WinnerOf).collect();
                pairings
            })
            .collect()
    }

    /// The bracket of the pairings added, each numbered, see [`BracketPairing::number`].
    pub(crate) fn build(self) -> Bracket {
        let mut bracket = self.0;
        let byes = bracket.byes(&bracket.sources());
        let mut matches: Vec<usize> = (0..bracket.pairings.len())
            .filter(|&id| !byes[id].into_iter().any(|bye| bye))
            .collect();
        // stable, so that the pairings of a round keep the order they were added in
        matches.sort_by_key(|&id| bracket.pairings[id].round);
        for (id, number) in matches.into_iter().zip(NonZeroU32::MIN..) {
            bracket.pairings[id].number = Some(number);
        }
        bracket
    }
}

/// Phase round number `round`, counted from 1.
///
/// # Panics
/// If `round` is 0.
pub(crate) fn phase_round(round: u32) -> NonZeroU32 {
    NonZeroU32::new(round).expect("rounds are counted from 1")
}

// The seats were saved as the array `[a, b]` before they were `Sides`, as saved brackets still
// hold them.
mod pair {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use crate::entities::details::Sides;

    pub(super) fn serialize<T: Serialize, S: Serializer>(
        sides: &Sides<T>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        [&sides.a, &sides.b].serialize(serializer)
    }

    pub(super) fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Sides<T>, D::Error> {
        let [a, b] = <[T; 2]>::deserialize(deserializer)?;
        Ok(Sides::new(a, b))
    }
}

/// The seeds of a full bracket of `2^rounds`, counted from 0, in the order they are placed into
/// its first round, two neighbours each forming a match. The best seed meets the worst, and the
/// best two seeds can meet in the final at the earliest.
pub(crate) fn seeding_order(rounds: u32) -> Vec<usize> {
    let mut order = vec![0];
    for _ in 0..rounds {
        let size = 2 * order.len();
        order = order
            .iter()
            .flat_map(|&seed| [seed, size - 1 - seed])
            .collect();
    }
    order
}

#[cfg(test)]
mod tests {
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;

    #[test]
    fn seeds_are_placed_so_that_the_best_ones_meet_last() {
        assert_eq!(seeding_order(0), [0]);
        assert_eq!(seeding_order(3), [0, 7, 3, 4, 1, 6, 2, 5]);
    }
}
