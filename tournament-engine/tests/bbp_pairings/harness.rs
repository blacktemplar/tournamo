//! bbpPairings, the reference implementation of FIDE's Dutch system, called as a program: where it
//! is, the tournaments it generates, the rounds it pairs and the tournaments it checks, each call
//! in a temporary directory of its own.

use std::{
    fmt, fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use tournament_engine::{
    Sides,
    plugins::phase_format::Pairings,
    trf::{TrfFile, entrant_id},
};
use vec1::vec1;

/// The environment variable naming the program.
const VARIABLE: &str = "BBP_PAIRINGS";

/// The program, as [`VARIABLE`] names it.
pub struct BbpPairings {
    program: PathBuf,
}

impl BbpPairings {
    /// The program `BBP_PAIRINGS` names, or `None` if it is unset, saying that `test` is skipped.
    pub fn from_env(test: &str) -> Option<Self> {
        match std::env::var_os(VARIABLE) {
            Some(program) if !program.is_empty() => Some(Self {
                program: program.into(),
            }),
            _ => {
                eprintln!("{test}: skipped, {VARIABLE} does not name bbpPairings");
                None
            }
        }
    }

    /// The tournament bbpPairings generates of `config` and `seed`.
    ///
    /// # Errors
    /// If bbpPairings fails, as it does when it finds no valid pairing for a round.
    pub fn generate(&self, config: &Config, seed: u64) -> Result<TrfFile, Failure> {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let config_path = dir.path().join("config.txt");
        fs::write(&config_path, config.to_string()).expect("the config is written");
        let output = dir.path().join("generated.trf");
        let mut command = self.command();
        command
            .arg("-g")
            .arg(&config_path)
            .arg("-o")
            .arg(&output)
            .arg("-s")
            .arg(seed.to_string());
        run(&mut command)?;
        Ok(read(&output))
    }

    /// The pairing bbpPairings gives the round after those `file` lists, leaving out the players
    /// that have an entry for that round already.
    ///
    /// # Errors
    /// If bbpPairings refuses the file or finds no valid pairing.
    pub fn pair(&self, file: &TrfFile) -> Result<Pairings, Failure> {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let input = write(dir.path(), file);
        let output = dir.path().join("pairing.txt");
        let mut command = self.command();
        command.arg(&input).arg("-p").arg(&output);
        run(&mut command)?;
        let text = fs::read_to_string(&output).expect("bbpPairings writes the pairing");
        Ok(parse_pairing(&text))
    }

    /// The checklist bbpPairings writes when it pairs the round after those `file` lists: what it
    /// knows of each player before that round.
    ///
    /// # Errors
    /// If bbpPairings refuses the file or finds no valid pairing.
    pub fn checklist(&self, file: &TrfFile) -> Result<String, Failure> {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let input = write(dir.path(), file);
        let checklist = dir.path().join("checklist.txt");
        let mut command = self.command();
        command
            .arg(&input)
            .arg("-p")
            .arg(dir.path().join("pairing.txt"))
            .arg("-l")
            .arg(&checklist);
        run(&mut command)?;
        Ok(fs::read_to_string(&checklist).expect("bbpPairings writes the checklist"))
    }

    /// Where the pairings of `file` differ from those bbpPairings gives, as it lists them: none if
    /// it pairs every round as the file does.
    ///
    /// # Errors
    /// If bbpPairings refuses the file.
    pub fn check(&self, file: &TrfFile) -> Result<Vec<String>, Failure> {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let input = write(dir.path(), file);
        let mut command = self.command();
        command.arg(&input).arg("-c");
        let output = run(&mut command)?;
        // every round is announced as `<file name>: Round #<n>`, its discrepancies listed after it
        Ok(String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|line| !line.trim().is_empty() && !line.contains(": Round #"))
            .map(str::to_owned)
            .collect())
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.arg("--dutch");
        command
    }
}

/// A call of bbpPairings that failed.
#[derive(Debug)]
pub struct Failure {
    pub command: String,
    /// Its exit code: 1 if no valid pairing exists, 3 for an invalid request (such as a file it
    /// refuses), `None` if it was killed.
    pub code: Option<i32>,
    pub stderr: String,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "`{}` failed ({:?}): {}",
            self.command,
            self.code,
            self.stderr.trim()
        )
    }
}

fn run(command: &mut Command) -> Result<Output, Failure> {
    let output = command
        .output()
        .unwrap_or_else(|error| panic!("bbpPairings ({command:?}) cannot be run: {error}"));
    if output.status.success() {
        Ok(output)
    } else {
        Err(Failure {
            command: format!("{command:?}"),
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}

fn write(dir: &Path, file: &TrfFile) -> PathBuf {
    let path = dir.join("tournament.trf");
    fs::write(&path, file.write().expect("the file is written")).expect("the file is saved");
    path
}

fn read(path: &Path) -> TrfFile {
    let text = fs::read_to_string(path).expect("bbpPairings writes the tournament");
    TrfFile::parse(&text).expect("a file bbpPairings writes parses")
}

/// What bbpPairings generates a tournament of, written as the keys of its random tournament
/// generator; `None` leaves a key to its default.
#[derive(Debug, Clone, Default)]
pub struct Config {
    pub players: Option<u32>,
    pub rounds: Option<u32>,
    /// The percentage of games drawn.
    pub draws: Option<u32>,
    /// One in how many games is forfeited, at least 1.
    pub forfeits: Option<u32>,
    /// One in how many players retires, at least 1.
    pub retirements: Option<u32>,
    /// One in how many players asks for a half-point bye, at least 1.
    pub half_point_byes: Option<u32>,
    pub points_for_win: Option<f64>,
    pub points_for_draw: Option<f64>,
    pub points_for_pairing_allocated_bye: Option<f64>,
}

impl Config {
    /// The largest rate bbpPairings takes, which in effect never happens: it takes no 0.
    const NEVER: u32 = i32::MAX as u32;

    /// This config without byes asked for and players retiring, who may be absent from round 1:
    /// a competition pairs it at the start, before anyone can be marked absent from it, so the
    /// format compared would pair them. Games forfeited stay.
    pub fn all_present(self) -> Self {
        Self {
            retirements: Some(Self::NEVER),
            half_point_byes: Some(Self::NEVER),
            ..self
        }
    }
}

impl fmt::Display for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let integers = [
            ("PlayersNumber", self.players),
            ("RoundsNumber", self.rounds),
            ("DrawPercentage", self.draws),
            ("ForfeitRate", self.forfeits),
            ("RetiredRate", self.retirements),
            ("HalfPointByeRate", self.half_point_byes),
        ];
        for (key, value) in integers {
            if let Some(value) = value {
                writeln!(f, "{key}={value}")?;
            }
        }
        let decimals = [
            ("PointsForWin", self.points_for_win),
            ("PointsForDraw", self.points_for_draw),
            ("PointsForPAB", self.points_for_pairing_allocated_bye),
        ];
        for (key, value) in decimals {
            if let Some(value) = value {
                writeln!(f, "{key}={value:.1}")?;
            }
        }
        Ok(())
    }
}

/// The pairing bbpPairings writes: the number of games, then a line of the starting numbers of
/// white and black for each, `0` for black meaning a pairing-allocated bye; the players by the ids
/// [`entrant_id`] gives their numbers.
fn parse_pairing(text: &str) -> Pairings {
    let mut lines = text.lines();
    let count: usize = lines
        .next()
        .and_then(|line| line.trim().parse().ok())
        .unwrap_or_else(|| panic!("bbpPairings wrote no number of games: {text:?}"));
    let mut pairings = Pairings::default();
    for line in lines.filter(|line| !line.trim().is_empty()) {
        let numbers: Vec<u16> = line
            .split_whitespace()
            .map(|word| word.parse().expect("a starting number"))
            .collect();
        let [white, black] = numbers[..] else {
            panic!("`{line}` is no pair");
        };
        if black == 0 {
            pairings.byes.push(entrant_id(white));
        } else {
            pairings.matches.push(Sides::new(
                vec1![entrant_id(white)],
                vec1![entrant_id(black)],
            ));
        }
    }
    assert_eq!(
        pairings.matches.len() + pairings.byes.len(),
        count,
        "{text}"
    );
    pairings
}
