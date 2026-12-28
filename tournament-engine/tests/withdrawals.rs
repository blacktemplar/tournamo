//! Entrants withdrawing from a started competition.

use std::num::NonZeroU32;

use serde_json::json;
use tournament_engine::{
    Absence, AbsenceKind, AddEntrant, AddPhase, ByeKind, CompetitionStateMachine,
    CompetitionStateMachineExt, CompetitionTransition, Entrant, EntrantId, EntryMeta, MarkAbsent,
    Match, MatchId, MatchResult, PhaseId, PhasePlugins, PhasePluginsBuilder, RankingId,
    ReportMatchResult, Score, Seed, SetCompetitionSeed, Source, SourceOf, StartCompetition,
    StartPhase, WithdrawEntrant,
    plugins::{
        metrics_calculator::{
            LaterFirstLoss, MorePoints, RoundOfFirstLossCalculator, WinsDrawsLosses,
            WinsDrawsLossesCalculator, points::PointsCalculator,
        },
        phase_format::SingleElimination,
        teams::RandomPairs,
    },
    transitions::{ReinstateError, StartPhaseError, UnstartPhaseError, WithdrawEntrantError},
    undoable_state_machine::{SessionHistory, Transition},
    uuid::Uuid,
};
use vec1::{Vec1, vec1};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const SEED: Seed = Seed::new(*b"withdrawals!");

fn phase(id: u128) -> PhaseId {
    PhaseId::new(Uuid::from_u128(id))
}

fn entrant(entrant: u128) -> EntrantId {
    EntrantId::new(Uuid::from_u128(entrant))
}

fn round(round: u32) -> NonZeroU32 {
    NonZeroU32::new(round).unwrap()
}

/// The places `from..=to` of the phase `of`.
fn places(of: PhaseId, from: u32, to: u32) -> Source {
    Source::new(SourceOf::Phase(of), round(from), Some(round(to)))
}

/// A round robin ranked by points.
fn round_robin() -> PhasePluginsBuilder {
    PhasePluginsBuilder::new()
        .add_ranking(MorePoints)
        .add_metric(WinsDrawsLossesCalculator)
        .add_metric(PointsCalculator::new(Score::ONE, Score::new(0.5)))
}

/// A knockout ranked by the round of the first loss.
fn knockout() -> PhasePlugins {
    PhasePluginsBuilder::new()
        .format(SingleElimination::new())
        .add_ranking(LaterFirstLoss)
        .add_metric(RoundOfFirstLossCalculator)
        .build()
        .unwrap()
}

/// A competition of `entrants` entrants started with the phases `phases`, the first of them fed
/// by the registration.
fn started(entrants: u128, phases: Vec<AddPhase>) -> CompetitionStateMachine {
    let mut machine = CompetitionStateMachine::default();
    machine
        .apply_new(SetCompetitionSeed::new(SEED).into(), EntryMeta::default())
        .unwrap();
    for id in 0..entrants {
        machine
            .apply_new(
                AddEntrant::new(Entrant::new(entrant(id))).into(),
                EntryMeta::default(),
            )
            .unwrap();
    }
    for added in phases {
        machine
            .apply_new(added.into(), EntryMeta::default())
            .unwrap();
    }
    // the registration in the order of the ids, which the lots then follow too
    let order = (0..entrants).map(|id| vec1![entrant(id)]).collect();
    machine
        .apply_new(StartCompetition::new(order).into(), EntryMeta::default())
        .unwrap();
    machine
}

/// A round robin of four, the phase `1`.
fn round_robin_of_four() -> CompetitionStateMachine {
    started(
        4,
        vec![AddPhase::new(phase(1), round_robin().build().unwrap())],
    )
}

fn matches(machine: &CompetitionStateMachine, phase_id: PhaseId) -> Vec<&Match> {
    machine.current().phases()[&phase_id]
        .divisions()
        .iter()
        .flat_map(|division| division.data().matches().values())
        .collect()
}

/// The ranking of `entrant` in the phase `phase_id`.
fn ranking_of(machine: &CompetitionStateMachine, phase_id: PhaseId, of: EntrantId) -> RankingId {
    machine.current().phases()[&phase_id]
        .standings()
        .iter()
        .find(|standing| standing.ranking().entrants().contains(&of))
        .unwrap()
        .ranking()
        .id()
}

/// The matches of `entrant` in the phase `phase_id`, by round.
fn matches_of(machine: &CompetitionStateMachine, phase_id: PhaseId, of: EntrantId) -> Vec<&Match> {
    let ranking = ranking_of(machine, phase_id, of);
    let mut found: Vec<_> = matches(machine, phase_id)
        .into_iter()
        .filter(|m| m.rankings().any(|r| *r == ranking))
        .collect();
    found.sort_by_key(|m| m.round());
    found
}

fn report(
    machine: &mut CompetitionStateMachine,
    phase_id: PhaseId,
    id: MatchId,
    result: MatchResult,
) {
    machine
        .apply_new(
            ReportMatchResult::new(phase_id, id, result).into(),
            EntryMeta::default(),
        )
        .unwrap();
}

/// Reports every open match of the phase `phase_id` as won by the side with the lower id, so that
/// a round robin ends in the order of the ids.
fn play_out(machine: &mut CompetitionStateMachine, phase_id: PhaseId) {
    loop {
        let open: Vec<_> = matches(machine, phase_id)
            .into_iter()
            .filter(|m| !m.is_finished())
            .map(|m| {
                let division = machine.current().phases()[&phase_id]
                    .division_of(&m.id())
                    .unwrap()
                    .1
                    .data();
                let first = |team: &Vec1<RankingId>| division.rankings()[&team[0]].entrants()[0];
                let a_wins =
                    number(machine, first(m.team_a())) < number(machine, first(m.team_b()));
                (
                    m.id(),
                    if a_wins {
                        MatchResult::AWins
                    } else {
                        MatchResult::BWins
                    },
                )
            })
            .collect();
        if open.is_empty() {
            return;
        }
        for (id, result) in open {
            report(machine, phase_id, id, result);
        }
    }
}

/// The place of `of` in the registration, which the start orders by id.
fn number(machine: &CompetitionStateMachine, of: EntrantId) -> usize {
    machine
        .current()
        .registration()
        .iter()
        .position(|registered| *registered == of)
        .unwrap()
}

fn withdraw(machine: &mut CompetitionStateMachine, of: EntrantId) {
    machine
        .apply_new(WithdrawEntrant::new(of).into(), EntryMeta::default())
        .unwrap();
}

/// A round robin of five, the phase `1`, and the entrant with the bye in its last round.
fn round_robin_of_five() -> (CompetitionStateMachine, EntrantId) {
    let machine = started(
        5,
        vec![AddPhase::new(phase(1), round_robin().build().unwrap())],
    );
    let data = machine.current().phases()[&phase(1)].divisions()[0].data();
    let mut byes = data.byes().values();
    let last = byes.find(|bye| bye.round() == round(5)).unwrap();
    let entrant = data.rankings()[&last.ranking()].entrants()[0];
    (machine, entrant)
}

/// What the byes of `of` in the phase `1` are.
fn byes_of(machine: &CompetitionStateMachine, of: EntrantId) -> Vec<ByeKind> {
    let ranking = ranking_of(machine, phase(1), of);
    let divisions = machine.current().phases()[&phase(1)].divisions();
    let byes = divisions[0].data().byes().values();
    byes.filter(|bye| bye.ranking() == ranking)
        .map(|bye| bye.kind())
        .collect()
}

#[test]
fn a_withdrawal_takes_the_place_of_a_bye_to_come() {
    let (mut machine, withdrawn) = round_robin_of_five();

    withdraw(&mut machine, withdrawn);

    assert_eq!(
        byes_of(&machine, withdrawn),
        [ByeKind::Absence(AbsenceKind::Absent)]
    );
}

/// 0.6.0 saved a withdrawal without saying what becomes of the byes, which stayed.
#[test]
fn a_withdrawal_saved_before_leaves_the_byes_as_they_were() {
    let (mut machine, withdrawn) = round_robin_of_five();
    let saved = json!({ "WithdrawEntrant": { "entrant_id": withdrawn } });
    let saved: CompetitionTransition = serde_json::from_value(saved).unwrap();

    machine.apply_new(saved, EntryMeta::default()).unwrap();

    assert_eq!(byes_of(&machine, withdrawn), [ByeKind::Allocated]);
}

#[track_caller]
fn refusal(machine: &CompetitionStateMachine, of: EntrantId) -> WithdrawEntrantError {
    let error = CompetitionTransition::from(WithdrawEntrant::new(of))
        .check_applicable(machine.current())
        .expect_err("the withdrawal is refused");
    match error.downcast::<WithdrawEntrantError>() {
        Ok(error) => *error,
        Err(error) => panic!("refused for another reason: {error}"),
    }
}

#[test]
fn a_withdrawn_entrant_loses_their_matches_left_and_keeps_their_results() {
    let mut machine = round_robin_of_four();
    let alice = entrant(0);
    // the third round first, out of order
    let third = matches_of(&machine, phase(1), alice)[2].id();
    report(&mut machine, phase(1), third, MatchResult::Draw);

    withdraw(&mut machine, alice);

    let decided: Vec<_> = matches_of(&machine, phase(1), alice)
        .iter()
        .map(|m| (m.round().get(), m.decision().map(|d| d.is_forfeit())))
        .collect();
    assert_eq!(
        decided,
        [(1, Some(true)), (2, Some(true)), (3, Some(false))]
    );
    let phase = &machine.current().phases()[&phase(1)];
    let row = phase
        .standings()
        .iter()
        .find(|s| s.ranking().entrants().contains(&alice))
        .map(|s| (s.is_withdrawn(), s.ranking().id()))
        .unwrap();
    assert!(row.0);
    // ranked after everyone else
    let last = phase
        .standings()
        .iter()
        .last()
        .map(|s| (s.ranking().id(), s.rank().get()));
    assert_eq!(last, Some((row.1, 4)));
    // a result counts as played for everyone, the forfeits as forfeits
    let record = phase.divisions()[0].data().rankings()[&row.1]
        .metric::<WinsDrawsLosses>()
        .copied()
        .unwrap();
    assert_eq!((record.draws, record.forfeit_losses), (1, 2));
    assert_eq!(machine.current().withdrawn(), [alice]);
}

#[test]
fn an_entrant_withdraws_once_and_only_after_the_start() {
    let mut machine = round_robin_of_four();
    withdraw(&mut machine, entrant(0));

    assert!(matches!(
        refusal(&machine, entrant(0)),
        WithdrawEntrantError::AlreadyWithdrawn
    ));
    assert!(matches!(
        refusal(&machine, entrant(9)),
        WithdrawEntrantError::UnknownEntrant
    ));
    assert!(matches!(
        refusal(&CompetitionStateMachine::default(), entrant(0)),
        WithdrawEntrantError::NotStarted
    ));
}

/// A qualification of eight, whose best three go to the phase `2`, the next two to the phase `3`.
fn qualification_and_two_finals() -> CompetitionStateMachine {
    started(
        8,
        vec![
            AddPhase::new(phase(1), round_robin().build().unwrap()),
            AddPhase::new(phase(2), knockout()).with_sources(vec1![places(phase(1), 1, 3)]),
            AddPhase::new(phase(3), knockout()).with_sources(vec1![places(phase(1), 4, 5)]),
        ],
    )
}

fn start(machine: &mut CompetitionStateMachine, phase_id: PhaseId) {
    machine
        .apply_new(StartPhase::new(phase_id).into(), EntryMeta::default())
        .unwrap();
}

/// The entrants the phase `phase_id` started with.
fn field(machine: &CompetitionStateMachine, phase_id: PhaseId) -> Vec<EntrantId> {
    let mut field: Vec<_> = machine.current().phases()[&phase_id].divisions()[0]
        .data()
        .rankings()
        .values()
        .map(|ranking| ranking.entrants()[0])
        .collect();
    field.sort_by_key(|entrant| number(machine, *entrant));
    field
}

/// The entrants of the phase `phase_id`, best first.
fn standings(machine: &CompetitionStateMachine, phase_id: PhaseId) -> Vec<(EntrantId, u32)> {
    machine.current().phases()[&phase_id]
        .standings()
        .iter()
        .map(|s| (s.ranking().entrants()[0], s.rank().get()))
        .collect()
}

/// Every entrant with their place in the competition, best first.
fn ranking(machine: &CompetitionStateMachine) -> Vec<(EntrantId, u32)> {
    machine
        .current()
        .ranking()
        .into_iter()
        .map(|placed| (placed.entrant, placed.place.get()))
        .collect()
}

#[test]
fn the_next_place_moves_up_past_an_entrant_withdrawn() {
    for later_first in [false, true] {
        let mut machine = qualification_and_two_finals();
        play_out(&mut machine, phase(1));

        // the winner of the qualification leaves before the finals
        withdraw(&mut machine, entrant(0));
        // in either order, the finals take the same places
        if later_first {
            start(&mut machine, phase(3));
            start(&mut machine, phase(2));
        } else {
            start(&mut machine, phase(2));
            start(&mut machine, phase(3));
        }

        assert_eq!(
            field(&machine, phase(2)),
            [entrant(1), entrant(2), entrant(3)]
        );
        assert_eq!(field(&machine, phase(3)), [entrant(4), entrant(5)]);
        // ranked after everyone else of the qualification, and placed after them
        assert_eq!(standings(&machine, phase(1)).last(), Some(&(entrant(0), 8)));
        assert_eq!(ranking(&machine).last(), Some(&(entrant(0), 8)));
    }
}

#[test]
fn nobody_moves_up_past_places_a_started_phase_took() {
    let mut machine = qualification_and_two_finals();
    play_out(&mut machine, phase(1));
    start(&mut machine, phase(3));
    assert_eq!(field(&machine, phase(3)), [entrant(3), entrant(4)]);

    // the winner of the qualification leaves once the places after theirs are taken
    withdraw(&mut machine, entrant(0));
    start(&mut machine, phase(2));

    // the phase `2` is one short: the next place plays in the phase `3`
    assert_eq!(field(&machine, phase(2)), [entrant(1), entrant(2)]);
    assert_eq!(standings(&machine, phase(1)).last(), Some(&(entrant(0), 8)));
    let ranking = ranking(&machine);
    let place_of = |of: EntrantId| ranking.iter().find(|(e, _)| *e == of).unwrap().1;
    // the phase `2`, the phase `3`, the rest of the qualification, the entrant withdrawn
    assert!(place_of(entrant(1)) < place_of(entrant(3)));
    assert_eq!(
        ranking[4..],
        [
            (entrant(5), 5),
            (entrant(6), 6),
            (entrant(7), 7),
            (entrant(0), 8)
        ]
    );
}

/// A round robin of `entrants`, the phase `1`, played out, then knockouts of its places `ranges`,
/// the phases `2`, `3` and so on.
fn qualification_and_finals(entrants: u128, ranges: &[(u32, u32)]) -> CompetitionStateMachine {
    let qualification = AddPhase::new(phase(1), round_robin().build().unwrap());
    let finals = ranges.iter().zip(2..).map(|(&(from, to), id)| {
        AddPhase::new(phase(id), knockout()).with_sources(vec1![places(phase(1), from, to)])
    });
    let phases = std::iter::once(qualification).chain(finals).collect();
    let mut machine = started(entrants, phases);
    play_out(&mut machine, phase(1));
    machine
}

/// A place held by an entrant withdrawn stays empty in the phase it belongs to: the phases after
/// that take their places as ever.
#[test]
fn a_place_held_is_missing_only_in_the_phase_taking_it() {
    let mut machine = qualification_and_finals(12, &[(3, 6), (7, 8), (9, 10)]);
    start(&mut machine, phase(3));
    withdraw(&mut machine, entrant(3));

    start(&mut machine, phase(2));
    start(&mut machine, phase(4));

    let field = |id| field(&machine, phase(id));
    assert_eq!(field(2), [entrant(2), entrant(4), entrant(5)]);
    assert_eq!(field(3), [entrant(6), entrant(7)]);
    assert_eq!(field(4), [entrant(8), entrant(9)]);
}

/// Whoever a correction moves into a place a started phase took, and who then withdraws, leaves
/// the first of the places left empty, not the one the phase took: nobody moves up.
#[test]
fn an_entrant_corrected_into_a_place_taken_leaves_one_of_the_places_left_empty() {
    let mut machine = qualification_and_finals(8, &[(1, 2), (3, 4), (5, 6)]);
    start(&mut machine, phase(2));
    start(&mut machine, phase(4));
    let [second, third] = [1, 2].map(|id| ranking_of(&machine, phase(1), entrant(id)));
    let met = matches(&machine, phase(1))
        .into_iter()
        .find(|m| {
            m.rankings()
                .all(|ranking| [second, third].contains(ranking))
        })
        .unwrap();
    let result = if *met.team_a().first() == third {
        MatchResult::AWins
    } else {
        MatchResult::BWins
    };
    let report = ReportMatchResult::new(phase(1), met.id(), result);
    machine
        .correct_match_result(&mut SessionHistory::new(), report, EntryMeta::default())
        .unwrap();
    assert_eq!(standings(&machine, phase(1))[1].0, entrant(2));
    withdraw(&mut machine, entrant(2));

    let field = machine.current().field_of(&phase(3));

    let field: Vec<_> = field.iter().map(|q| *q.entrants.first()).collect();
    assert_eq!(field, [entrant(3)]);
}

/// In groups, whoever moves up in the group of an entrant withdrawn may overtake others of the
/// overall standings. A phase started then still takes those no started phase holds.
#[test]
fn moving_up_in_a_group_puts_nobody_into_two_phases() {
    let groups = round_robin().divisions(2).add_across(MorePoints);
    let mut machine = started(
        8,
        vec![
            AddPhase::new(phase(1), groups.build().unwrap()),
            AddPhase::new(phase(2), knockout()).with_sources(vec1![places(phase(1), 1, 4)]),
            AddPhase::new(phase(3), knockout()).with_sources(vec1![places(phase(1), 5, 8)]),
        ],
    );
    // the best three of one group share their points, more than the second of the other has
    for [a, b] in [[0, 3], [0, 4], [3, 4], [2, 5], [5, 6]] {
        let opponent = ranking_of(&machine, phase(1), entrant(b));
        let drawn = matches_of(&machine, phase(1), entrant(a))
            .into_iter()
            .find(|m| m.rankings().any(|ranking| *ranking == opponent))
            .unwrap()
            .id();
        report(&mut machine, phase(1), drawn, MatchResult::Draw);
    }
    play_out(&mut machine, phase(1));
    let before = standings(&machine, phase(1));
    start(&mut machine, phase(3));
    let consolation = field(&machine, phase(3));

    // the third of the group moves up to its second place, before the second of the other
    let (first, _) = before[1];
    withdraw(&mut machine, first);
    assert!(consolation.contains(&standings(&machine, phase(1))[2].0));
    start(&mut machine, phase(2));

    let mut left: Vec<_> = before[..4].iter().map(|(entrant, _)| *entrant).collect();
    left.retain(|entrant| *entrant != first);
    left.sort_by_key(|entrant| number(&machine, *entrant));
    assert_eq!(field(&machine, phase(2)), left);
}

/// The start of a phase whose places nobody moved up past is not undone while a phase started since
/// would then gain an entrant.
#[test]
fn a_start_is_not_undone_where_a_phase_started_since_would_gain_an_entrant() {
    let mut machine = qualification_and_finals(8, &[(1, 3), (4, 5)]);
    start(&mut machine, phase(3));
    withdraw(&mut machine, entrant(0));
    start(&mut machine, phase(2));
    let mut history = SessionHistory::new();

    let refused = machine.unstart_phase(&mut history, phase(3), EntryMeta::default());

    assert!(matches!(
        refused,
        Err(UnstartPhaseError::StartsOtherwise(phases)) if phases == [phase(2)]
    ));
    assert_eq!(field(&machine, phase(2)), [entrant(1), entrant(2)]);
    machine
        .unstart_phase(&mut history, phase(2), EntryMeta::default())
        .unwrap();
}

/// An absence from the round of a bye that counted moves the places, too.
#[test]
fn a_start_is_not_undone_where_a_phase_started_after_an_absence_would_start_otherwise() {
    let points = PointsCalculator::new(Score::ONE, Score::new(0.5)).with_points_for_bye(Score::ONE);
    let qualification = PhasePluginsBuilder::new()
        .add_ranking(MorePoints)
        .add_metric(WinsDrawsLossesCalculator)
        .add_metric(points);
    let mut machine = started(
        5,
        vec![
            AddPhase::new(phase(1), qualification.build().unwrap()),
            AddPhase::new(phase(2), knockout()).with_sources(vec1![places(phase(1), 1, 2)]),
            AddPhase::new(phase(3), knockout()).with_sources(vec1![places(phase(1), 3, 4)]),
        ],
    );
    // the second and the third share their points
    let third = ranking_of(&machine, phase(1), entrant(2));
    let drawn = matches_of(&machine, phase(1), entrant(1))
        .into_iter()
        .find(|m| m.rankings().any(|ranking| *ranking == third))
        .unwrap()
        .id();
    report(&mut machine, phase(1), drawn, MatchResult::Draw);
    play_out(&mut machine, phase(1));
    start(&mut machine, phase(2));
    let (second, _) = standings(&machine, phase(1))[1];
    let ranking = ranking_of(&machine, phase(1), second);
    let data = machine.current().phases()[&phase(1)].divisions()[0].data();
    let bye = data.byes().values().find(|bye| bye.ranking() == ranking);
    let round = bye.unwrap().round();
    let absence = Absence::new(ranking, round, Some(round), AbsenceKind::Absent);
    machine
        .apply_new(
            MarkAbsent::new(phase(1), absence).into(),
            EntryMeta::default(),
        )
        .unwrap();
    assert_ne!(standings(&machine, phase(1))[1].0, second);
    start(&mut machine, phase(3));

    let refused = machine.unstart_phase(&mut SessionHistory::new(), phase(2), EntryMeta::default());

    assert!(matches!(
        refused,
        Err(UnstartPhaseError::StartsOtherwise(phases)) if phases == [phase(3)]
    ));
}

/// The place an entrant withdrawn left empty in a phase stays that phase's, also where corrections
/// moved the entrant among the places of another: the phase started last leaves nobody out.
#[test]
fn a_place_left_empty_is_missing_in_no_other_phase() {
    let mut machine = qualification_and_finals(8, &[(1, 2), (3, 4), (5, 8)]);
    start(&mut machine, phase(4));
    // whoever plays the phase of the last places now stands before everyone else
    let last_four = [4, 5, 6, 7].map(|id| ranking_of(&machine, phase(1), entrant(id)));
    let is_last = |ranking: &RankingId| last_four.contains(ranking);
    let corrected: Vec<_> = matches(&machine, phase(1))
        .into_iter()
        .filter_map(
            |m| match (is_last(m.team_a().first()), is_last(m.team_b().first())) {
                (true, false) => Some((m.id(), MatchResult::AWins)),
                (false, true) => Some((m.id(), MatchResult::BWins)),
                _ => None,
            },
        )
        .collect();
    for (id, result) in corrected {
        let report = ReportMatchResult::new(phase(1), id, result);
        machine
            .correct_match_result(&mut SessionHistory::new(), report, EntryMeta::default())
            .unwrap();
    }
    assert_eq!(standings(&machine, phase(1))[4].0, entrant(0));
    withdraw(&mut machine, entrant(0));

    start(&mut machine, phase(2));
    start(&mut machine, phase(3));

    assert_eq!(field(&machine, phase(2)), [entrant(1)]);
    assert_eq!(field(&machine, phase(3)), [entrant(2), entrant(3)]);
}

/// A round robin of drawn pairs, the phase `2`, of the places `sources`.
fn pairs_of(sources: Vec1<Source>) -> AddPhase {
    let plugins = round_robin().teams(RandomPairs).build().unwrap();
    AddPhase::new(phase(2), plugins).with_sources(sources)
}

#[test]
fn a_field_a_withdrawal_leaves_odd_does_not_start_in_pairs() {
    let round_robin = || AddPhase::new(phase(1), round_robin().build().unwrap());
    let registered = |from, to| Source::new(SourceOf::Registration, round(from), to);
    let of_a_phase = started(
        4,
        vec![round_robin(), pairs_of(vec1![places(phase(1), 1, 4)])],
    );
    let of_the_registration_too = started(
        6,
        vec![
            round_robin().with_sources(vec1![registered(1, Some(round(4)))]),
            pairs_of(vec1![places(phase(1), 1, 2), registered(5, None)]),
        ],
    );
    for (mut machine, withdrawn) in [(of_a_phase, 0), (of_the_registration_too, 4)] {
        withdraw(&mut machine, entrant(withdrawn));
        play_out(&mut machine, phase(1));

        let error = CompetitionTransition::from(StartPhase::new(phase(2)))
            .check_applicable(machine.current())
            .expect_err("three entrants form no pairs");
        assert_eq!(
            error.downcast_ref(),
            Some(&StartPhaseError::FieldDoesNotFit {
                phase: phase(2),
                qualifiers: 3
            })
        );
    }
}

#[test]
fn a_field_a_withdrawal_leaves_even_starts_in_pairs() {
    let mut machine = started(
        5,
        vec![
            AddPhase::new(phase(1), round_robin().build().unwrap()),
            pairs_of(vec1![places(phase(1), 1, 5)]),
        ],
    );
    withdraw(&mut machine, entrant(0));
    play_out(&mut machine, phase(1));

    start(&mut machine, phase(2));

    let standings = machine.current().phases()[&phase(2)].standings();
    let mut playing: Vec<_> = standings
        .iter()
        .flat_map(|standing| standing.ranking().entrants().iter().copied())
        .collect();
    playing.sort_by_key(|entrant| number(&machine, *entrant));
    assert_eq!(playing, [1, 2, 3, 4].map(entrant));
}

#[test]
fn a_knockout_forfeits_the_match_of_an_entrant_withdrawn() {
    let mut machine = started(4, vec![AddPhase::new(phase(1), knockout())]);
    play_out_round(&mut machine, 1);
    let winner = matches(&machine, phase(1))
        .into_iter()
        .find(|m| m.round() == round(2))
        .unwrap()
        .team_a()[0];
    let winner = machine.current().phases()[&phase(1)].divisions()[0]
        .data()
        .rankings()[&winner]
        .entrants()[0];

    withdraw(&mut machine, winner);

    let r#final = matches_of(&machine, phase(1), winner)[1];
    assert!(r#final.decision().is_some_and(|d| d.is_forfeit()));
    assert!(machine.current().phases()[&phase(1)].is_finished());
}

/// Reports every open match of the round `round` of the phase `1`, see [`play_out`].
fn play_out_round(machine: &mut CompetitionStateMachine, of: u32) {
    let open: Vec<_> = matches(machine, phase(1))
        .into_iter()
        .filter(|m| !m.is_finished() && m.round() == round(of))
        .map(Match::id)
        .collect();
    for id in open {
        report(machine, phase(1), id, MatchResult::AWins);
    }
}

#[test]
fn a_team_withdraws_with_a_member() {
    let mut machine = started(
        8,
        vec![AddPhase::new(
            phase(1),
            round_robin().teams(RandomPairs).build().unwrap(),
        )],
    );

    withdraw(&mut machine, entrant(0));

    let ranking = ranking_of(&machine, phase(1), entrant(0));
    let data = machine.current().phases()[&phase(1)].divisions()[0].data();
    assert!(data.is_withdrawn(ranking));
    assert!(
        matches_of(&machine, phase(1), entrant(0))
            .iter()
            .all(|m| m.decision().is_some_and(|d| d.is_forfeit()))
    );
    // the other member withdraws as well, which changes nothing more
    let partner = data.rankings()[&ranking]
        .entrants()
        .iter()
        .copied()
        .find(|e| *e != entrant(0))
        .unwrap();
    withdraw(&mut machine, partner);
    assert_eq!(machine.current().withdrawn(), [entrant(0), partner]);
}

#[test]
fn a_withdrawal_is_taken_back_while_nothing_depends_on_it() {
    let mut machine = round_robin_of_four();
    withdraw(&mut machine, entrant(0));
    let mut history = SessionHistory::new();

    machine
        .reinstate(&mut history, entrant(0), EntryMeta::default())
        .unwrap();

    assert!(machine.current().withdrawn().is_empty());
    assert!(
        matches_of(&machine, phase(1), entrant(0))
            .iter()
            .all(|m| !m.is_finished())
    );
    assert!(matches!(
        machine.reinstate(&mut history, entrant(0), EntryMeta::default()),
        Err(ReinstateError::NotWithdrawn)
    ));

    // the final of a knockout scheduled after a forfeit depends on it
    let mut machine = started(4, vec![AddPhase::new(phase(1), knockout())]);
    withdraw(&mut machine, entrant(0));
    play_out_round(&mut machine, 1);
    play_out_round(&mut machine, 2);
    assert!(matches!(
        machine.reinstate(&mut history, entrant(0), EntryMeta::default()),
        Err(ReinstateError::Rejected(_))
    ));
}
