//! The mapping layer: what a [`TrfFile`] says was played, in the engine's types.

use std::collections::{HashMap, HashSet};

use thiserror::Error;
use uuid::{Uuid, uuid};

use super::file::{Colour, Line, PointKind, ResultCode, RoundsCode, TrfFile, TrfPlayer, TrfRound};
use crate::{Decision, EntrantId, MatchResult, ResultOfTeam, ResultReason, Score, Sides, Team};

/// The reason of the [`Decision`] of a game played but not rated (`W`, `D` and `L`).
pub const NOT_RATED: ResultReason = ResultReason::new("not_rated");

const NAMESPACE_TRF: Uuid = uuid!("8c1f5e2a-6b3d-4f7e-9a20-3d5c8e1b7f64");

/// The id [`History::from_trf`] gives the player of starting number `number`.
pub fn entrant_id(number: u16) -> EntrantId {
    EntrantId::new(Uuid::new_v5(&NAMESPACE_TRF, &number.to_be_bytes()))
}

/// What was played in a tournament of games between two players, such as one of chess: who
/// played, and in each round who played whom with which colours and how each game ended, and who
/// was not paired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History {
    /// The players, in the order of their starting numbers.
    pub players: Vec<Player>,
    /// The rounds, from the first. Each player plays a game in a round or is not paired in it.
    pub rounds: Vec<Round>,
    /// The points each kind of result gives.
    pub scoring: Scoring,
    /// How many rounds the tournament has, if known.
    pub total_rounds: Option<u32>,
    /// The colour of the top player in the first round, if given (`XXC white1` or `black1`).
    pub first_colour: Option<Colour>,
}

/// A player and their starting number, which orders the players for pairing and names them in a
/// TRF file. Starting numbers need not follow each other: there may be gaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Player {
    pub id: EntrantId,
    pub number: u16,
}

/// A round: its games, in the order of the starting number of their first player, and the players
/// not paired, in the order of their starting numbers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Round {
    pub games: Vec<Game>,
    pub unpaired: Vec<Unpaired>,
}

/// A game between two players. Side A plays white and side B black if `coloured`; else, as a game
/// forfeited before the colours were drawn may be, side A is the player of the lower starting
/// number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    pub sides: Sides<EntrantId>,
    pub coloured: bool,
    /// How the game ended, `None` while it is not.
    pub outcome: Option<Outcome>,
}

/// How a game ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// A result for side A: won or lost when played (no reason), by forfeit
    /// ([`ResultReason::FORFEIT`]), or in a game not rated ([`NOT_RATED`]).
    Decided(Decision),
    /// Both players lost by forfeit.
    DoubleForfeit,
}

/// A player not paired in a round, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unpaired {
    pub player: EntrantId,
    pub absence: Absence,
}

/// Why a player was not paired in a round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Absence {
    /// The player was left over when pairing an odd number of players (`U`).
    PairingAllocatedBye,
    /// A bye asked for, worth the points of a win (`F`).
    FullPointBye,
    /// A bye asked for, worth the points of a draw (`H`).
    HalfPointBye,
    /// A bye asked for, worth the points of a zero-point bye (`Z`).
    ZeroPointBye,
    /// The player was absent: a blank round, worth the points of a zero-point bye.
    NotPaired,
}

/// The points of each kind of result: by default 1, ½ and 0, and 1 for a pairing-allocated bye.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scoring {
    /// A win, also by forfeit, and a full-point bye.
    pub win: Score,
    /// A draw, and a half-point bye.
    pub draw: Score,
    /// A game lost when played.
    pub loss: Score,
    /// A game lost by forfeit.
    pub forfeit_loss: Score,
    /// A zero-point bye, and a round not paired.
    pub zero_point_bye: Score,
    /// A pairing-allocated bye.
    pub pairing_allocated_bye: Score,
}

impl Default for Scoring {
    fn default() -> Self {
        Self {
            win: Score::ONE,
            draw: Score::new(0.5),
            loss: Score::ZERO,
            forfeit_loss: Score::ZERO,
            zero_point_bye: Score::ZERO,
            pairing_allocated_bye: Score::ONE,
        }
    }
}

impl Scoring {
    fn of(&self, kind: PointKind) -> Score {
        match kind {
            PointKind::Win => self.win,
            PointKind::Draw => self.draw,
            PointKind::Loss => self.loss,
            PointKind::ZeroPointBye => self.zero_point_bye,
            PointKind::ForfeitLoss => self.forfeit_loss,
            PointKind::PairingAllocatedBye => self.pairing_allocated_bye,
        }
    }

    /// The scoring of the point lines of `file`, read in order, as bbpPairings reads them: the
    /// points of a win are those of a pairing-allocated bye unless given for it.
    fn of_file(file: &TrfFile) -> Result<Self, MappingError> {
        let mut scoring = Self::default();
        let mut bye_given = false;
        let mut set = |scoring: &mut Self, kind, points| match kind {
            PointKind::Win => {
                scoring.win = points;
                if !bye_given {
                    scoring.pairing_allocated_bye = points;
                }
            }
            PointKind::Draw => scoring.draw = points,
            PointKind::Loss => scoring.loss = points,
            PointKind::ZeroPointBye => scoring.zero_point_bye = points,
            PointKind::ForfeitLoss => scoring.forfeit_loss = points,
            PointKind::PairingAllocatedBye => {
                scoring.pairing_allocated_bye = points;
                bye_given = true;
            }
        };
        for line in &file.lines {
            match line {
                Line::PointValue { kind, points } => set(&mut scoring, *kind, *points),
                Line::PointSystem(entries) => {
                    for &(kind, points) in entries {
                        match kind {
                            'W' => set(&mut scoring, PointKind::Win, points),
                            'D' => set(&mut scoring, PointKind::Draw, points),
                            'L' => set(&mut scoring, PointKind::Loss, points),
                            'Z' | 'A' => {
                                set(&mut scoring, PointKind::ZeroPointBye, points);
                                set(&mut scoring, PointKind::ForfeitLoss, points);
                            }
                            'P' => set(&mut scoring, PointKind::PairingAllocatedBye, points),
                            _ => return Err(MappingError::UnknownPointKind(kind)),
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(scoring)
    }

    /// The lines `BBW` to `BBU` of what differs from the default.
    fn lines(&self) -> impl Iterator<Item = Line> {
        let default = Self::default();
        [
            PointKind::Win,
            PointKind::Draw,
            PointKind::Loss,
            PointKind::ZeroPointBye,
            PointKind::ForfeitLoss,
            PointKind::PairingAllocatedBye,
        ]
        .into_iter()
        .filter(move |&kind| match kind {
            PointKind::PairingAllocatedBye => self.pairing_allocated_bye != self.win,
            kind => self.of(kind) != default.of(kind),
        })
        .map(|kind| Line::PointValue {
            kind,
            points: self.of(kind),
        })
    }
}

/// Something a file says that does not agree with what it was read into.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Warning {
    #[error("player {number} has {stored} points, their results give {calculated}")]
    PointsDiffer {
        number: u16,
        stored: Score,
        calculated: Score,
    },
}

/// Why a [`TrfFile`] cannot be read into a [`History`], or a history cannot be written as one.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MappingError {
    #[error("starting number {0} is given twice")]
    DuplicateNumber(u16),
    #[error("0 is no starting number")]
    ZeroNumber,
    #[error("round {round}: player {number} plays against themselves")]
    PlaysThemselves { round: u32, number: u16 },
    #[error("round {round}: player {number} plays against {opponent}, who is no player")]
    UnknownOpponent {
        round: u32,
        number: u16,
        opponent: u16,
    },
    #[error(
        "round {round}: what player {number} played against {opponent} does not agree with what \
         {opponent} played"
    )]
    Contradiction {
        round: u32,
        number: u16,
        opponent: u16,
    },
    #[error("round {round}: player {number} has the bye `{code}` but an opponent")]
    ByeWithOpponent { round: u32, number: u16, code: char },
    #[error("round {round}: player {number} has the result `{code}` but no opponent")]
    ResultWithoutOpponent { round: u32, number: u16, code: char },
    #[error("round {round}: player {number} has a colour but no opponent")]
    ColourWithoutOpponent { round: u32, number: u16 },
    #[error("{played} rounds are listed of a tournament of {total}")]
    MoreRoundsThanTotal { played: u32, total: u32 },
    #[error("`{0}` is no kind of result of a point system")]
    UnknownPointKind(char),
    #[error("{0:?} is no player")]
    UnknownPlayer(EntrantId),
    #[error("round {round}: player {number} is paired twice")]
    PairedTwice { round: u32, number: u16 },
    #[error("round {round}: TRF has no code for the decision {decision:?}")]
    NoCode { round: u32, decision: Decision },
    #[error("player {0} is in the file but not in the history")]
    NotInHistory(u16),
    #[error("player {0} is in the history but not in the file")]
    NotInFile(u16),
}

impl History {
    /// What `file` says was played, and where the points it states differ from those its results
    /// give. A player of starting number `n` gets the id [`entrant_id(n)`](entrant_id).
    ///
    /// # Errors
    /// If two player lines have the same starting number, the entries of the two players of a game
    /// do not agree (each names the other, one plays white and the other black or neither has a
    /// colour, and their results fit), an entry without an opponent has a colour or a result that
    /// is no bye, an entry with one has a bye, or more rounds are listed than the tournament has.
    pub fn from_trf(file: &TrfFile) -> Result<(Self, Vec<Warning>), MappingError> {
        let mut lines: Vec<&TrfPlayer> = file.players().collect();
        lines.sort_by_key(|player| player.number);
        if lines.first().is_some_and(|player| player.number == 0) {
            return Err(MappingError::ZeroNumber);
        }
        if let Some(pair) = lines
            .windows(2)
            .find(|pair| pair[0].number == pair[1].number)
        {
            return Err(MappingError::DuplicateNumber(pair[0].number));
        }
        let index: HashMap<u16, usize> = lines
            .iter()
            .enumerate()
            .map(|(index, player)| (player.number, index))
            .collect();

        let played = lines
            .iter()
            .map(|player| player.rounds.len())
            .max()
            .unwrap_or(0);
        let played = u32::try_from(played).expect("a line holds fewer than 2^32 rounds");
        let total_rounds = file.lines.iter().rev().find_map(|line| match line {
            Line::TotalRounds { rounds, .. } => Some(*rounds),
            _ => None,
        });
        if let Some(total) = total_rounds.filter(|&total| played > total) {
            return Err(MappingError::MoreRoundsThanTotal { played, total });
        }

        let blank = TrfRound::default();
        let mut rounds = Vec::new();
        for round in 0..played {
            let entry = |index: usize| lines[index].rounds.get(round as usize).unwrap_or(&blank);
            let round = round + 1;
            let mut paired = vec![false; lines.len()];
            let mut games = Vec::new();
            let mut unpaired = Vec::new();
            for (at, line) in lines.iter().enumerate() {
                if paired[at] {
                    continue;
                }
                let number = line.number;
                let own = entry(at);
                let Some(opponent) = own.opponent else {
                    if own.colour.is_some() {
                        return Err(MappingError::ColourWithoutOpponent { round, number });
                    }
                    let absence = match own.result {
                        None => Absence::NotPaired,
                        Some(ResultCode::PairingAllocatedBye) => Absence::PairingAllocatedBye,
                        Some(ResultCode::FullPointBye) => Absence::FullPointBye,
                        Some(ResultCode::HalfPointBye) => Absence::HalfPointBye,
                        Some(ResultCode::ZeroPointBye) => Absence::ZeroPointBye,
                        Some(code) => {
                            return Err(MappingError::ResultWithoutOpponent {
                                round,
                                number,
                                code: code.code(),
                            });
                        }
                    };
                    unpaired.push(Unpaired {
                        player: entrant_id(number),
                        absence,
                    });
                    continue;
                };
                if opponent == number {
                    return Err(MappingError::PlaysThemselves { round, number });
                }
                let &theirs_at = index.get(&opponent).ok_or(MappingError::UnknownOpponent {
                    round,
                    number,
                    opponent,
                })?;
                let theirs = entry(theirs_at);
                let contradiction = MappingError::Contradiction {
                    round,
                    number,
                    opponent,
                };
                if theirs.opponent != Some(number) {
                    return Err(contradiction);
                }
                for (number, result) in [(number, own.result), (opponent, theirs.result)] {
                    if let Some(code) = result.filter(|&code| is_bye(code)) {
                        return Err(MappingError::ByeWithOpponent {
                            round,
                            number,
                            code: code.code(),
                        });
                    }
                }
                // side A is white, or else the lower starting number, which is this player's
                let (a, b, coloured) = match (own.colour, theirs.colour) {
                    (Some(Colour::White), Some(Colour::Black)) => {
                        ((number, own), (opponent, theirs), true)
                    }
                    (Some(Colour::Black), Some(Colour::White)) => {
                        ((opponent, theirs), (number, own), true)
                    }
                    (None, None) => ((number, own), (opponent, theirs), false),
                    _ => return Err(contradiction),
                };
                let outcome = outcome(a.1.result, b.1.result).ok_or(contradiction)?;
                games.push(Game {
                    sides: Sides::new(entrant_id(a.0), entrant_id(b.0)),
                    coloured,
                    outcome,
                });
                paired[at] = true;
                paired[theirs_at] = true;
            }
            rounds.push(Round { games, unpaired });
        }

        let first_colour = file
            .lines
            .iter()
            .filter_map(|line| match line {
                Line::Configuration(words) => Some(words),
                _ => None,
            })
            .flatten()
            .filter_map(|word| match word.as_str() {
                "white1" => Some(Colour::White),
                "black1" => Some(Colour::Black),
                _ => None,
            })
            .next_back();
        let history = Self {
            players: lines
                .iter()
                .map(|line| Player {
                    id: entrant_id(line.number),
                    number: line.number,
                })
                .collect(),
            rounds,
            scoring: Scoring::of_file(file)?,
            total_rounds,
            first_colour,
        };
        let warnings = lines
            .iter()
            .filter_map(|line| {
                let stored = line.points?;
                let calculated = history.points(entrant_id(line.number));
                (stored != calculated).then_some(Warning::PointsDiffer {
                    number: line.number,
                    stored,
                    calculated,
                })
            })
            .collect();
        Ok((history, warnings))
    }

    /// The history as a file: the number of rounds (`XXR`) if known, the colour of the first round
    /// (`XXC`) if given, the points that differ from the default (`BBW` to `BBU`), and a player
    /// line for each player, in the order of their starting numbers, with their points and rounds.
    ///
    /// # Errors
    /// See [`write_into`](Self::write_into).
    pub fn to_trf(&self) -> Result<TrfFile, MappingError> {
        let mut file = TrfFile::default();
        if let Some(rounds) = self.total_rounds {
            file.lines.push(Line::TotalRounds {
                code: RoundsCode::Xxr,
                rounds,
            });
        }
        if let Some(colour) = self.first_colour {
            let word = match colour {
                Colour::White => "white1",
                Colour::Black => "black1",
            };
            file.lines.push(Line::Configuration(vec![word.to_owned()]));
        }
        file.lines.extend(self.scoring.lines());
        file.lines.extend(self.players.iter().map(|player| {
            Line::Player(TrfPlayer {
                number: player.number,
                ..TrfPlayer::default()
            })
        }));
        self.write_into(&mut file)?;
        Ok(file)
    }

    /// Writes the points and rounds of each player into their line of `file`, leaving everything
    /// else as it is, the point lines and the number of rounds too. The points are those the
    /// history gives.
    ///
    /// # Errors
    /// If a starting number is 0 or given twice, a game or unpaired player is no player, a player
    /// is paired twice in a round, an outcome has no code in TRF (a draw by forfeit, or a reason
    /// other than [`ResultReason::FORFEIT`] and [`NOT_RATED`]), or the players of the file and the
    /// history differ. Then `file` is left as it was.
    pub fn write_into(&self, file: &mut TrfFile) -> Result<(), MappingError> {
        let mut entries = self.entries()?;
        for player in file.players() {
            if !entries.contains_key(&player.number) {
                return Err(MappingError::NotInHistory(player.number));
            }
        }
        let numbers: Vec<u16> = file.players().map(|player| player.number).collect();
        if let Some(missing) = self
            .players
            .iter()
            .find(|player| !numbers.contains(&player.number))
        {
            return Err(MappingError::NotInFile(missing.number));
        }
        for line in &mut file.lines {
            if let Line::Player(player) = line
                && let Some((points, rounds)) = entries.remove(&player.number)
            {
                player.points = Some(points);
                player.rounds = rounds;
            }
        }
        Ok(())
    }

    /// The points of `player` after the rounds of the history.
    ///
    /// # Panics
    /// If `player` plays twice in a round.
    pub fn points(&self, player: EntrantId) -> Score {
        let scoring = &self.scoring;
        self.rounds
            .iter()
            .map(|round| {
                let game = round.games.iter().find_map(|game| {
                    let team = if game.sides.a == player {
                        Team::A
                    } else if game.sides.b == player {
                        Team::B
                    } else {
                        return None;
                    };
                    Some((game, team))
                });
                if let Some((game, team)) = game {
                    return match &game.outcome {
                        None => Score::ZERO,
                        Some(Outcome::DoubleForfeit) => scoring.forfeit_loss,
                        Some(Outcome::Decided(decision)) => {
                            match decision.result().for_team(team) {
                                ResultOfTeam::Win => scoring.win,
                                ResultOfTeam::Draw => scoring.draw,
                                ResultOfTeam::Loss
                                    if decision.reason() == Some(&ResultReason::FORFEIT) =>
                                {
                                    scoring.forfeit_loss
                                }
                                ResultOfTeam::Loss => scoring.loss,
                            }
                        }
                    };
                }
                match round
                    .unpaired
                    .iter()
                    .find(|unpaired| unpaired.player == player)
                    .map(|unpaired| unpaired.absence)
                {
                    Some(Absence::PairingAllocatedBye) => scoring.pairing_allocated_bye,
                    Some(Absence::FullPointBye) => scoring.win,
                    Some(Absence::HalfPointBye) => scoring.draw,
                    Some(Absence::ZeroPointBye | Absence::NotPaired) | None => {
                        scoring.zero_point_bye
                    }
                }
            })
            .sum()
    }

    /// The points and the rounds of each player's line, by starting number.
    fn entries(&self) -> Result<HashMap<u16, (Score, Vec<TrfRound>)>, MappingError> {
        let mut numbers = HashMap::new();
        let mut rounds: HashMap<u16, Vec<TrfRound>> = HashMap::new();
        for player in &self.players {
            if player.number == 0 {
                return Err(MappingError::ZeroNumber);
            }
            let blank = vec![TrfRound::default(); self.rounds.len()];
            if numbers.insert(player.id, player.number).is_some()
                || rounds.insert(player.number, blank).is_some()
            {
                return Err(MappingError::DuplicateNumber(player.number));
            }
        }
        let number_of = |id: EntrantId| {
            numbers
                .get(&id)
                .copied()
                .ok_or(MappingError::UnknownPlayer(id))
        };
        for (at, round) in self.rounds.iter().enumerate() {
            let number = u32::try_from(at + 1).expect("fewer than 2^32 rounds");
            let mut seen = HashSet::new();
            let mut set = |player: u16, entry: TrfRound| {
                if !seen.insert(player) {
                    return Err(MappingError::PairedTwice {
                        round: number,
                        number: player,
                    });
                }
                rounds.get_mut(&player).expect("a player has rounds")[at] = entry;
                Ok(())
            };
            for game in &round.games {
                let sides = Sides::new(number_of(game.sides.a)?, number_of(game.sides.b)?);
                let codes =
                    codes(game.outcome.as_ref()).map_err(|decision| MappingError::NoCode {
                        round: number,
                        decision: decision.clone(),
                    })?;
                for team in [Team::A, Team::B] {
                    let colour = match team {
                        Team::A => Colour::White,
                        Team::B => Colour::Black,
                    };
                    set(
                        *sides.of(team),
                        TrfRound {
                            opponent: Some(*sides.of(team.opponent())),
                            colour: game.coloured.then_some(colour),
                            result: *codes.of(team),
                        },
                    )?;
                }
            }
            for unpaired in &round.unpaired {
                let result = match unpaired.absence {
                    Absence::PairingAllocatedBye => Some(ResultCode::PairingAllocatedBye),
                    Absence::FullPointBye => Some(ResultCode::FullPointBye),
                    Absence::HalfPointBye => Some(ResultCode::HalfPointBye),
                    Absence::ZeroPointBye => Some(ResultCode::ZeroPointBye),
                    Absence::NotPaired => None,
                };
                set(
                    number_of(unpaired.player)?,
                    TrfRound {
                        opponent: None,
                        colour: None,
                        result,
                    },
                )?;
            }
        }
        Ok(self
            .players
            .iter()
            .map(|player| {
                let mut rounds = rounds.remove(&player.number).expect("a player has rounds");
                while rounds.last().is_some_and(TrfRound::is_blank) {
                    rounds.pop();
                }
                (player.number, (self.points(player.id), rounds))
            })
            .collect())
    }
}

fn is_bye(code: ResultCode) -> bool {
    matches!(
        code,
        ResultCode::PairingAllocatedBye
            | ResultCode::FullPointBye
            | ResultCode::HalfPointBye
            | ResultCode::ZeroPointBye
    )
}

/// The outcome of a game whose sides have the results `a` and `b`, `None` if they do not fit.
fn outcome(a: Option<ResultCode>, b: Option<ResultCode>) -> Option<Option<Outcome>> {
    use ResultCode::*;
    let decided = |result, reason: Option<ResultReason>| {
        let decision = Decision::new(result);
        Some(Some(Outcome::Decided(match reason {
            Some(reason) => decision.with_reason(reason),
            None => decision,
        })))
    };
    let (Some(a), Some(b)) = (a, b) else {
        return (a.is_none() && b.is_none()).then_some(None);
    };
    match (a, b) {
        (Win, Loss) => decided(MatchResult::AWins, None),
        (Loss, Win) => decided(MatchResult::BWins, None),
        (Draw, Draw) => decided(MatchResult::Draw, None),
        (UnratedWin, UnratedLoss) => decided(MatchResult::AWins, Some(NOT_RATED)),
        (UnratedLoss, UnratedWin) => decided(MatchResult::BWins, Some(NOT_RATED)),
        (UnratedDraw, UnratedDraw) => decided(MatchResult::Draw, Some(NOT_RATED)),
        (ForfeitWin, ForfeitLoss) => decided(MatchResult::AWins, Some(ResultReason::FORFEIT)),
        (ForfeitLoss, ForfeitWin) => decided(MatchResult::BWins, Some(ResultReason::FORFEIT)),
        (ForfeitLoss, ForfeitLoss) => Some(Some(Outcome::DoubleForfeit)),
        _ => None,
    }
}

/// The results of the sides of a game that ended as `outcome`, or the decision TRF has no codes
/// for.
fn codes(outcome: Option<&Outcome>) -> Result<Sides<Option<ResultCode>>, &Decision> {
    use ResultCode::*;
    let both = |a, b| Ok(Sides::new(Some(a), Some(b)));
    let Some(outcome) = outcome else {
        return Ok(Sides::new(None, None));
    };
    let decision = match outcome {
        Outcome::DoubleForfeit => return both(ForfeitLoss, ForfeitLoss),
        Outcome::Decided(decision) => decision,
    };
    let [win, draw, loss] = match decision.reason() {
        None => [Win, Draw, Loss],
        Some(reason) if *reason == NOT_RATED => [UnratedWin, UnratedDraw, UnratedLoss],
        Some(reason)
            if *reason == ResultReason::FORFEIT && decision.result() != MatchResult::Draw =>
        {
            [ForfeitWin, Draw, ForfeitLoss]
        }
        Some(_) => return Err(decision),
    };
    match decision.result() {
        MatchResult::AWins => both(win, loss),
        MatchResult::BWins => both(loss, win),
        MatchResult::Draw => both(draw, draw),
    }
}
