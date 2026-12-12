use tournament_engine::{AbsenceKind, plugins::phase_format::Dutch};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    error::{PairError, UnpairError},
    view::{RoundOf, RoundToPair},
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
