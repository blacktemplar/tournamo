use tournament_engine::{
    AbsenceKind, Team,
    plugins::{
        match_format::Scored,
        metrics_calculator::{
            MorePoints, PointsByRoundCalculator, PointsCalculator, WinsDrawsLossesCalculator,
        },
        phase_format::{Dutch, MonsterDyp, SingleElimination},
    },
    uuid::Uuid,
    vec1::vec1,
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    error::{AbsenceError, ChangeRoundError, PairError, UnpairError, WithdrawError},
    form::Editable as _,
    result_form::{Forfeit, ResultForm},
    view::{RoundOf, RoundPairing, RoundToPair, RoundsInTheWay},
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
            withdrawn: Vec::new(),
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
fn a_team_withdrawn_is_told_apart_from_one_absent() {
    let mut session = swiss();
    let phase = session.first();
    let first = DivisionRef::first(phase);
    let alice = id_of(&session, "Alice");
    session
        .mark_absent(phase, alice, round(2), Some(round(2)), AbsenceKind::Absent)
        .unwrap();
    for _ in 1..=2 {
        session.pair_round(first).unwrap();
        play_round(&mut session);
    }

    session.withdraw(alice).unwrap();
    let to_pair = to_pair(&session).unwrap();
    session.pair_round(first).unwrap();

    assert_eq!(to_pair.round, round(3));
    assert!(to_pair.absent.is_empty());
    assert_eq!(
        to_pair
            .withdrawn
            .iter()
            .map(|team| names(team))
            .collect::<Vec<_>>(),
        [["Alice"]]
    );
    let bye_of_alice = |number| {
        let round = session.round(session.all(), round(number)).unwrap();
        let bye = round
            .byes
            .into_iter()
            .find(|bye| names(&bye.entrants) == ["Alice"])
            .unwrap();
        (bye.absence, bye.withdrawn)
    };
    assert_eq!(bye_of_alice(2), (Some(AbsenceKind::Absent), false));
    assert_eq!(bye_of_alice(3), (Some(AbsenceKind::Absent), true));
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

/// A round no pairing is left for ends the phase, which can be told afterwards, and is unpaired
/// from the last round, so that a result can be reopened and fewer rounds set.
#[test]
fn a_round_without_a_pairing_is_told_and_unpaired_from_the_last_round() {
    let mut session = swiss();
    let phase = session.first();
    let first = DivisionRef::first(phase);
    // each of the four has met everyone after three rounds
    for _ in 1..=3 {
        session.pair_round(first).unwrap();
        play_round(&mut session);
        assert!(session.rounds_without_pairing(phase).is_empty());
    }

    assert_eq!(session.pair_round(first).unwrap().matches, 0);

    let fourth = RoundOf {
        division: first,
        round: round(4),
    };
    assert_eq!(session.rounds_without_pairing(phase), [fourth]);
    let to_unpair = |session: &Session, chosen| {
        let view = session.rounds_view(MatchesOf::phase(phase), Some(round(chosen)), "");
        view.unwrap().to_unpair
    };
    assert_eq!(to_unpair(&session, 3), [fourth]);
    assert_eq!(to_unpair(&session, 2), []);

    let mut form = session.phase_form_to_edit(phase).unwrap();
    let rounds = ConfigPath::ROOT.field("format").field("rounds");
    form.enter(&rounds, "3").unwrap();
    assert!(
        session.edit_phase(phase, &form).is_err(),
        "round 4 is asked for"
    );
    session.unpair_round(first).unwrap();
    session.edit_phase(phase, &form).unwrap();
    assert!(session.rounds_without_pairing(phase).is_empty());
    assert_eq!(to_pair(&session), None);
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
        ..RoundPairing::default()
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

/// The rematches of round `number`, changed to `matches` (names): the names of the two teams, side
/// A first, and the other rounds they meet in.
fn rematches(
    session: &Session,
    number: u32,
    matches: &[[&str; 2]],
) -> Vec<([String; 2], Vec<u32>)> {
    let of = RoundOf {
        round: round(number),
        ..first_round(session)
    };
    session
        .rematches(of, &pairing_of(session, matches, &[]))
        .into_iter()
        .map(|rematch| {
            (
                [&rematch.a, &rematch.b].map(|team| names(team)[0].to_owned()),
                rematch.rounds.into_iter().map(NonZeroU32::get).collect(),
            )
        })
        .collect()
}

#[test]
fn teams_that_met_in_an_earlier_round_meet_again_whichever_side_they_are_on() {
    let mut session = swiss();
    pair(&mut session);
    let (first, _) = paired(&session);
    play_round(&mut session);
    pair(&mut session);
    let [[a, b], [c, d]] = [&first[0], &first[1]];

    assert_eq!(
        rematches(&session, 2, &[[a, b], [d, c]]),
        [
            ([a.clone(), b.clone()], vec![1]),
            ([d.clone(), c.clone()], vec![1])
        ]
    );
}

#[test]
fn teams_whose_match_was_forfeited_do_not_meet_again() {
    let mut session = swiss();
    pair(&mut session);
    let (first, _) = paired(&session);
    let phase = session.first();
    let mut form = session.result_form(phase, matches(&session)[0].id).unwrap();
    form.set_forfeit(Some(Forfeit::By(Team::B)));
    session.report_form(&form).unwrap();
    play_round(&mut session);
    pair(&mut session);

    assert_eq!(
        rematches(&session, 2, &as_strs(&first)),
        [(first[1].clone(), vec![1])]
    );
}

#[test]
fn teams_that_meet_in_a_later_round_meet_again() {
    let session = Given::new().started();
    let (first, _) = paired(&session);
    let [[a, b], [c, d]] = [&first[0], &first[1]];
    let later = matches(&session)
        .into_iter()
        .find(|row| {
            let teams = [names(&row.a)[0], names(&row.b)[0]];
            teams.contains(&a.as_str()) && teams.contains(&d.as_str())
        })
        .unwrap()
        .round
        .get();
    assert!(later > 1);

    // where A plays D, C plays B
    assert_eq!(
        rematches(&session, 1, &[[a, d], [c, b]]),
        [
            ([a.clone(), d.clone()], vec![later]),
            ([c.clone(), b.clone()], vec![later])
        ]
    );
}

#[test]
fn teams_drawn_anew_meet_again_only_as_the_same_two_teams() {
    let session = Given::new().format(MonsterDyp::ID).started();
    let first = first_round(&session);
    let met = session.round_pairing(first).unwrap().matches.remove(0);
    let ([a, b], [c, d]) = ([met.a[0], met.a[1]], [met.b[0], met.b[1]]);
    let rounds = |a, b| {
        let pairing = RoundPairing {
            matches: vec![Sides::new(a, b)],
            ..RoundPairing::default()
        };
        // a round after every one scheduled
        let of = RoundOf {
            round: round(100),
            ..first
        };
        session
            .rematches(of, &pairing)
            .into_iter()
            .flat_map(|rematch| rematch.rounds)
            .collect::<Vec<_>>()
    };

    assert!(rounds(vec1![d, c], vec1![b, a]).contains(&round(1)));
    // each plays one they played in round 1, but in other teams
    assert!(!rounds(vec1![a, c], vec1![b, d]).contains(&round(1)));
}

#[test]
fn a_match_the_round_has_already_is_no_rematch() {
    let mut session = Given::new().started();
    let of = first_round(&session);
    let (first, _) = paired(&session);
    let [[a, b], [c, d]] = [&first[0], &first[1]];
    assert_eq!(rematches(&session, 1, &[[a, b], [d, c]]), []);

    session
        .change_round(of, &pairing_of(&session, &[[a, d], [c, b]], &[]))
        .unwrap();

    let changed = session.round_pairing(of).unwrap();
    assert_eq!(session.rematches(of, &changed), [], "warned of before");
}

/// A round robin of six that Zoe joined after seven results, with catch-ups, and a round with an
/// open catch-up of hers.
fn caught_up() -> (Session, RoundOf) {
    let mut session = Given::new()
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Eve", "Frank"])
        .started();
    let phase = session.first();
    for row in matches(&session).into_iter().take(7) {
        session.report(phase, row.id, MatchResult::AWins).unwrap();
    }
    session
        .add_late_entrant(phase, "Zoe", "", AbsenceKind::Absent)
        .unwrap();
    let open = matches(&session)
        .into_iter()
        .find(|row| row.catch_up && row.result.is_none())
        .unwrap();
    let of = RoundOf {
        division: DivisionRef::first(phase),
        round: open.round,
    };
    (session, of)
}

/// The index of Zoe's catch-up in `pairing`, with her opponent.
fn zoes_catch_up(session: &Session, pairing: &RoundPairing) -> (usize, EntrantId) {
    let zoe = id_of(session, "Zoe");
    let index = pairing
        .catch_ups
        .iter()
        .position(|sides| sides.a.contains(&zoe) || sides.b.contains(&zoe))
        .unwrap();
    let sides = &pairing.catch_ups[index];
    let opponent = if sides.a.contains(&zoe) {
        sides.b[0]
    } else {
        sides.a[0]
    };
    (index, opponent)
}

/// The entrants without a catch-up in the round `of`.
fn uncaught(session: &Session, of: RoundOf) -> Vec<EntrantId> {
    let caught: Vec<EntrantId> = matches(session)
        .into_iter()
        .filter(|row| row.round == of.round && row.catch_up)
        .flat_map(|row| row.a.into_iter().chain(row.b))
        .map(|entrant| entrant.id)
        .collect();
    session
        .entrants()
        .into_iter()
        .map(|row| row.id)
        .filter(|id| !caught.contains(id))
        .collect()
}

#[test]
fn a_catch_up_gets_another_opponent_by_hand() {
    let (mut session, of) = caught_up();
    let zoe = id_of(&session, "Zoe");
    let mut pairing = session.round_pairing(of).unwrap();
    let (index, opponent) = zoes_catch_up(&session, &pairing);
    let other = uncaught(&session, of)[0];
    assert_ne!(other, opponent);
    pairing.catch_ups[index] = Sides::new(vec1![zoe], vec1![other]);

    session.change_round(of, &pairing).unwrap();

    let changed = session.round_pairing(of).unwrap();
    assert!(
        changed
            .catch_ups
            .contains(&Sides::new(vec1![zoe], vec1![other]))
    );
}

#[test]
fn a_catch_up_removed_by_hand_leaves_a_bye() {
    let (mut session, of) = caught_up();
    let mut pairing = session.round_pairing(of).unwrap();
    let (index, _) = zoes_catch_up(&session, &pairing);
    pairing.catch_ups.remove(index);

    session.change_round(of, &pairing).unwrap();

    let changed = session.round_pairing(of).unwrap();
    assert!(changed.byes.contains(&id_of(&session, "Zoe")));
    assert_eq!(changed.catch_ups.len(), pairing.catch_ups.len());
}

#[test]
fn a_catch_up_is_added_only_in_place_of_one() {
    let (mut session, of) = caught_up();
    let mut pairing = session.round_pairing(of).unwrap();
    // two who do not play each other in the round, which would make it a match there already
    let free = uncaught(&session, of);
    let rows = matches(&session);
    let meet = |a: EntrantId, b: EntrantId| {
        rows.iter().any(|row| {
            let ids: Vec<_> = row
                .a
                .iter()
                .chain(&row.b)
                .map(|entrant| entrant.id)
                .collect();
            row.round == of.round && ids.contains(&a) && ids.contains(&b)
        })
    };
    let a = free[0];
    let b = *free[1..].iter().find(|b| !meet(a, **b)).unwrap();
    pairing.catch_ups.push(Sides::new(vec1![a], vec1![b]));

    assert!(matches!(
        session.change_round(of, &pairing),
        Err(ChangeRoundError::NewCatchUp)
    ));
}

#[test]
fn a_round_with_open_matches_can_be_changed_where_the_format_takes_it() {
    let mut session = swiss();
    let phase = session.first();
    let of = MatchesOf::phase(phase);
    assert!(
        session.rounds_to_change(of, round(1)).is_empty(),
        "not paired"
    );

    session.pair_round(DivisionRef::first(phase)).unwrap();

    assert_eq!(
        session.rounds_to_change(of, round(1)),
        [RoundOf {
            division: DivisionRef::first(phase),
            round: round(1),
        }]
    );
    play_round(&mut session);
    assert!(
        session.rounds_to_change(of, round(1)).is_empty(),
        "every match has a result"
    );
}

#[test]
fn a_knockout_keeps_its_matches() {
    let session = Given::new().format(SingleElimination::ID).started();

    let of = MatchesOf::phase(session.first());

    assert!(session.rounds_to_change(of, round(1)).is_empty());
}

/// Swaps side A of the first open match of the round `of` with side B of the last by hand.
fn swap_by_hand(session: &mut Session, of: RoundOf) {
    let mut pairing = session.round_pairing(of).unwrap();
    let a = pairing.matches.first().unwrap().a.to_vec();
    let b = pairing.matches.last().unwrap().b.to_vec();
    assert!(pairing.swap(&a, &b));
    session.change_round(of, &pairing).unwrap();
}

/// The form editing the result of the match `id` of the first phase to its other side winning.
fn other_winner(session: &Session, id: MatchId) -> ResultForm {
    let mut form = session.edit_form(session.first(), id).unwrap();
    let other = match form.view().root.result {
        Some(MatchResult::AWins) => MatchResult::BWins,
        _ => MatchResult::AWins,
    };
    form.choose(&[], Some(other));
    form
}

/// Whether `rounds` are the round `number` of the only division of a phase alone.
fn is_round(rounds: &RoundsInTheWay, number: u32) -> bool {
    rounds.rounds == [(0, round(number))]
}

/// The question of `refused`: what would be drawn anew, with nothing in the way.
fn question(refused: EditReportError) -> Redraw {
    match refused {
        EditReportError::Redraws { redraw, in_the_way } if in_the_way.is_empty() => *redraw,
        refused => panic!("no question: {refused:?}"),
    }
}

/// A Swiss with round 1 played and round 2 paired on it, and the form editing the first match so
/// that round 2 would be paired otherwise.
fn paired_on_a_wrong_result() -> (Session, ResultForm) {
    let mut session = swiss();
    pair(&mut session);
    play_round(&mut session);
    pair(&mut session);
    let form = other_winner(&session, matches(&session)[0].id);
    (session, form)
}

#[test]
fn an_edit_that_would_pair_a_later_round_otherwise_is_asked_about() {
    let (mut session, form) = paired_on_a_wrong_result();
    let (before, changes, undo) = (matches(&session), session.changes(), session.next_undo());

    let refused = session.edit_report(&form).unwrap_err();

    assert_eq!(
        refused.to_string(),
        "changed this way, round 2 would be paired differently"
    );
    assert_eq!(matches(&session), before);
    assert_eq!(session.changes(), changes);
    assert_eq!(session.next_undo(), undo);
    assert!(session.correctable(&form));
}

#[test]
fn a_round_is_paired_anew_once_agreed_to() {
    let (mut session, form) = paired_on_a_wrong_result();
    let before = matches(&session);
    let agreed = question(session.edit_report(&form).unwrap_err());

    let edited = session.edit_report_redrawing(&form, &agreed).unwrap();

    assert_eq!(edited.row.result, form.view().root.result);
    let ids = |rows: &[MatchRow]| rows.iter().map(|row| row.id).collect::<Vec<_>>();
    let after = matches(&session);
    assert_eq!(ids(&after[..2]), ids(&before[..2]));
    assert_ne!(ids(&after[2..]), ids(&before[2..]));
    session.undo().unwrap();
    assert_eq!(matches(&session), before);
}

/// What was agreed to is compared with the competition as it is by then.
#[test]
fn an_edit_agreed_to_is_made_once_nothing_would_be_paired_anew() {
    let (mut session, form) = paired_on_a_wrong_result();
    let agreed = question(session.edit_report(&form).unwrap_err());
    session
        .unpair_round(DivisionRef::first(session.first()))
        .unwrap();

    session.edit_report_redrawing(&form, &agreed).unwrap();

    assert_eq!(matches(&session).len(), 2);
}

/// With results in the round it is not paired anew, agreed to or not; its matches can be kept.
#[test]
fn a_round_with_results_in_the_way_is_only_kept() {
    let (mut session, form) = paired_on_a_wrong_result();
    let agreed = question(session.edit_report(&form).unwrap_err());
    play_round(&mut session);
    // every other match; the points before round 2 follow the correction
    let kept = |session: &Session| {
        let rows = matches(session).into_iter().skip(1);
        rows.map(|row| (row.id, row.result)).collect::<Vec<_>>()
    };
    let before = kept(&session);

    let refused = session.edit_report_redrawing(&form, &agreed).unwrap_err();

    assert_eq!(
        refused.to_string(),
        "changed this way, round 2 would be paired differently, but the results of matches 3, \
         4 do not fit that; reopen those matches first"
    );
    session.correct_report(&form).unwrap();
    assert_eq!(kept(&session), before);
}

/// A score corrected without another winner leaves the points, and so the round paired on them.
#[test]
fn an_edit_that_pairs_a_later_round_alike_is_made() {
    let mut session = Given::new()
        .format(Dutch::ID)
        .match_format(PluginConfig::of::<Scored>())
        .started();
    pair(&mut session);
    for number in 1..=2 {
        session
            .report_entered(session.all(), &format!("{number} 3-1"))
            .unwrap();
    }
    pair(&mut session);
    let before = matches(&session);
    let mut form = session.edit_form(session.first(), before[0].id).unwrap();
    form.enter_scores(&scores([(3, 2)])).unwrap();

    let edited = session.edit_report(&form).unwrap();

    assert_eq!(edited.row.scores, scores([(3, 2)]));
    assert_eq!(matches(&session)[1..], before[1..]);
}

#[test]
fn an_edit_a_later_round_changed_by_hand_does_not_fit_names_that_round() {
    let mut session = swiss();
    pair(&mut session);
    play_round(&mut session);
    let form = other_winner(&session, matches(&session)[0].id);
    pair(&mut session);
    let second = RoundOf {
        round: round(2),
        ..first_round(&session)
    };
    // changed twice, the round is named once
    swap_by_hand(&mut session, second);
    swap_by_hand(&mut session, second);

    let refused = session.edit_report(&form).unwrap_err();

    assert!(
        matches!(
            &refused,
            EditReportError::ChangedByHand { rounds, unpair: true } if is_round(rounds, 2)
        ),
        "{refused:?}"
    );
    assert_eq!(
        refused.to_string(),
        "in 1 · Dutch system, the matches of round 2 were changed by hand after this; unpair \
         that round first"
    );
    session.unpair_round(second.division).unwrap();
    session.edit_report(&form).unwrap();
}

/// Without the first of the registration everyone else moves up, so round 1 is paired otherwise.
#[test]
fn an_absence_a_round_was_changed_by_hand_after_names_that_round() {
    let mut session = Given::new()
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Erin"])
        .format(Dutch::ID)
        .started();
    let (phase, of) = (session.first(), first_round(&session));
    let first = session.competition().registration()[0];
    let row = session
        .mark_absent(phase, first, round(1), Some(round(1)), AbsenceKind::Absent)
        .unwrap();
    pair(&mut session);
    swap_by_hand(&mut session, of);

    let refused = session.take_back_absence(phase, &row.absence).unwrap_err();

    assert!(
        matches!(
            &refused,
            AbsenceError::ChangedByHand { rounds, unpair: true } if is_round(rounds, 1)
        ),
        "{refused:?}"
    );
    session.unpair_round(of.division).unwrap();
    session.take_back_absence(phase, &row.absence).unwrap();
}

#[test]
fn a_withdrawal_a_round_was_changed_by_hand_after_names_that_round() {
    let mut session = Given::new()
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Erin"])
        .format(Dutch::ID)
        .started();
    let of = first_round(&session);
    let first = session.competition().registration()[0];
    session.withdraw(first).unwrap();
    pair(&mut session);
    swap_by_hand(&mut session, of);

    let refused = session.reinstate(first).unwrap_err();

    assert!(
        matches!(
            &refused,
            WithdrawError::ChangedByHand { rounds, unpair: true } if is_round(rounds, 1)
        ),
        "{refused:?}"
    );
    session.unpair_round(of.division).unwrap();
    session.reinstate(first).unwrap();
}

/// A knockout takes no change of its matches.
#[test]
fn an_edit_of_a_phase_a_round_changed_by_hand_does_not_fit_names_that_round() {
    let mut session = Given::new().format(RoundRobin::ID).started();
    let (phase, of) = (session.first(), first_round(&session));
    swap_by_hand(&mut session, of);
    let mut form = session.phase_form_to_edit(phase).unwrap();
    form.choose(
        &ConfigPath::ROOT.field("format"),
        Some(SingleElimination::ID),
    )
    .unwrap();

    let refused = session.edit_phase(phase, &form).unwrap_err();

    assert!(
        matches!(
            &refused,
            EditPhaseError::ChangedByHand { rounds, unpair: false } if is_round(rounds, 1)
        ),
        "{refused:?}"
    );
}

/// The points by round and what they are calculated from.
fn points_by_round() -> Vec<PluginConfig> {
    vec![
        PluginConfig::of::<WinsDrawsLossesCalculator>(),
        PluginConfig::of::<PointsCalculator>(),
        PluginConfig::of::<PointsByRoundCalculator>(),
    ]
}

/// Checks that every match of each round after the first of the only division says the points its
/// sides scored in the rounds before, a win and a bye a point each, and those of round 1 none.
#[track_caller]
fn assert_points_before(session: &Session) {
    let rounds: Vec<_> = session
        .rounds(session.all())
        .iter()
        .map(|summary| session.round(session.all(), summary.round).unwrap())
        .collect();
    let scored = |team: &[EntrantRow], before: NonZeroU32| -> Score {
        let earlier = || rounds.iter().filter(|round| round.round < before);
        team.iter()
            .map(|entrant| {
                let won = earlier()
                    .flat_map(|round| &round.matches)
                    .filter(|row| match row.result {
                        Some(MatchResult::AWins) => row.a.contains(entrant),
                        Some(MatchResult::BWins) => row.b.contains(entrant),
                        _ => false,
                    })
                    .count();
                let rested = earlier()
                    .flat_map(|round| &round.byes)
                    .filter(|bye| bye.entrants.contains(entrant))
                    .count();
                Score::from(u32::try_from(won + rested).unwrap())
            })
            .sum()
    };
    for row in rounds.iter().flat_map(|round| &round.matches) {
        let expected = (row.round > NonZeroU32::MIN)
            .then(|| Sides::new(scored(&row.a, row.round), scored(&row.b, row.round)));
        assert_eq!(row.points_before, expected, "match {}", row.number);
    }
}

/// A match of a Swiss says the points its players had before its round, also once later rounds are
/// played, and those that count since a result was corrected.
#[test]
fn a_match_says_the_points_before_its_round() {
    let mut session = Given::new()
        .format(Dutch::ID)
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Erin"])
        .started();
    for _ in 1..=3 {
        pair(&mut session);
        assert_points_before(&session);
        play_round(&mut session);
        assert_points_before(&session);
    }

    let before = matches(&session);
    let mut form = session.edit_form(session.first(), before[0].id).unwrap();
    form.choose(&[], Some(MatchResult::BWins));
    session.correct_report(&form).unwrap();

    assert_points_before(&session);
    assert_ne!(
        matches(&session)
            .iter()
            .map(|row| row.points_before)
            .collect::<Vec<_>>(),
        before
            .iter()
            .map(|row| row.points_before)
            .collect::<Vec<_>>()
    );
}

/// The points of a team drawn for a match are those of its entrants together, which it was paired
/// by.
#[test]
fn a_match_of_drawn_teams_says_the_points_of_each_team_together() {
    let mut session = Given::new()
        .configured_format::<MonsterDyp>(|config| config.with("swiss", true))
        .metrics(points_by_round())
        .entrants(&["A", "B", "C", "D", "E", "F", "G", "H", "I"])
        .started();
    for _ in 1..=3 {
        pair(&mut session);
        assert_points_before(&session);
        play_round(&mut session);
    }
    assert_points_before(&session);
}

/// Where every round is scheduled at the start, the points before a round would leave out the
/// matches still to play.
#[test]
fn a_match_of_a_round_robin_says_no_points() {
    let mut session = Given::new()
        .ranking(vec![PluginConfig::of::<MorePoints>()])
        .metrics(points_by_round())
        .started();
    play_round(&mut session);

    assert!(
        matches(&session)
            .iter()
            .all(|row| row.points_before.is_none())
    );
}
