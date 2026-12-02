//! What a pairing engine pairs a round from, as a file: the rounds before it, and the players who
//! asked for a bye in it, both as a competition holds them. This is what bbpPairings pairs with
//! `-p`, and what a comparison saves of a round paired otherwise.

use std::num::NonZeroU32;

use tournament_engine::{
    ByeKind, Competition, EntrantId,
    trf::{Absence, Colour, History, Line, Round, TrfFile, Unpaired},
};

use crate::convert::{absence_of, division, history_of};

/// What an engine pairs a round from: the rounds before it, and the players not to be paired in
/// it, who asked for a bye.
#[derive(Debug, Clone)]
pub struct Request {
    /// The rounds before the one to pair, and the number of rounds of the tournament.
    pub history: History,
    /// Who is not to be paired, each with a requested bye (full, half or zero point).
    pub absent: Vec<Unpaired>,
}

impl Request {
    /// The request for round `round` (from 1) of the phase of `competition`, which it may not have
    /// paired yet: what it played before (see [`history_of`]), [completed](completed) where it
    /// is not played in the Dutch system, and who is absent from the round.
    ///
    /// # Panics
    /// If the competition played fewer rounds before `round`, or a player is absent from it
    /// without a requested bye (TRF has no entry for such a player in the round to pair).
    pub fn cut(competition: &Competition, round: usize) -> Self {
        let mut history = completed(history_of(competition));
        assert!(history.rounds.len() >= round - 1, "rounds before {round}");
        history.rounds.truncate(round - 1);
        let number = u32::try_from(round)
            .ok()
            .and_then(NonZeroU32::new)
            .expect("a round from 1");
        let data = division(competition).data();
        let absent = data
            .rankings()
            .values()
            .filter_map(|ranking| {
                let absence = data.absence_of(ranking.id(), number)?;
                Some(Unpaired {
                    player: ranking.entrants()[0],
                    absence: absence_of(ByeKind::Absence(absence.kind())),
                })
            })
            .collect();
        let request = Self { history, absent };
        request.check_absent();
        request
    }

    fn check_absent(&self) {
        for unpaired in &self.absent {
            assert!(
                matches!(
                    unpaired.absence,
                    Absence::FullPointBye | Absence::HalfPointBye | Absence::ZeroPointBye
                ),
                "a player absent from the round to pair has a requested bye, not {:?}",
                unpaired.absence
            );
        }
    }

    /// The players to pair, in the order of their starting numbers.
    // asked only by what calls bbpPairings
    #[cfg(not(target_arch = "wasm32"))]
    pub fn to_pair(&self) -> Vec<EntrantId> {
        self.history
            .players
            .iter()
            .map(|player| player.id)
            .filter(|&id| !self.absent.iter().any(|unpaired| unpaired.player == id))
            .collect()
    }

    /// The request as bbpPairings reads it: the rounds before, and an entry in the round to pair
    /// for each player absent from it.
    ///
    /// # Panics
    /// If a player is absent without a requested bye, or the history cannot be written.
    pub fn to_trf(&self) -> TrfFile {
        self.check_absent();
        let mut history = self.history.clone();
        history.rounds.push(Round {
            games: Vec::new(),
            unpaired: self.absent.clone(),
        });
        let mut file = history.to_trf().expect("the request is written");
        // the players to pair are not paired in the round yet, which the history would count as
        // a round not paired
        for line in &mut file.lines {
            if let Line::Player(line) = line {
                let player = self
                    .history
                    .players
                    .iter()
                    .find(|player| player.number == line.number)
                    .expect("a player of the history");
                if !self.absent.iter().any(|absent| absent.player == player.id) {
                    line.points = Some(self.history.points(player.id));
                }
            }
        }
        file
    }
}

/// `history` with what a competition of it knows (see [`dutch_of`](crate::dutch_of)) and the file
/// may leave out: its number of rounds, else as many as it played, at least 1, and the colour of
/// the top player in round 1, else as bbpPairings infers it ([`initial_colour`]), else white.
pub fn completed(history: History) -> History {
    let played = u32::try_from(history.rounds.len()).expect("fewer than 2^32 rounds");
    let first_colour = history
        .first_colour
        .or_else(|| initial_colour(&history))
        .unwrap_or(Colour::White);
    History {
        total_rounds: Some(history.total_rounds.unwrap_or(played).max(1)),
        first_colour: Some(first_colour),
        ..history
    }
}

/// The colour of the first round as bbpPairings infers it where a file does not give it: in the
/// first round with colours, that of the highest player paired, the `k`th of those paired in it
/// (from 0) giving their colour if `k` is even and the other one if odd.
pub fn initial_colour(history: &History) -> Option<Colour> {
    let round = history
        .rounds
        .iter()
        .find(|round| round.games.iter().any(|game| game.coloured))?;
    let requested = |id: EntrantId| {
        round.unpaired.iter().any(|unpaired| {
            unpaired.player == id && unpaired.absence != Absence::PairingAllocatedBye
        })
    };
    let paired = history
        .players
        .iter()
        .map(|player| player.id)
        .filter(|&id| !requested(id));
    paired.enumerate().find_map(|(k, id)| {
        let game = round
            .games
            .iter()
            .find(|game| game.coloured && (game.sides.a == id || game.sides.b == id))?;
        let colour = if game.sides.a == id {
            Colour::White
        } else {
            Colour::Black
        };
        Some(if k % 2 == 0 {
            colour
        } else {
            colour.opposite()
        })
    })
}
