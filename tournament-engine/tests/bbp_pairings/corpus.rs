//! The corpus of Gacrux (<https://github.com/OttoMilvang/TieBreakServer>, `tests/corpus`), FIDE's
//! checker of pairings and tie-breaks: tournaments in TRF, each marked valid if its pairings are
//! those the rules prescribe and its ranks those its tie-breaks give.

use std::{fs, path::Path};

use serde::Deserialize;

/// The records of TRF-2026 that change the pairings and that we do not support: an accelerated
/// system (`250`), players who must not meet (`260`) and adjustments of a score (`299`).
pub const UNSUPPORTED: [&str; 3] = ["250", "260", "299"];

/// A tournament of the corpus, as it holds it.
#[derive(Debug, Deserialize)]
pub struct Tournament {
    pub name: String,
    category: String,
    valid: bool,
    pub trf: String,
}

impl Tournament {
    /// Whether it is a tournament of individuals, paired as the rules prescribe, with no record of
    /// [`UNSUPPORTED`].
    pub fn is_ours(&self) -> bool {
        self.category == "individual"
            && self.valid
            && !self
                .trf
                .lines()
                .any(|line| UNSUPPORTED.iter().any(|code| line.starts_with(code)))
    }
}

/// The corpus in the directory that the environment variable `GACRUX_CORPUS` names, or `None`
/// (after saying so) if it is not set: `corpus.jsonl`, then each `fixture_overlays/*.jsonl` in
/// the order of its name, a tournament of an overlay replacing the one of the same name, as
/// Gacrux' harness applies them (the files of the repository, uncompressed).
///
/// # Panics
/// If a file cannot be read or a line is no tournament.
pub fn from_env(test: &str) -> Option<Vec<Tournament>> {
    let Some(dir) = std::env::var_os("GACRUX_CORPUS") else {
        eprintln!("{test}: skipped, GACRUX_CORPUS names no corpus of Gacrux");
        return None;
    };
    let dir = Path::new(&dir);
    let mut overlays: Vec<_> = fs::read_dir(dir.join("fixture_overlays"))
        .map(|entries| {
            entries
                .map(|entry| entry.expect("an overlay").path())
                .filter(|path| path.extension().is_some_and(|ext| ext == "jsonl"))
                .collect()
        })
        .unwrap_or_default();
    overlays.sort();
    let mut tournaments = read(&dir.join("corpus.jsonl"));
    for overlay in overlays {
        for tournament in read(&overlay) {
            match tournaments.iter_mut().find(|t| t.name == tournament.name) {
                Some(replaced) => *replaced = tournament,
                None => tournaments.push(tournament),
            }
        }
    }
    Some(tournaments)
}

fn read(path: &Path) -> Vec<Tournament> {
    let text = fs::read_to_string(path).unwrap_or_else(|error| panic!("{path:?}: {error}"));
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).unwrap_or_else(|error| panic!("{path:?}: {error}")))
        .collect()
}
