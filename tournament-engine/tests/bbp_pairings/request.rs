//! What a pairing engine pairs a round from, as a file: the rounds before it, and the players who
//! asked for a bye in it. This is what bbpPairings pairs with `-p`, and what a comparison saves of
//! a round paired otherwise.

use tournament_engine::{
    EntrantId,
    trf::{Absence, Colour, History, Line, Round, TrfFile, Unpaired},
};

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
    /// The request for round `round` (from 1) of `history`: its rounds before it, and who was not
    /// paired in it other than for the pairing-allocated bye.
    ///
    /// # Panics
    /// If `history` has no round `round`, or a player is absent from it without a requested bye
    /// (TRF has no entry for such a player in the round to pair).
    pub fn cut(history: &History, round: usize) -> Self {
        let mut cut = history.clone();
        let total = history
            .total_rounds
            .unwrap_or(0)
            .max(u32::try_from(history.rounds.len()).expect("fewer than 2^32 rounds"));
        cut.total_rounds = Some(total);
        cut.first_colour = history.first_colour.or_else(|| initial_colour(history));
        cut.rounds.truncate(round - 1);
        let absent = history.rounds[round - 1]
            .unpaired
            .iter()
            .filter(|unpaired| unpaired.absence != Absence::PairingAllocatedBye)
            .copied()
            .collect();
        let request = Self {
            history: cut,
            absent,
        };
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
