use Colour::{Black, White};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    Decision, Division, DivisionBuilder, MatchResult, ResultReason,
    plugins::metrics_calculator::{
        PointsByRoundCalculator, PointsCalculator, WinsDrawsLossesCalculator,
        test_utils::{KindedByeSpec, MatchSpec, match_id, phase_with_annotated_matches},
    },
    type_map::TypeMap,
};

fn round(round: u32) -> NonZeroU32 {
    NonZeroU32::new(round).unwrap()
}

/// The points of chess, a bye worth a win.
const CHESS: PointsCalculator =
    PointsCalculator::new(Score::ONE, Score::new(0.5)).with_points_for_bye(Score::ONE);

/// A division of `players` scored as chess, with `matches` and `byes` scheduled.
fn division(players: u32, matches: Vec<MatchSpec>, byes: Vec<KindedByeSpec>) -> Division {
    scored(CHESS, players, matches, byes)
}

/// A division as [`division`] makes it, scored by `points`.
fn scored(
    points: PointsCalculator,
    players: u32,
    matches: Vec<MatchSpec>,
    byes: Vec<KindedByeSpec>,
) -> Division {
    let matches = matches
        .into_iter()
        .map(|r#match| (r#match, TypeMap::new()))
        .collect();
    phase_with_annotated_matches(
        DivisionBuilder::new()
            .add_players(players)
            .add_metric(WinsDrawsLossesCalculator)
            .add_metric(points)
            .add_metric(PointsByRoundCalculator),
        matches,
        byes,
    )
}

/// The ranking of the index `index` in the order of initial unique ranks.
fn ranking(division: &Division, index: usize) -> RankingId {
    let mut rankings: Vec<_> = division.data().rankings().values().collect();
    rankings.sort_by_key(|ranking| ranking.initial_unique_rank());
    rankings[index].id()
}

/// Reports `decision` for the match of `round` between the single rankings `a` and `b`.
fn report(division: &mut Division, round: u32, a: usize, b: usize, decision: impl Into<Decision>) {
    division.report_match_result(match_id(division, round, &[a], &[b]), decision);
}

fn forfeit(result: MatchResult) -> Decision {
    Decision::new(result).with_reason(ResultReason::FORFEIT)
}

/// The state of the ranking `index` before `of`.
fn state(division: &Division, index: usize, of: u32) -> PlayerState {
    PairingState::of(&division.view(), round(of))
        .player(ranking(division, index))
        .unwrap()
        .clone()
}

fn preference(colours: &[Colour]) -> Option<ColourPreference> {
    ColourPreference::of(colours.iter().copied())
}

fn prefers(colour: Colour, strength: Strength) -> Option<ColourPreference> {
    Some(ColourPreference { colour, strength })
}

#[test]
fn without_a_game_there_is_no_colour_preference() {
    assert_eq!(preference(&[]), None);
}

#[test]
fn a_colour_difference_of_0_prefers_the_other_colour_than_last_mildly() {
    assert_eq!(preference(&[White, Black]), prefers(White, Strength::Mild));
    assert_eq!(
        preference(&[Black, Black, White, White]),
        prefers(Black, Strength::Absolute),
        "two of the same colour last are more"
    );
}

#[test]
fn a_colour_difference_of_1_prefers_the_colour_played_less_strongly() {
    assert_eq!(preference(&[White]), prefers(Black, Strength::Strong));
    assert_eq!(
        preference(&[Black, White, Black]),
        prefers(White, Strength::Strong)
    );
}

#[test]
fn two_games_of_a_colour_last_prefer_the_other_absolutely() {
    assert_eq!(
        preference(&[White, Black, Black]),
        prefers(White, Strength::Absolute)
    );
    // the colour difference would prefer white
    assert_eq!(
        preference(&[Black, Black, Black, White, White]),
        prefers(Black, Strength::Absolute)
    );
}

#[test]
fn a_colour_difference_beyond_1_prefers_the_colour_played_less_absolutely() {
    assert_eq!(
        preference(&[White, White]),
        prefers(Black, Strength::Absolute)
    );
    // even where the two last games would ask for the other one
    assert_eq!(
        preference(&[Black, Black, Black, Black, White, White]),
        prefers(White, Strength::Absolute)
    );
}

#[test]
fn the_score_counts_the_rounds_before_alone() {
    let mut division = division(
        3,
        vec![(1, vec![0], vec![1]), (2, vec![0], vec![2])],
        vec![(2, 1, ByeKind::Absence(AbsenceKind::FullPointBye))],
    );
    report(&mut division, 1, 0, 1, MatchResult::Draw);
    report(&mut division, 2, 0, 2, MatchResult::AWins);

    assert_eq!(state(&division, 0, 2).score(), Score::new(0.5));
    assert_eq!(state(&division, 1, 2).score(), Score::new(0.5));
    assert_eq!(state(&division, 0, 3).score(), Score::new(1.5));
    assert_eq!(state(&division, 1, 3).score(), Score::new(1.5));
}

#[test]
fn the_games_are_those_played_by_round_with_their_colours() {
    let mut division = division(
        3,
        vec![
            (2, vec![2], vec![0]),
            (1, vec![0], vec![1]),
            (3, vec![0], vec![2]),
        ],
        vec![],
    );
    report(&mut division, 2, 2, 0, MatchResult::Draw);
    report(&mut division, 1, 0, 1, MatchResult::AWins);
    report(&mut division, 3, 0, 2, forfeit(MatchResult::AWins));

    let player = state(&division, 0, 4);

    let opponent = |index| ranking(&division, index);
    assert_eq!(
        player.games(),
        [
            Game {
                round: round(1),
                opponent: opponent(1),
                colour: White
            },
            Game {
                round: round(2),
                opponent: opponent(2),
                colour: Black
            },
        ]
    );
    assert!(player.has_played(opponent(2)));
    assert_eq!(player.colour_difference(), 0);
    assert_eq!(player.colour_preference(), prefers(White, Strength::Mild));
    // the forfeit is no game
    assert_eq!(state(&division, 2, 4).games().len(), 1);
}

#[test]
fn a_game_floats_the_higher_score_down_and_the_lower_up() {
    let mut division = division(
        4,
        vec![
            (1, vec![0], vec![1]),
            (1, vec![2], vec![3]),
            (2, vec![0], vec![2]),
            (2, vec![1], vec![3]),
        ],
        vec![],
    );
    report(&mut division, 1, 0, 1, MatchResult::AWins);
    report(&mut division, 1, 2, 3, MatchResult::Draw);
    report(&mut division, 2, 0, 2, MatchResult::AWins);
    report(&mut division, 2, 1, 3, MatchResult::BWins);

    let floats = |index| {
        let player = state(&division, index, 3);
        [player.float_in(round(1)), player.float_in(round(2))]
    };
    assert_eq!(floats(0), [None, Some(Float::Down)]);
    assert_eq!(floats(1), [None, Some(Float::Up)]);
    assert_eq!(floats(2), [None, Some(Float::Up)]);
    assert_eq!(floats(3), [None, Some(Float::Down)]);
    assert_eq!(state(&division, 0, 3).float_in(round(3)), None);
}

#[test]
fn a_round_not_played_floats_down_where_it_gained_points() {
    let mut division = division(
        8,
        vec![(1, vec![0], vec![1]), (1, vec![2], vec![3])],
        vec![
            (1, 4, ByeKind::Allocated),
            (1, 5, ByeKind::Absence(AbsenceKind::HalfPointBye)),
            (1, 6, ByeKind::Absence(AbsenceKind::ZeroPointBye)),
            (1, 7, ByeKind::Absence(AbsenceKind::Absent)),
        ],
    );
    report(&mut division, 1, 0, 1, forfeit(MatchResult::AWins));
    report(&mut division, 1, 2, 3, MatchResult::DoubleForfeit);

    let floats: Vec<_> = (0..8)
        .map(|index| state(&division, index, 2).float_in(round(1)))
        .collect();
    let down = Some(Float::Down);
    assert_eq!(floats, [down, None, None, None, down, down, None, None]);
}

/// As a loss scores, so a round not played that gains no more is no float.
#[test]
fn a_round_not_played_floats_down_where_it_gained_more_than_a_loss() {
    let three_two_one = PointsCalculator::new(Score::new(3.0), Score::new(2.0))
        .with_points_for_losses(Score::ONE, Score::ONE)
        .with_points_for_bye(Score::ONE);
    let mut division = scored(
        three_two_one,
        5,
        vec![(1, vec![0], vec![1]), (1, vec![2], vec![3])],
        vec![(1, 4, ByeKind::Allocated)],
    );
    report(&mut division, 1, 0, 1, forfeit(MatchResult::AWins));
    report(&mut division, 1, 2, 3, MatchResult::DoubleForfeit);

    let floats: Vec<_> = (0..5)
        .map(|index| state(&division, index, 2).float_in(round(1)))
        .collect();
    assert_eq!(floats, [Some(Float::Down), None, None, None, None]);
}

#[test]
fn a_bye_or_a_point_without_playing_takes_the_pairing_allocated_bye() {
    let mut division = division(
        9,
        vec![
            (1, vec![0], vec![1]),
            (1, vec![2], vec![3]),
            (1, vec![4], vec![5]),
        ],
        vec![
            (1, 6, ByeKind::Allocated),
            (1, 7, ByeKind::Absence(AbsenceKind::FullPointBye)),
            (1, 8, ByeKind::Absence(AbsenceKind::HalfPointBye)),
        ],
    );
    report(&mut division, 1, 0, 1, forfeit(MatchResult::AWins));
    report(&mut division, 1, 2, 3, MatchResult::AWins);
    report(&mut division, 1, 4, 5, MatchResult::DoubleForfeit);

    let eligible: Vec<_> = (0..9)
        .map(|index| state(&division, index, 2).is_eligible_for_bye())
        .collect();
    assert_eq!(
        eligible,
        [false, true, true, true, true, true, false, false, true]
    );
    assert!(
        state(&division, 6, 1).is_eligible_for_bye(),
        "a bye of the round paired is not before it"
    );
}
