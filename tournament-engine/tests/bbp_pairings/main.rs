//! bbpPairings, the reference implementation of FIDE's Dutch system, against the engine, in two
//! directions on real competitions: bbpPairings' tournaments read into a competition, where a
//! format of ours is asked to pair each round ([`directions::compare`]), and our competitions
//! played to the end, which bbpPairings checks round by round ([`directions::play`]).
//!
//! Besides, the tournaments of the corpus of Gacrux, FIDE's checker of pairings and tie-breaks,
//! that bbpPairings accepts are read into a competition and paired as they were ([`corpus`]).
//!
//! The fast set runs without bbpPairings, here and in wasm: the tournaments of `fixtures/`, which
//! bbpPairings generated, and a sample of the corpus. Everything calling bbpPairings needs the
//! program, named by the environment variable `BBP_PAIRINGS` (a release of
//! <https://github.com/BieremaBoyzProgramming/bbpPairings>), and is skipped without it, as the
//! whole corpus is without `GACRUX_CORPUS`; the full set is `#[ignore]`d. `full-set.sh` runs
//! everything, by default with `bbpPairings` on the PATH and the corpus in `target/gacrux`.

mod chess;
mod colours;
mod convert;
#[cfg(not(target_arch = "wasm32"))]
mod corpus;
mod directions;
#[cfg(not(target_arch = "wasm32"))]
mod harness;
mod request;
mod state;

use std::{collections::HashSet, num::NonZeroU32};

use colours::check_colours;
use convert::{competition_for, competition_of, history_of};
use directions::{compare, play};
use rand::{RngExt, SeedableRng, rngs::StdRng, seq::SliceRandom};
use request::{completed, initial_colour};
use serde::{Deserialize, Serialize};
use tournament_engine::{
    Bye, CompetitionStateMachine, Decision, DivisionData, DivisionView, EntrantId, Match,
    MatchResult, ResultReason, Score, Sides,
    plugin_factory::{Plugin, PluginType, downcast_ref},
    plugins::phase_format::{Dutch, GivenRounds, Pairings, PhaseFormat, Schedule},
    trf::{
        Absence, Colour, Game, History, NOT_RATED, Player, Round, Scoring, TrfFile, Unpaired,
        entrant_id,
    },
};
use vec1::vec1;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// Tournaments bbpPairings v6.0.0 generated without forfeits, retirements or requested byes, see
/// `fixtures/README.md`.
const FIXTURES: [(&str, &str); 5] = [
    ("small-10", include_str!("fixtures/small-10.trf")),
    ("odd-13", include_str!("fixtures/odd-13.trf")),
    ("points-3-1-0", include_str!("fixtures/points-3-1-0.trf")),
    ("large-40", include_str!("fixtures/large-40.trf")),
    ("odd-large-61", include_str!("fixtures/odd-large-61.trf")),
];

/// Tournaments bbpPairings generated with every kind of game and bye its generator makes.
const WITH_UNPLAYED: [(&str, &str); 3] = [
    (
        "bbp-default",
        include_str!("../../src/trf/fixtures/bbp-default.trf"),
    ),
    (
        "bbp-odd",
        include_str!("../../src/trf/fixtures/bbp-odd.trf"),
    ),
    (
        "bbp-points",
        include_str!("../../src/trf/fixtures/bbp-points.trf"),
    ),
];

/// A sample of the corpus of Gacrux, tournaments of the Dutch system with every kind of game
/// and bye, some with a player absent from round 1, see `fixtures/README.md`.
const CORPUS_SAMPLE: [(&str, &str); 8] = [
    ("ind_00020", include_str!("fixtures/gacrux/ind_00020.trf")),
    ("ind_00044", include_str!("fixtures/gacrux/ind_00044.trf")),
    ("ind_00092", include_str!("fixtures/gacrux/ind_00092.trf")),
    ("ind_00190", include_str!("fixtures/gacrux/ind_00190.trf")),
    ("ind_00220", include_str!("fixtures/gacrux/ind_00220.trf")),
    ("ind_00526", include_str!("fixtures/gacrux/ind_00526.trf")),
    ("ind_01821", include_str!("fixtures/gacrux/ind_01821.trf")),
    ("ind_04201", include_str!("fixtures/gacrux/ind_04201.trf")),
];

/// The checklists bbpPairings writes when pairing the round after the last of each of
/// [`WITH_UNPLAYED`], see `fixtures/README.md`.
const CHECKLISTS: [&str; 3] = [
    include_str!("fixtures/checklists/bbp-default.txt"),
    include_str!("fixtures/checklists/bbp-odd.txt"),
    include_str!("fixtures/checklists/bbp-points.txt"),
];

fn history(text: &str) -> History {
    let (history, warnings) = History::from_trf(&TrfFile::parse(text).unwrap()).unwrap();
    assert_eq!(warnings, []);
    history
}

/// The Dutch system, with the number of rounds and the initial colour of `history`, as
/// [`completed`] gives them.
fn dutch_of(history: &History) -> Dutch {
    let History {
        total_rounds,
        first_colour,
        ..
    } = completed(history.clone());
    Dutch::new(
        total_rounds.expect("completed"),
        Some(first_colour == Some(Colour::White)),
    )
}

/// The number of rounds the Dutch system plays in our competitions.
const ROUNDS: u32 = 5;

/// The scorings our competitions are played with: as chess, 3-1-0 with a bye worth a win, and 2
/// for a win, 1 for a draw and 1 for a bye.
fn scorings() -> [Scoring; 3] {
    [
        Scoring::default(),
        Scoring {
            win: Score::new(3.0),
            draw: Score::ONE,
            pairing_allocated_bye: Score::new(3.0),
            ..Scoring::default()
        },
        Scoring {
            win: Score::new(2.0),
            draw: Score::ONE,
            pairing_allocated_bye: Score::ONE,
            ..Scoring::default()
        },
    ]
}

/// What a competition of [`play`] holds besides games played, counted: games forfeited, absences
/// marked, withdrawals, and entrants who joined late (each missing the rounds before).
#[derive(Debug, Default, Clone, Copy)]
struct Unplayed {
    forfeits: usize,
    absences: usize,
    withdrawals: usize,
    late: usize,
}

impl Unplayed {
    fn of(machine: &CompetitionStateMachine) -> Self {
        let data = convert::division(machine.current()).data();
        Self {
            forfeits: data
                .matches()
                .values()
                .filter(|m| m.decision().is_some_and(Decision::is_forfeit))
                .count(),
            absences: data.absences().len(),
            withdrawals: data.withdrawals().len(),
            late: data.missed().len(),
        }
    }

    fn add(&mut self, other: Self) {
        self.forfeits += other.forfeits;
        self.absences += other.absences;
        self.withdrawals += other.withdrawals;
        self.late += other.late;
    }

    /// Whether there is some of each.
    fn has_each(self) -> bool {
        self.forfeits > 0 && self.absences > 0 && self.withdrawals > 0 && self.late > 0
    }
}

/// The competition the log of `machine` replays into, once saved and read.
fn replayed(machine: &CompetitionStateMachine) -> CompetitionStateMachine {
    serde_json::from_str(&serde_json::to_string(machine).unwrap()).unwrap()
}

#[test]
fn every_fixture_comes_back_from_its_competition() {
    for (name, text) in FIXTURES
        .into_iter()
        .chain(WITH_UNPLAYED)
        .chain(CORPUS_SAMPLE)
    {
        let history = history(text);
        let machine = competition_of(&history, Box::new(dutch_of(&history)));
        let completed = completed(history);
        assert_eq!(history_of(machine.current()), completed, "{name}");
        assert_eq!(
            history_of(replayed(&machine).current()),
            completed,
            "{name}"
        );
    }
}

#[test]
fn any_history_comes_back_from_its_competition() {
    let mut rng = StdRng::seed_from_u64(65);
    // the rounds without a game, with the pairing-allocated bye and pairing nobody
    let (mut with_bye, mut nobody) = (0, 0);
    for state in 0..100 {
        let players: Vec<Player> = (1..=rng.random_range(2..=12))
            .map(|number| Player {
                id: entrant_id(number),
                number,
            })
            .collect();
        let count = rng.random_range(1..=4);
        let rounds = arbitrary_rounds(&mut rng, &players, count);
        let history = History {
            players,
            rounds,
            scoring: Scoring {
                win: Score::new(2.0),
                loss: Score::new(0.5),
                forfeit_loss: Score::new(0.25),
                zero_point_bye: Score::new(0.5),
                pairing_allocated_bye: Score::new(1.5),
                ..Scoring::default()
            },
            total_rounds: None,
            first_colour: None,
        };
        for round in history.rounds.iter().filter(|round| round.games.is_empty()) {
            let allocated = |unpaired: &Unpaired| unpaired.absence == Absence::PairingAllocatedBye;
            if round.unpaired.iter().any(allocated) {
                with_bye += 1;
            } else {
                nobody += 1;
            }
        }
        let machine = competition_of(&history, Box::new(dutch_of(&history)));
        assert_eq!(
            history_of(machine.current()),
            completed(history),
            "state {state}"
        );
    }
    assert!(
        with_bye > 0 && nobody > 0,
        "{with_bye} and {nobody} rounds without a game"
    );
}

/// A probe of what a format sees when asked to pair: a bye for every ranking not absent from the
/// round after the last one scheduled.
#[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
#[plugin(id = "test::present", label = "present")]
struct Present;

impl Present {
    /// The round after the last one scheduled.
    fn round_after_last(data: &DivisionData) -> NonZeroU32 {
        data.matches()
            .values()
            .map(Match::round)
            .chain(data.byes().values().map(Bye::round))
            .max()
            .map_or(NonZeroU32::MIN, |round| round.saturating_add(1))
    }
}

#[typetag::serde(name = <Present as PluginType>::ID)]
impl PhaseFormat for Present {
    fn pairs_when_asked(&self) -> bool {
        true
    }

    fn next_round(&self, phase: &DivisionData) -> Option<NonZeroU32> {
        Some(Self::round_after_last(phase))
    }

    fn create_new_matches(&mut self, phase: &DivisionView<'_>) -> Schedule {
        let data = phase.data();
        let round = Self::round_after_last(data);
        Schedule {
            matches: Vec::new(),
            byes: data
                .rankings()
                .keys()
                .filter(|ranking| data.absence_of(**ranking, round).is_none())
                .map(|ranking| Bye::new(*ranking, round))
                .collect(),
        }
    }
}

#[test]
fn a_format_pairs_each_round_knowing_who_is_absent_from_it() {
    let (_, text) = WITH_UNPLAYED[2];
    let history = history(text);
    let machine = competition_of(&history, Box::new(Present));
    let division = convert::division(machine.current());
    let given = downcast_ref::<GivenRounds, _>(division.format()).unwrap();
    let mut asked = 0;
    for (number, (round, answer)) in (1..).zip(history.rounds.iter().zip(given.answers())) {
        let round_number = NonZeroU32::new(number).unwrap();
        let present: HashSet<EntrantId> = answer.round(round_number).byes.into_iter().collect();
        let expected: HashSet<EntrantId> = history
            .players
            .iter()
            .map(|player| player.id)
            .filter(|id| {
                !round.unpaired.iter().any(|unpaired| {
                    unpaired.player == *id && unpaired.absence != Absence::PairingAllocatedBye
                })
            })
            .collect();
        assert_eq!(present, expected, "round {number}");
        asked += usize::from(expected.len() < history.players.len());
    }
    assert!(asked > 0, "a round has a player absent");
}

/// What the Dutch system knows of each player after a tournament with games not played is what
/// bbpPairings knows; the checklist of `bbp-odd` is also checked by hand against the rules.
#[test]
fn the_pairing_state_after_every_tournament_is_that_of_bbp_pairings() {
    for ((name, text), listed) in WITH_UNPLAYED.into_iter().zip(CHECKLISTS) {
        let history = history(text);
        let states = state::states_of(&history);
        assert_eq!(states.len(), history.rounds.len() + 1, "{name}");
        let (state, numbers) = states.last().unwrap();
        let listed = state::checklist(listed);
        assert_eq!(listed.len(), history.players.len(), "{name}");
        state::compare(name, &listed, state, numbers);
    }
}

#[test]
fn every_round_of_every_fixture_is_paired_as_bbp_pairings_did() {
    for (name, text) in FIXTURES {
        let history = history(text);
        let compared = compare(name, &history, Box::new(dutch_of(&history)));
        assert_eq!(compared, history.rounds.len(), "{name}");
    }
}

#[test]
fn every_round_of_the_corpus_sample_is_paired_as_it_was() {
    for (name, text) in CORPUS_SAMPLE {
        let history = history(text);
        let compared = compare(name, &history, Box::new(dutch_of(&history)));
        assert_eq!(compared, history.rounds.len(), "{name}");
    }
}

/// The colours of every pair of every round of the fixtures are those the colour allocation gives
/// them, every rule of it deciding some.
#[test]
fn every_pair_of_the_fixtures_has_the_colours_bbp_pairings_gave_it() {
    for (name, text) in FIXTURES {
        let history = history(text);
        let games: usize = history.rounds.iter().map(|round| round.games.len()).sum();
        assert_eq!(check_colours(name, &history), games, "{name}");
    }
}

#[test]
#[cfg_attr(target_arch = "wasm32", ignore = "a panic aborts in wasm")]
fn a_round_paired_otherwise_is_named_and_saved() {
    let (_, text) = FIXTURES[1];
    let history = history(text);
    let wrong = Dutch::new(
        u32::try_from(history.rounds.len()).unwrap(),
        Some(initial_colour(&history) == Some(Colour::Black)),
    );
    let panic = std::panic::catch_unwind(|| compare("wrong-colours", &history, Box::new(wrong)))
        .unwrap_err();
    let message = panic.downcast_ref::<String>().unwrap();
    assert!(message.contains("wrong-colours, round 1"), "{message}");
    #[cfg(not(target_arch = "wasm32"))]
    {
        let saved = directions::mismatches().join("wrong-colours-round-1.trf");
        let file = TrfFile::parse(&std::fs::read_to_string(saved).unwrap()).unwrap();
        let (request, _) = History::from_trf(&file).unwrap();
        assert!(request.rounds.is_empty());
        assert_eq!(request.players, history.players);
    }
}

#[test]
#[cfg_attr(target_arch = "wasm32", ignore = "a panic aborts in wasm")]
fn a_round_the_format_pairs_nothing_for_is_paired_otherwise() {
    let (_, text) = FIXTURES[0];
    let history = history(text);
    // pairing round 1 alone
    let short = Dutch::new(1, Some(initial_colour(&history) != Some(Colour::Black)));
    let panic =
        std::panic::catch_unwind(|| compare("one-round", &history, Box::new(short))).unwrap_err();
    let message = panic.downcast_ref::<String>().unwrap();
    assert!(message.contains("one-round, round 2"), "{message}");
    assert!(!message.contains("one-round, round 1"), "{message}");
}

/// What the Dutch system of the competition of `history` pairs the round after it with, the players
/// of `absent` absent from it (see [`competition_for`]).
fn next_round_of(history: &History, absent: &[Unpaired]) -> Pairings {
    let machine = competition_for(history, absent, Box::new(dutch_of(history)));
    let division = convert::division(machine.current());
    let given = downcast_ref::<GivenRounds, _>(division.format()).unwrap();
    let round = NonZeroU32::new(u32::try_from(history.rounds.len() + 1).unwrap()).unwrap();
    given.answers().last().unwrap().round(round)
}

/// A player absent from a round who never took part in a pairing takes no pairing number, as
/// bbpPairings numbers players: player 2, the first numbered, ranks above player 3 without a game
/// played, so takes the initial colour, white.
#[test]
fn a_player_never_paired_and_absent_takes_no_pairing_number() {
    let players: Vec<Player> = (1..=4)
        .map(|number| Player {
            id: entrant_id(number),
            number,
        })
        .collect();
    let unpaired = |number, absence| Unpaired {
        player: entrant_id(number),
        absence,
    };
    let history = History {
        players,
        rounds: vec![Round {
            games: vec![Game {
                sides: Sides::new(entrant_id(4), entrant_id(3)),
                coloured: true,
                outcome: Some(Decision::new(MatchResult::DoubleForfeit)),
            }],
            unpaired: vec![
                unpaired(1, Absence::NotPaired),
                unpaired(2, Absence::PairingAllocatedBye),
            ],
        }],
        scoring: Scoring::default(),
        total_rounds: Some(2),
        first_colour: Some(Colour::White),
    };

    let paired = next_round_of(&history, &[unpaired(1, Absence::FullPointBye)]);

    let expected = Pairings {
        matches: vec![Sides::new(vec1![entrant_id(2)], vec1![entrant_id(3)])],
        byes: vec![entrant_id(4)],
        ..Pairings::default()
    };
    assert!(
        paired.same_as(&expected),
        "{}",
        convert::describe(&paired, &history)
    );
}

#[test]
fn our_competitions_replay_from_their_logs_into_the_same_tournament() {
    let mut unplayed = Unplayed::default();
    for (seed, players) in (0..12).zip([2, 5, 8, 13, 20, 33].into_iter().cycle()) {
        let scoring = &scorings()[seed as usize % 3];
        let machine = play(
            Dutch::new(ROUNDS, Some(seed % 2 == 0)),
            players,
            scoring,
            0.3,
            seed,
        );
        let history = history_of(machine.current());
        assert!((1..=ROUNDS as usize).contains(&history.rounds.len()));
        assert!(
            history.rounds[0]
                .games
                .iter()
                .all(|game| game.outcome.is_some())
        );
        assert_eq!(
            history_of(replayed(&machine).current()),
            history,
            "seed {seed}"
        );
        unplayed.add(Unplayed::of(&machine));
    }
    assert!(unplayed.has_each(), "{unplayed:?}");
}

/// What needs bbpPairings.
#[cfg(not(target_arch = "wasm32"))]
mod with_binary {
    use std::{
        sync::{
            Mutex,
            atomic::{AtomicUsize, Ordering},
        },
        thread,
    };

    use super::*;
    use crate::{
        convert::{describe, pairings_of},
        harness::{BbpPairings, Config},
        request::Request,
    };

    /// The competition of `history`, played in its Dutch system ([`dutch_of`]).
    fn competition(history: &History) -> CompetitionStateMachine {
        competition_of(history, Box::new(dutch_of(history)))
    }

    /// Small tournaments of each kind bbpPairings generates: by default, with forfeits,
    /// retirements and half-point byes, and with other points.
    fn fast_configs() -> [(&'static str, Config); 3] {
        [
            (
                "plain",
                Config {
                    players: Some(12),
                    rounds: Some(5),
                    ..Config::default()
                },
            ),
            (
                "absences",
                Config {
                    players: Some(15),
                    rounds: Some(7),
                    forfeits: Some(10),
                    retirements: Some(20),
                    half_point_byes: Some(15),
                    ..Config::default()
                },
            ),
            (
                "points",
                Config {
                    players: Some(11),
                    rounds: Some(6),
                    draws: Some(30),
                    points_for_win: Some(3.0),
                    points_for_draw: Some(1.0),
                    points_for_pairing_allocated_bye: Some(2.0),
                    ..Config::default()
                },
            ),
        ]
    }

    /// The tournament bbpPairings generates of `config` and `seed`, `None` if it finds no valid
    /// pairing for a round.
    fn generated(bbp: &BbpPairings, name: &str, config: &Config, seed: u64) -> Option<History> {
        match bbp.generate(config, seed) {
            Ok(file) => Some(super::history(&file.write().unwrap())),
            Err(failure) if failure.code == Some(1) => None,
            Err(failure) => panic!("{name}, seed {seed}: {failure}"),
        }
    }

    /// Checks with bbpPairings that the tournament of `machine` is paired as it would pair it.
    fn check(bbp: &BbpPairings, name: &str, machine: &CompetitionStateMachine) {
        let file = history_of(machine.current()).to_trf().unwrap();
        let discrepancies = bbp
            .check(&file)
            .unwrap_or_else(|failure| panic!("{name}: {failure}"));
        assert_eq!(
            discrepancies,
            Vec::<String>::new(),
            "{name}\n{}",
            file.write().unwrap()
        );
    }

    #[test]
    fn bbp_pairings_finds_the_pairings_of_its_tournaments_rewritten() {
        let Some(bbp) = BbpPairings::from_env("rewritten tournaments") else {
            return;
        };
        let bbp = &bbp;
        let fixtures = FIXTURES.into_iter().chain(WITH_UNPLAYED);
        let fixtures = fixtures.map(|(name, text)| (name.to_owned(), super::history(text)));
        let generated = fast_configs().into_iter().flat_map(|(name, config)| {
            (0..4).filter_map(move |seed| {
                let name = format!("{name}, seed {seed}");
                Some((name.clone(), generated(bbp, &name, &config, seed)?))
            })
        });
        let generated: Vec<_> = generated.collect();
        assert!(generated.len() >= 8, "bbpPairings generates tournaments");
        for (name, history) in fixtures.chain(generated) {
            // the file of the competition, which keeps the games, the points, the number of rounds
            // and the initial colour, and nothing else
            let rewritten = history_of(competition(&history).current())
                .to_trf()
                .unwrap();
            let discrepancies = bbp
                .check(&rewritten)
                .unwrap_or_else(|failure| panic!("{name}: {failure}"));
            assert_eq!(discrepancies, Vec::<String>::new(), "{name}");
        }
    }

    /// What comparing the next round of arbitrary competitions did.
    #[derive(Debug, Default, PartialEq, Eq)]
    struct NextRounds {
        /// Rounds both paired the same.
        paired: usize,
        /// Rounds for which neither finds a valid pairing.
        neither: usize,
    }

    /// Compares what the Dutch system pairs the round after an arbitrary competition with, one of
    /// each of `states` (see [`arbitrary_request`]), with what bbpPairings pairs it with, also in
    /// that neither finds a valid pairing.
    ///
    /// # Panics
    /// If they pair a round otherwise, naming its request.
    fn compare_next_rounds(bbp: &BbpPairings, states: &[u64]) -> NextRounds {
        let total = Mutex::new(NextRounds::default());
        in_parallel(states, |&state| {
            let Request { history, absent } = arbitrary_request(&mut StdRng::seed_from_u64(state));
            let round = history.rounds.len() + 1;
            let machine = competition_for(&history, &absent, Box::new(dutch_of(&history)));
            let request = Request::cut(machine.current(), round);
            let ours = next_round_of(&history, &absent);
            let file = request.to_trf();
            let request_text = || file.write().unwrap().replace('\r', "\n");
            match bbp.pair(&file) {
                Ok(theirs) => {
                    assert!(
                        theirs.same_as(&ours),
                        "state {state}: bbpPairings {}, ours {}\n{}",
                        describe(&theirs, &request.history),
                        describe(&ours, &request.history),
                        request_text()
                    );
                    total.lock().unwrap().paired += 1;
                }
                // no pairing fits the rounds before (a rematch or a colour each would need)
                Err(failure) if failure.code == Some(1) => {
                    assert!(
                        ours.matches.is_empty() && ours.byes.is_empty(),
                        "state {state}: bbpPairings finds no pairing, ours {}\n{}",
                        describe(&ours, &request.history),
                        request_text()
                    );
                    total.lock().unwrap().neither += 1;
                }
                Err(failure) => panic!("state {state}: {failure}\n{}", request_text()),
            }
        });
        total.into_inner().unwrap()
    }

    #[test]
    fn the_next_round_of_any_competition_is_paired_as_bbp_pairings_pairs_it() {
        let Some(bbp) = BbpPairings::from_env("arbitrary competitions") else {
            return;
        };
        let states: Vec<u64> = (0..1000).collect();
        let compared = compare_next_rounds(&bbp, &states);
        assert!(compared.paired >= 750, "{compared:?}");
    }

    #[test]
    fn bbp_pairings_refuses_gaps_in_the_starting_numbers() {
        let Some(bbp) = BbpPairings::from_env("gaps") else {
            return;
        };
        let mut rng = StdRng::seed_from_u64(1);
        let mut request = arbitrary_request(&mut rng);
        let last = request.history.players.pop().unwrap();
        request.history.players.push(Player {
            number: last.number + 1,
            ..last
        });
        let failure = bbp.pair(&request.to_trf()).unwrap_err();
        assert_eq!(failure.code, Some(3), "{failure}");
        assert!(
            failure.stderr.contains("pairing number is missing"),
            "{failure}"
        );
    }

    /// The harness itself: what a comparison saves of a round is the request bbpPairings pairs as
    /// it paired the round, byes asked for included.
    #[test]
    fn bbp_pairings_pairs_each_request_cut_from_its_tournaments_as_it_did() {
        let Some(bbp) = BbpPairings::from_env("requests") else {
            return;
        };
        for (name, config) in fast_configs() {
            let mut compared = 0;
            for seed in 0..12 {
                let Some(history) = generated(&bbp, name, &config, seed) else {
                    continue;
                };
                let machine = competition(&history);
                let history = history_of(machine.current());
                for (round, played) in (1..).zip(&history.rounds) {
                    let request = Request::cut(machine.current(), round);
                    let paired = bbp
                        .pair(&request.to_trf())
                        .unwrap_or_else(|failure| panic!("{name}, seed {seed}: {failure}"));
                    let expected = pairings_of(played);
                    assert!(
                        paired.same_as(&expected),
                        "{name}, seed {seed}, round {round}: {} instead of {}",
                        describe(&paired, &history),
                        describe(&expected, &history),
                    );
                    compared += 1;
                }
            }
            assert!(compared >= 40, "{name}: {compared} rounds");
        }
    }

    /// Before every round of every tournament of the fixtures, the Dutch system knows of each
    /// player what bbpPairings knows, which it writes in its checklist.
    #[test]
    fn the_pairing_state_before_every_round_is_that_of_bbp_pairings() {
        let Some(bbp) = BbpPairings::from_env("pairing state") else {
            return;
        };
        let fixtures = FIXTURES
            .into_iter()
            .chain(WITH_UNPLAYED)
            .map(|(name, text)| (name.to_owned(), history(text)));
        let mut generated_histories = Vec::new();
        for (name, config) in fast_configs() {
            for seed in 0..12 {
                if let Some(history) = generated(&bbp, name, &config, seed) {
                    generated_histories.push((format!("{name}-seed-{seed}"), history));
                }
            }
        }
        let mut compared = 0;
        for (name, history) in fixtures.chain(generated_histories) {
            let states = state::states_of(&history);
            let machine = competition(&history);
            for (round, (state, numbers)) in (1..=history.rounds.len()).zip(&states) {
                let request = Request::cut(machine.current(), round);
                let listed = bbp
                    .checklist(&request.to_trf())
                    .unwrap_or_else(|failure| panic!("{name}, round {round}: {failure}"));
                state::compare(
                    &format!("{name}, round {round}"),
                    &state::checklist(&listed),
                    state,
                    numbers,
                );
                compared += 1;
            }
        }
        assert!(compared >= 150, "{compared} rounds");
    }

    #[test]
    fn every_round_of_its_tournaments_is_paired_as_bbp_pairings_did() {
        let Some(bbp) = BbpPairings::from_env("direction 1") else {
            return;
        };
        for (name, config) in fast_configs() {
            for seed in 0..8 {
                let Some(history) = generated(&bbp, name, &config, seed) else {
                    continue;
                };
                let name = format!("{name}-seed-{seed}");
                let compared = compare(&name, &history, Box::new(dutch_of(&history)));
                assert_eq!(compared, history.rounds.len(), "{name}");
            }
        }
    }

    /// The colours of every pair of the tournaments bbpPairings generates, forfeits, byes asked
    /// for and retirements included, are those the colour allocation gives them.
    #[test]
    fn every_pair_of_its_tournaments_has_the_colours_it_gave() {
        let Some(bbp) = BbpPairings::from_env("colours") else {
            return;
        };
        let mut checked = 0;
        for (name, config) in fast_configs() {
            for seed in 0..12 {
                if let Some(history) = generated(&bbp, name, &config, seed) {
                    checked += check_colours(&format!("{name}-seed-{seed}"), &history);
                }
            }
        }
        assert!(checked >= 500, "{checked} games");
    }

    #[test]
    fn bbp_pairings_finds_our_competitions_paired_as_it_would() {
        let Some(bbp) = BbpPairings::from_env("direction 2") else {
            return;
        };
        let mut unplayed = Unplayed::default();
        for (seed, players) in (0..12).zip([2, 3, 8, 13, 20, 33].into_iter().cycle()) {
            let scoring = &scorings()[seed as usize % 3];
            let machine = play(
                Dutch::new(ROUNDS, Some(seed % 2 == 0)),
                players,
                scoring,
                0.3,
                seed,
            );
            check(&bbp, &format!("seed {seed}"), &replayed(&machine));
            unplayed.add(Unplayed::of(&machine));
        }
        assert!(unplayed.has_each(), "{unplayed:?}");
    }

    /// Runs `job` on each of `tasks`, on as many threads as there are processors.
    fn in_parallel<T: Sync>(tasks: &[T], job: impl Fn(&T) + Sync) {
        let next = AtomicUsize::new(0);
        let threads = thread::available_parallelism().map_or(1, usize::from);
        thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| {
                    while let Some(task) = tasks.get(next.fetch_add(1, Ordering::Relaxed)) {
                        job(task);
                    }
                });
            }
        });
    }

    #[test]
    #[ignore = "5000 tournaments: minutes"]
    fn full_set() {
        let Some(bbp) = BbpPairings::from_env("full set") else {
            return;
        };
        // direction 1: tournaments of 7 to 61 players and 5 to 11 rounds
        let configs: Vec<(u32, u64)> = (0..10)
            .flat_map(|index| (0..250).map(move |seed| (index, seed)))
            .collect();
        let compared = AtomicUsize::new(0);
        in_parallel(&configs, |&(index, seed)| {
            let config = Config {
                players: Some(7 + index * 6),
                rounds: Some(5 + index % 7),
                draws: Some(10 + index * 3 % 40),
                points_for_win: (index % 3 == 2).then_some(3.0),
                points_for_draw: (index % 3 == 2).then_some(1.0),
                ..Config::default()
            };
            let name = format!("full-{index}-seed-{seed}");
            if let Some(history) = generated(&bbp, &name, &config, seed) {
                let rounds = compare(&name, &history, Box::new(dutch_of(&history)));
                assert_eq!(rounds, history.rounds.len(), "{name}");
                compared.fetch_add(rounds, Ordering::Relaxed);
            }
        });
        let compared = compared.into_inner();
        eprintln!("direction 1: {compared} rounds compared");
        assert!(compared > 18000, "{compared}");

        // the round after arbitrary competitions
        let states: Vec<u64> = (1000..31_000).collect();
        let next_rounds = compare_next_rounds(&bbp, &states);
        eprintln!("next rounds: {next_rounds:?}");
        assert!(next_rounds.paired > 22_000, "{next_rounds:?}");

        // direction 2: competitions of 2 to 80 players
        let competitions: Vec<u64> = (0..2500).collect();
        let unplayed = Mutex::new(Unplayed::default());
        in_parallel(&competitions, |&seed| {
            let players = 2 + u32::try_from(seed * 7 % 79).unwrap();
            let scoring = &scorings()[seed as usize % 3];
            let draws = (seed % 5) as f64 / 10.0;
            let machine = play(
                Dutch::new(ROUNDS, Some(seed % 2 == 0)),
                players,
                scoring,
                draws,
                seed,
            );
            check(&bbp, &format!("seed {seed}"), &replayed(&machine));
            unplayed.lock().unwrap().add(Unplayed::of(&machine));
        });
        let unplayed = unplayed.into_inner().unwrap();
        eprintln!("direction 2: {unplayed:?}");
        assert!(unplayed.has_each(), "{unplayed:?}");
    }

    /// The part of `tournaments` the environment variable `GACRUX_PART` names, e.g. `1/2` the first
    /// of two, each taking every other tournament; all of them if it is unset or empty.
    ///
    /// # Panics
    /// If the variable names no part.
    fn part<T>(tournaments: Vec<T>) -> Vec<T> {
        let variable = std::env::var("GACRUX_PART").unwrap_or_default();
        if variable.is_empty() {
            return tournaments;
        }
        let (part, parts) = variable
            .split_once('/')
            .and_then(|(part, parts)| Some((part.parse().ok()?, parts.parse::<usize>().ok()?)))
            .filter(|(part, parts)| (1..=*parts).contains(part))
            .unwrap_or_else(|| panic!("GACRUX_PART={variable} is no part, e.g. 1/2"));
        tournaments
            .into_iter()
            .skip(part - 1)
            .step_by(parts)
            .collect()
    }

    /// Each tournament of the corpus that is ours ([`corpus::Tournament::is_ours`]) is one that
    /// bbpPairings pairs as it was paired (a tournament it pairs otherwise is a disagreement of
    /// the corpus with our reference, to be decided), and so does a format of ours.
    #[test]
    #[ignore = "2600 tournaments: minutes"]
    fn the_tournaments_of_the_corpus_are_paired_as_they_were() {
        let Some(bbp) = BbpPairings::from_env("the corpus") else {
            return;
        };
        let Some(corpus) = corpus::from_env("the corpus") else {
            return;
        };
        let ours: Vec<_> = corpus.iter().filter(|t| t.is_ours()).collect();
        let all = ours.len();
        assert!(all > 2500, "{all} tournaments");
        let ours = part(ours);
        let compared = AtomicUsize::new(0);
        in_parallel(&ours, |tournament| {
            let name = &tournament.name;
            let file =
                TrfFile::parse(&tournament.trf).unwrap_or_else(|error| panic!("{name}: {error}"));
            let discrepancies = bbp
                .check(&file)
                .unwrap_or_else(|failure| panic!("{name}: {failure}"));
            assert_eq!(
                discrepancies,
                Vec::<String>::new(),
                "{name}: bbpPairings pairs it otherwise"
            );
            let history = history(&tournament.trf);
            let rounds = compare(name, &history, Box::new(dutch_of(&history)));
            assert_eq!(rounds, history.rounds.len(), "{name}: every round compared");
            compared.fetch_add(rounds, Ordering::Relaxed);
        });
        let compared = compared.into_inner();
        eprintln!(
            "the corpus: {} of {all} tournaments, {compared} rounds compared",
            ours.len()
        );
    }

    #[test]
    #[ignore = "large fields of 100 to 300 players: a minute"]
    fn large_tournaments() {
        let Some(bbp) = BbpPairings::from_env("large tournaments") else {
            return;
        };
        // (whether ours, for bbpPairings to check, else its own; players; rounds; seed), the
        // largest first, so that the threads finish together
        let mut tasks: Vec<(bool, u32, u32, u64)> = [(100, 13), (150, 14), (200, 15), (300, 15)]
            .into_iter()
            .flat_map(|(players, rounds)| (0..3).map(move |seed| (false, players, rounds, seed)))
            .chain(
                [(100, 13), (200, 14), (300, 15)]
                    .into_iter()
                    // seeds that are no multiple of 4 play unplayed games too
                    .flat_map(|(players, rounds)| [1, 2].map(|seed| (true, players, rounds, seed))),
            )
            .collect();
        tasks.sort_by_key(|&(_, players, rounds, _)| std::cmp::Reverse(players * rounds));
        let compared = AtomicUsize::new(0);
        in_parallel(&tasks, |&(ours, players, rounds, seed)| {
            let name = format!("large-{players}-{rounds}-seed-{seed}");
            if ours {
                let scoring = &scorings()[seed as usize % 3];
                let format = Dutch::new(rounds, Some(seed % 2 == 0));
                let machine = play(format, players, scoring, 0.3, seed);
                check(&bbp, &name, &machine);
                assert_eq!(history_of(machine.current()).rounds.len(), rounds as usize);
                return;
            }
            let config = Config {
                players: Some(players),
                rounds: Some(rounds),
                draws: Some(30),
                ..Config::default()
            };
            let history = generated(&bbp, &name, &config, seed)
                .unwrap_or_else(|| panic!("{name}: bbpPairings pairs every round"));
            let rounds = compare(&name, &history, Box::new(dutch_of(&history)));
            assert_eq!(rounds, history.rounds.len(), "{name}");
            compared.fetch_add(rounds, Ordering::Relaxed);
        });
        let compared = compared.into_inner();
        eprintln!("large tournaments: {compared} rounds compared");
        assert!(compared >= 12 * 13 - 12, "{compared}");
    }

    /// A request for the round after a history of any results and byes TRF holds (not following
    /// any system of pairing), numbered without gaps, with points of any kind, some players absent
    /// from that round with a bye they asked for, but not all.
    fn arbitrary_request(rng: &mut StdRng) -> Request {
        // numbered without gaps, as bbpPairings needs
        let players: Vec<Player> = (1..=rng.random_range(2..=16))
            .map(|number| Player {
                id: entrant_id(number),
                number,
            })
            .collect();
        let mut scorings = scorings().to_vec();
        scorings.push(Scoring {
            win: Score::new(2.0),
            loss: Score::new(0.5),
            zero_point_bye: Score::new(0.5),
            pairing_allocated_bye: Score::new(1.5),
            ..Scoring::default()
        });
        let scoring = scorings[rng.random_range(0..scorings.len())];
        let played = rng.random_range(0..=4);
        let rounds = arbitrary_rounds(rng, &players, played as usize);
        let total_rounds = played + rng.random_range(1..=3);
        let byes = [
            Absence::FullPointBye,
            Absence::HalfPointBye,
            Absence::ZeroPointBye,
        ];
        let mut absent = Vec::new();
        for player in &players {
            if rng.random_bool(0.1) {
                absent.push(Unpaired {
                    player: player.id,
                    absence: byes[rng.random_range(0..byes.len())],
                });
            }
        }
        // a round pairing nobody is in TRF a column of byes asked for and blanks: after one, the
        // round to pair has a column only if someone asked for a bye in it
        let pairs_nobody = rounds.last().is_some_and(|round| {
            round.games.is_empty()
                && round
                    .unpaired
                    .iter()
                    .all(|unpaired| unpaired.absence != Absence::PairingAllocatedBye)
        });
        if pairs_nobody && absent.is_empty() {
            absent.push(Unpaired {
                player: players[rng.random_range(0..players.len())].id,
                absence: byes[rng.random_range(0..byes.len())],
            });
        }
        // with nobody to pair, bbpPairings refuses the request or pairs those who asked for a bye
        if absent.len() == players.len() {
            absent.pop();
        }
        let history = History {
            players,
            rounds,
            scoring,
            total_rounds: Some(total_rounds),
            first_colour: Some(if rng.random_bool(0.5) {
                Colour::White
            } else {
                Colour::Black
            }),
        };
        Request { history, absent }
    }
}

/// `count` rounds of any results and byes TRF holds among `players`, not following any system of
/// pairing, maybe without a game, but the first with one: the first round of a competition is
/// paired at the start, before anyone can be marked absent, and without a result it would lead to
/// the next one at the start too (see [`competition_of`]).
fn arbitrary_rounds(rng: &mut StdRng, players: &[Player], count: usize) -> Vec<Round> {
    (0..count)
        .map(|index| {
            loop {
                let round = any_round(rng, players);
                if index > 0 || !round.games.is_empty() {
                    return round;
                }
            }
        })
        .collect()
}

/// A round of any results and byes TRF holds among `players`, maybe without a game.
fn any_round(rng: &mut StdRng, players: &[Player]) -> Round {
    let mut ids: Vec<EntrantId> = players.iter().map(|player| player.id).collect();
    ids.shuffle(rng);
    let absences = [
        Absence::FullPointBye,
        Absence::HalfPointBye,
        Absence::ZeroPointBye,
        Absence::NotPaired,
    ];
    // now and then a round most are absent from, so that some pair one player or nobody
    let absent = if rng.random_bool(0.1) { 0.8 } else { 0.15 };
    let mut round = Round::default();
    let mut to_pair = Vec::new();
    for id in ids {
        if rng.random_bool(absent) {
            round.unpaired.push(Unpaired {
                player: id,
                absence: absences[rng.random_range(0..absences.len())],
            });
        } else {
            to_pair.push(id);
        }
    }
    if to_pair.len() % 2 == 1 {
        round.unpaired.push(Unpaired {
            player: to_pair.pop().expect("an odd number"),
            absence: Absence::PairingAllocatedBye,
        });
    }
    let decided = |result, reason| {
        let decision = Decision::new(result);
        match reason {
            Some(reason) => decision.with_reason(reason),
            None => decision,
        }
    };
    let outcomes = [
        decided(MatchResult::AWins, None),
        decided(MatchResult::BWins, None),
        decided(MatchResult::Draw, None),
        decided(MatchResult::AWins, Some(NOT_RATED)),
        decided(MatchResult::BWins, Some(NOT_RATED)),
        decided(MatchResult::Draw, Some(NOT_RATED)),
        decided(MatchResult::AWins, Some(ResultReason::FORFEIT)),
        decided(MatchResult::BWins, Some(ResultReason::FORFEIT)),
        Decision::new(MatchResult::DoubleForfeit),
    ];
    let order = |id: EntrantId| number_of(players, id);
    for pair in to_pair.chunks(2) {
        let outcome = outcomes[rng.random_range(0..outcomes.len())].clone();
        let forfeited = outcome.is_forfeit();
        // a game forfeited may have been so before the colours were drawn; then side A is the
        // lower starting number
        let coloured = !forfeited || rng.random_bool(0.5);
        let (a, b) = if coloured || order(pair[0]) < order(pair[1]) {
            (pair[0], pair[1])
        } else {
            (pair[1], pair[0])
        };
        round.games.push(Game {
            sides: Sides::new(a, b),
            coloured,
            outcome: Some(outcome),
        });
    }
    round
        .games
        .sort_by_key(|game| order(game.sides.a).min(order(game.sides.b)));
    round
        .unpaired
        .sort_by_key(|unpaired| order(unpaired.player));
    round
}

fn number_of(players: &[Player], id: EntrantId) -> u16 {
    players
        .iter()
        .find(|player| player.id == id)
        .expect("a player")
        .number
}
