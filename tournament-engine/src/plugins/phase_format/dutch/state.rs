//! What the Dutch rules need to know about each player before a round, worked out from what the
//! division holds whenever a round is paired, see [`PairingState`].

use std::{cmp::Ordering, num::NonZeroU32};

use crate::{
    AbsenceKind, ByeKind, DivisionView, Match, RankingId, ResultOfTeam, Score, Team,
    map::Map,
    plugins::metrics_calculator::{PointsByRound, PointsCalculator},
};

/// The colour a player plays a game with: side A of a match plays white.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Colour {
    White,
    Black,
}

impl Colour {
    /// The colour of `team`.
    pub fn of(team: Team) -> Self {
        match team {
            Team::A => Self::White,
            Team::B => Self::Black,
        }
    }

    /// The other colour.
    pub fn opposite(self) -> Self {
        match self {
            Self::White => Self::Black,
            Self::Black => Self::White,
        }
    }
}

/// How strongly a player prefers a colour (C.04.3, A.6), the weakest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Strength {
    /// The colour difference is 0: the other colour than in the last game.
    Mild,
    /// The colour difference is 1 or -1: the colour played less.
    Strong,
    /// The colour difference is beyond 1 or -1, or the last two games were of the same colour.
    Absolute,
}

/// The colour a player should get next, and how strongly (C.04.3, A.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ColourPreference {
    pub colour: Colour,
    pub strength: Strength,
}

impl ColourPreference {
    /// The preference of a player who played `colours`, in the order of the games; `None` without
    /// a game.
    ///
    /// A colour difference beyond 1 or -1 asks for the colour played less, else two games of the
    /// same colour last for the other one, as bbpPairings decides where the two disagree (`B B B W
    /// W` prefers black).
    fn of(colours: impl IntoIterator<Item = Colour>) -> Option<Self> {
        let mut difference = 0i32;
        let mut last = None;
        let mut repeated = false;
        for colour in colours {
            difference += match colour {
                Colour::White => 1,
                Colour::Black => -1,
            };
            repeated = last == Some(colour);
            last = Some(colour);
        }
        let other = last?.opposite();
        let played_less = if difference > 0 {
            Colour::Black
        } else {
            Colour::White
        };
        let (colour, strength) = if difference.abs() > 1 {
            (played_less, Strength::Absolute)
        } else if repeated {
            (other, Strength::Absolute)
        } else if difference != 0 {
            (played_less, Strength::Strong)
        } else {
            (other, Strength::Mild)
        };
        Some(Self { colour, strength })
    }
}

/// Which way a player floated in a round (C.04.3, A.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Float {
    /// Played an opponent of a lower score before the round, or did not play but gained more
    /// points than a loss gives.
    Down,
    /// Played an opponent of a higher score before the round.
    Up,
}

/// A game a player played, not one decided by a forfeit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Game {
    pub round: NonZeroU32,
    /// The first ranking of the other side, the only one in a match of single players.
    pub opponent: RankingId,
    pub colour: Colour,
}

/// What the Dutch rules need to know about a player before a round, see [`PairingState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerState {
    score: Score,
    games: Vec<Game>,
    // the float of each round before, from round 1
    floats: Vec<Option<Float>>,
    eligible_for_bye: bool,
}

impl PlayerState {
    /// The points before the round.
    pub fn score(&self) -> Score {
        self.score
    }

    /// The games played before the round, in the order they were played.
    pub fn games(&self) -> &[Game] {
        &self.games
    }

    /// The opponents of the games played, whom the player must not meet again; not those of a
    /// forfeit.
    pub fn opponents(&self) -> impl Iterator<Item = RankingId> + '_ {
        self.games.iter().map(|game| game.opponent)
    }

    /// Whether the player played `other`.
    pub fn has_played(&self, other: RankingId) -> bool {
        self.opponents().any(|opponent| opponent == other)
    }

    /// The games played with white minus those played with black.
    pub fn colour_difference(&self) -> i32 {
        self.games
            .iter()
            .map(|game| match game.colour {
                Colour::White => 1,
                Colour::Black => -1,
            })
            .sum()
    }

    /// The colour the player should get, `None` before a game was played (C.04.3, A.6).
    pub fn colour_preference(&self) -> Option<ColourPreference> {
        ColourPreference::of(self.games.iter().map(|game| game.colour))
    }

    /// Which way the player floated in `round`, an earlier one: down or up in a game against an
    /// opponent of another score before it, down in a round not played that gained more points
    /// than a loss gives, else `None`, as for a round not reached yet.
    pub fn float_in(&self, round: NonZeroU32) -> Option<Float> {
        self.floats.get(round.get() as usize - 1).copied().flatten()
    }

    /// Whether the player may get the pairing-allocated bye: not after one, nor after a point
    /// without playing, by a forfeit win or a full-point bye (FIDE's basic rules of Swiss systems,
    /// C.04.1).
    pub fn is_eligible_for_bye(&self) -> bool {
        self.eligible_for_bye
    }
}

#[cfg(test)]
impl PlayerState {
    /// A player of `score` before the round who played games of `colours`, in this order, from
    /// round 1, against the same opponent.
    pub(super) fn with_colours(score: Score, colours: &[Colour]) -> Self {
        let opponent = RankingId::derive(&[crate::EntrantId::new(uuid::Uuid::nil())]);
        Self {
            score,
            games: (1..)
                .zip(colours)
                .map(|(round, &colour)| Game {
                    round: NonZeroU32::new(round).expect("from 1"),
                    opponent,
                    colour,
                })
                .collect(),
            floats: Vec::new(),
            eligible_for_bye: true,
        }
    }

    /// A player of `score` before the round, without a game, eligible for the bye.
    pub(super) fn of_score(score: Score) -> Self {
        Self::with_colours(score, &[])
    }

    /// This player, having played `opponent` with `colour` in the round after their last game.
    pub(super) fn having_played(mut self, opponent: RankingId, colour: Colour) -> Self {
        let round = u32::try_from(self.games.len() + 1).expect("few games");
        self.games.push(Game {
            round: NonZeroU32::new(round).expect("from 1"),
            opponent,
            colour,
        });
        self
    }

    /// This player, having floated `way` in `round`.
    pub(super) fn having_floated(mut self, round: NonZeroU32, way: Float) -> Self {
        let index = round.get() as usize - 1;
        if self.floats.len() <= index {
            self.floats.resize(index + 1, None);
        }
        self.floats[index] = Some(way);
        self
    }

    /// This player, not eligible for the bye: having had it, or a point without playing.
    pub(super) fn not_eligible_for_bye(mut self) -> Self {
        self.eligible_for_bye = false;
        self
    }
}

/// What the Dutch rules need to know about every ranking of a division before a round: its score,
/// its games with their colours and opponents, its floats and whether it may get the bye. Nothing
/// of it is stored: it is worked out from the matches and byes each time a round is paired, in
/// `O(matches + byes)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingState {
    round: NonZeroU32,
    players: Map<RankingId, PlayerState>,
}

impl PairingState {
    /// The state of every ranking of the division `view` before `round`, from the finished matches
    /// and reached byes of the rounds before it. A loss gives the points of a loss of the
    /// division's [`PointsCalculator`], none without one.
    ///
    /// # Panics
    /// If the division does not calculate the [`PointsByRound`].
    pub fn of(view: &DivisionView<'_>, round: NonZeroU32) -> Self {
        let data = view.data();
        let loss = view
            .calculator::<PointsCalculator>()
            .map_or(Score::ZERO, PointsCalculator::points_for_loss);
        let points = |ranking: &RankingId| -> &PointsByRound {
            data.rankings()[ranking]
                .metric()
                .expect("the division calculates the points by round")
        };
        let mut players: Map<RankingId, PlayerState> = data
            .rankings()
            .keys()
            .map(|ranking| {
                let player = PlayerState {
                    score: points(ranking).before(round),
                    games: Vec::new(),
                    floats: Vec::new(),
                    eligible_for_bye: true,
                };
                (*ranking, player)
            })
            .collect();

        let mut matches: Vec<&Match> = data
            .matches()
            .values()
            .filter(|r#match| r#match.round() < round && r#match.is_finished())
            .collect();
        matches.sort_by_key(|r#match| (r#match.round(), r#match.number()));
        for r#match in matches {
            for team in [Team::A, Team::B] {
                let opponent = *r#match.rankings_of(team.opponent()).first();
                for ranking in r#match.rankings_of(team) {
                    let player = &mut players[ranking];
                    if r#match.was_played() {
                        player.games.push(Game {
                            round: r#match.round(),
                            opponent,
                            colour: Colour::of(team),
                        });
                    } else if r#match.result_of_team(team) == Some(ResultOfTeam::Win) {
                        player.eligible_for_bye = false;
                    }
                }
            }
        }
        for bye in data
            .byes()
            .values()
            .filter(|bye| bye.round() < round && bye.is_reached())
        {
            if matches!(
                bye.kind(),
                ByeKind::Allocated | ByeKind::Absence(AbsenceKind::FullPointBye)
            ) {
                players[&bye.ranking()].eligible_for_bye = false;
            }
        }

        let floats: Vec<Vec<Option<Float>>> = players
            .iter()
            .map(|(ranking, player)| {
                (1..round.get())
                    .map(|of| {
                        let of = NonZeroU32::new(of).expect("rounds count from 1");
                        match player.games.iter().find(|game| game.round == of) {
                            Some(game) => {
                                let opponent = points(&game.opponent).before(of);
                                match points(ranking).before(of).cmp(&opponent) {
                                    Ordering::Greater => Some(Float::Down),
                                    Ordering::Less => Some(Float::Up),
                                    Ordering::Equal => None,
                                }
                            }
                            None => points(ranking)
                                .of(of)
                                .is_some_and(|gained| gained > loss)
                                .then_some(Float::Down),
                        }
                    })
                    .collect()
            })
            .collect();
        for (player, floats) in players.values_mut().zip(floats) {
            player.floats = floats;
        }
        Self { round, players }
    }

    /// The round the state is of, which is paired next.
    pub fn round(&self) -> NonZeroU32 {
        self.round
    }

    /// The state of `ranking`, if it is one of the division.
    pub fn player(&self, ranking: RankingId) -> Option<&PlayerState> {
        self.players.get(&ranking)
    }

    /// Every ranking with its state, in the order of the division's rankings.
    pub fn players(&self) -> impl Iterator<Item = (RankingId, &PlayerState)> {
        self.players
            .iter()
            .map(|(ranking, player)| (*ranking, player))
    }
}

#[cfg(test)]
mod tests;
