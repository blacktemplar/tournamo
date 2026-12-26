//! Changing the matches of a division by hand.

use std::num::NonZeroU32;

use tournament_engine::{
    Absence, AbsenceKind, AddEntrant, AddLateEntrant, AddPhase, Annotated, ByeKind, ChangeMatches,
    CompetitionStateMachine, CompetitionStateMachineExt, CompetitionTransition, Division, Entrant,
    EntrantId, EntryMeta, MarkAbsent, Match, MatchId, MatchResult, PairRound, PhaseId,
    PhasePluginsBuilder, RankingId, ReportMatchResult, Score, Sides, StartCompetition,
    WithoutRoles,
    plugins::{
        metrics_calculator::{
            Points, PointsByRoundCalculator, PointsCalculator, WinsDrawsLossesCalculator,
        },
        phase_format::{Dutch, MonsterDyp, RoundRobin, SingleElimination},
    },
    transitions::{AddedMatch, Change, ChangeMatchesError, Conflict, Conflicting},
    undoable_state_machine::{SessionHistory, Transition},
    uuid::Uuid,
};
use vec1::vec1;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn phase_id() -> PhaseId {
    PhaseId::new(Uuid::from_u128(0xc4a))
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

/// The plugins of a Swiss system of three rounds, a bye worth a win.
fn swiss_plugins() -> PhasePluginsBuilder {
    PhasePluginsBuilder::new()
        .format(Dutch::new(3, Some(true)))
        .add_metric(WinsDrawsLossesCalculator)
        .add_metric(
            PointsCalculator::new(Score::ONE, Score::new(0.5)).with_points_for_bye(Score::ONE),
        )
        .add_metric(PointsByRoundCalculator)
}

/// A started Swiss system of `entrants` players, its first round paired.
fn swiss(entrants: u128) -> CompetitionStateMachine {
    let mut machine = started(entrants, swiss_plugins());
    apply(&mut machine, PairRound::new(phase_id(), 0, round(1)));
    machine
}

fn apply(machine: &mut CompetitionStateMachine, transition: impl Into<CompetitionTransition>) {
    machine
        .apply_new(transition.into(), EntryMeta::default())
        .unwrap();
}

fn refusal(machine: &CompetitionStateMachine, change: &ChangeMatches) -> ChangeMatchesError {
    let error = change.check_applicable(machine.current()).unwrap_err();
    *error.downcast::<ChangeMatchesError>().unwrap()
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

/// The matches of `round`, in the order they were scheduled.
fn matches_in(machine: &CompetitionStateMachine, round: u32) -> Vec<&Match> {
    division(machine)
        .data()
        .matches()
        .values()
        .filter(|r#match| r#match.round().get() == round)
        .collect()
}

/// The pairs of the matches of `round`, each its two rankings, sorted.
fn pairs_in(machine: &CompetitionStateMachine, round: u32) -> Vec<[RankingId; 2]> {
    let mut pairs: Vec<_> = matches_in(machine, round)
        .iter()
        .map(|r#match| {
            let mut pair = [r#match.team_a()[0], r#match.team_b()[0]];
            pair.sort();
            pair
        })
        .collect();
    pairs.sort();
    pairs
}

fn one_against_one(a: RankingId, b: RankingId, round: NonZeroU32) -> AddedMatch {
    AddedMatch {
        sides: Sides::new(vec1![a], vec1![b]),
        round,
        without_roles: false,
        catch_up: false,
    }
}

/// A change of the division of the phase that swaps the opponents of the two matches `first` and
/// `second` of the same round: side A of each plays side B of the other.
fn swapping(machine: &CompetitionStateMachine, first: MatchId, second: MatchId) -> ChangeMatches {
    let matches = division(machine).data().matches();
    let (first, second) = (&matches[&first], &matches[&second]);
    let round = first.round();
    ChangeMatches::new(phase_id(), 0)
        .dropping(first.id())
        .dropping(second.id())
        .adding(one_against_one(
            first.team_a()[0],
            second.team_b()[0],
            round,
        ))
        .adding(one_against_one(
            second.team_a()[0],
            first.team_b()[0],
            round,
        ))
}

fn points(machine: &CompetitionStateMachine, ranking: RankingId) -> Score {
    division(machine).data().rankings()[&ranking]
        .metric::<Points>()
        .unwrap()
        .total()
}

/// Swapping the opponents of two matches replaces them by the swapped ones, numbered after every
/// match, and the next round is paired on the matches as changed.
#[test]
fn a_swap_replaces_the_matches_of_a_round() {
    let mut machine = swiss(4);
    let before = matches_in(&machine, 1)
        .iter()
        .map(|r#match| r#match.id())
        .collect::<Vec<_>>();
    let highest = matches_in(&machine, 1)
        .iter()
        .map(|r#match| r#match.number().get())
        .max()
        .unwrap();
    let change = swapping(&machine, before[0], before[1]);
    let expected: Vec<_> = {
        let mut pairs: Vec<_> = change
            .added_matches()
            .iter()
            .map(|added| {
                let mut pair = [added.sides.a[0], added.sides.b[0]];
                pair.sort();
                pair
            })
            .collect();
        pairs.sort();
        pairs
    };

    apply(&mut machine, change);

    assert_eq!(pairs_in(&machine, 1), expected);
    let numbers: Vec<_> = matches_in(&machine, 1)
        .iter()
        .map(|r#match| r#match.number().get())
        .collect();
    assert_eq!(numbers, [highest + 1, highest + 2]);
    let changed: Vec<_> = matches_in(&machine, 1).iter().map(|m| m.id()).collect();
    for id in changed {
        apply(
            &mut machine,
            ReportMatchResult::new(phase_id(), id, MatchResult::AWins),
        );
    }
    apply(&mut machine, PairRound::new(phase_id(), 0, round(2)));
    let met_again = pairs_in(&machine, 2)
        .iter()
        .any(|pair| pairs_in(&machine, 1).contains(pair));
    assert!(
        !met_again,
        "the Dutch system pairs on the matches as changed"
    );
}

/// The matches added stand in the round where those dropped stood, so that the others keep their
/// places, e.g. their boards.
#[test]
fn a_swap_keeps_the_places_of_the_other_matches() {
    let mut machine = swiss(8);
    let before: Vec<_> = matches_in(&machine, 1).iter().map(|m| m.id()).collect();
    let sides_a = |machine: &CompetitionStateMachine| -> Vec<RankingId> {
        let matches = matches_in(machine, 1);
        matches.iter().map(|r#match| r#match.team_a()[0]).collect()
    };
    let expected = sides_a(&machine);

    let change = swapping(&machine, before[0], before[2]);
    apply(&mut machine, change);

    assert_eq!(sides_a(&machine), expected);
    let after: Vec<_> = matches_in(&machine, 1).iter().map(|m| m.id()).collect();
    assert_eq!((after[1], after[3]), (before[1], before[3]));
    assert_ne!((after[0], after[2]), (before[0], before[2]));
}

/// A match finished keeps its result: dropping it is refused, while the open matches of its round
/// can still be changed around it.
#[test]
fn only_open_matches_can_be_dropped() {
    let mut machine = swiss(6);
    let ids: Vec<_> = matches_in(&machine, 1).iter().map(|m| m.id()).collect();
    apply(
        &mut machine,
        ReportMatchResult::new(phase_id(), ids[0], MatchResult::AWins),
    );

    let refused = swapping(&machine, ids[0], ids[1]);
    assert!(matches!(
        refusal(&machine, &refused),
        ChangeMatchesError::MatchFinished(id) if id == ids[0]
    ));

    let change = swapping(&machine, ids[1], ids[2]);
    apply(&mut machine, change);
    assert!(matches_in(&machine, 1)[0].is_finished());
    assert_eq!(matches_in(&machine, 1).len(), 3);
}

/// After a change each ranking plays a round it touches once: in two matches, or left out of one it
/// played, is refused.
#[test]
fn every_ranking_has_one_match_or_bye_in_a_round_changed() {
    let machine = swiss(4);
    let ids: Vec<_> = matches_in(&machine, 1).iter().map(|m| m.id()).collect();
    let first = &division(&machine).data().matches()[&ids[0]];
    let (a, b) = (first.team_a()[0], first.team_b()[0]);
    let other = &division(&machine).data().matches()[&ids[1]];
    let c = other.team_a()[0];

    let twice = ChangeMatches::new(phase_id(), 0)
        .dropping(ids[0])
        .adding(one_against_one(a, c, round(1)))
        .adding_bye(b, round(1));
    assert!(matches!(
        refusal(&machine, &twice),
        ChangeMatchesError::Twice(ranking, at) if ranking == c && at == round(1)
    ));

    let left_out = ChangeMatches::new(phase_id(), 0).dropping(ids[0]);
    assert!(matches!(
        refusal(&machine, &left_out),
        ChangeMatchesError::LeftOut(ranking, at) if ranking == a && at == round(1)
    ));

    let nothing = ChangeMatches::new(phase_id(), 0);
    assert!(matches!(
        refusal(&machine, &nothing),
        ChangeMatchesError::Unchanged
    ));

    let not_paired = ChangeMatches::new(phase_id(), 0)
        .dropping(ids[0])
        .adding(one_against_one(a, b, round(2)));
    assert!(matches!(
        refusal(&machine, &not_paired),
        ChangeMatchesError::RoundNotPaired(at) if at == round(2)
    ));
}

/// Moving the bye to another player: the bye that counted no longer does, the new one does.
#[test]
fn a_bye_moved_counts_for_its_new_ranking_only() {
    let mut machine = swiss(5);
    let bye = division(&machine)
        .data()
        .byes()
        .values()
        .find(|bye| bye.kind() == ByeKind::Allocated)
        .unwrap();
    let (bye_id, had_bye) = (bye.id(), bye.ranking());
    let r#match = matches_in(&machine, 1)[0];
    let (match_id, a, b) = (r#match.id(), r#match.team_a()[0], r#match.team_b()[0]);
    assert_eq!(points(&machine, had_bye), Score::ONE);

    apply(
        &mut machine,
        ChangeMatches::new(phase_id(), 0)
            .dropping(match_id)
            .dropping_bye(bye_id)
            .adding(one_against_one(had_bye, b, round(1)))
            .adding_bye(a, round(1)),
    );

    assert_eq!(points(&machine, had_bye), Score::ZERO);
    assert_eq!(points(&machine, a), Score::ONE);
    let byes = &division(&machine).data().byes();
    let new_bye = byes.values().find(|bye| bye.ranking() == a).unwrap();
    assert!(new_bye.is_reached());
}

/// A ranking whose last open match before a bye is dropped reaches the bye, though it is not one of
/// those added.
#[test]
fn a_bye_no_longer_held_back_is_reached() {
    let mut machine = started(3, PhasePluginsBuilder::new());
    let bye_in = |machine: &CompetitionStateMachine, at: u32| {
        let byes = division(machine).data().byes().values();
        let mut of_round = byes.filter(|bye| bye.round() == round(at));
        let bye = of_round.next().unwrap();
        (bye.id(), bye.ranking(), bye.is_reached())
    };
    let (_, held_back, reached) = bye_in(&machine, 2);
    assert!(!reached, "round 1 is open");
    let (first_bye, resting, _) = bye_in(&machine, 1);
    let r#match = matches_in(&machine, 1)[0];
    let other = *r#match.rankings().find(|r| **r != held_back).unwrap();
    let change = ChangeMatches::new(phase_id(), 0)
        .dropping(r#match.id())
        .dropping_bye(first_bye)
        .adding(one_against_one(resting, other, round(1)))
        .adding_bye(held_back, round(1));

    apply(&mut machine, change);

    let (_, still, reached) = bye_in(&machine, 2);
    assert_eq!((still, reached), (held_back, true));
}

/// The bye of an absence goes with the absence: it is not changed.
#[test]
fn a_bye_of_an_absence_is_kept() {
    let mut machine = started(5, swiss_plugins());
    let absent = ranking(&machine, 4);
    apply(
        &mut machine,
        MarkAbsent::new(
            phase_id(),
            Absence::new(absent, round(1), Some(round(1)), AbsenceKind::HalfPointBye),
        ),
    );
    apply(&mut machine, PairRound::new(phase_id(), 0, round(1)));
    let bye = division(&machine)
        .data()
        .byes()
        .values()
        .find(|bye| bye.ranking() == absent)
        .unwrap();

    let change = ChangeMatches::new(phase_id(), 0)
        .dropping_bye(bye.id())
        .adding_bye(absent, round(1));
    assert!(matches!(
        refusal(&machine, &change),
        ChangeMatchesError::ByeOfAbsence(id) if id == bye.id()
    ));
}

/// A round robin of six that a seventh joined late after seven results, with catch-ups: the
/// competition and the ranking of the late entrant.
fn caught_up() -> (CompetitionStateMachine, RankingId) {
    let mut machine = started(6, PhasePluginsBuilder::new().format(RoundRobin));
    let ids: Vec<_> = division(&machine)
        .data()
        .matches()
        .keys()
        .copied()
        .collect();
    for id in &ids[..7] {
        apply(
            &mut machine,
            ReportMatchResult::new(phase_id(), *id, MatchResult::AWins),
        );
    }
    let late = EntrantId::new(Uuid::from_u128(6));
    apply(
        &mut machine,
        AddLateEntrant::new(Entrant::new(late), phase_id(), None, AbsenceKind::Absent),
    );
    let ranking = division(&machine)
        .data()
        .rankings()
        .values()
        .find(|ranking| ranking.entrants().contains(&late))
        .unwrap()
        .id();
    (machine, ranking)
}

/// An open catch-up of `late`, with the opponent.
fn catch_up_of(machine: &CompetitionStateMachine, late: RankingId) -> (&Match, RankingId) {
    let catch_up = division(machine)
        .data()
        .matches()
        .values()
        .find(|r#match| r#match.is_catch_up() && !r#match.is_finished())
        .unwrap();
    let opponent = *catch_up.rankings().find(|r| **r != late).unwrap();
    (catch_up, opponent)
}

fn catch_up(a: RankingId, b: RankingId, round: NonZeroU32) -> AddedMatch {
    AddedMatch {
        catch_up: true,
        ..one_against_one(a, b, round)
    }
}

/// The late entrant's catch-up gets another opponent, who has no catch-up in its round.
#[test]
fn a_catch_up_gets_another_opponent() {
    let (mut machine, late) = caught_up();
    let (old, opponent) = catch_up_of(&machine, late);
    let (old_id, round) = (old.id(), old.round());
    let data = division(&machine).data();
    let other = *data
        .rankings()
        .keys()
        .find(|ranking| {
            ![late, opponent].contains(ranking)
                && !data.matches().values().any(|m| {
                    m.round() == round && m.is_catch_up() && m.rankings().any(|r| r == *ranking)
                })
        })
        .unwrap();

    apply(
        &mut machine,
        ChangeMatches::new(phase_id(), 0)
            .dropping(old_id)
            .adding(catch_up(late, other, round)),
    );

    let new = matches_in(&machine, round.get())
        .into_iter()
        .find(|m| m.rankings().any(|r| *r == late))
        .unwrap();
    assert!(new.is_catch_up());
    assert!(new.rankings().any(|r| *r == other));
}

/// A catch-up dropped leaves the late entrant with nothing in its round unless it gets something
/// else there, e.g. a bye; the opponent keeps its match.
#[test]
fn a_catch_up_dropped_leaves_its_late_entrant_a_bye() {
    let (mut machine, late) = caught_up();
    let (old, _) = catch_up_of(&machine, late);
    let (old_id, round) = (old.id(), old.round());

    let dropped = ChangeMatches::new(phase_id(), 0).dropping(old_id);
    assert!(matches!(
        refusal(&machine, &dropped),
        ChangeMatchesError::LeftOut(ranking, at) if ranking == late && at == round
    ));

    apply(&mut machine, dropped.adding_bye(late, round));
    let data = division(&machine).data();
    assert!(!data.matches().contains_key(&old_id));
    assert!(
        data.byes()
            .values()
            .any(|bye| bye.ranking() == late && bye.round() == round)
    );
}

/// A catch-up is added only in place of one dropped of the same ranking, so that nobody else plays
/// twice in a round.
#[test]
fn a_catch_up_replaces_one_dropped() {
    let (machine, late) = caught_up();
    let (old, opponent) = catch_up_of(&machine, late);
    let round = old.round();
    let data = division(&machine).data();
    let [first, second] = [0, 1].map(|index| {
        *data
            .rankings()
            .keys()
            .filter(|ranking| ![late, opponent].contains(ranking))
            .nth(index)
            .unwrap()
    });

    let new = ChangeMatches::new(phase_id(), 0).adding(catch_up(first, second, round));
    assert!(matches!(
        refusal(&machine, &new),
        ChangeMatchesError::NewCatchUp(at) if at == round
    ));
    let unrelated = ChangeMatches::new(phase_id(), 0)
        .dropping(old.id())
        .adding_bye(late, round)
        .adding(catch_up(first, second, round));
    assert!(matches!(
        refusal(&machine, &unrelated),
        ChangeMatchesError::NewCatchUp(_)
    ));
}

/// The same match is added once.
#[test]
fn a_match_is_added_once() {
    let machine = swiss(4);
    let ids: Vec<_> = matches_in(&machine, 1).iter().map(|m| m.id()).collect();
    let first = &division(&machine).data().matches()[&ids[0]];
    let (a, b) = (first.team_a()[0], first.team_b()[0]);

    let twice = ChangeMatches::new(phase_id(), 0)
        .dropping(ids[0])
        .adding(one_against_one(a, b, round(1)))
        .adding(one_against_one(a, b, round(1)));
    assert!(matches!(
        refusal(&machine, &twice),
        ChangeMatchesError::MatchTwice(at) if at == round(1)
    ));
}

/// A ranking does not play itself.
#[test]
fn a_ranking_on_both_sides_is_refused() {
    let machine = swiss(4);
    let r#match = matches_in(&machine, 1)[0];
    let a = r#match.team_a()[0];

    let against_itself = ChangeMatches::new(phase_id(), 0)
        .dropping(r#match.id())
        .adding(one_against_one(a, a, round(1)));
    assert!(matches!(
        refusal(&machine, &against_itself),
        ChangeMatchesError::Twice(ranking, at) if ranking == a && at == round(1)
    ));
}

/// A match and a bye named twice among those dropped are dropped once, also by a log that lists
/// them twice.
#[test]
fn a_match_or_bye_named_twice_is_dropped_once() {
    let mut machine = swiss(5);
    let bye = division(&machine).data().byes().values().next().unwrap();
    let (bye_id, had_bye) = (bye.id(), bye.ranking());
    let r#match = matches_in(&machine, 1)[0];
    let (match_id, a, b) = (r#match.id(), r#match.team_a()[0], r#match.team_b()[0]);

    apply(
        &mut machine,
        ChangeMatches::new(phase_id(), 0)
            .dropping(match_id)
            .dropping(match_id)
            .dropping_bye(bye_id)
            .dropping_bye(bye_id)
            .adding(one_against_one(had_bye, b, round(1)))
            .adding_bye(a, round(1)),
    );

    let matches = division(&machine).data().matches();
    assert!(!matches.contains_key(&match_id));
    assert_eq!(matches_in(&machine, 1).len(), 2);
    let byes = division(&machine).data().byes().values();
    assert_eq!(byes.map(|bye| bye.ranking()).collect::<Vec<_>>(), [a]);

    let mut log = serde_json::to_string(&machine).unwrap();
    for (field, id) in [
        ("dropped_matches", serde_json::to_string(&match_id).unwrap()),
        ("dropped_byes", serde_json::to_string(&bye_id).unwrap()),
    ] {
        let once = format!("\"{field}\":[{id}]");
        assert!(log.contains(&once), "{once} is not in the log");
        log = log.replace(&once, &format!("\"{field}\":[{id},{id}]"));
    }
    let loaded: CompetitionStateMachine = serde_json::from_str(&log).unwrap();
    assert_eq!(
        serde_json::to_value(loaded.current()).unwrap(),
        serde_json::to_value(machine.current()).unwrap()
    );
}

/// A knockout keeps its bracket, which a change would contradict; a Monster DYP takes only matches
/// of two against two.
#[test]
fn a_format_says_which_changes_it_takes() {
    let knockout = started(
        4,
        PhasePluginsBuilder::new().format(SingleElimination::new()),
    );
    let ids: Vec<_> = matches_in(&knockout, 1).iter().map(|m| m.id()).collect();
    assert!(matches!(
        refusal(&knockout, &swapping(&knockout, ids[0], ids[1])),
        ChangeMatchesError::NotAccepted
    ));

    let monster_dyp = PhasePluginsBuilder::new()
        .format(MonsterDyp::new(3).swiss())
        .add_metric(WinsDrawsLossesCalculator)
        .add_metric(PointsCalculator::new(Score::ONE, Score::new(0.5)));
    let mut monster = started(8, monster_dyp);
    apply(&mut monster, PairRound::new(phase_id(), 0, round(1)));
    let matches = matches_in(&monster, 1);
    let (first, second) = (matches[0], matches[1]);
    let swapped_partners = ChangeMatches::new(phase_id(), 0)
        .dropping(first.id())
        .dropping(second.id())
        .adding(AddedMatch {
            sides: Sides::new(
                vec1![first.team_a()[0], second.team_a()[1]],
                first.team_b().clone(),
            ),
            round: round(1),
            without_roles: false,
            catch_up: false,
        })
        .adding(AddedMatch {
            sides: Sides::new(
                vec1![second.team_a()[0], first.team_a()[1]],
                second.team_b().clone(),
            ),
            round: round(1),
            without_roles: false,
            catch_up: false,
        });
    assert!(matches!(
        refusal(&monster, &one_against_one_change(&monster)),
        ChangeMatchesError::NotAccepted
    ));
    apply(&mut monster, swapped_partners);
}

/// The matches of the first match of round 1 of `machine` split into two matches of one against
/// one.
fn one_against_one_change(machine: &CompetitionStateMachine) -> ChangeMatches {
    let first = matches_in(machine, 1)[0];
    ChangeMatches::new(phase_id(), 0)
        .dropping(first.id())
        .adding(one_against_one(
            first.team_a()[0],
            first.team_b()[0],
            round(1),
        ))
        .adding(one_against_one(
            first.team_a()[1],
            first.team_b()[1],
            round(1),
        ))
}

/// A match added whose sides have no roles is annotated so.
#[test]
fn a_match_added_may_have_sides_without_roles() {
    let mut machine = swiss(4);
    let ids: Vec<_> = matches_in(&machine, 1).iter().map(|m| m.id()).collect();
    let mut change = swapping(&machine, ids[0], ids[1]);
    let added = change.added_matches()[0].clone();
    change = ChangeMatches::new(phase_id(), 0)
        .dropping(ids[0])
        .dropping(ids[1])
        .adding(AddedMatch {
            without_roles: true,
            ..added
        })
        .adding(change.added_matches()[1].clone());

    apply(&mut machine, change);

    let without_roles: Vec<_> = matches_in(&machine, 1)
        .iter()
        .map(|r#match| r#match.annotation::<WithoutRoles>().is_some())
        .collect();
    assert_eq!(without_roles, [true, false]);
}

/// Unpairing a round takes back the changes of its matches with it, in one action, and undoing
/// that pairs it again as changed.
#[test]
fn unpairing_takes_the_changes_of_the_round_back() {
    let mut machine = swiss(4);
    let paired = pairs_in(&machine, 1);
    let ids: Vec<_> = matches_in(&machine, 1).iter().map(|m| m.id()).collect();
    let change = swapping(&machine, ids[0], ids[1]);
    apply(&mut machine, change);
    let changed = pairs_in(&machine, 1);
    let mut history = SessionHistory::new();

    machine
        .unpair_round(&mut history, phase_id(), 0, EntryMeta::default())
        .unwrap();
    assert!(matches_in(&machine, 1).is_empty());
    assert_eq!(division(&machine).round_to_pair(), Some(round(1)));

    history
        .undo_last(&mut machine, EntryMeta::default())
        .unwrap();
    assert_eq!(pairs_in(&machine, 1), changed);
    assert_ne!(changed, paired);
}

/// A result of a match a change added depends on the change: the dry run of undoing it names the
/// result.
#[test]
fn a_result_of_a_match_added_depends_on_the_change() {
    let mut machine = swiss(4);
    let ids: Vec<_> = matches_in(&machine, 1).iter().map(|m| m.id()).collect();
    let changed = machine
        .apply_new(
            swapping(&machine, ids[0], ids[1]).into(),
            EntryMeta::default(),
        )
        .unwrap();
    let added = matches_in(&machine, 1)[0].id();
    let reported = machine
        .apply_new(
            ReportMatchResult::new(phase_id(), added, MatchResult::AWins).into(),
            EntryMeta::default(),
        )
        .unwrap();

    assert_eq!(
        machine.effects_of(Change::Undo(changed)).unwrap().conflicts,
        [Conflict {
            entry: reported,
            phase_id: phase_id(),
            what: Conflicting::Result(added),
        }]
    );
}

/// A pairing a change depends on names the change among its conflicts.
#[test]
fn a_change_depends_on_the_pairing_of_its_round() {
    let mut machine = swiss(4);
    let ids: Vec<_> = matches_in(&machine, 1).iter().map(|m| m.id()).collect();
    let changed = machine
        .apply_new(
            swapping(&machine, ids[0], ids[1]).into(),
            EntryMeta::default(),
        )
        .unwrap();
    let (paired, _) = machine.paired_by(phase_id(), 0).unwrap();

    assert_eq!(
        machine.effects_of(Change::Undo(paired)).unwrap().conflicts,
        [Conflict {
            entry: changed,
            phase_id: phase_id(),
            what: Conflicting::Change { division: 0 },
        }]
    );
}

/// In a round robin, a match moves to another round by swapping it with one there; a late entrant
/// joins the rounds as changed.
#[test]
fn a_round_robin_takes_matches_moved_between_rounds() {
    let plugins = PhasePluginsBuilder::new().format(RoundRobin);
    let mut machine = started(4, plugins);
    let (r2, r3) = (matches_in(&machine, 2), matches_in(&machine, 3));
    let mut change = ChangeMatches::new(phase_id(), 0);
    for r#match in r2.iter().chain(&r3) {
        change = change.dropping(r#match.id());
    }
    for (r#match, to) in r2.iter().map(|m| (m, 3)).chain(r3.iter().map(|m| (m, 2))) {
        change = change.adding(one_against_one(
            r#match.team_a()[0],
            r#match.team_b()[0],
            round(to),
        ));
    }
    let (pairs_2, pairs_3) = (pairs_in(&machine, 2), pairs_in(&machine, 3));

    apply(&mut machine, change);

    assert_eq!(pairs_in(&machine, 2), pairs_3);
    assert_eq!(pairs_in(&machine, 3), pairs_2);
    apply(
        &mut machine,
        AddLateEntrant::new(
            Entrant::new(EntrantId::new(Uuid::from_u128(4))),
            phase_id(),
            None,
            AbsenceKind::Absent,
        ),
    );
    let late = ranking(&machine, 4);
    let opponents = division(&machine)
        .data()
        .matches()
        .values()
        .filter(|r#match| r#match.rankings().any(|r| *r == late))
        .count();
    assert_eq!(opponents, 4, "the late entrant plays everyone once");
}
