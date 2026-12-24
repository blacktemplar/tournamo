use itertools::Itertools;
use uuid::Uuid;
use vec1::vec1;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    Decision, MatchResult, Score,
    entities::{Division, DivisionBuilder},
    plugins::{
        match_format::WinnerOnly,
        metrics_calculator::{MorePoints, PointsCalculator, WinsDrawsLossesCalculator},
        phase_format::{MonsterDyp, SingleElimination},
    },
};

/// A format of the tests deriving everything from the division: once every match is finished,
/// a round of the first in the standings against the second, the third against the fourth and so
/// on, the last of an odd number with a bye; three rounds.
#[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
#[plugin(id = "test::by_standings", label = "by standings")]
struct ByStandings;

#[typetag::serde(name = "test::by_standings")]
impl PhaseFormat for ByStandings {
    fn create_new_matches(&mut self, phase: &DivisionView<'_>) -> Schedule {
        let data = phase.data();
        let played = data.matches().values().map(Match::round).max();
        let round = played.map_or(NonZeroU32::MIN, |round| round.saturating_add(1));
        if round.get() > 3 || !data.matches().values().all(Match::is_finished) {
            return Schedule::default();
        }
        let order = phase
            .standings()
            .iter()
            .map(|standing| standing.ranking().id())
            .collect_vec();
        let mut schedule = Schedule::default();
        for pair in order.chunks(2) {
            match *pair {
                [a, b] => schedule
                    .matches
                    .push(NewMatch::new(vec1![a], vec1![b], round)),
                [alone] => schedule.byes.push(Bye::new(alone, round)),
                _ => unreachable!(),
            }
        }
        schedule
    }
}

/// The entrant of the `n`th player of a [`DivisionBuilder`], from 0.
fn player(n: u128) -> EntrantId {
    EntrantId::new(Uuid::from_u128(n))
}

fn game(a: u128, b: u128) -> Sides<Vec1<EntrantId>> {
    Sides::new(vec1![player(a)], vec1![player(b)])
}

fn division(format: GivenRounds, players: u32) -> Division {
    let mut division = DivisionBuilder::new()
        .format(format)
        .add_ranking(MorePoints)
        .add_metric(WinsDrawsLossesCalculator)
        .add_metric(PointsCalculator::new(Score::ONE, Score::new(0.5)))
        .add_players(players)
        .build();
    division.create_new_matches();
    division
}

fn given(division: &Division) -> &GivenRounds {
    plugin_factory::downcast_ref::<GivenRounds, _>(division.format()).unwrap()
}

/// The matches and byes of `round` in `division`.
fn scheduled(division: &Division, round: u32) -> Pairings {
    let data = division.data();
    let entrant = |ranking: &RankingId| data.rankings()[ranking].entrants()[0];
    let round = NonZeroU32::new(round).unwrap();
    Pairings {
        matches: data
            .matches()
            .values()
            .filter(|m| m.round() == round)
            .map(|m| {
                Sides::new(
                    m.team_a().mapped_ref(entrant),
                    m.team_b().mapped_ref(entrant),
                )
            })
            .collect(),
        byes: data
            .byes()
            .values()
            .filter(|bye| bye.round() == round)
            .map(|bye| entrant(&bye.ranking()))
            .collect(),
        ..Pairings::default()
    }
}

/// Side A wins every open match of `division`, one after the other.
fn play(division: &mut Division) {
    let open = division
        .data()
        .matches()
        .values()
        .filter(|m| !m.is_finished())
        .map(Match::id)
        .collect_vec();
    for id in open {
        division.report_match_result(id, Decision::new(MatchResult::AWins));
    }
}

/// Two rounds of four players, which pair them otherwise than by the standings.
fn two_rounds() -> Vec<Pairings> {
    vec![
        Pairings {
            matches: vec![game(3, 0), game(1, 2)],
            byes: vec![],
            ..Pairings::default()
        },
        Pairings {
            matches: vec![game(0, 2), game(1, 3)],
            byes: vec![],
            ..Pairings::default()
        },
    ]
}

#[test]
fn each_given_round_is_scheduled_once_the_one_before_is_finished() {
    let mut division = division(GivenRounds::new(Box::new(ByStandings), two_rounds()), 4);
    assert!(scheduled(&division, 1).same_as(&two_rounds()[0]));

    let first = division.data().matches().keys().next().copied().unwrap();
    division.report_match_result(first, Decision::new(MatchResult::AWins));
    assert!(scheduled(&division, 2).matches.is_empty());

    play(&mut division);
    assert!(scheduled(&division, 2).same_as(&two_rounds()[1]));
    // side A stays side A
    assert_eq!(scheduled(&division, 2).matches[0], game(0, 2));
}

#[test]
fn the_inner_format_is_asked_on_the_history_before_each_round_and_after_the_last() {
    let mut division = division(GivenRounds::new(Box::new(ByStandings), two_rounds()), 4);
    let answer = |division: &Division, index: usize, round: u32| {
        given(division).answers()[index].round(NonZeroU32::new(round).unwrap())
    };
    // before any result, the standings are the order the players start in
    assert_eq!(given(&division).answers().len(), 1);
    let first = Pairings {
        matches: vec![game(0, 1), game(2, 3)],
        byes: vec![],
        ..Pairings::default()
    };
    assert!(answer(&division, 0, 1).same_as(&first));

    // 3 and 1 won, and the standings say so, not the round given
    play(&mut division);
    assert_eq!(given(&division).answers().len(), 2);
    let second = Pairings {
        matches: vec![game(1, 3), game(0, 2)],
        byes: vec![],
        ..Pairings::default()
    };
    assert!(answer(&division, 1, 2).same_as(&second));

    play(&mut division);
    assert_eq!(given(&division).answers().len(), 3);
    assert_eq!(answer(&division, 2, 3).matches.len(), 2);
    // nothing of the answers was scheduled, and the phase stops after the given rounds
    assert!(scheduled(&division, 3).matches.is_empty());
}

#[test]
fn after_the_given_rounds_the_inner_format_may_go_on() {
    let format = GivenRounds::new(Box::new(ByStandings), two_rounds()).then_inner();
    let mut division = division(format, 4);
    play(&mut division);
    play(&mut division);

    let answer = given(&division).answers()[2].round(NonZeroU32::new(3).unwrap());
    assert!(scheduled(&division, 3).same_as(&answer));
    // and on, no longer asked but playing
    play(&mut division);
    assert_eq!(given(&division).answers().len(), 3);
    assert!(division.data().matches().values().all(Match::is_finished));
}

#[test]
fn a_match_given_without_roles_has_none_where_the_others_have_them() {
    let rounds = vec![Pairings {
        matches: vec![game(0, 1), game(3, 2)],
        without_roles: vec![1],
        ..Pairings::default()
    }];
    let mut division = DivisionBuilder::new()
        .format(GivenRounds::new(Box::new(ByStandings), rounds))
        .sides_have_roles(true)
        .add_players(4)
        .build();
    division.create_new_matches();
    let roles = |a: u128| {
        let r#match = division
            .data()
            .matches()
            .values()
            .find(|m| division.data().rankings()[&m.team_a()[0]].entrants()[0] == player(a))
            .unwrap();
        division.sides_have_roles(r#match)
    };
    assert!(roles(0));
    assert!(!roles(3));
}

#[test]
fn no_match_has_roles_where_the_phase_gives_none() {
    let division = division(GivenRounds::new(Box::new(ByStandings), two_rounds()), 4);
    assert!(
        division
            .data()
            .matches()
            .values()
            .all(|m| !division.sides_have_roles(m))
    );
}

#[test]
fn a_given_bye_goes_to_the_ranking_of_its_entrant() {
    let rounds = vec![Pairings {
        matches: vec![game(2, 0)],
        byes: vec![player(1)],
        ..Pairings::default()
    }];
    let division = division(GivenRounds::new(Box::new(ByStandings), rounds.clone()), 3);
    assert!(scheduled(&division, 1).same_as(&rounds[0]));
    let answer = given(&division).answers()[0].round(NonZeroU32::MIN);
    assert_eq!(answer.byes, [player(2)]);
}

#[test]
fn a_monster_dyp_inside_answers_first_with_its_whole_schedule() {
    let rounds = vec![Pairings {
        matches: vec![Sides::new(
            vec1![player(0), player(1)],
            vec1![player(2), player(3)],
        )],
        byes: vec![],
        ..Pairings::default()
    }];
    let division = division(
        GivenRounds::new(Box::new(MonsterDyp::new(3)), rounds.clone()),
        4,
    );
    assert!(scheduled(&division, 1).same_as(&rounds[0]));

    let mut alone = DivisionBuilder::new()
        .format(MonsterDyp::new(3))
        .add_players(4)
        .build();
    alone.create_new_matches();
    let answer = &given(&division).answers()[0];
    for round in 1..=3 {
        let round_of = answer.round(NonZeroU32::new(round).unwrap());
        assert!(round_of.same_as(&scheduled(&alone, round)), "round {round}");
    }
}

#[test]
fn a_monster_dyp_inside_has_nothing_more_to_answer_once_something_is_scheduled() {
    let rounds = vec![
        Pairings {
            matches: vec![Sides::new(
                vec1![player(0), player(1)],
                vec1![player(2), player(3)]
            )],
            byes: vec![],
            ..Pairings::default()
        };
        2
    ];
    let mut division = division(GivenRounds::new(Box::new(MonsterDyp::new(3)), rounds), 4);
    play(&mut division);
    assert_eq!(given(&division).answers().len(), 2);
    assert!(given(&division).answers()[1].is_empty());
}

#[test]
fn everything_but_scheduling_is_the_inner_formats() {
    let format: Box<dyn PhaseFormat> =
        Box::new(GivenRounds::new(Box::new(MonsterDyp::new(3)), vec![]));
    assert_eq!(format.min_entrants(), 4);
    assert!(!format.reads_seeding());
    assert!(format.allows_draws());
    assert_eq!(
        format.suggestions(&WinnerOnly).ranking.len(),
        MonsterDyp::new(3).suggestions(&WinnerOnly).ranking.len()
    );
    let knockout: Box<dyn PhaseFormat> =
        Box::new(GivenRounds::new(Box::new(SingleElimination::new()), vec![]));
    assert!(!knockout.allows_draws());
}

#[test]
fn the_given_rounds_and_answers_are_saved_with_the_format() {
    let division = division(GivenRounds::new(Box::new(ByStandings), two_rounds()), 4);
    let format: Box<dyn PhaseFormat> = dyn_clone::clone_box(division.format());
    let json: Box<dyn PhaseFormat> =
        serde_json::from_str(&serde_json::to_string(&format).unwrap()).unwrap();
    let postcard: Box<dyn PhaseFormat> =
        postcard::from_bytes(&postcard::to_allocvec(&format).unwrap()).unwrap();
    for read in [json, postcard] {
        let read = plugin_factory::downcast_ref::<GivenRounds, _>(&*read).unwrap();
        assert_eq!(read.rounds, two_rounds());
        assert_eq!(read.answers(), given(&division).answers());
        assert_eq!(read.inner().id(), "test::by_standings");
    }
}
