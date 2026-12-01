#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    entities::{
        AbsenceKind, ByeKind, Division, DivisionBuilder, MatchResult,
        details::{Decision, Part, ResultReason},
    },
    plugins::metrics_calculator::{
        PointsCalculator, WinsDrawsLossesCalculator,
        test_utils::{self, KindedByeSpec, MatchSpec, match_id, metric_ref_of},
    },
    type_map::TypeMap,
};

/// The scoring of most association football leagues, whose byes score nothing.
const THREE_ONE: PointsCalculator = PointsCalculator::new(Score::new(3.0), Score::ONE);

fn round(round: u32) -> NonZeroU32 {
    NonZeroU32::new(round).unwrap()
}

/// The points by round of `rounds`, each a round and the points gained in it.
fn by_round(rounds: &[(u32, f64)]) -> PointsByRound {
    PointsByRound(
        rounds
            .iter()
            .map(|&(of, points)| (round(of), Score::new(points)))
            .collect(),
    )
}

/// A division of `players` scoring by `points`, with `matches` and `byes` scheduled.
fn division_with(
    players: u32,
    points: PointsCalculator,
    matches: Vec<MatchSpec>,
    byes: Vec<KindedByeSpec>,
) -> Division {
    let matches = matches
        .into_iter()
        .map(|r#match| (r#match, TypeMap::new()))
        .collect();
    test_utils::phase_with_annotated_matches(
        DivisionBuilder::new()
            .add_players(players)
            .add_metric(WinsDrawsLossesCalculator)
            .add_metric(points)
            .add_metric(PointsByRoundCalculator),
        matches,
        byes,
    )
}

fn of(division: &Division, ranking: usize) -> &PointsByRound {
    metric_ref_of(division, ranking)
}

/// Reports `decision` for the match of `round` between the single rankings `a` and `b`.
fn report(division: &mut Division, round: u32, a: usize, b: usize, decision: impl Into<Decision>) {
    division.report_match_result(match_id(division, round, &[a], &[b]), decision);
}

#[test]
fn every_round_holds_what_its_result_gained_also_nothing() {
    let mut division = division_with(
        2,
        THREE_ONE,
        vec![(1, vec![0], vec![1]), (2, vec![0], vec![1])],
        vec![],
    );

    report(&mut division, 1, 0, 1, MatchResult::AWins);
    report(&mut division, 2, 0, 1, MatchResult::Draw);

    assert_eq!(*of(&division, 0), by_round(&[(1, 3.0), (2, 1.0)]));
    assert_eq!(*of(&division, 1), by_round(&[(1, 0.0), (2, 1.0)]));
}

#[test]
fn the_rounds_stay_in_order_whatever_order_the_results_come_in() {
    let mut division = division_with(
        2,
        THREE_ONE,
        vec![(1, vec![0], vec![1]), (2, vec![0], vec![1])],
        vec![],
    );

    report(&mut division, 2, 0, 1, MatchResult::BWins);
    report(&mut division, 1, 0, 1, MatchResult::AWins);

    assert_eq!(*of(&division, 1), by_round(&[(1, 0.0), (2, 3.0)]));
}

#[test]
fn a_forfeit_gains_what_the_points_give_it() {
    let mut division = division_with(
        4,
        THREE_ONE.with_points_for_losses(Score::ZERO, Score::new(-1.0)),
        vec![(1, vec![0], vec![1]), (1, vec![2], vec![3])],
        vec![],
    );

    report(
        &mut division,
        1,
        0,
        1,
        Decision::new(MatchResult::AWins).with_reason(ResultReason::FORFEIT),
    );
    report(&mut division, 1, 2, 3, MatchResult::DoubleForfeit);

    assert_eq!(*of(&division, 0), by_round(&[(1, 3.0)]));
    assert_eq!(*of(&division, 1), by_round(&[(1, -1.0)]));
    assert_eq!(*of(&division, 2), by_round(&[(1, -1.0)]));
    assert_eq!(*of(&division, 3), by_round(&[(1, -1.0)]));
}

#[test]
fn every_kind_of_bye_gains_what_the_points_give_it() {
    let byes = vec![
        (1, 0, ByeKind::Allocated),
        (1, 1, ByeKind::Absence(AbsenceKind::FullPointBye)),
        (1, 2, ByeKind::Absence(AbsenceKind::HalfPointBye)),
        (1, 3, ByeKind::Absence(AbsenceKind::ZeroPointBye)),
        (1, 4, ByeKind::Absence(AbsenceKind::Absent)),
    ];
    let division = division_with(
        5,
        THREE_ONE.with_points_for_bye(Score::new(2.0)),
        vec![],
        byes,
    );

    let gained: Vec<_> = (0..5)
        .map(|ranking| of(&division, ranking).clone())
        .collect();
    assert_eq!(
        gained,
        [
            by_round(&[(1, 2.0)]),
            by_round(&[(1, 1.0)]),
            by_round(&[(1, 0.5)]),
            by_round(&[(1, 0.0)]),
            by_round(&[(1, 0.0)]),
        ]
    );
}

#[test]
fn every_ranking_of_a_team_gains_the_points() {
    let mut division = division_with(4, THREE_ONE, vec![(1, vec![0, 1], vec![2, 3])], vec![]);

    let match_id = match_id(&division, 1, &[0, 1], &[2, 3]);
    division.report_match_result(match_id, MatchResult::AWins);

    assert_eq!(*of(&division, 1), by_round(&[(1, 3.0)]));
    assert_eq!(*of(&division, 3), by_round(&[(1, 0.0)]));
}

#[test]
fn a_correction_counts_the_rounds_anew() {
    let mut division = division_with(
        2,
        THREE_ONE,
        vec![(1, vec![0], vec![1]), (2, vec![0], vec![1])],
        vec![],
    );
    report(&mut division, 1, 0, 1, MatchResult::AWins);
    report(&mut division, 2, 0, 1, MatchResult::AWins);

    let calculators = division.plugins().metrics().clone();
    division.correct(
        match_id(&division, 1, &[0], &[1]),
        Part::new().with_decision(MatchResult::Draw),
        calculators,
    );

    assert_eq!(*of(&division, 0), by_round(&[(1, 1.0), (2, 3.0)]));
    assert_eq!(*of(&division, 1), by_round(&[(1, 1.0), (2, 0.0)]));
}

#[test]
fn the_points_before_a_round_add_up_those_of_the_rounds_before() {
    let points = by_round(&[(1, 1.0), (2, 0.5), (4, 1.0)]);

    assert_eq!(points.before(round(1)), Score::ZERO);
    assert_eq!(points.before(round(3)), Score::new(1.5));
    assert_eq!(points.before(round(4)), Score::new(1.5));
    assert_eq!(points.before(round(5)), Score::new(2.5));
    assert_eq!(points.of(round(2)), Some(Score::new(0.5)));
    assert_eq!(points.of(round(3)), None);
}

#[test]
fn a_second_match_in_a_round_adds_to_its_points() {
    let mut points = by_round(&[(1, 1.0)]);

    points.add(round(1), Score::new(0.5));
    points.add(round(3), Score::ONE);
    points.add(round(2), Score::ZERO);

    assert_eq!(points, by_round(&[(1, 1.5), (2, 0.0), (3, 1.0)]));
}
