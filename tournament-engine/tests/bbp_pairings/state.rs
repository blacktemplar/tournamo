//! What the Dutch system knows of each player before a round ([`PairingState`]), as bbpPairings
//! lists it in the checklist it writes with a pairing (`-l`): the score, the colours played, the
//! colour preference, whether the player may get the bye (`C2`), the floats of the two rounds
//! before (`C14`, `C16`) and the opponent of each round played.

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};
use tournament_engine::{
    Bye, DivisionData, DivisionView, EntrantId, Match, RankingId, Score,
    plugin_factory::{Plugin, PluginType, downcast_ref},
    plugins::phase_format::{
        GivenRounds, PhaseFormat, Schedule,
        dutch::{Colour, ColourPreference, Float, PairingState, Strength},
    },
    trf::History,
};

use crate::convert::{competition_of, division};

/// A format that pairs nothing and records the [`PairingState`] before each round it is asked
/// to pair, the round after the last one scheduled.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Plugin)]
#[plugin(id = "test::pairing_states", label = "pairing states")]
struct Recorder {
    #[serde(skip)]
    #[plugin(skip)]
    states: Vec<PairingState>,
}

#[typetag::serde(name = <Recorder as PluginType>::ID)]
impl PhaseFormat for Recorder {
    fn pairs_when_asked(&self) -> bool {
        true
    }

    fn next_round(&self, phase: &DivisionData) -> Option<NonZeroU32> {
        Some(round_after_last(phase))
    }

    fn create_new_matches(&mut self, phase: &DivisionView<'_>) -> Schedule {
        let round = round_after_last(phase.data());
        self.states.push(PairingState::of(phase, round));
        Schedule::default()
    }
}

/// The round after the last one `data` scheduled.
fn round_after_last(data: &DivisionData) -> NonZeroU32 {
    data.matches()
        .values()
        .map(Match::round)
        .chain(data.byes().values().map(Bye::round))
        .max()
        .map_or(NonZeroU32::MIN, |round| round.saturating_add(1))
}

/// A player's row of the checklist, as far as the pairing state tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub number: u16,
    pub score: Score,
    pub colours: Vec<Colour>,
    pub preference: Option<ColourPreference>,
    pub eligible_for_bye: bool,
    /// The floats of the round before and of the one before it.
    pub floats: [Option<Float>; 2],
    /// The opponent of each round before, `None` where no game was played.
    pub opponents: Vec<Option<u16>>,
}

/// The rows of the checklist bbpPairings writes, in its order.
///
/// # Panics
/// If `text` is not such a checklist.
pub fn checklist(text: &str) -> Vec<Row> {
    let mut lines = text
        .lines()
        .map(|line| line.trim_end_matches('\r'))
        .filter(|line| !line.trim().is_empty());
    let header: Vec<&str> = lines.next().expect("a header").split('\t').collect();
    let rounds = header
        .iter()
        .filter(|column| column.trim().starts_with('R'))
        .count();
    lines
        // after the rows, bbpPairings names itself
        .take_while(|line| line.starts_with(|c: char| c == ' ' || c.is_ascii_digit()))
        .map(|line| {
            let columns: Vec<&str> = line.split('\t').map(str::trim).collect();
            let float = |column: &str| match column {
                "D" => Some(Float::Down),
                "U" => Some(Float::Up),
                "" => None,
                other => panic!("a float, not {other:?}"),
            };
            Row {
                number: columns[0].parse().expect("a starting number"),
                score: columns[1].parse().expect("a score"),
                colours: columns[2].chars().map(colour).collect(),
                preference: preference(columns[3]),
                eligible_for_bye: columns[4] == "Y",
                floats: [float(columns[5]), float(columns[6])],
                // a row may end before its last empty columns
                opponents: (9..9 + rounds)
                    .map(|column| columns.get(column).copied().unwrap_or_default())
                    .map(|opponent| (!opponent.is_empty()).then(|| opponent.parse().unwrap()))
                    .collect(),
            }
        })
        .collect()
}

fn colour(letter: char) -> Colour {
    match letter.to_ascii_uppercase() {
        'W' => Colour::White,
        'B' => Colour::Black,
        other => panic!("a colour, not {other:?}"),
    }
}

/// A preference as the checklist writes it: `W` absolute, `(W)` strong, `w` mild, `A` none.
fn preference(column: &str) -> Option<ColourPreference> {
    let letter = column.trim_matches(['(', ')']).chars().next()?;
    let strength = if column.starts_with('(') {
        Strength::Strong
    } else if letter.is_ascii_uppercase() {
        Strength::Absolute
    } else {
        Strength::Mild
    };
    (letter != 'A').then(|| ColourPreference {
        colour: colour(letter),
        strength,
    })
}

/// The [`PairingState`] of `history` read into a competition before each of its rounds and
/// before the round after them, each with the starting number of every ranking.
pub fn states_of(history: &History) -> Vec<(PairingState, Vec<(RankingId, u16)>)> {
    let machine = competition_of(history, Box::new(Recorder::default()));
    let division = division(machine.current());
    let given = downcast_ref::<GivenRounds, _>(division.format()).expect("given rounds");
    let recorder = downcast_ref::<Recorder, _>(given.inner()).expect("the recorder");
    let number = |entrant: EntrantId| {
        history
            .players
            .iter()
            .find(|player| player.id == entrant)
            .expect("a player of every entrant")
            .number
    };
    let numbers: Vec<(RankingId, u16)> = division
        .data()
        .rankings()
        .values()
        .map(|ranking| (ranking.id(), number(ranking.entrants()[0])))
        .collect();
    recorder
        .states
        .iter()
        .map(|state| (state.clone(), numbers.clone()))
        .collect()
}

/// The rows of `state` as the checklist writes them, by starting number (`numbers`).
pub fn rows_of(state: &PairingState, numbers: &[(RankingId, u16)]) -> Vec<Row> {
    let number = |ranking: RankingId| {
        numbers
            .iter()
            .find(|(of, _)| *of == ranking)
            .expect("a number of every ranking")
            .1
    };
    let before = |back: u32| {
        state
            .round()
            .get()
            .checked_sub(back)
            .and_then(NonZeroU32::new)
    };
    state
        .players()
        .map(|(ranking, player)| Row {
            number: number(ranking),
            score: player.score(),
            colours: player.games().iter().map(|game| game.colour).collect(),
            preference: player.colour_preference(),
            eligible_for_bye: player.is_eligible_for_bye(),
            floats: [1, 2].map(|back| before(back).and_then(|round| player.float_in(round))),
            opponents: (1..state.round().get())
                .map(|round| {
                    player
                        .games()
                        .iter()
                        .find(|game| game.round.get() == round)
                        .map(|game| number(game.opponent))
                })
                .collect(),
        })
        .collect()
}

/// Compares every row of `listed`, a checklist, with that of the same player in `state`.
///
/// # Panics
/// If a row differs, naming `name`.
pub fn compare(name: &str, listed: &[Row], state: &PairingState, numbers: &[(RankingId, u16)]) {
    let ours = rows_of(state, numbers);
    assert!(!listed.is_empty(), "{name}: an empty checklist");
    for row in listed {
        let our = ours
            .iter()
            .find(|our| our.number == row.number)
            .unwrap_or_else(|| panic!("{name}: no player {}", row.number));
        assert_eq!(our, row, "{name}, player {}", row.number);
    }
}
