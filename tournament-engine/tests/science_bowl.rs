//! The double elimination of the National Science Bowl of 2004, as Wikipedia's article on the
//! double-elimination tournament shows it
//! (<https://en.wikipedia.org/wiki/File:NSB-doubleelim-draw-2004.svg>): a bracket somebody else
//! drew and played, which the engine pairs match by match.

use itertools::Itertools;
use tournament_engine::{
    AddEntrant, AddPhase, CompetitionStateMachine, CompetitionTransition, Division, Entrant,
    EntrantId, EntryMeta, Match, MatchResult, PhaseId, PhasePluginsBuilder, ReportMatchResult,
    Seed, SetCompetitionSeed, StartCompetition, Team,
    plugins::{
        metrics_calculator::{
            FewerLosses, LaterElimination, RoundOfEliminationCalculator, WinsDrawsLossesCalculator,
        },
        phase_format::DoubleElimination,
    },
    uuid::Uuid,
};
use vec1::vec1;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// The teams from the best seed to the worst. The Science Bowl gave no seeds; these make the
/// engine's first round that of the Science Bowl. Its games 5 and 6 change places with 7 and 8,
/// since there the losers of the second round dropped into the loser bracket with the halves
/// swapped, not in reverse as here: with that, both are the same bracket.
const SEEDS: [&str; 16] = [
    "George Walton",
    "Ward Melville",
    "Thomas Jefferson",
    "Newton North",
    "Baton Rouge",
    "Poudre",
    "Harker",
    "Chaska",
    "East Brunswick",
    "Smoky Hill",
    "North Hollywood",
    "Iolani",
    "Taylor Allderdice",
    "Woodinville",
    "Montgomery Blair",
    "A&M Consolidated",
];

/// The winner and the loser of every match, by the engine's rounds, which interleave both brackets.
const ROUNDS: [&[(&str, &str)]; 9] = [
    // winner bracket, games 1 to 8
    &[
        ("A&M Consolidated", "George Walton"),
        ("East Brunswick", "Chaska"),
        ("Taylor Allderdice", "Newton North"),
        ("Baton Rouge", "Iolani"),
        ("Thomas Jefferson", "Woodinville"),
        ("Poudre", "North Hollywood"),
        ("Montgomery Blair", "Ward Melville"),
        ("Smoky Hill", "Harker"),
    ],
    &[
        // winner bracket, games 9 to 12
        ("A&M Consolidated", "East Brunswick"),
        ("Baton Rouge", "Taylor Allderdice"),
        ("Thomas Jefferson", "Poudre"),
        ("Montgomery Blair", "Smoky Hill"),
        // loser bracket
        ("George Walton", "Chaska"),
        ("Newton North", "Iolani"),
        ("North Hollywood", "Woodinville"),
        ("Harker", "Ward Melville"),
    ],
    // loser bracket, against the losers of games 9 to 12
    &[
        ("George Walton", "Poudre"),
        ("Smoky Hill", "Newton North"),
        ("North Hollywood", "East Brunswick"),
        ("Taylor Allderdice", "Harker"),
    ],
    &[
        // winner bracket, games 13 and 14
        ("Baton Rouge", "A&M Consolidated"),
        ("Thomas Jefferson", "Montgomery Blair"),
        // loser bracket
        ("Smoky Hill", "George Walton"),
        ("North Hollywood", "Taylor Allderdice"),
    ],
    // loser bracket, games K and L, against the losers of games 13 and 14
    &[
        ("A&M Consolidated", "Smoky Hill"),
        ("Montgomery Blair", "North Hollywood"),
    ],
    &[
        // the final of the winner bracket, game 15
        ("Thomas Jefferson", "Baton Rouge"),
        // loser bracket, game M
        ("A&M Consolidated", "Montgomery Blair"),
    ],
    // the final of the loser bracket, game N
    &[("A&M Consolidated", "Baton Rouge")],
    // the grand final, game 16
    &[("A&M Consolidated", "Thomas Jefferson")],
    // its reset, game 17
    &[("Thomas Jefferson", "A&M Consolidated")],
];

/// The teams by place, those knocked out in the same round sharing theirs. The Science Bowl played
/// one more match for the fifth place, which North Hollywood won against Smoky Hill.
const PLACES: [(u32, &[&str]); 8] = [
    (1, &["Thomas Jefferson"]),
    (2, &["A&M Consolidated"]),
    (3, &["Baton Rouge"]),
    (4, &["Montgomery Blair"]),
    (5, &["North Hollywood", "Smoky Hill"]),
    (7, &["George Walton", "Taylor Allderdice"]),
    (9, &["East Brunswick", "Harker", "Newton North", "Poudre"]),
    (13, &["Chaska", "Iolani", "Ward Melville", "Woodinville"]),
];

fn phase_id() -> PhaseId {
    PhaseId::new(Uuid::from_u128(0))
}

/// The entrant of the team `SEEDS[index]`.
fn entrant(index: usize) -> EntrantId {
    EntrantId::new(Uuid::from_u128(index as u128))
}

fn name(id: EntrantId) -> &'static str {
    let index = (0..SEEDS.len()).find(|&index| entrant(index) == id);
    SEEDS[index.unwrap()]
}

fn apply(machine: &mut CompetitionStateMachine, transition: CompetitionTransition) {
    machine
        .apply_new(transition, EntryMeta::default())
        .unwrap_or_else(|error| panic!("{error}"));
}

fn division(machine: &CompetitionStateMachine) -> &Division {
    &machine.current().phase(&phase_id()).unwrap().divisions()[0]
}

/// The team on the side `side` of `match`.
fn team(division: &Division, r#match: &Match, side: Team) -> &'static str {
    let ranking = &division.data().rankings()[&r#match.rankings_of(side)[0]];
    name(ranking.entrants()[0])
}

#[test]
fn the_national_science_bowl_of_2004_is_paired_and_placed_as_it_was() {
    let entrants = (0..SEEDS.len()).map(entrant);
    let mut machine = CompetitionStateMachine::default();
    apply(
        &mut machine,
        SetCompetitionSeed::new(Seed::new(*b"science bowl")).into(),
    );
    for entrant in entrants.clone() {
        apply(&mut machine, AddEntrant::new(Entrant::new(entrant)).into());
    }
    let plugins = PhasePluginsBuilder::new()
        .format(DoubleElimination::new().with_grand_final_reset())
        .add_ranking(LaterElimination)
        .add_ranking(FewerLosses)
        .add_metric(RoundOfEliminationCalculator)
        .add_metric(WinsDrawsLossesCalculator)
        .build()
        .unwrap();
    apply(&mut machine, AddPhase::new(phase_id(), plugins).into());
    apply(
        &mut machine,
        StartCompetition::new(entrants.map(|entrant| vec1![entrant]).collect()).into(),
    );

    for (round, expected) in (1..).zip(ROUNDS) {
        let division = division(&machine);
        let matches = division
            .data()
            .matches()
            .values()
            .filter(|r#match| r#match.round().get() == round)
            .map(|r#match| {
                let sides = [Team::A, Team::B].map(|side| team(division, r#match, side));
                (r#match.id(), sides)
            })
            .collect_vec();
        let sorted = |sides: [&'static str; 2]| sides.into_iter().sorted().collect_vec();
        assert_eq!(
            matches
                .iter()
                .map(|&(_, sides)| sorted(sides))
                .sorted()
                .collect_vec(),
            expected
                .iter()
                .map(|&(winner, loser)| sorted([winner, loser]))
                .sorted()
                .collect_vec(),
            "round {round}"
        );
        for (id, [side_a, _]) in matches {
            let a_wins = expected.iter().any(|&(winner, _)| winner == side_a);
            let result = if a_wins {
                MatchResult::AWins
            } else {
                MatchResult::BWins
            };
            apply(
                &mut machine,
                ReportMatchResult::new(phase_id(), id, result).into(),
            );
        }
    }

    let division = division(&machine);
    assert_eq!(
        division.data().matches().len(),
        ROUNDS.iter().map(|round| round.len()).sum::<usize>()
    );
    let places = division
        .standings()
        .iter()
        .map(|standing| {
            (
                standing.rank().get(),
                name(standing.ranking().entrants()[0]),
            )
        })
        .sorted()
        .collect_vec();
    let expected = PLACES
        .iter()
        .flat_map(|&(place, teams)| teams.iter().map(move |&team| (place, team)))
        .collect_vec();
    assert_eq!(places, expected);
}
