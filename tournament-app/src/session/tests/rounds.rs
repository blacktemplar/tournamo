use tournament_engine::{
    AbsenceKind,
    plugins::phase_format::{Dutch, SingleElimination},
    uuid::Uuid,
    vec1::vec1,
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    error::{ChangeRoundError, PairError, UnpairError},
    view::{RoundOf, RoundPairing, RoundToPair},
};

/// A Swiss of the Dutch system among Alice, Bob, Carol and Dave, started, no round paired.
fn swiss() -> Session {
    Given::new().format(Dutch::ID).started()
}

/// The round the only division pairs next, if any.
fn to_pair(session: &Session) -> Option<RoundToPair> {
    let mut rounds = session.rounds_to_pair(session.first());
    assert!(rounds.len() <= 1, "one division");
    rounds.pop()
}

/// Reports every playable match of the first phase, each won by side A.
fn play_round(session: &mut Session) {
    let phase = session.first();
    while let Some(open) = session.playable(MatchesOf::phase(phase)).first().cloned() {
        session.report(phase, open.id, MatchResult::AWins).unwrap();
    }
}

#[test]
fn a_swiss_pairs_each_round_when_asked() {
    let mut session = swiss();
    let first = DivisionRef::first(session.first());
    assert!(matches(&session).is_empty());
    assert_eq!(
        to_pair(&session),
        Some(RoundToPair {
            division: first,
            round: round(1),
            absent: Vec::new(),
        })
    );

    let paired = session.pair_round(first).unwrap();

    assert_eq!((paired.round, paired.matches), (round(1), 2));
    assert_eq!(matches(&session).len(), 2);
    assert_eq!(to_pair(&session), None, "round 1 is under way");
    assert!(matches!(
        session.pair_round(first),
        Err(PairError::NothingToPair)
    ));
    play_round(&mut session);
    assert_eq!(
        to_pair(&session).map(|to_pair| to_pair.round),
        Some(round(2))
    );
}

#[test]
fn a_team_absent_from_the_round_to_pair_is_left_out_of_it() {
    let mut session = swiss();
    let phase = session.first();
    let alice = id_of(&session, "Alice");
    session
        .mark_absent(
            phase,
            alice,
            round(1),
            Some(round(1)),
            AbsenceKind::HalfPointBye,
        )
        .unwrap();

    let absent = to_pair(&session).unwrap().absent;
    session.pair_round(DivisionRef::first(phase)).unwrap();

    assert_eq!(
        absent.iter().map(|team| names(team)).collect::<Vec<_>>(),
        [["Alice"]]
    );
    assert!(
        matches(&session)
            .iter()
            .all(|row| !names(&row.a).contains(&"Alice") && !names(&row.b).contains(&"Alice"))
    );
}

#[test]
fn a_round_paired_is_unpaired_by_undo() {
    let mut session = swiss();
    let first = DivisionRef::first(session.first());
    session.pair_round(first).unwrap();

    assert_eq!(session.undo().unwrap(), Action::PairRound(first, round(1)));

    assert!(matches(&session).is_empty());
    assert_eq!(
        to_pair(&session).map(|to_pair| to_pair.round),
        Some(round(1))
    );
}

#[test]
fn a_format_scheduling_on_its_own_has_no_round_to_pair() {
    let session = Given::new().started();

    assert_eq!(to_pair(&session), None);
}

#[test]
fn the_list_of_rounds_offers_the_round_to_pair_before_any_is_paired() {
    let mut session = swiss();
    let of = MatchesOf::phase(session.first());

    let view = session.rounds_view(of, None, "").unwrap();

    assert_eq!(view.current, round(1));
    assert!(view.matches.is_empty());
    assert_eq!(
        view.to_pair
            .iter()
            .map(|to_pair| to_pair.round)
            .collect::<Vec<_>>(),
        [round(1)]
    );
    session
        .pair_round(DivisionRef::first(session.first()))
        .unwrap();
    assert!(
        session
            .rounds_view(of, None, "")
            .unwrap()
            .to_pair
            .is_empty()
    );
}

#[test]
fn a_round_to_pair_is_how_far_the_competition_is() {
    let mut session = swiss();
    assert_eq!(
        session.progress(),
        Progress::Playing {
            round: round(1),
            open: 0
        }
    );

    session
        .pair_round(DivisionRef::first(session.first()))
        .unwrap();

    assert_eq!(
        session.progress(),
        Progress::Playing {
            round: round(1),
            open: 2
        }
    );
}

#[test]
fn a_result_is_not_undone_while_the_round_after_it_is_paired() {
    let mut session = swiss();
    let (phase, first) = (session.first(), DivisionRef::first(session.first()));
    session.pair_round(first).unwrap();
    play_round(&mut session);
    session.pair_round(first).unwrap();
    let played = matches(&session)[0].id;

    let refused = session.undo_report(phase, played).unwrap_err();

    assert_eq!(
        refused.to_string(),
        "round 2 is paired after this; unpair it first"
    );
    assert_eq!(matches(&session).len(), 4, "round 2 stays paired");
    assert_eq!(
        session.unpair_round(first).unwrap(),
        RoundOf {
            division: first,
            round: round(2)
        }
    );
    assert_eq!(matches(&session).len(), 2);
    session.undo_report(phase, played).unwrap();
}

#[test]
fn a_round_is_unpaired_until_a_match_of_it_has_a_result() {
    let mut session = swiss();
    let (phase, first) = (session.first(), DivisionRef::first(session.first()));
    assert!(session.rounds_to_unpair(phase).is_empty(), "nothing paired");
    session.pair_round(first).unwrap();
    assert_eq!(
        session.rounds_to_unpair(phase),
        [RoundOf {
            division: first,
            round: round(1)
        }]
    );
    let reported = matches(&session)[0].clone();
    session
        .report(phase, reported.id, MatchResult::AWins)
        .unwrap();

    assert!(session.rounds_to_unpair(phase).is_empty());
    assert!(matches!(
        session.unpair_round(first),
        Err(UnpairError::DependedOnBy(numbers)) if numbers == [reported.number]
    ));
}

#[test]
fn undo_pairs_a_round_unpaired_again() {
    let mut session = swiss();
    let first = DivisionRef::first(session.first());
    session.pair_round(first).unwrap();
    session.unpair_round(first).unwrap();
    assert!(matches(&session).is_empty());

    assert_eq!(
        session.undo().unwrap(),
        Action::UnpairRound(first, round(1))
    );

    assert_eq!(matches(&session).len(), 2);
}

#[test]
fn a_format_scheduling_on_its_own_has_no_round_to_unpair() {
    let mut session = Given::new().started();
    let phase = session.first();

    assert!(session.rounds_to_unpair(phase).is_empty());
    assert!(matches!(
        session.unpair_round(DivisionRef::first(phase)),
        Err(UnpairError::NothingToUnpair)
    ));
}

/// Round 1 of the only division of the first phase.
fn first_round(session: &Session) -> RoundOf {
    RoundOf {
        division: DivisionRef::first(session.first()),
        round: round(1),
    }
}

/// The names of the open matches of round 1, side A first, and of the teams with a bye there.
fn paired(session: &Session) -> (Vec<[String; 2]>, Vec<String>) {
    let pairing = session.round_pairing(first_round(session)).unwrap();
    let name = |id: &EntrantId| {
        session
            .entrants()
            .into_iter()
            .find(|row| row.id == *id)
            .unwrap()
            .name
            .unwrap()
    };
    let matches = pairing
        .matches
        .iter()
        .map(|sides| [name(&sides.a[0]), name(&sides.b[0])])
        .collect();
    (matches, pairing.byes.iter().map(name).collect())
}

/// The pairing of `matches` (names, side A first) and `byes` (names).
fn pairing_of(session: &Session, matches: &[[&str; 2]], byes: &[&str]) -> RoundPairing {
    RoundPairing {
        matches: matches
            .iter()
            .map(|[a, b]| Sides::new(vec1![id_of(session, a)], vec1![id_of(session, b)]))
            .collect(),
        byes: byes.iter().map(|name| id_of(session, name)).collect(),
    }
}

/// The names of `paired` as `pairing_of` takes them.
fn as_strs(paired: &[[String; 2]]) -> Vec<[&str; 2]> {
    paired
        .iter()
        .map(|[a, b]| [a.as_str(), b.as_str()])
        .collect()
}

#[test]
fn the_matches_of_a_round_are_changed_by_hand() {
    let mut session = swiss();
    pair(&mut session);
    let of = first_round(&session);
    let (before, _) = paired(&session);
    let [[a, b], [c, d]] = [&before[0], &before[1]];
    let swapped = [[a.as_str(), d.as_str()], [c.as_str(), b.as_str()]];

    session
        .change_round(of, &pairing_of(&session, &swapped, &[]))
        .unwrap();

    assert_eq!(as_strs(&paired(&session).0), swapped);
    assert_eq!(
        session.undo().unwrap(),
        Action::ChangeRound(of.division, of.round)
    );
    assert_eq!(paired(&session).0, before);
}

#[test]
fn a_bye_is_given_to_another_team_by_hand() {
    let mut session = Given::new()
        .format(Dutch::ID)
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Erin"])
        .started();
    pair(&mut session);
    let (matches, byes) = paired(&session);
    let resting = byes[0].as_str();
    let [a, b] = [matches[0][0].as_str(), matches[0][1].as_str()];
    let mut changed = as_strs(&matches);
    changed[0] = [resting, b];

    session
        .change_round(first_round(&session), &pairing_of(&session, &changed, &[a]))
        .unwrap();

    let (mut after, byes) = paired(&session);
    after.sort();
    let mut expected: Vec<[String; 2]> = changed
        .iter()
        .map(|[a, b]| [(*a).to_owned(), (*b).to_owned()])
        .collect();
    expected.sort();
    assert_eq!((after, byes), (expected, vec![a.to_owned()]));
}

#[test]
fn a_match_with_a_result_stays_as_it_is() {
    let mut session = swiss();
    pair(&mut session);
    let phase = session.first();
    let reported = matches(&session)[0].clone();
    session
        .report(phase, reported.id, MatchResult::AWins)
        .unwrap();
    let (open, _) = paired(&session);
    assert_eq!(open.len(), 1, "only the open match is changed");
    let [[a, b]] = [&open[0]];
    let winner = names(&reported.a)[0];

    session
        .change_round(
            first_round(&session),
            &pairing_of(&session, &[[b.as_str(), a.as_str()]], &[]),
        )
        .unwrap();
    assert_eq!(paired(&session).0, [[b.clone(), a.clone()]]);

    let refused = session.change_round(
        first_round(&session),
        &pairing_of(&session, &[[a.as_str(), winner]], &[]),
    );
    assert!(matches!(
        refused,
        Err(ChangeRoundError::Twice(team)) if names(&team) == [winner]
    ));
}

#[test]
fn a_change_leaves_every_team_one_match_or_bye() {
    let mut session = swiss();
    pair(&mut session);
    let of = first_round(&session);
    let (before, _) = paired(&session);
    let [[a, b], [c, d]] = [&before[0], &before[1]];

    let twice = session.change_round(
        of,
        &pairing_of(
            &session,
            &[[a.as_str(), b.as_str()], [a.as_str(), c.as_str()]],
            &[],
        ),
    );
    assert!(matches!(
        twice,
        Err(ChangeRoundError::Twice(team)) if names(&team) == [a.as_str()]
    ));
    let left_out =
        session.change_round(of, &pairing_of(&session, &[[a.as_str(), b.as_str()]], &[]));
    // the first of them in the order of the division
    assert!(matches!(
        left_out,
        Err(ChangeRoundError::LeftOut(team))
            if names(&team) == [c.as_str()] || names(&team) == [d.as_str()]
    ));
    let unchanged = session.change_round(of, &pairing_of(&session, &as_strs(&before), &[]));
    assert!(matches!(unchanged, Err(ChangeRoundError::Unchanged)));
}

#[test]
fn a_knockout_takes_no_change_of_its_matches() {
    let mut session = Given::new().format(SingleElimination::ID).started();
    let (before, _) = paired(&session);
    let [[a, b], [c, d]] = [&before[0], &before[1]];
    let swapped = [[a.as_str(), d.as_str()], [c.as_str(), b.as_str()]];

    let refused = session.change_round(first_round(&session), &pairing_of(&session, &swapped, &[]));

    assert!(matches!(refused, Err(ChangeRoundError::NotChangeable)));
}

#[test]
fn unpairing_a_round_changed_takes_the_change_back_too() {
    let mut session = swiss();
    pair(&mut session);
    let of = first_round(&session);
    let (before, _) = paired(&session);
    let [[a, b], [c, d]] = [&before[0], &before[1]];
    let swapped = [[a.as_str(), d.as_str()], [c.as_str(), b.as_str()]];
    session
        .change_round(of, &pairing_of(&session, &swapped, &[]))
        .unwrap();

    session.unpair_round(of.division).unwrap();
    assert!(matches(&session).is_empty());

    assert_eq!(
        session.undo().unwrap(),
        Action::UnpairRound(of.division, of.round)
    );
    assert_eq!(as_strs(&paired(&session).0), swapped);
}

#[test]
fn two_teams_swapped_trade_their_places_in_the_round() {
    let mut session = Given::new()
        .format(Dutch::ID)
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Erin"])
        .started();
    pair(&mut session);
    let (matches, byes) = paired(&session);
    let [[a, b], [x, c]] = [&matches[0], &matches[1]];
    let resting = &byes[0];
    let team = |name: &str| [id_of(&session, name)];
    let (a_id, b_id, c_id, resting_id) = (team(a), team(b), team(c), team(resting));
    let mut pairing = session.round_pairing(first_round(&session)).unwrap();

    assert!(pairing.swap(&a_id, &resting_id), "a match and a bye");
    assert!(pairing.swap(&a_id, &c_id), "a bye and a match");
    assert!(pairing.swap(&resting_id, &b_id), "the sides of a match");
    assert!(!pairing.swap(&a_id, &[EntrantId::new(Uuid::nil())]));
    session
        .change_round(first_round(&session), &pairing)
        .unwrap();

    let after = paired(&session);
    assert_eq!(
        after,
        (
            vec![[b.clone(), resting.clone()], [x.clone(), a.clone()]],
            vec![c.clone()]
        )
    );
}
