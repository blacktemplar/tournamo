//! FIDE's Tournament Report File (TRF16, with the codes of TRF-2026 that bbpPairings writes), to
//! exchange the games of a chess tournament with other tools, such as the pairing program
//! bbpPairings.
//!
//! Two layers:
//! - [`TrfFile`] mirrors the file line by line, parsed ([`TrfFile::parse`]) and written
//!   ([`TrfFile::write`]) in its fixed columns, and knows nothing of what the lines mean. Lines it
//!   does not know are kept as they are, so a file is written back as it was read.
//! - [`History`] is what was played, in the engine's types: the players, and in each round its
//!   games and who was not paired, plus the points a result gives. [`History::from_trf`] reads it
//!   from a file, [`History::to_trf`] writes it as one, [`History::write_into`] into the file it
//!   came from, keeping everything of it but the games.
//!
//! # Examples
//! ```
//! use tournament_engine::{
//!     Score,
//!     trf::{Colour, History, Line, ResultCode, TrfFile, TrfPlayer, TrfRound, entrant_id},
//! };
//!
//! let player = |number, name: &str, opponent, colour, result| {
//!     Line::Player(TrfPlayer {
//!         number,
//!         name: name.to_owned(),
//!         rounds: vec![TrfRound {
//!             opponent: Some(opponent),
//!             colour: Some(colour),
//!             result: Some(result),
//!         }],
//!         ..TrfPlayer::default()
//!     })
//! };
//! let file = TrfFile {
//!     lines: vec![
//!         player(1, "Alice", 2, Colour::White, ResultCode::Win),
//!         player(2, "Bob", 1, Colour::Black, ResultCode::Loss),
//!     ],
//! };
//! assert_eq!(TrfFile::parse(&file.write()?)?, file);
//!
//! let (history, warnings) = History::from_trf(&file)?;
//! assert!(warnings.is_empty());
//! assert_eq!(history.rounds[0].games.len(), 1);
//! assert_eq!(history.points(entrant_id(1)), Score::ONE);
//!
//! // the points the history gives are written into the file
//! let mut written = file.clone();
//! history.write_into(&mut written)?;
//! assert_eq!(written.players().next().unwrap().points, Some(Score::ONE));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod file;
mod history;
#[cfg(test)]
mod tests;

pub use file::{
    Colour, Header, Line, ParseError, ParseErrorKind, PointKind, ResultCode, RoundsCode, TrfFile,
    TrfPlayer, TrfRound, WriteError, codes,
};
pub use history::{
    Absence, FORFEIT, Game, History, MappingError, NOT_RATED, Outcome, Player, Round, Scoring,
    Unpaired, Warning, entrant_id,
};
