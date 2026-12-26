//! Rankings absent from rounds: byes asked for, absences, and the forfeits they lead to.

use std::num::NonZeroU32;

use itertools::Itertools;
use serde::{Deserialize, Serialize};
use tournament_engine::{
    Absence, AbsenceKind, AddEntrant, AddPhase, Bye, ByeKind, CompetitionStateMachine,
    CompetitionStateMachineExt, CompetitionTransition, Decision, Division, DivisionView, Entrant,
    EntrantId, EntryMeta, MarkAbsent, Match, MatchId, MatchResult, NewMatch, PairRound, PhaseId,
    PhasePluginsBuilder, RankingId, ReportMatchResult, ResultReason, Score, StartCompetition, Team,
    WithdrawEntrant,
    plugin_factory::{Plugin, register},
    plugins::{
        metrics_calculator::{
            PointsByRoundCalculator, WinsDrawsLosses, WinsDrawsLossesCalculator,
            points::{Points, PointsCalculator},
        },
        phase_format::{
            DoubleElimination, Dutch, MonsterDyp, PhaseFormat, Schedule, SingleElimination,
        },
    },
    transitions::{
        Change, ChangeAbsenceError, Conflict, Conflicting, MarkAbsentError, OverAbsenceError,
        PairRoundError, UnpairRoundError,
    },
    undoable_state_machine::{SessionHistory, Transition},
    uuid::Uuid,
};
use vec1::vec1;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn phase_id() -> PhaseId {
    PhaseId::new(Uuid::from_u128(0xab5))
}

fn round(round: u32) -> NonZeroU32 {
    NonZeroU32::new(round).unwrap()
}

/// A started competition of `entrants` entrants playing a phase of `plugins`.
fn started(entrants: u128, plugins: PhasePluginsBuilder) -> CompetitionStateMachine {
    let mut machine = CompetitionStateMachine::default();
    for entrant in 0..entrants {
        let entrant = Entrant::new(EntrantId::new(Uuid::from_u128(entrant)));
        machine
            .apply_new(AddEntrant::new(entrant).into(), EntryMeta::default())
            .unwrap();
    }
    machine
        .apply_new(
            AddPhase::new(phase_id(), plugins.build().unwrap()).into(),
            EntryMeta::default(),
        )
        .unwrap();
    machine
        .apply_new(StartCompetition::default().into(), EntryMeta::default())
        .unwrap();
    machine
}

fn division(machine: &CompetitionStateMachine) -> &Division {
    &machine.current().phases()[&phase_id()].divisions()[0]
}

/// The ranking at `index` in the order the division started with.
fn ranking(machine: &CompetitionStateMachine, index: usize) -> RankingId {
    *division(machine)
        .data()
        .rankings()
        .keys()
        .nth(index)
        .unwrap()
}

/// The matches of `ranking` in `round`.
fn matches_of(machine: &CompetitionStateMachine, ranking: RankingId, round: u32) -> Vec<&Match> {
    division(machine)
        .data()
        .matches()
        .values()
        .filter(|m| m.round().get() == round && m.rankings().any(|r| *r == ranking))
        .collect()
}

/// The one match of `ranking` in `round`.
#[track_caller]
fn match_of(machine: &CompetitionStateMachine, ranking: RankingId, round: u32) -> &Match {
    let [only] = matches_of(machine, ranking, round)[..] else {
        panic!("one match of the ranking in round {round}");
    };
    only
}

/// `ranking` absent of `kind` from the round `from` until `until`.
fn absence(ranking: RankingId, from: u32, until: Option<u32>, kind: AbsenceKind) -> Absence {
    Absence::new(ranking, round(from), until.map(round), kind)
}

fn mark(machine: &mut CompetitionStateMachine, absence: Absence) {
    machine
        .apply_new(
            MarkAbsent::new(phase_id(), absence).into(),
            EntryMeta::default(),
        )
        .unwrap();
}

#[track_caller]
fn refusal(machine: &CompetitionStateMachine, absence: Absence) -> MarkAbsentError {
    let error = CompetitionTransition::from(MarkAbsent::new(phase_id(), absence))
        .check_applicable(machine.current())
        .expect_err("the absence is refused");
    match error.downcast::<MarkAbsentError>() {
        Ok(error) => *error,
        Err(error) => panic!("refused for another reason: {error}"),
    }
}

fn report(machine: &mut CompetitionStateMachine, r#match: MatchId, result: MatchResult) {
    let report = ReportMatchResult::new(phase_id(), r#match, result);
    machine
        .apply_new(report.into(), EntryMeta::default())
        .unwrap();
}

/// How a match is lost by forfeit by `team`.
fn forfeited_by(team: Team) -> Decision {
    let result = match team {
        Team::A => MatchResult::BWins,
        Team::B => MatchResult::AWins,
    };
    Decision::new(result).with_reason(ResultReason::FORFEIT)
}

#[test]
fn an_open_match_of_a_round_absent_from_is_lost_by_forfeit() {
    let mut machine = started(4, PhasePluginsBuilder::new());
    let absent = ranking(&machine, 0);

    mark(
        &mut machine,
        absence(absent, 2, Some(2), AbsenceKind::Absent),
    );

    let forfeited = match_of(&machine, absent, 2);
    let team = forfeited.team_of(&absent).unwrap();
    assert_eq!(forfeited.decision(), Some(&forfeited_by(team)));
    assert!(!match_of(&machine, absent, 1).is_finished());
    assert!(!match_of(&machine, absent, 3).is_finished());
}

#[test]
fn an_absence_to_the_end_forfeits_every_match_left() {
    let mut machine = started(4, PhasePluginsBuilder::new());
    let absent = ranking(&machine, 0);
    let first = match_of(&machine, absent, 1).id();
    report(&mut machine, first, MatchResult::Draw);

    mark(&mut machine, absence(absent, 2, None, AbsenceKind::Absent));

    let result = |round| match_of(&machine, absent, round).decision().cloned();
    assert_eq!(result(1).map(|d| d.result()), Some(MatchResult::Draw));
    assert!(result(2).unwrap().is_forfeit());
    assert!(result(3).unwrap().is_forfeit());
}

/// The opponent of `ranking` in its match of `round`.
fn opponent(machine: &CompetitionStateMachine, ranking: RankingId, round: u32) -> RankingId {
    match_of(machine, ranking, round)
        .rankings()
        .copied()
        .find(|r| *r != ranking)
        .unwrap()
}

#[test]
fn a_match_both_sides_are_absent_from_is_a_double_forfeit() {
    let mut machine = started(
        4,
        PhasePluginsBuilder::new().add_metric(WinsDrawsLossesCalculator),
    );
    let first = ranking(&machine, 0);
    let opponent = opponent(&machine, first, 1);
    mark(
        &mut machine,
        absence(opponent, 1, Some(1), AbsenceKind::Absent),
    );

    mark(&mut machine, absence(first, 1, None, AbsenceKind::Absent));

    let decision = match_of(&machine, first, 1).decision().unwrap();
    assert_eq!(decision.result(), MatchResult::DoubleForfeit);
    // the opponent's win counted no more
    let record = |ranking| {
        *division(&machine).data().rankings()[&ranking]
            .metric::<WinsDrawsLosses>()
            .unwrap()
    };
    assert_eq!((record(first).wins, record(first).losses), (0, 3));
    assert_eq!(record(opponent).forfeit_losses, 1);
}

#[test]
fn a_round_played_cannot_be_covered() {
    let mut machine = started(4, PhasePluginsBuilder::new());
    let absent = ranking(&machine, 0);
    let first = match_of(&machine, absent, 1).id();
    report(&mut machine, first, MatchResult::AWins);

    let refused = refusal(&machine, absence(absent, 1, Some(2), AbsenceKind::Absent));

    assert!(matches!(refused, MarkAbsentError::Played(r) if r == round(1)));
}

#[test]
fn a_bye_cannot_be_asked_for_a_round_paired() {
    let machine = monster_dyp();
    let absent = ranking(&machine, 0);

    let refused = refusal(
        &machine,
        absence(absent, 1, Some(2), AbsenceKind::HalfPointBye),
    );

    assert!(matches!(refused, MarkAbsentError::Paired(r) if r == round(1)));
}

#[test]
fn a_bye_cannot_be_asked_for_a_round_with_a_bye() {
    let mut machine = unpaired_monster_dyp(5);
    pair(&mut machine);
    let absent = bye_in_round_1(&machine);

    let refused = refusal(
        &machine,
        absence(absent, 1, None, AbsenceKind::HalfPointBye),
    );

    assert!(matches!(refused, MarkAbsentError::Paired(r) if r == round(1)));
}

/// The one ranking with a bye in round 1.
fn bye_in_round_1(machine: &CompetitionStateMachine) -> RankingId {
    let byes = division(machine).data().byes().values();
    byes.filter(|bye| bye.round() == round(1))
        .map(Bye::ranking)
        .exactly_one()
        .unwrap()
}

#[test]
fn an_absence_takes_the_place_of_the_bye_of_a_round_robin() {
    for index in 0..5 {
        let mut machine = started(5, PhasePluginsBuilder::new());
        let absent = ranking(&machine, index);

        mark(&mut machine, absence(absent, 1, None, AbsenceKind::Absent));

        let data = division(&machine).data();
        let forfeited = data
            .matches()
            .values()
            .filter(|m| data.is_decided_by_absence(m));
        assert_eq!(forfeited.count(), 4);
        let byes = data.byes().values().filter(|bye| bye.ranking() == absent);
        assert_eq!(
            byes.map(Bye::kind).collect_vec(),
            [ByeKind::Absence(AbsenceKind::Absent)]
        );
    }
}

#[test]
fn a_bye_that_counted_counts_no_more_once_absent() {
    let mut machine = unpaired_monster_dyp(5);
    pair(&mut machine);
    let absent = bye_in_round_1(&machine);
    let counted = |machine: &CompetitionStateMachine| {
        let rankings = division(machine).data().rankings();
        let record = rankings[&absent].metric::<WinsDrawsLosses>().unwrap();
        (record.byes, record.absences)
    };
    assert_eq!(counted(&machine), (1, 0));

    mark(
        &mut machine,
        absence(absent, 1, Some(1), AbsenceKind::Absent),
    );

    assert_eq!(counted(&machine), (0, 1));
}

#[test]
fn a_ranking_with_a_bye_in_a_knockout_is_absent_from_its_round_on() {
    let mut machine = started(
        3,
        PhasePluginsBuilder::new().format(SingleElimination::new()),
    );
    let absent = bye_in_round_1(&machine);
    let semifinal = *division(&machine).data().matches().keys().next().unwrap();

    mark(&mut machine, absence(absent, 1, None, AbsenceKind::Absent));
    let mut byes = division(&machine).data().byes().values();
    assert!(
        byes.all(|bye| bye.kind() == ByeKind::Allocated),
        "they move on by the bye"
    );
    report(&mut machine, semifinal, MatchResult::AWins);

    let r#final = match_of(&machine, absent, 2);
    let team = r#final.team_of(&absent).unwrap();
    assert_eq!(r#final.decision(), Some(&forfeited_by(team)));
}

#[test]
fn a_format_pairing_every_round_ahead_takes_no_bye_asked_for() {
    let machine = started(4, PhasePluginsBuilder::new());

    let refused = refusal(
        &machine,
        absence(ranking(&machine, 0), 4, None, AbsenceKind::FullPointBye),
    );

    assert!(matches!(refused, MarkAbsentError::ByesNotTaken));
}

#[test]
fn a_ranking_is_absent_from_a_round_once() {
    let mut machine = started(4, PhasePluginsBuilder::new());
    let absent = ranking(&machine, 0);
    mark(
        &mut machine,
        absence(absent, 2, Some(3), AbsenceKind::Absent),
    );

    let refused = refusal(&machine, absence(absent, 1, Some(2), AbsenceKind::Absent));

    assert!(matches!(refused, MarkAbsentError::AlreadyAbsent(r) if r == round(2)));
}

#[test]
fn an_absence_ends_no_earlier_than_it_starts() {
    let machine = started(4, PhasePluginsBuilder::new());

    let refused = refusal(
        &machine,
        absence(ranking(&machine, 0), 3, Some(2), AbsenceKind::Absent),
    );

    assert!(matches!(refused, MarkAbsentError::NoRounds));
}

#[test]
fn a_knockout_forfeits_a_match_it_pairs_an_absent_ranking_in() {
    let mut machine = started(
        4,
        PhasePluginsBuilder::new().format(SingleElimination::new()),
    );
    let absent = ranking(&machine, 0);
    let semifinal = match_of(&machine, absent, 1).id();
    let team = match_of(&machine, absent, 1).team_of(&absent).unwrap();
    let won = match team {
        Team::A => MatchResult::AWins,
        Team::B => MatchResult::BWins,
    };

    mark(&mut machine, absence(absent, 2, None, AbsenceKind::Absent));
    report(&mut machine, semifinal, won);
    let other = division(&machine)
        .data()
        .matches()
        .values()
        .find(|m| m.round() == round(1) && !m.is_finished())
        .unwrap()
        .id();
    report(&mut machine, other, MatchResult::AWins);

    // the bracket pairs the final as it must, which the absent side loses at once
    let r#final = match_of(&machine, absent, 2);
    let team = r#final.team_of(&absent).unwrap();
    assert_eq!(r#final.decision(), Some(&forfeited_by(team)));
    assert!(division(&machine).data().is_decided_by_absence(r#final));
}

/// Pairs the rankings two by two, in the order they start with, in round 1 and again in round 2,
/// the last of an odd number with a bye, saying nothing of double forfeits.
#[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
#[plugin(id = "absences_test::two_rounds", label = "two rounds")]
struct TwoRounds;

#[register]
impl PhaseFormat for TwoRounds {
    fn create_new_matches(&mut self, phase: &DivisionView<'_>) -> Schedule {
        let data = phase.data();
        let round = match data.matches().values().map(Match::round).max() {
            None => round(1),
            Some(last) if last == round(1) && data.matches().values().all(Match::is_finished) => {
                round(2)
            }
            Some(_) => return Schedule::default(),
        };
        let mut pairs = data.rankings().keys().tuples();
        let matches = pairs
            .by_ref()
            .map(|(a, b)| NewMatch::new(vec1![*a], vec1![*b], round))
            .collect();
        let byes = pairs
            .into_buffer()
            .map(|ranking| Bye::new(*ranking, round))
            .collect();
        Schedule { matches, byes }
    }
}

#[test]
fn a_format_without_double_forfeits_takes_absences_only_of_rounds_paired() {
    let machine = started(4, PhasePluginsBuilder::new().format(TwoRounds));
    let absent = ranking(&machine, 0);

    let refused = refusal(&machine, absence(absent, 1, Some(2), AbsenceKind::Absent));
    assert!(matches!(refused, MarkAbsentError::NotPaired(r) if r == round(2)));
    let refused = refusal(&machine, absence(absent, 1, None, AbsenceKind::Absent));
    assert!(matches!(refused, MarkAbsentError::NotPaired(r) if r == round(1)));
}

#[test]
fn a_format_without_double_forfeits_takes_an_absence_of_a_round_with_a_bye() {
    let mut machine = started(5, PhasePluginsBuilder::new().format(TwoRounds));
    let absent = bye_in_round_1(&machine);

    let refused = refusal(&machine, absence(absent, 1, Some(2), AbsenceKind::Absent));
    assert!(matches!(refused, MarkAbsentError::NotPaired(r) if r == round(2)));
    mark(
        &mut machine,
        absence(absent, 1, Some(1), AbsenceKind::Absent),
    );
}

/// A Monster DYP of eight entrants, drawn round by round, scoring the points.
fn monster_dyp() -> CompetitionStateMachine {
    let mut machine = unpaired_monster_dyp(8);
    pair(&mut machine);
    machine
}

/// A started competition of `entrants` entrants playing a Monster DYP in the Swiss system, nothing
/// drawn.
fn unpaired_monster_dyp(entrants: u128) -> CompetitionStateMachine {
    started(
        entrants,
        PhasePluginsBuilder::new()
            .format(MonsterDyp::new(3).swiss())
            .add_metric(WinsDrawsLossesCalculator)
            .add_metric(PointsCalculator::new(Score::ONE, Score::new(0.5))),
    )
}

/// Pairs the round the division of `machine` pairs next.
#[track_caller]
fn pair(machine: &mut CompetitionStateMachine) {
    let round = division(machine).round_to_pair().expect("a round to pair");
    machine
        .apply_new(
            PairRound::new(phase_id(), 0, round).into(),
            EntryMeta::default(),
        )
        .unwrap();
}

/// Reports every open match of `machine` as won by side A.
fn play_round(machine: &mut CompetitionStateMachine) {
    let open: Vec<_> = division(machine)
        .data()
        .matches()
        .values()
        .filter(|m| !m.is_finished())
        .map(Match::id)
        .collect();
    for id in open {
        let report = ReportMatchResult::new(phase_id(), id, MatchResult::AWins);
        machine
            .apply_new(report.into(), EntryMeta::default())
            .unwrap();
    }
}

#[test]
fn a_format_pairing_round_by_round_leaves_out_who_asked_for_a_bye() {
    let mut machine = monster_dyp();
    let absent = ranking(&machine, 0);
    mark(
        &mut machine,
        absence(absent, 2, Some(2), AbsenceKind::HalfPointBye),
    );

    play_round(&mut machine);
    pair(&mut machine);

    assert!(matches_of(&machine, absent, 2).is_empty());
    let byes: Vec<_> = division(&machine)
        .data()
        .byes()
        .values()
        .filter(|bye| bye.round() == round(2))
        .map(|bye| (bye.ranking(), bye.kind()))
        .collect();
    // with seven left, three sit out besides
    assert_eq!(byes.len(), 4);
    assert!(byes.contains(&(absent, ByeKind::Absence(AbsenceKind::HalfPointBye))));
    let points = division(&machine).data().rankings()[&absent]
        .metric::<Points>()
        .unwrap();
    assert_eq!(points.total() - points.of_matches(), Score::new(0.5));

    play_round(&mut machine);
    pair(&mut machine);
    assert_eq!(matches_of(&machine, absent, 3).len(), 1);
}

/// The rounds of the matches of `machine`, and those of its byes, each once.
fn rounds_scheduled(machine: &CompetitionStateMachine) -> (Vec<u32>, Vec<u32>) {
    let data = division(machine).data();
    (
        data.matches()
            .values()
            .map(|m| m.round().get())
            .unique()
            .collect(),
        data.byes()
            .values()
            .map(|b| b.round().get())
            .unique()
            .collect(),
    )
}

#[test]
fn a_round_of_byes_alone_is_followed_by_the_next_when_asked() {
    let mut machine = monster_dyp();
    // three present, too few for a match
    for index in 3..8 {
        let absent = ranking(&machine, index);
        mark(
            &mut machine,
            absence(absent, 2, Some(2), AbsenceKind::Absent),
        );
    }

    play_round(&mut machine);
    pair(&mut machine);

    assert_eq!(rounds_scheduled(&machine), (vec![1], vec![2]));
    assert_eq!(division(&machine).round_to_pair(), Some(round(3)));
    pair(&mut machine);
    assert_eq!(rounds_scheduled(&machine), (vec![1, 3], vec![2]));
    let byes = division(&machine).data().byes().values();
    let (present, absent): (Vec<_>, Vec<_>) =
        byes.partition(|bye| bye.kind() == ByeKind::Allocated);
    assert_eq!((present.len(), absent.len()), (3, 5));
    assert!(
        division(&machine)
            .data()
            .byes()
            .values()
            .all(|bye| bye.is_reached())
    );
}

#[test]
fn a_round_of_one_player_present_is_followed_by_the_next_when_asked() {
    let mut machine = started(
        4,
        PhasePluginsBuilder::new()
            .format(Dutch::new(3, None))
            .add_metric(WinsDrawsLossesCalculator)
            .add_metric(PointsCalculator::new(Score::ONE, Score::new(0.5)))
            .add_metric(PointsByRoundCalculator),
    );
    pair(&mut machine);
    for index in 1..4 {
        let absent = ranking(&machine, index);
        mark(
            &mut machine,
            absence(absent, 2, Some(2), AbsenceKind::Absent),
        );
    }

    play_round(&mut machine);
    pair(&mut machine);
    pair(&mut machine);

    assert_eq!(rounds_scheduled(&machine), (vec![1, 3], vec![2]));
}

#[test]
fn a_round_nobody_is_present_in_is_followed_by_the_next_when_asked() {
    for plugins in [
        PhasePluginsBuilder::new().format(MonsterDyp::new(3).swiss()),
        PhasePluginsBuilder::new().format(Dutch::new(3, None)),
    ] {
        let plugins = plugins
            .add_metric(WinsDrawsLossesCalculator)
            .add_metric(PointsCalculator::new(Score::ONE, Score::new(0.5)))
            .add_metric(PointsByRoundCalculator);
        let mut machine = started(4, plugins);
        pair(&mut machine);
        for index in 0..4 {
            let absent = ranking(&machine, index);
            mark(
                &mut machine,
                absence(absent, 2, Some(2), AbsenceKind::Absent),
            );
        }

        play_round(&mut machine);
        pair(&mut machine);
        pair(&mut machine);

        assert_eq!(rounds_scheduled(&machine), (vec![1, 3], vec![2]));
        let byes = division(&machine).data().byes().values();
        assert!(byes.map(Bye::kind).all_equal_value() == Ok(ByeKind::Absence(AbsenceKind::Absent)));
    }
}

#[test]
fn a_team_with_an_entrant_absent_loses_by_forfeit() {
    let mut machine = monster_dyp();
    let absent = ranking(&machine, 0);
    let r#match = match_of(&machine, absent, 1);
    let team = r#match.team_of(&absent).unwrap();
    let partner = *r#match
        .rankings_of(team)
        .iter()
        .find(|r| **r != absent)
        .unwrap();

    mark(
        &mut machine,
        absence(absent, 1, Some(1), AbsenceKind::Absent),
    );

    let r#match = match_of(&machine, absent, 1);
    assert_eq!(r#match.decision(), Some(&forfeited_by(team)));
    assert_eq!(r#match.team_of(&partner), Some(team));
}

#[test]
fn an_absence_taken_back_opens_its_matches_again() {
    let mut machine = started(4, PhasePluginsBuilder::new());
    let absent = ranking(&machine, 0);
    let marked = absence(absent, 2, None, AbsenceKind::Absent);
    mark(&mut machine, marked);
    let mut history = SessionHistory::new();

    machine
        .take_back_absence(&mut history, phase_id(), &marked, EntryMeta::default())
        .unwrap();

    assert!(!match_of(&machine, absent, 2).is_finished());
    assert!(division(&machine).data().absences().is_empty());
    assert!(matches!(
        machine.take_back_absence(&mut history, phase_id(), &marked, EntryMeta::default()),
        Err(ChangeAbsenceError::NotMarked)
    ));
}

#[test]
fn an_absence_ended_earlier_keeps_what_its_earlier_rounds_got() {
    let mut machine = started(4, PhasePluginsBuilder::new());
    let absent = ranking(&machine, 0);
    let marked = absence(absent, 2, None, AbsenceKind::Absent);
    mark(&mut machine, marked);
    let mut history = SessionHistory::new();

    machine
        .change_absence(
            &mut history,
            phase_id(),
            &marked,
            absence(absent, 2, Some(2), AbsenceKind::Absent),
            EntryMeta::default(),
        )
        .unwrap();

    assert!(match_of(&machine, absent, 2).is_finished());
    assert!(!match_of(&machine, absent, 3).is_finished());
}

#[test]
fn an_absence_a_later_result_depends_on_is_not_taken_back() {
    let mut machine = monster_dyp();
    let absent = ranking(&machine, 0);
    let marked = absence(absent, 2, Some(2), AbsenceKind::FullPointBye);
    mark(&mut machine, marked);
    play_round(&mut machine);
    pair(&mut machine);
    // a result of the second round, drawn without the absent ranking
    play_round(&mut machine);
    let mut history = SessionHistory::new();

    let refused =
        machine.take_back_absence(&mut history, phase_id(), &marked, EntryMeta::default());

    assert!(matches!(refused, Err(ChangeAbsenceError::Rejected(_))));
}

#[test]
fn a_bye_can_be_asked_for_the_first_round_before_it_is_paired() {
    let mut machine = unpaired_monster_dyp(8);
    let absent = ranking(&machine, 0);

    mark(
        &mut machine,
        absence(absent, 1, Some(1), AbsenceKind::FullPointBye),
    );
    pair(&mut machine);

    assert!(matches_of(&machine, absent, 1).is_empty());
    let bye = division(&machine)
        .data()
        .byes()
        .values()
        .find(|bye| bye.ranking() == absent)
        .unwrap();
    assert_eq!(bye.kind(), ByeKind::Absence(AbsenceKind::FullPointBye));
}

#[test]
fn a_round_paired_is_unpaired_by_undoing_its_pairing() {
    let mut machine = unpaired_monster_dyp(8);
    let mut history = SessionHistory::new();
    history
        .apply_new(
            &mut machine,
            PairRound::new(phase_id(), 0, round(1)).into(),
            EntryMeta::default(),
        )
        .unwrap();
    assert!(division(&machine).data().has_schedule());

    history
        .undo_last(&mut machine, EntryMeta::default())
        .unwrap();

    assert!(!division(&machine).data().has_schedule());
    assert_eq!(division(&machine).round_to_pair(), Some(round(1)));
}

#[test]
fn only_the_round_to_pair_is_paired() {
    let mut machine = monster_dyp();
    let refusal = |machine: &CompetitionStateMachine, asked: u32| {
        let refused = CompetitionTransition::from(PairRound::new(phase_id(), 0, round(asked)))
            .check_applicable(machine.current())
            .expect_err("another round is to pair");
        assert!(matches!(
            refused.downcast_ref::<PairRoundError>(),
            Some(PairRoundError::NotNext(r)) if *r == round(asked)
        ));
    };

    refusal(&machine, 1);
    play_round(&mut machine);
    refusal(&machine, 3);
}

#[test]
fn a_result_is_not_undone_while_the_round_after_it_is_paired() {
    let mut machine = monster_dyp();
    let mut history = SessionHistory::new();
    let last = division(&machine)
        .data()
        .matches()
        .keys()
        .copied()
        .last()
        .unwrap();
    play_round(&mut machine);
    let paired = history
        .apply_new(
            &mut machine,
            PairRound::new(phase_id(), 0, round(2)).into(),
            EntryMeta::default(),
        )
        .unwrap();
    let reported = machine.reported_by(phase_id(), last).unwrap();

    assert!(
        machine
            .undo_match_result(&mut history, phase_id(), last, EntryMeta::default())
            .is_err()
    );
    assert_eq!(
        machine
            .effects_of(Change::Undo(reported))
            .unwrap()
            .conflicts,
        [Conflict {
            entry: paired,
            phase_id: phase_id(),
            what: Conflicting::Pairing {
                division: 0,
                round: round(2)
            },
        }]
    );
    assert_eq!(rounds_scheduled(&machine).0, [1, 2]);
}

#[test]
fn a_round_is_unpaired_until_it_has_a_result() {
    let mut machine = monster_dyp();
    let mut history = SessionHistory::new();
    let (_, unpaired) = machine
        .unpair_round(&mut history, phase_id(), 0, EntryMeta::default())
        .unwrap();
    assert_eq!(unpaired, round(1));
    assert!(!division(&machine).data().has_schedule());
    assert_eq!(division(&machine).round_to_pair(), Some(round(1)));
    history
        .undo_last(&mut machine, EntryMeta::default())
        .unwrap();
    assert_eq!(rounds_scheduled(&machine).0, [1], "paired again");
    let first = *division(&machine).data().matches().keys().next().unwrap();
    report(&mut machine, first, MatchResult::AWins);

    assert!(matches!(
        machine.unpair_round(&mut history, phase_id(), 0, EntryMeta::default()),
        Err(UnpairRoundError::Rejected(_))
    ));
    assert!(matches!(
        machine.unpair_round(&mut history, phase_id(), 1, EntryMeta::default()),
        Err(UnpairRoundError::NotPaired)
    ));
}

/// A started competition of `entrants` entrants playing the knockout `format`, counting wins and
/// losses.
fn knockout(entrants: u128, format: impl PhaseFormat) -> CompetitionStateMachine {
    started(
        entrants,
        PhasePluginsBuilder::new()
            .format(format)
            .add_metric(WinsDrawsLossesCalculator),
    )
}

/// `ranking` absent from round 1 to the end.
fn from_the_start(ranking: RankingId) -> Absence {
    absence(ranking, 1, None, AbsenceKind::Absent)
}

/// Reports the match of `ranking` in `round` as won by it.
fn win(machine: &mut CompetitionStateMachine, ranking: RankingId, round: u32) -> MatchId {
    let r#match = match_of(machine, ranking, round);
    let result = match r#match.team_of(&ranking).unwrap() {
        Team::A => MatchResult::AWins,
        Team::B => MatchResult::BWins,
    };
    let id = r#match.id();
    report(machine, id, result);
    id
}

/// A bracket schedules a round match by match, so it may still pair an absent ranking in a round
/// that others are paired in already.
#[test]
fn a_knockout_gives_no_bye_of_an_absence() {
    let mut machine = knockout(8, SingleElimination::new());
    let [first, second, third, fourth] = [0, 1, 2, 3].map(|index| ranking(&machine, index));
    mark(&mut machine, absence(first, 2, None, AbsenceKind::Absent));
    for others in [second, third] {
        win(&mut machine, others, 1);
    }
    win(&mut machine, first, 1);
    win(&mut machine, fourth, 1);

    assert!(match_of(&machine, first, 2).is_finished());
    assert!(division(&machine).data().byes().is_empty());
}

#[test]
fn a_ranking_marked_absent_in_a_round_under_way_drops_into_the_loser_bracket() {
    let mut machine = knockout(8, DoubleElimination::new());
    let [first, second, third] = [0, 1, 2].map(|index| ranking(&machine, index));
    for others in [second, third] {
        win(&mut machine, others, 1);
    }

    mark(&mut machine, from_the_start(first));
    let fourth = ranking(&machine, 3);
    win(&mut machine, fourth, 1);

    assert!(match_of(&machine, first, 2).is_finished());
    assert!(division(&machine).data().byes().is_empty());
}

/// Marks `absence` through the log as an operator does, which may report a match won by forfeit
/// over the absence that decided it.
fn mark_in(
    machine: &mut CompetitionStateMachine,
    history: &mut SessionHistory,
    absence: Absence,
) -> Result<(), OverAbsenceError> {
    machine.mark_absent(history, phase_id(), absence, EntryMeta::default())
}

/// Marks `absences`, one after the other, each of which has to be taken.
fn mark_all(machine: &mut CompetitionStateMachine, absences: impl IntoIterator<Item = Absence>) {
    let mut history = SessionHistory::new();
    for absence in absences {
        mark_in(machine, &mut history, absence).unwrap();
    }
}

fn result_of(
    machine: &CompetitionStateMachine,
    ranking: RankingId,
    round: u32,
) -> Option<MatchResult> {
    match_of(machine, ranking, round).result()
}

/// Every match with how it was decided, and every bye, in an order of their own.
fn outcome(machine: &CompetitionStateMachine) -> Vec<String> {
    let data = division(machine).data();
    let matches = data
        .matches()
        .values()
        .map(|m| format!("{} {:?} {:?}", m.number(), m.id(), m.decision()));
    let byes = data
        .byes()
        .values()
        .map(|bye| format!("{:?} {}", bye.ranking(), bye.round()));
    matches.chain(byes).sorted().collect()
}

/// The competition as serialized, and as the log saved and loaded replays into.
fn saved_and_loaded(machine: &CompetitionStateMachine) -> [serde_json::Value; 2] {
    let log = serde_json::to_string(machine).unwrap();
    let loaded: CompetitionStateMachine = serde_json::from_str(&log).unwrap();
    [machine, &loaded].map(|machine| serde_json::to_value(machine.current()).unwrap())
}

#[test]
fn both_sides_of_a_knockout_match_are_absent_in_either_order() {
    let outcomes = [[0, 7], [7, 0]].map(|order| {
        let mut machine = knockout(8, SingleElimination::new());
        let absent = order.map(|index| ranking(&machine, index));
        let next = ranking(&machine, 3);
        win(&mut machine, next, 1);

        mark_all(&mut machine, absent.map(from_the_start));

        assert_eq!(
            result_of(&machine, absent[0], 1),
            Some(MatchResult::DoubleForfeit)
        );
        // whoever they would have met moves on without a match
        assert!(matches_of(&machine, next, 2).is_empty());
        let byes = division(&machine).data().byes();
        assert!(byes.values().map(Bye::ranking).eq([next]));
        // reported now, each is absent from the round after it on
        let data = division(&machine).data();
        assert!(!data.is_decided_by_absence(match_of(&machine, absent[0], 1)));
        assert!(data.absences().iter().all(|a| a.from() == round(2)));
        let [saved, loaded] = saved_and_loaded(&machine);
        assert_eq!(loaded, saved);
        outcome(&machine)
    });
    assert_eq!(outcomes[0], outcomes[1]);
}

/// The one absent first has lost its match of the loser bracket by forfeit too by then.
#[test]
fn both_sides_of_a_winner_bracket_match_are_absent_in_either_order() {
    let outcomes = [[0, 7], [7, 0]].map(|order| {
        let mut machine = knockout(8, DoubleElimination::new());
        let absent = order.map(|index| ranking(&machine, index));
        let next = ranking(&machine, 3);
        win(&mut machine, next, 1);

        mark_all(&mut machine, absent.map(from_the_start));

        for absent in absent {
            assert_eq!(
                result_of(&machine, absent, 1),
                Some(MatchResult::DoubleForfeit)
            );
            // each keeps a second life, lost by forfeit as soon as it is paired
            let data = division(&machine).data();
            assert!(
                data.matches()
                    .values()
                    .filter(|m| m.rankings().contains(&absent))
                    .all(Match::is_finished)
            );
            let record = data.rankings()[&absent]
                .metric::<WinsDrawsLosses>()
                .unwrap();
            assert_eq!(record.wins, 0);
        }
        let [saved, loaded] = saved_and_loaded(&machine);
        assert_eq!(loaded, saved);
        outcome(&machine)
    });
    assert_eq!(outcomes[0], outcomes[1]);
}

/// Four no-shows of two matches whose winners would meet, in every order.
#[test]
fn several_no_shows_are_absent_in_any_order() {
    let play = |double: bool| {
        let outcomes: Vec<_> = [0, 7, 3, 4]
            .into_iter()
            .permutations(4)
            .map(|order| {
                let mut machine = if double {
                    knockout(8, DoubleElimination::new())
                } else {
                    knockout(8, SingleElimination::new())
                };
                let absent = order.iter().map(|index| ranking(&machine, *index));
                let absences = absent.map(from_the_start).collect_vec();
                mark_all(&mut machine, absences);
                for index in [0, 3] {
                    let absent = ranking(&machine, index);
                    assert_eq!(
                        result_of(&machine, absent, 1),
                        Some(MatchResult::DoubleForfeit)
                    );
                }
                outcome(&machine)
            })
            .collect();
        assert!(outcomes.iter().all_equal());
    };
    play(false);
    play(true);
}

#[test]
fn the_final_is_lost_by_both_once_the_first_absence_finished_the_phase() {
    for order in [[0, 1], [1, 0]] {
        let mut machine = knockout(4, SingleElimination::new());
        let finalists = order.map(|index| ranking(&machine, index));
        for finalist in finalists {
            win(&mut machine, finalist, 1);
        }
        let mut history = SessionHistory::new();
        let absent = finalists.map(|r| absence(r, 2, None, AbsenceKind::Absent));
        mark_in(&mut machine, &mut history, absent[0]).unwrap();
        assert!(division(&machine).is_finished());

        mark_in(&mut machine, &mut history, absent[1]).unwrap();

        assert_eq!(
            result_of(&machine, finalists[0], 2),
            Some(MatchResult::DoubleForfeit)
        );
    }
}

#[test]
fn a_winner_bracket_final_both_sides_are_absent_from_is_lost_by_both() {
    let mut machine = knockout(4, DoubleElimination::new());
    let [first, second, survivor] = [0, 1, 2].map(|index| ranking(&machine, index));
    win(&mut machine, first, 1);
    win(&mut machine, second, 1);

    let absent = [first, second].map(|r| absence(r, 2, None, AbsenceKind::Absent));
    mark_all(&mut machine, absent);
    win(&mut machine, survivor, 2);

    assert_eq!(
        result_of(&machine, first, 2),
        Some(MatchResult::DoubleForfeit)
    );
    // the survivor of the loser bracket beats one of them in its final and the other in the grand
    // final
    assert!(division(&machine).is_finished());
    let rankings = division(&machine).data().rankings();
    let wins = |ranking: &RankingId| rankings[ranking].metric::<WinsDrawsLosses>().unwrap().wins;
    assert_eq!([&first, &second, &survivor].map(wins), [1, 1, 3]);
}

#[test]
fn results_elsewhere_stay_when_both_sides_are_absent() {
    let mut machine = knockout(8, SingleElimination::new());
    let [first, second, third, last] = [0, 1, 2, 7].map(|index| ranking(&machine, index));
    let played = [
        win(&mut machine, second, 1),
        win(&mut machine, third, 1),
        win(&mut machine, third, 2),
    ];
    let results = |machine: &CompetitionStateMachine| {
        played.map(|id| {
            let r#match = &division(machine).data().matches()[&id];
            (r#match.number(), r#match.decision().cloned())
        })
    };
    let before = results(&machine);

    mark_all(&mut machine, [first, last].map(from_the_start));

    assert_eq!(results(&machine), before);
}

/// Every match a result was reported for after the walkover is named, and nothing is logged.
#[test]
fn a_walkover_played_on_after_is_not_taken_away() {
    for double in [false, true] {
        let mut machine = if double {
            knockout(8, DoubleElimination::new())
        } else {
            knockout(8, SingleElimination::new())
        };
        let [first, fourth, last] = [0, 3, 7].map(|index| ranking(&machine, index));
        win(&mut machine, fourth, 1);
        let mut history = SessionHistory::new();
        mark_in(&mut machine, &mut history, from_the_start(first)).unwrap();
        let played = win(&mut machine, last, 2);
        let entries = machine.log().len();

        for until in [None, Some(1)] {
            let absent = absence(last, 1, until, AbsenceKind::Absent);
            let refused = mark_in(&mut machine, &mut history, absent).unwrap_err();
            let OverAbsenceError::Conflicts(conflicts) = refused else {
                panic!("{refused:?}");
            };
            assert!(
                conflicts
                    .iter()
                    .map(|conflict| conflict.what)
                    .eq([Conflicting::Result(played)])
            );
        }
        assert_eq!(machine.log().len(), entries);
    }
}

#[test]
fn a_walkover_by_a_withdrawal_is_not_taken_away() {
    let mut machine = knockout(8, SingleElimination::new());
    let [first, last] = [0, 7].map(|index| ranking(&machine, index));
    let withdrawn = division(&machine).data().rankings()[&first].entrants()[0];
    machine
        .apply_new(WithdrawEntrant::new(withdrawn).into(), EntryMeta::default())
        .unwrap();
    let r#match = match_of(&machine, last, 1).id();

    let refused = mark_in(
        &mut machine,
        &mut SessionHistory::new(),
        from_the_start(last),
    );

    assert!(matches!(refused, Err(OverAbsenceError::Withdrawn(id)) if id == r#match));
}

/// Marking the second no-show appends several entries, undone and redone as one action.
#[test]
fn marking_the_second_no_show_is_undone_and_redone_as_one_action() {
    let mut machine = knockout(8, DoubleElimination::new());
    let [first, last] = [0, 7].map(|index| ranking(&machine, index));
    let mut history = SessionHistory::new();
    mark_in(&mut machine, &mut history, from_the_start(first)).unwrap();
    let one = outcome(&machine);
    mark_in(&mut machine, &mut history, from_the_start(last)).unwrap();
    let both = outcome(&machine);
    assert_ne!(one, both);

    for _ in 0..2 {
        history
            .undo_last(&mut machine, EntryMeta::default())
            .unwrap();
        assert_eq!(outcome(&machine), one);
        history
            .redo_last(&mut machine, EntryMeta::default())
            .unwrap();
        assert_eq!(outcome(&machine), both);
        let [saved, loaded] = saved_and_loaded(&machine);
        assert_eq!(loaded, saved);
    }
}

/// The match was reported, so it stays as it is, and what is left of the absence goes.
#[test]
fn an_absence_is_taken_back_after_both_lost_the_match() {
    for taken_back in [0, 7] {
        let mut machine = knockout(8, DoubleElimination::new());
        let mut history = SessionHistory::new();
        for absent in [0, 7] {
            let absent = from_the_start(ranking(&machine, absent));
            mark_in(&mut machine, &mut history, absent).unwrap();
        }
        let back = ranking(&machine, taken_back);

        machine
            .take_back_absence(
                &mut history,
                phase_id(),
                &absence(back, 2, None, AbsenceKind::Absent),
                EntryMeta::default(),
            )
            .unwrap();

        assert_eq!(
            result_of(&machine, back, 1),
            Some(MatchResult::DoubleForfeit)
        );
        assert_eq!(division(&machine).data().absences().len(), 1);
        while let Some(open) = division(&machine)
            .data()
            .matches()
            .values()
            .find(|m| !m.is_finished())
            .map(Match::id)
        {
            report(&mut machine, open, MatchResult::AWins);
        }
        // the one back plays on in the loser bracket
        let data = division(&machine).data();
        assert!(
            data.matches()
                .values()
                .any(|m| m.rankings().contains(&back) && m.was_played())
        );
    }
}

/// Reports a match its absences decided as `result`.
fn report_over(
    machine: &mut CompetitionStateMachine,
    history: &mut SessionHistory,
    r#match: MatchId,
    result: MatchResult,
) -> Result<(), OverAbsenceError> {
    let report = ReportMatchResult::new(phase_id(), r#match, result);
    machine.report_over_absence(history, report, EntryMeta::default())
}

/// The absence is kept for the rounds before and after the match.
#[test]
fn a_match_decided_by_an_absence_is_reported_over_it() {
    let mut machine = started(6, PhasePluginsBuilder::new());
    let absent = ranking(&machine, 0);
    let mut history = SessionHistory::new();
    let whole = absence(absent, 2, None, AbsenceKind::Absent);
    mark_in(&mut machine, &mut history, whole).unwrap();
    let before = outcome(&machine);
    let third = match_of(&machine, absent, 3).id();

    report_over(&mut machine, &mut history, third, MatchResult::Draw).unwrap();

    assert_eq!(result_of(&machine, absent, 3), Some(MatchResult::Draw));
    assert_eq!(
        division(&machine).data().absences(),
        [
            absence(absent, 2, Some(2), AbsenceKind::Absent),
            absence(absent, 4, None, AbsenceKind::Absent),
        ]
    );
    assert!([2, 4, 5].iter().all(|round| {
        match_of(&machine, absent, *round)
            .decision()
            .is_some_and(Decision::is_forfeit)
    }));
    history
        .undo_last(&mut machine, EntryMeta::default())
        .unwrap();
    assert_eq!(outcome(&machine), before);
}

#[test]
fn a_match_both_absences_decided_is_reported_over_both() {
    let mut machine = started(4, PhasePluginsBuilder::new());
    let first = ranking(&machine, 0);
    let other = opponent(&machine, first, 1);
    mark_all(&mut machine, [first, other].map(from_the_start));
    let r#match = match_of(&machine, first, 1).id();

    report_over(
        &mut machine,
        &mut SessionHistory::new(),
        r#match,
        MatchResult::AWins,
    )
    .unwrap();

    assert_eq!(result_of(&machine, first, 1), Some(MatchResult::AWins));
    let absences = division(&machine).data().absences();
    assert!(absences.iter().all(|absence| absence.from() == round(2)));
}

#[test]
fn only_a_match_decided_by_an_absence_is_reported_over_it() {
    let mut machine = started(4, PhasePluginsBuilder::new());
    let open = match_of(&machine, ranking(&machine, 0), 1).id();

    let refused = report_over(
        &mut machine,
        &mut SessionHistory::new(),
        open,
        MatchResult::AWins,
    );

    assert!(matches!(
        refused,
        Err(OverAbsenceError::NotDecidedByAbsence)
    ));
}

/// A format keeping nothing of who won corrects the match in place, whatever was played since, and
/// the absences stay as they were marked.
#[test]
fn a_round_robin_corrects_the_match_of_the_second_no_show_in_place() {
    let mut machine = started(4, PhasePluginsBuilder::new());
    let first = ranking(&machine, 0);
    let other = opponent(&machine, first, 1);
    let mut history = SessionHistory::new();
    mark_in(&mut machine, &mut history, from_the_start(first)).unwrap();
    let entries = machine.log().len();

    mark_in(
        &mut machine,
        &mut history,
        absence(other, 1, Some(1), AbsenceKind::Absent),
    )
    .unwrap();

    assert_eq!(machine.log().len(), entries + 1);
    let r#match = match_of(&machine, first, 1);
    assert_eq!(r#match.result(), Some(MatchResult::DoubleForfeit));
    assert!(division(&machine).data().is_decided_by_absence(r#match));
}
