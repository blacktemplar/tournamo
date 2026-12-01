//! The Dutch system of FIDE's Swiss rules (C.04.3).

pub mod matching;
mod state;

pub use state::{Colour, ColourPreference, Float, Game, PairingState, PlayerState, Strength};
