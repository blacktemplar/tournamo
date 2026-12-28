use tournament_engine::{
    Source, SourceOf,
    plugins::{
        phase_format::{Dutch, Length},
        template::GroupsAndKnockout,
    },
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    error::{RemovePhaseError, StartPhaseError, UnstartPhaseError},
    form::{Editable as _, End},
    i18n::{Language, Message as _, Text, Translator},
    people::Rating,
    result_form::ResultForm,
    view::{Advance, Advancing, Cut, Open, PhaseState, RoundOf, SourceProgress, SourceRow},
};

/// A round robin of Alice, Bob, Carol and Dave, then a knockout of its places 1–2, added through
/// the form a session offers for a further phase, not started.
fn qualification_and_final() -> Session {
    let mut session = Given::new().added();
    let mut knockout = session.phase_form().unwrap();
    knockout
        .choose(
            &ConfigPath::ROOT.field("format"),
            Some(SingleElimination::ID),
        )
        .unwrap();
    knockout.set_name(" Final ");
    knockout.enter_place(0, End::To, "2");
    session.add_phase(&knockout).unwrap();
    session
}

/// The phase of `session`, then a round robin of its places 1–2, both not started.
fn with_final(mut session: Session) -> Session {
    let mut final_round = session.phase_form().unwrap();
    final_round.enter_place(0, End::To, "2");
    session.add_phase(&final_round).unwrap();
    session
}

/// The id of the phase listed at `number`, from 1.
fn phase(session: &Session, number: usize) -> PhaseId {
    session.phases()[number - 1].id
}

/// Reports every open match of the phase `phase`, each won by the entrant registered first, who
/// is first by name too.
fn play_out_by_name(session: &mut Session, phase: PhaseId) {
    while let Some(open) = session.playable(MatchesOf::phase(phase)).first().cloned() {
        let result = if names(&open.a) < names(&open.b) {
            MatchResult::AWins
        } else {
            MatchResult::BWins
        };
        session.report(phase, open.id, result).unwrap();
    }
}

/// A refused edit names the results of a later phase it does not fit, by that phase: ranked by
/// Buchholz alone, Dave and Carol, who lost most, played the strongest and would reach the final
/// Alice and Bob played.
#[test]
fn an_edit_names_the_results_of_a_later_phase_it_does_not_fit() {
    let mut session = qualification_and_final();
    session.start().unwrap();
    let qualification = session.first();
    play_out_by_name(&mut session, qualification);
    let r#final = phase(&session, 2);
    session.start_phase(r#final).unwrap();
    play_out(&mut session, r#final);
    let mut draft = session.phase_draft_to_edit(qualification).unwrap();
    draft
        .set(
            &ConfigPath::ROOT.field("ranking"),
            vec![
                PluginConfig::of::<MoreBuchholz>()
                    .with("lowest", 0)
                    .with("highest", 0),
            ],
        )
        .unwrap();

    let result = session.edit_phase(qualification, &form(draft));

    let later = MatchesOfPhase {
        phase: session.name_of_phase(r#final),
        numbers: vec![7],
    };
    assert!(
        matches!(&result, Err(EditPhaseError::ResultDoesNotFit(matches)) if *matches == [later]),
        "{result:?}"
    );
    assert_eq!(
        crate::i18n::english(&result.unwrap_err()),
        "changed this way, the phase does not fit the result of match 7 of Final, which it sends \
         entrants to; reopen that match first"
    );
}

/// The entrants of the overall standings of the phase `phase`, best first.
fn standing(session: &Session, phase: PhaseId) -> Vec<String> {
    session
        .overall_standings(phase)
        .unwrap()
        .rows
        .iter()
        .flat_map(|row| names(&row.entrants).into_iter().map(str::to_owned))
        .collect()
}

/// The qualification of [`qualification_and_final`] played by name, so that Alice and Bob reach the
/// final, which is played, and the form editing the result of Bob against Carol, entered as won by
/// Carol, which would have sent Carol to the final instead.
fn bob_beaten_after_the_final() -> (Session, ResultForm) {
    let mut session = qualification_and_final();
    session.start().unwrap();
    let qualification = session.first();
    play_out_by_name(&mut session, qualification);
    let r#final = phase(&session, 2);
    session.start_phase(r#final).unwrap();
    play_out(&mut session, r#final);
    let form = bob_beaten_by_carol(&session);
    (session, form)
}

/// The form editing the result of Bob against Carol in the first phase, entered as won by Carol.
fn bob_beaten_by_carol(session: &Session) -> ResultForm {
    beaten_by(session, "Bob", "Carol")
}

/// The form editing the result of `loser` against `winner`, registered in this order, in the first
/// phase, entered as won by `winner`.
fn beaten_by(session: &Session, loser: &str, winner: &str) -> ResultForm {
    let played = matches(session)
        .into_iter()
        .find(|row| {
            let mut both = names(&row.a);
            both.extend(names(&row.b));
            both.sort_unstable();
            both == [loser, winner]
        })
        .unwrap();
    let result = if names(&played.a) == [winner] {
        MatchResult::AWins
    } else {
        MatchResult::BWins
    };
    let mut form = session.edit_form(session.first(), played.id).unwrap();
    form.choose(&[], Some(result));
    form
}

/// [`qualification_and_final`] with the qualification played by name and the final started, Alice
/// against Bob, not played yet.
fn final_started() -> Session {
    let mut session = qualification_and_final();
    session.start().unwrap();
    let qualification = session.first();
    play_out_by_name(&mut session, qualification);
    session.start_phase(phase(&session, 2)).unwrap();
    session
}

/// The entrants of the matches of the phase `phase`, each match by its sides in order.
fn who_plays(session: &Session, phase: PhaseId) -> Vec<Vec<String>> {
    session
        .playable(MatchesOf::phase(phase))
        .iter()
        .map(|row| {
            let sides = names(&row.a).into_iter().chain(names(&row.b));
            sides.map(str::to_owned).collect()
        })
        .collect()
}

#[test]
fn an_edit_that_would_start_a_later_phase_with_others_is_asked_about() {
    let mut session = final_started();
    let r#final = phase(&session, 2);
    let form = bob_beaten_by_carol(&session);
    let changes = session.changes();

    let refused = session.edit_report(&form).unwrap_err();

    assert_eq!(
        refused.to_string(),
        "changed this way, Final would start with other teams, matches or sides"
    );
    assert_eq!(session.changes(), changes);
    let EditReportError::Redraws { redraw, .. } = refused else {
        unreachable!("just said so");
    };
    session.edit_report_redrawing(&form, &redraw).unwrap();
    let mut finalists = who_plays(&session, r#final).remove(0);
    finalists.sort_unstable();
    assert_eq!(finalists, ["Alice", "Carol"]);
}

/// Seeded the other way round, the same two meet on swapped sides, e.g. with the other colours in
/// chess: another match.
#[test]
fn an_edit_that_would_swap_the_sides_of_a_final_is_asked_about() {
    let mut session = final_started();
    let form = beaten_by(&session, "Alice", "Bob");

    let refused = session.edit_report(&form).unwrap_err();

    assert!(
        matches!(&refused, EditReportError::Redraws { in_the_way, .. } if in_the_way.is_empty()),
        "{refused:?}"
    );
}

/// The places 1 and 2 change, but whoever plays third and fourth does not.
#[test]
fn an_edit_that_starts_a_later_phase_alike_is_made() {
    let mut session = Given::new().added();
    let qualification = session.first();
    let last = add_phase_of(
        &mut session,
        vec![places(SourceOf::Phase(qualification), 3, 4)],
    );
    session.start().unwrap();
    play_out_by_name(&mut session, qualification);
    session.start_phase(last).unwrap();
    let before = who_plays(&session, last);

    session
        .edit_report(&beaten_by(&session, "Alice", "Bob"))
        .unwrap();

    assert_eq!(who_plays(&session, last), before);
}

/// A phase started while the question is open would start anew too, which nobody agreed to.
#[test]
fn an_edit_is_asked_about_again_once_it_would_redraw_something_else() {
    let mut session = with_final(qualification_and_final());
    let mut third = session.phase_form_to_edit(phase(&session, 3)).unwrap();
    third.choose_source(0, Some(session.first()));
    third.enter_place(0, End::From, "3");
    third.enter_place(0, End::To, "4");
    session.edit_phase(phase(&session, 3), &third).unwrap();
    session.start().unwrap();
    let qualification = session.first();
    play_out_by_name(&mut session, qualification);
    session.start_phase(phase(&session, 2)).unwrap();
    let form = bob_beaten_by_carol(&session);
    let asked = |refused| match refused {
        EditReportError::Redraws { redraw, .. } => redraw,
        refused => panic!("no question: {refused:?}"),
    };
    let agreed = asked(session.edit_report(&form).unwrap_err());
    session.start_phase(phase(&session, 3)).unwrap();

    let again = asked(session.edit_report_redrawing(&form, &agreed).unwrap_err());

    let numbers = |redraw: &Redraw| redraw.phases.iter().map(|p| p.number).collect::<Vec<_>>();
    assert_eq!((numbers(&agreed), numbers(&again)), (vec![2], vec![2, 3]));
    session.edit_report_redrawing(&form, &again).unwrap();
}

/// A later phase is asked about, but not what the edit draws anew in the phase edited.
#[test]
fn an_edited_phase_asks_before_starting_a_later_one_with_others() {
    let mut session = final_started();
    let (qualification, r#final) = (session.first(), phase(&session, 2));
    let mut draft = session.phase_draft_to_edit(qualification).unwrap();
    draft
        .set(
            &ConfigPath::ROOT.field("ranking"),
            vec![
                PluginConfig::of::<MoreBuchholz>()
                    .with("lowest", 0)
                    .with("highest", 0),
            ],
        )
        .unwrap();
    let edited = form(draft);
    let (before, changes) = (who_plays(&session, r#final), session.changes());

    let refused = session.edit_phase(qualification, &edited).unwrap_err();

    assert_eq!(
        refused.to_string(),
        "changed this way, Final would start with other teams, matches or sides"
    );
    assert_eq!(who_plays(&session, r#final), before);
    assert_eq!(session.changes(), changes);
    let EditPhaseError::Redraws(agreed) = refused else {
        unreachable!("just said so");
    };
    assert!(
        session
            .edit_phase_redrawing(qualification, &edited, &agreed)
            .unwrap()
    );
    let mut finalists = who_plays(&session, r#final).remove(0);
    finalists.sort_unstable();
    assert_eq!(finalists, ["Carol", "Dave"]);
}

/// Ranked by wins alone, Alice and Bob still come first and second.
#[test]
fn an_edited_phase_starting_a_later_one_alike_does_not_ask() {
    let mut session = final_started();
    let (qualification, r#final) = (session.first(), phase(&session, 2));
    let mut draft = session.phase_draft_to_edit(qualification).unwrap();
    draft
        .set(
            &ConfigPath::ROOT.field("ranking"),
            vec![PluginConfig::of::<MoreWins>()],
        )
        .unwrap();
    let before = who_plays(&session, r#final);

    assert!(session.edit_phase(qualification, &form(draft)).unwrap());

    assert_eq!(who_plays(&session, r#final), before);
}

#[test]
fn an_edited_phase_draws_itself_anew_without_asking() {
    let mut session = final_started();
    let r#final = phase(&session, 2);
    let mut edited = session.phase_form_to_edit(r#final).unwrap();
    edited
        .choose(&ConfigPath::ROOT.field("format"), Some(Dutch::ID))
        .unwrap();

    assert!(session.edit_phase(r#final, &edited).unwrap());
}

/// A result of a phase whose next phase has started is corrected in place: the standings count
/// it, while the next phase keeps the entrants it started with and what they played.
#[test]
fn a_result_is_corrected_in_place_keeping_the_next_phase_as_it_started() {
    let (mut session, form) = bob_beaten_after_the_final();
    let (qualification, r#final) = (session.first(), phase(&session, 2));
    let finalists = standing(&session, r#final);
    assert!(
        session.edit_report(&form).is_err(),
        "Carol would reach the final"
    );
    assert!(session.correctable(&form));

    let corrected = session.correct_report(&form).unwrap();

    assert_eq!(corrected.row.result, form.view().root.result);
    assert_eq!(standing(&session, qualification)[..2], ["Alice", "Carol"]);
    assert_eq!(standing(&session, r#final), finalists);
    assert_eq!(
        session.undo().unwrap(),
        Action::EditResult(Some(corrected.row))
    );
    assert_eq!(standing(&session, qualification)[..2], ["Alice", "Bob"]);
}

/// After a result corrected in place across the cut of the final, who goes on, the medals and the
/// places are those of who played the final: Bob did, Carol did not.
#[test]
fn after_a_correction_the_medals_go_to_who_played_the_final() {
    let (mut session, form) = bob_beaten_after_the_final();
    let (qualification, r#final) = (session.first(), phase(&session, 2));
    let finalists = standing(&session, r#final);

    session.correct_report(&form).unwrap();

    let standings = session
        .standings(DivisionRef::first(qualification))
        .unwrap();
    let rows: Vec<_> = standings
        .rows
        .iter()
        .map(|row| {
            (
                names(&row.entrants)[0],
                row.advances.map(|advance| advance.to),
                row.medal,
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("Alice", Some(r#final), None),
            ("Carol", None, Some(Medal::Bronze)),
            ("Bob", Some(r#final), None),
            ("Dave", None, None),
        ]
    );
    let podium = session.podium().unwrap();
    let podium: Vec<_> = podium
        .iter()
        .map(|row| (names(&row.entrants)[0], row.place.get(), row.phase))
        .collect();
    assert_eq!(
        podium,
        [
            (&*finalists[0], 1, r#final),
            (&*finalists[1], 2, r#final),
            ("Carol", 3, qualification),
        ]
    );
}

/// After a result corrected in place across the cut of the final, a phase of the places after it
/// takes whom the final left, as the standings mark them before: Carol, though second now, not Bob.
#[test]
fn after_a_correction_the_next_phase_takes_whom_the_final_left() {
    let (mut session, form) = bob_beaten_after_the_final();
    session.correct_report(&form).unwrap();
    let (qualification, r#final) = (session.first(), phase(&session, 2));
    let mut consolation = session.phase_form().unwrap();
    consolation.choose_source(0, Some(qualification));
    consolation.enter_place(0, End::From, "3");
    consolation.enter_place(0, End::To, "4");
    session.add_phase(&consolation).unwrap();
    let consolation = phase(&session, 3);
    let going_on = |session: &Session| -> Vec<_> {
        let standings = session.standings(DivisionRef::first(qualification));
        let rows = standings.unwrap().rows.into_iter();
        rows.map(|row| (names(&row.entrants)[0].to_owned(), row.advances.unwrap().to))
            .collect()
    };
    let before = going_on(&session);
    assert_eq!(
        before,
        [
            ("Alice".to_owned(), r#final),
            ("Carol".to_owned(), consolation),
            ("Bob".to_owned(), r#final),
            ("Dave".to_owned(), consolation),
        ]
    );

    session.start_phase(consolation).unwrap();

    let mut playing = standing(&session, consolation);
    playing.sort_unstable();
    assert_eq!(playing, ["Carol", "Dave"]);
    assert_eq!(going_on(&session), before);

    // the consolation would take Bob without the final
    let started = session.phase(r#final).unwrap();
    let played = *started.divisions()[0]
        .data()
        .matches()
        .keys()
        .next()
        .unwrap();
    session.undo_report(r#final, played).unwrap();
    assert!(matches!(
        session.unstart_phase_refusal(r#final),
        Some(UnstartPhaseError::StartsOtherwise(phases)) if phases[0].number == 3
    ));
    session.unstart_phase(consolation).unwrap();
    session.unstart_phase(r#final).unwrap();
}

/// Once corrected in place, a result is corrected in place on every edit, without being refused
/// again; it is reopened only as any result of the phase would be.
#[test]
fn a_corrected_result_is_corrected_in_place_again() {
    let (mut session, form) = bob_beaten_after_the_final();
    let qualification = session.first();
    session.correct_report(&form).unwrap();
    let mut again = session.edit_form(qualification, form.match_id()).unwrap();
    again.choose(&[], Some(MatchResult::Draw));

    let edited = session.edit_report(&again).unwrap();

    assert_eq!(edited.row.result, Some(MatchResult::Draw));
    // a phase taking entrants from the qualification has started, so it is not reopened
    assert!(matches!(
        session.undo_report(qualification, form.match_id()),
        Err(UndoReportError::PhaseStarted(_))
    ));
}

#[test]
fn a_further_phase_starts_out_at_every_place_of_the_phase_before() {
    let session = Given::new().added();

    let form = session.phase_form().unwrap();

    let view = form.view().entry;
    assert_eq!(view.unnamed.as_ref().unwrap().number, 2);
    assert!(!view.everyone_registered);
    assert_eq!(view.rows.len(), 1);
    assert_eq!(view.rows[0].of, Some(session.first()));
    assert_eq!((&*view.rows[0].from, &*view.rows[0].to), ("1", ""));
    assert_eq!(view.choices.len(), 2, "the registration and the phase");
    assert!(form.view().complete);
}

#[test]
fn the_first_phase_takes_everyone_registered() {
    let session = Session::new("cup");

    let view = session.phase_form().unwrap().view().entry;

    assert!(view.everyone_registered);
    assert!(view.rows.is_empty());
}

/// Asked for, the first phase takes only some places of the registration, e.g. to leave the best
/// rated for a later phase.
#[test]
fn the_first_phase_takes_some_places_of_the_registration_when_asked() {
    let mut session = Session::new("cup");
    let mut form = session.phase_form().unwrap();

    form.take_some_places();
    form.enter_place(0, End::From, "3");

    let view = form.view().entry;
    assert!(!view.everyone_registered);
    assert_eq!(view.rows.len(), 1);
    assert_eq!(view.rows[0].of, None);
    assert_eq!((&*view.rows[0].from, &*view.rows[0].to), ("3", ""));
    session.add_phase(&form).unwrap();
    assert_eq!(
        session.competition().only_phase().unwrap().sources()[..],
        [Source::new(
            SourceOf::Registration,
            NonZeroU32::new(3).unwrap(),
            None
        )]
    );
}

/// The lot decides who of the registration a source takes where its cut goes through entrants
/// of equal ratings or none.
#[test]
fn a_cut_through_equal_ratings_or_none_is_decided_by_lot() {
    let mut session = Given::new()
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Eve"])
        .added();
    let ids: Vec<_> = session.entrants().iter().map(|row| row.id).collect();
    for (id, rating) in ids.iter().zip(["1900", "1800", "1800", "1700"]) {
        session
            .set_rating(*id, Rating::parse(rating, Language::English))
            .unwrap();
    }
    let places = |from: u32, to: Option<u32>| {
        [Source::new(
            SourceOf::Registration,
            NonZeroU32::new(from).unwrap(),
            to.and_then(NonZeroU32::new),
        )]
    };
    let cuts = |session: &Session, sources: &[Source]| -> Vec<usize> {
        let warnings = session.lot_cuts(sources);
        (1..5)
            .filter(|&place| {
                warnings.contains(&Text::new("warning-lot-decides-cut").with("place", place))
            })
            .collect()
    };

    // 1900 | 1800 1800 | 1700 | none
    assert_eq!(cuts(&session, &places(1, Some(1))), Vec::<usize>::new());
    assert_eq!(cuts(&session, &places(1, Some(2))), [2]);
    assert_eq!(cuts(&session, &places(2, Some(3))), Vec::<usize>::new());
    assert_eq!(cuts(&session, &places(4, None)), Vec::<usize>::new());
    assert_eq!(cuts(&session, &places(3, Some(4))), [2]);
    session.set_rating(ids[4], None).unwrap();
    session.set_rating(ids[3], None).unwrap();
    // 1900 | 1800 1800 | none none
    assert_eq!(cuts(&session, &places(1, Some(4))), [4]);
    session.start().unwrap();
    assert!(session.lot_cuts(&places(1, Some(2))).is_empty());
}

#[test]
fn the_phases_are_listed_with_their_names_sources_and_states() {
    let session = qualification_and_final();

    let phases = session.phases();

    assert_eq!(phases.len(), 2);
    assert_eq!(phases[0].name.number, 1);
    assert_eq!(phases[0].name.name, None);
    assert_eq!(phases[0].name.format.id, RoundRobin::ID);
    assert_eq!(phases[1].name.name.as_deref(), Some("Final"));
    assert_eq!(
        phases[1].sources,
        [SourceRow {
            phase: Some(phases[0].id),
            from: NonZeroU32::MIN,
            to: NonZeroU32::new(2),
        }]
    );
    assert_eq!(
        phases[1].state,
        PhaseState::NotStarted {
            waiting_for: vec![SourceProgress {
                phase: phases[0].id,
                open: Open::NotStarted,
            }]
        }
    );
}

#[test]
fn a_phase_starts_once_the_phase_it_takes_entrants_from_is_finished() {
    let mut session = qualification_and_final();
    session.start().unwrap();
    let (first, last) = (phase(&session, 1), phase(&session, 2));
    assert_eq!(session.shown_first(), Some(first));
    assert_eq!(
        session.start_phase(last).unwrap_err().to_string(),
        "the phase can start once its entrants are known: 1 · Round robin still has 6 matches to \
         play"
    );

    play_out(&mut session, first);
    assert_eq!(
        session.phases()[0].state,
        PhaseState::Finished {
            can_start: vec![last]
        }
    );
    assert_eq!(session.shown_first(), Some(last));
    assert_eq!(session.competition_winners(), None, "a phase is left");
    session.start_phase(last).unwrap();

    assert_eq!(session.shown_first(), Some(last));
    assert_eq!(session.phases()[1].state, PhaseState::Running);
    assert_eq!(
        session
            .next_undo()
            .map(|action| matches!(action, Action::StartPhase(_))),
        Some(true)
    );
    let reported = {
        let open = session.playable(MatchesOf::phase(last))[0].id;
        session.report(last, open, MatchResult::AWins).unwrap()
    };
    assert!(reported.finished_phase);
    assert_eq!(reported.winners.as_ref().map(Vec::len), Some(1));
}

/// Side A wins every match of a round robin of four, which does not leave four different
/// records: the cut after place 2 goes through a tie or it does not, and the warning says so.
#[test]
fn a_cut_through_a_tie_is_warned_of_and_started_all_the_same() {
    let mut session = qualification_and_final();
    session.start().unwrap();
    let (first, last) = (phase(&session, 1), phase(&session, 2));
    play_out(&mut session, first);
    let standings = session.overall_standings(first).unwrap();
    let tied = standings.rows[1].rank == standings.rows[2].rank;

    let refusal = session.start_phase_refusal(last);

    assert_eq!(
        matches!(refusal, Some(StartPhaseError::CutThroughTie(_))),
        tied
    );
    if let Some(StartPhaseError::CutThroughTie(ties)) = refusal {
        assert_eq!(ties[0].rank, standings.rows[1].rank);
        assert!(ties[0].favoured.contains(&standings.rows[1].entrants));
        assert!(ties[0].others.contains(&standings.rows[2].entrants));
    }
    session.start_phase(last).unwrap();
}

/// With everyone tied, each start warns only of what it leaves to the lot: not of who plays the
/// phase started before, and of nothing where that leaves it no choice.
#[test]
fn a_start_warns_of_no_tie_that_an_earlier_start_decided() {
    let six = ["Alice", "Bob", "Carol", "Dave", "Erin", "Frank"];
    let mut session = Given::new().entrants(&six).added();
    let first = session.first();
    for (from, to) in [("1", "2"), ("3", "4"), ("5", "6")] {
        let mut form = session.phase_form().unwrap();
        form.choose_source(0, Some(first));
        form.enter_place(0, End::From, from);
        form.enter_place(0, End::To, to);
        session.add_phase(&form).unwrap();
    }
    session.start().unwrap();
    while let Some(open) = session.playable(MatchesOf::phase(first)).first().cloned() {
        session.report(first, open.id, MatchResult::Draw).unwrap();
    }
    let tied = |session: &Session, number| match session.start_phase_refusal(phase(session, number))
    {
        Some(StartPhaseError::CutThroughTie(ties)) => ties
            .iter()
            .map(|tie| (tie.favoured.len(), tie.others.len()))
            .collect(),
        None => Vec::new(),
        Some(refusal) => panic!("{refusal}"),
    };

    assert_eq!(tied(&session, 2), [(2, 4)]);
    session.start_phase(phase(&session, 2)).unwrap();
    assert_eq!(tied(&session, 3), [(2, 2)]);
    session.start_phase(phase(&session, 3)).unwrap();
    assert_eq!(tied(&session, 4), []);
}

#[test]
fn the_rows_that_go_on_are_marked_with_the_phase_they_go_to() {
    let mut session = qualification_and_final();
    session.start().unwrap();
    let (first, last) = (phase(&session, 1), phase(&session, 2));

    let standings = session.overall_standings(first).unwrap();

    // before any result everyone is tied, yet the lot has set them apart: the first two go on
    // by their place, and a line follows them
    let advances: Vec<_> = standings.rows.iter().map(|row| row.advances).collect();
    let by_place = Some(Advance {
        to: last,
        how: Advancing::ByPlace,
    });
    assert_eq!(advances, [by_place, by_place, None, None]);
    let cuts: Vec<_> = standings.rows.iter().map(|row| row.cut.clone()).collect();
    let cut = Some(Cut {
        to: last,
        how: Advancing::ByPlace,
        from: NonZeroU32::MIN,
        through: NonZeroU32::new(2).unwrap(),
        below_by_lot: Vec::new(),
    });
    assert_eq!(cuts, [None, cut, None, None]);
    assert!(standings.rows.iter().all(|row| row.medal.is_none()));
}

#[test]
fn a_result_of_a_phase_is_not_undone_once_a_phase_taking_its_entrants_started() {
    let mut session = final_started();
    let reported = matches(&session)[0].id;

    assert!(matches!(
        session.undo_report(session.first(), reported),
        Err(UndoReportError::PhaseStarted(phase)) if phase.name.as_deref() == Some("Final")
    ));
}

/// The second phase is still played when the third starts, both of places of the first.
#[test]
fn a_started_phase_edited_to_a_source_unfinished_at_its_start_names_that_source() {
    let mut session = Given::new().added();
    let first = session.first();
    let second = add_phase_of(&mut session, vec![places(SourceOf::Phase(first), 1, 2)]);
    let third = add_phase_of(&mut session, vec![places(SourceOf::Phase(first), 3, 4)]);
    session.start().unwrap();
    play_out(&mut session, first);
    session.start_phase(second).unwrap();
    session.start_phase(third).unwrap();
    let mut form = session.phase_form_to_edit(third).unwrap();
    form.set_sources(vec![places(SourceOf::Phase(second), 1, 2)]);

    let error = session.edit_phase(third, &form).unwrap_err();
    assert!(
        matches!(&error, EditPhaseError::SourceNotFinished { phase, unfinished }
            if (phase.number, unfinished.number) == (3, 2)),
        "{error:?}"
    );
    let english = "3 · Round robin started before 2 · Round robin was finished, so it cannot take \
                   entrants from it; undo the start of 3 · Round robin first";
    assert_eq!(crate::i18n::english(&error), english);
    assert_eq!(
        Translator::new(Language::German, &[])
            .text(&error.text())
            .replace(['\u{2068}', '\u{2069}'], ""),
        "3 · Jeder gegen jeden hat begonnen, bevor 2 · Jeder gegen jeden beendet war, und kann \
         daher keine Teilnehmer daraus nehmen; mache zuerst den Beginn von 3 · Jeder gegen jeden \
         rückgängig"
    );

    // finished since, but still not when the third started
    play_out(&mut session, second);
    let error = session.edit_phase(third, &form).unwrap_err();
    assert_eq!(crate::i18n::english(&error), english);

    session.unstart_phase(third).unwrap();
    assert!(session.edit_phase(third, &form).unwrap());
}

/// Undoing the start of the final makes the results of the phase before it reopenable, without
/// the session's undo, which is gone after a reload.
#[test]
fn a_phase_whose_start_is_undone_frees_the_results_it_took_its_entrants_by() {
    let mut session = qualification_and_final();
    session.start().unwrap();
    let (first, last) = (phase(&session, 1), phase(&session, 2));
    play_out(&mut session, first);
    let reported = matches(&session)[0].id;
    session.start_phase(last).unwrap();

    assert!(matches!(
        session.unstart_phase_refusal(first),
        Some(UnstartPhaseError::InUse(phases)) if phases[0].name.as_deref() == Some("Final")
    ));
    assert!(session.unstart_phase_refusal(last).is_none());
    session.unstart_phase(last).unwrap();

    assert!(matches!(
        session.phases()[1].state,
        PhaseState::NotStarted { .. }
    ));
    assert!(matches!(
        session.unstart_phase_refusal(last),
        Some(UnstartPhaseError::NotStarted)
    ));
    session.undo_report(first, reported).unwrap();
    session.undo().unwrap();
    let undone = session.undo().unwrap();
    assert!(matches!(undone, Action::UnstartPhase(Some(phase)) if phase.number == 2));
    assert!(matches!(session.phases()[1].state, PhaseState::Running));
}

/// The first phase started with the competition, so undoing its start goes back to the setup.
#[test]
fn undoing_the_start_of_the_first_phase_goes_back_to_the_setup() {
    let mut session = qualification_and_final();
    session.start().unwrap();
    let first = phase(&session, 1);
    let reported = session.playable(MatchesOf::phase(first))[0].id;
    session.report(first, reported, MatchResult::AWins).unwrap();
    assert!(matches!(
        session.unstart_phase_refusal(first),
        Some(UnstartPhaseError::Played(phases)) if phases[0].number == 1
    ));
    session.undo_report(first, reported).unwrap();

    session.unstart_phase(first).unwrap();

    assert!(!session.competition().is_started());
    session.add_entrant("Erin").unwrap();
    let erin = session.entrants()[4].clone();
    assert_eq!(session.undo().unwrap(), Action::AddEntrant(erin));
    assert_eq!(session.undo().unwrap(), Action::Unstart);
    assert!(session.competition().is_started());
}

#[test]
fn a_phase_is_removed_unless_another_takes_its_entrants() {
    let mut session = qualification_and_final();
    let (first, last) = (phase(&session, 1), phase(&session, 2));

    assert!(matches!(
        session.remove_phase_refusal(first),
        Some(RemovePhaseError::InUse(phases)) if phases[0].name.as_deref() == Some("Final")
    ));
    assert!(session.remove_phase(first).is_err());
    assert!(session.remove_phase_refusal(last).is_none());
    session.remove_phase(last).unwrap();
    assert_eq!(session.phases().len(), 1);

    let undone = session.undo().unwrap();
    assert!(matches!(undone, Action::RemovePhase(phase) if phase.number == 2));
    assert_eq!(session.phases().len(), 2);
}

#[test]
fn a_phase_whose_adding_is_undone_comes_back_with_its_name_and_sources() {
    let mut session = qualification_and_final();
    let added = session.undo().unwrap();
    assert!(matches!(added, Action::AddPhase(phase) if phase.number == 2));

    let form = session.phase_form().unwrap();

    assert_eq!(form.name(), " Final ".trim());
    assert_eq!(
        form.sources(),
        [Source::new(
            SourceOf::Phase(session.first()),
            NonZeroU32::MIN,
            NonZeroU32::new(2)
        )]
    );
}

/// Asserts that the form of a new phase of `session` starts out at no undone phase.
fn assert_fresh_form(session: &Session) {
    let form = session.phase_form().unwrap();
    assert_eq!(form.name(), "");
    assert!(form.view().complete);
}

#[test]
fn an_undone_phase_is_offered_while_the_phases_stay() {
    let mut session = qualification_and_final();
    session.undo().unwrap();
    session.add_entrant("Erin").unwrap();

    assert_eq!(session.phase_form().unwrap().name(), "Final");
}

#[test]
fn an_undone_phase_is_offered_until_it_is_redone() {
    let mut session = qualification_and_final();
    session.undo().unwrap();
    session.redo().unwrap();

    assert_fresh_form(&session);
}

#[test]
fn an_undone_phase_is_offered_until_it_is_added_again() {
    let mut session = qualification_and_final();
    session.undo().unwrap();
    let form = session.phase_form().unwrap();
    session.add_phase(&form).unwrap();

    assert_fresh_form(&session);
}

#[test]
fn an_undone_phase_is_offered_until_a_template_is_added() {
    let mut session = Given::new().added();
    session.undo().unwrap();
    session
        .add_template(
            GroupsAndKnockout::ID,
            &Translator::new(Language::English, &[]),
        )
        .unwrap();

    assert_fresh_form(&session);
}

#[test]
fn sources_taking_places_taken_or_none_are_shown_as_issues() {
    let session = qualification_and_final();
    let mut form = session.phase_form().unwrap();

    // the phase before is the final, of which nobody takes a place yet
    assert!(form.view().complete);
    form.choose_source(0, Some(session.first()));
    let view = form.view();
    assert!(!view.complete);
    assert!(view.entry.rows[0].issue.is_some(), "the final takes 1–2");
    form.enter_place(0, End::From, "3");
    assert!(form.view().complete);
    form.enter_place(0, End::To, "two");
    assert!(form.view().entry.rows[0].to_rejected.is_some());
    assert!(!form.view().complete);
    form.enter_place(0, End::To, "2");
    assert!(form.view().entry.rows[0].issue.is_some(), "3 to 2 is empty");
    form.remove_source(0);
    assert!(!form.view().entry.issues.is_empty(), "no source");
    assert!(!form.view().complete);
}

#[test]
fn the_scale_of_a_phase_counts_the_places_its_sources_take() {
    let session = qualification_and_final();
    let mut form = session.phase_form_to_edit(phase(&session, 2)).unwrap();

    // a knockout of two is a final alone
    assert_eq!(
        session.scale(&form, None).map(|scale| scale.length),
        Some(Length::exactly(1, 1))
    );
    // with its match for third place
    form.enter_place(0, End::To, "");
    assert_eq!(
        session.scale(&form, None).map(|scale| scale.length),
        Some(Length::exactly(2, 4))
    );
}

#[test]
fn the_ranking_places_everyone_by_the_phase_they_stopped_in() {
    let mut session = qualification_and_final();
    session.start().unwrap();
    let (first, last) = (phase(&session, 1), phase(&session, 2));
    play_out(&mut session, first);
    session.start_phase(last).unwrap();
    assert!(!session.ranking().is_final);
    play_out(&mut session, last);

    let ranking = session.ranking();

    assert!(ranking.is_final);
    let in_phase: Vec<_> = ranking.rows.iter().map(|row| row.phase).collect();
    assert_eq!(in_phase, [last, last, first, first]);
    assert_eq!(ranking.rows[0].medal, Some(Medal::Gold));
    assert_eq!(
        session.competition_winners(),
        Some(vec![ranking.rows[0].entrants.clone()])
    );
    assert!(matches!(session.progress(), Progress::Won { .. }));
}

/// Before a phase is finished, a cut through a rank of it is not decided: the rows of the rank
/// share their place in the ranking, as they share it in the standings.
#[test]
fn a_cut_through_a_tie_of_a_phase_still_played_splits_nothing() {
    let mut session = qualification_and_final();
    session.start().unwrap();

    let places: Vec<_> = session
        .ranking()
        .rows
        .iter()
        .map(|row| row.place.get())
        .collect();

    assert_eq!(places, [1, 1, 1, 1]);
}

/// Entrants of the registration that a phase not started yet takes are placed by it, waiting,
/// each a row of their own sharing the place their range of the registration starts at.
#[test]
fn entrants_waiting_for_a_phase_are_in_the_ranking() {
    let mut session = Session::new("cup");
    for name in ["A", "B", "C", "D", "E", "F"] {
        session.add_entrant(name).unwrap();
    }
    // a qualification of the registration from place 3
    let mut qualification = session.phase_form().unwrap();
    qualification.take_some_places();
    qualification.enter_place(0, End::From, "3");
    session.add_phase(&qualification).unwrap();
    // its best two, and the best two of the registration
    let mut knockout = session.phase_form().unwrap();
    knockout
        .choose(
            &ConfigPath::ROOT.field("format"),
            Some(SingleElimination::ID),
        )
        .unwrap();
    knockout.enter_place(0, End::To, "2");
    knockout.add_source();
    knockout.choose_source(1, None);
    knockout.enter_place(1, End::From, "1");
    knockout.enter_place(1, End::To, "2");
    session.add_phase(&knockout).unwrap();
    session.start().unwrap();

    let ranking = session.ranking();

    let rows: Vec<_> = ranking
        .rows
        .iter()
        .map(|row| (row.place.get(), row.entrants.len(), row.waiting))
        .collect();
    assert_eq!(
        rows,
        [
            (1, 1, true),
            (1, 1, true),
            (3, 1, false),
            (3, 1, false),
            (3, 1, false),
            (3, 1, false),
        ]
    );
    assert_eq!(ranking.rows[0].phase, phase(&session, 2));
    let waiting: Vec<_> = ranking
        .waiting
        .iter()
        .map(|(phase, why)| (phase.number, why.key()))
        .collect();
    assert_eq!(waiting, [(2, "error-phase-waiting")]);

    let first = phase(&session, 1);
    play_out(&mut session, first);

    assert_eq!(session.ranking().waiting, [], "the knockout can start");
}

/// A phase waiting for a few matches of a knockout names them by number and stage.
#[test]
fn a_phase_waiting_for_a_knockout_names_the_matches_left() {
    let mut session = with_final(
        Given::new()
            .configured_format::<SingleElimination>(|format| format.with("third_place_match", true))
            .added(),
    );
    session.start().unwrap();
    let (knockout, last) = (phase(&session, 1), phase(&session, 2));
    assert_eq!(
        session.start_phase_refusal(last).unwrap().to_string(),
        "the phase can start once its entrants are known: 1 · Single elimination still has match \
         1 (Semifinals) and match 2 (Semifinals) to play"
    );
    play_out(&mut session, knockout);
    session.undo().unwrap();
    let open = session.playable(MatchesOf::phase(knockout));
    let [open] = open.as_slice() else {
        panic!("one match left: {open:?}");
    };

    assert_eq!(
        session.start_phase_refusal(last).unwrap().to_string(),
        format!(
            "the phase can start once its entrants are known: 1 · Single elimination still has \
             match {} ({}) to play",
            open.number,
            english(open.stage.clone()).unwrap()
        )
    );
}

/// A phase waiting for a Swiss whose next round is not paired yet names that round.
#[test]
fn a_phase_waiting_for_a_round_to_pair_names_it() {
    let mut session = with_final(
        Given::new()
            .format(tournament_engine::plugins::phase_format::Dutch::ID)
            .added(),
    );
    session.start().unwrap();
    let (swiss, last) = (phase(&session, 1), phase(&session, 2));

    assert_eq!(
        session.start_phase_refusal(last).unwrap().to_string(),
        "the phase can start once its entrants are known: 1 · Dutch system still has round 1 to \
         play"
    );
    session.pair_round(DivisionRef::first(swiss)).unwrap();
    play_out(&mut session, swiss);
    assert_eq!(
        session.start_phase_refusal(last).unwrap().to_string(),
        "the phase can start once its entrants are known: 1 · Dutch system still has round 2 to \
         play"
    );
}

/// A phase waiting for a phase not started says so.
#[test]
fn a_phase_waiting_for_a_phase_not_started_says_so() {
    let mut session = with_final(qualification_and_final());
    session.start().unwrap();

    assert_eq!(
        session
            .start_phase_refusal(phase(&session, 3))
            .unwrap()
            .to_string(),
        "the phase can start once its entrants are known: Final has not started yet"
    );
}

/// A round robin schedules its rounds at the start, so there is nothing to unpair.
#[test]
fn an_edit_a_later_phase_changed_by_hand_does_not_fit_names_its_round() {
    let mut session = with_final(Given::new().added());
    session.start().unwrap();
    let (qualification, last) = (session.first(), phase(&session, 2));
    play_out_by_name(&mut session, qualification);
    session.start_phase(last).unwrap();
    let of = RoundOf {
        division: DivisionRef::first(last),
        round: round(1),
    };
    let mut pairing = session.round_pairing(of).unwrap();
    let sides = pairing.matches[0].clone();
    assert!(pairing.swap(&sides.a, &sides.b));
    session.change_round(of, &pairing).unwrap();
    let form = bob_beaten_by_carol(&session);

    let refused = session.edit_report(&form).unwrap_err();

    assert_eq!(
        refused.to_string(),
        "in 2 · Round robin, the matches of round 1 were changed by hand after this"
    );
}
