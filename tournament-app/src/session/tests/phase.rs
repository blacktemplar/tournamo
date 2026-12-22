use tournament_engine::plugins::{
    metrics_calculator::RoundOfEliminationCalculator, phase_format::Dutch,
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::form::Editable;

/// What a GUI offers to pick from is every registered format, and each of them is played with
/// what it offers without anything else answered.
#[test]
fn every_format_adds_a_phase_with_the_answers_it_offers() {
    let formats = Session::formats();
    assert!(formats.iter().any(|format| format.id == RoundRobin::ID));

    for format in formats {
        let mut started = Given::new().format(format.id).started();
        pair(&mut started);

        assert!(!started.rounds(started.all()).is_empty(), "{format:?}");
    }
}

/// A help explains every plugin, each by its label and description.
#[test]
fn the_glossary_has_every_format_criterion_and_metric() {
    let glossary = Session::glossary();

    let ids =
        |plugins: &[Plugin]| -> Vec<&str> { plugins.iter().map(|plugin| plugin.id).collect() };
    assert!(ids(&glossary.formats).contains(&RoundRobin::ID));
    assert!(ids(&glossary.criteria).contains(&<MoreWins as PluginType>::ID));
    assert!(ids(&glossary.metrics).contains(&RoundOfFirstLossCalculator::ID));
    let all = [glossary.formats, glossary.criteria, glossary.metrics].concat();
    assert!(all.iter().all(|plugin| plugin.description.is_some()));
}

#[test]
fn an_unknown_format_has_no_draft() {
    let session = Session::new("cup");

    assert!(matches!(
        session.phase_draft("swiss"),
        Err(PhaseDraftError::UnknownFormat(format)) if format == "swiss"
    ));
}

/// The points can be scored in many ways, so a phase ranked by them without a points calculator
/// is not added with one the operator was not asked about.
#[test]
fn a_phase_whose_plugins_do_not_fit_is_not_added() {
    let mut session = Session::new("cup");
    let mut draft = session.phase_draft(RoundRobin::ID).unwrap();
    draft
        .set(
            &ConfigPath::ROOT.field("metrics"),
            Vec::<PluginConfig>::new(),
        )
        .unwrap();

    let result = session.add_phase(&form(draft.clone()));

    assert!(
        matches!(result, Err(AddPhaseError::Invalid(_))),
        "{result:?}"
    );
    assert!(session.competition().phases().is_empty());
}

/// The draft still holds the number before, which is not what the form shows.
#[test]
fn a_phase_with_a_number_not_taken_is_neither_added_nor_edited() {
    let divisions = ConfigPath::ROOT.field("divisions");
    let mut session = Session::new("cup");
    let mut form = session.phase_form().unwrap();
    form.enter(&divisions, "x").unwrap();

    let result = session.add_phase(&form);

    assert!(matches!(result, Err(AddPhaseError::NotTaken)), "{result:?}");
    assert!(session.competition().phases().is_empty());
    form.enter(&divisions, "2").unwrap();
    let phase = session.add_phase(&form).unwrap();

    let mut form = session.phase_form_to_edit(phase).unwrap();
    form.set_name("Groups");
    form.enter(&divisions, "x").unwrap();

    let result = session.edit_phase(phase, &form);

    assert!(
        matches!(result, Err(EditPhaseError::NotTaken)),
        "{result:?}"
    );
    assert_eq!(session.competition().phases()[0].name(), None);
    form.enter(&divisions, "3").unwrap();
    assert!(session.edit_phase(phase, &form).unwrap());
}

/// The engine refuses a phase taking places another one takes, and the session says which.
#[test]
fn a_phase_taking_places_another_takes_is_refused() {
    let mut session = Given::new().added();
    let draft = session.phase_draft(SingleElimination::ID).unwrap();
    let first = session.name_of_phase(session.first());

    assert!(matches!(
        session.add_phase(&form(draft)),
        Err(AddPhaseError::Sources(SourcesError::Overlap(phase))) if phase == first
    ));
}

/// An edit starts out at the configuration the phase is played with, so changing the ranking keeps
/// the metrics, and the results reported so far stay.
#[test]
fn a_phase_is_edited_starting_out_at_its_configuration() {
    let mut session = Given::new().started();
    session
        .report(session.first(), numbered(&session, 1), MatchResult::AWins)
        .unwrap();
    let mut draft = session.phase_draft_to_edit(session.first()).unwrap();
    draft
        .set(
            &ConfigPath::ROOT.field("ranking"),
            vec![PluginConfig::of::<MoreWins>()],
        )
        .unwrap();

    assert!(
        session
            .edit_phase(session.first(), &form(draft.clone()))
            .unwrap()
    );

    assert_eq!(matches(&session)[0].result, Some(MatchResult::AWins));
    let headers: Vec<_> = session
        .standings(session.only())
        .unwrap()
        .columns
        .iter()
        .map(|column| column.header)
        .collect();
    // the points and the Sonneborn-Berger score are still calculated, but ranked by wins alone
    // the table no longer shows them
    assert_eq!(headers, ["W-D-L"]);
    assert_eq!(
        session.competition().phases()[0].plugins().metrics().len(),
        3
    );
    session.undo().unwrap();
    let unedited = Given::new().started();
    assert_eq!(
        session
            .phase_draft_to_edit(session.first())
            .unwrap()
            .answers(),
        unedited
            .phase_draft_to_edit(unedited.first())
            .unwrap()
            .answers()
    );
}

#[test]
fn a_phase_edited_without_a_change_is_left_as_it_is() {
    let mut session = Given::new().started();
    let draft = session.phase_draft_to_edit(session.first()).unwrap();
    let undoable = session.actions().undo;

    assert!(
        !session
            .edit_phase(session.first(), &form(draft.clone()))
            .unwrap()
    );
    session.undo().unwrap();

    assert!(undoable);
    assert!(
        !session.competition().is_started(),
        "the edit that changed nothing is no action, so undo undoes the start"
    );
}

/// More rounds keep those drawn already, so rounds are added after a result.
#[test]
fn rounds_are_added_to_random_rounds_after_a_result() {
    let mut session = Given::new()
        .entrants(&["A", "B", "C", "D", "E", "F", "G", "H"])
        .format(RandomRounds::ID)
        .started();
    let first = numbered(&session, 1);
    session
        .report(session.first(), first, MatchResult::AWins)
        .unwrap();
    let mut draft = session.phase_draft_to_edit(session.first()).unwrap();
    draft
        .set(&ConfigPath::ROOT.field("format").field("rounds"), 7_u32)
        .unwrap();

    assert!(
        session
            .edit_phase(session.first(), &form(draft.clone()))
            .unwrap()
    );

    assert_eq!(session.rounds(session.all()).len(), 7);
    assert_eq!(numbered(&session, 1), first);
    assert_eq!(
        matches(&session)[0].result,
        Some(MatchResult::AWins),
        "the result stays"
    );
}

/// The teams of a Monster DYP are pairs, so it never schedules the match of single entrants whose
/// result was reported, which the refusal names.
#[test]
fn an_edit_a_reported_result_does_not_fit_is_refused() {
    let mut session = Given::new().started();
    session
        .report(session.first(), numbered(&session, 1), MatchResult::AWins)
        .unwrap();
    let draft = session.phase_draft(MonsterDyp::ID).unwrap();

    let result = session.edit_phase(session.first(), &form(draft.clone()));

    assert!(
        matches!(&result, Err(EditPhaseError::ResultDoesNotFit(matches)) if *matches == [own(&[1])]),
        "{result:?}"
    );
    assert_eq!(matches(&session)[0].result, Some(MatchResult::AWins));
    assert!(matches!(
        Session::new("cup").phase_draft_to_edit(session.first()),
        Err(NoPhase)
    ));
}

/// A refused edit names every result that does not fit it, not only the first.
#[test]
fn an_edit_names_every_reported_result_it_does_not_fit() {
    let mut session = Given::new().started();
    for number in 1..=2 {
        session
            .report(
                session.first(),
                numbered(&session, number),
                MatchResult::AWins,
            )
            .unwrap();
    }
    let draft = session.phase_draft(MonsterDyp::ID).unwrap();

    let result = session.edit_phase(session.first(), &form(draft.clone()));

    assert!(
        matches!(
            &result,
            Err(EditPhaseError::ResultDoesNotFit(matches)) if *matches == [own(&[1, 2])]
        ),
        "{result:?}"
    );
    assert_eq!(
        crate::i18n::english(&result.unwrap_err()),
        "changed this way, the phase does not fit the results of its matches 1, 2; reopen those \
         matches first"
    );
}

/// A round robin pairs every round at the start, so it has no round to pair when asked.
#[test]
fn an_edit_a_paired_round_does_not_fit_names_that_round() {
    let mut session = Given::new().format(Dutch::ID).started();
    pair(&mut session);
    let draft = session.phase_draft(RoundRobin::ID).unwrap();

    let result = session.edit_phase(session.first(), &form(draft));

    assert!(
        matches!(
            &result,
            Err(EditPhaseError::PairedAfter(paired)) if paired.rounds == [(0, round(1))]
        ),
        "{result:?}"
    );
}

/// The matches of the phase edited numbered `numbers`.
fn own(numbers: &[usize]) -> MatchesOfPhase {
    MatchesOfPhase {
        phase: None,
        numbers: numbers.to_vec(),
    }
}

/// The matches of the phase that have a result, with that result.
fn reported(session: &Session) -> Vec<(MatchId, MatchResult)> {
    matches(session)
        .into_iter()
        .filter_map(|row| Some((row.id, row.result?)))
        .collect()
}

/// A round robin pairs its first round as a knockout does, so the results of a knockout's first
/// round stay when it is changed to a round robin.
#[test]
fn a_knockout_changed_to_a_round_robin_keeps_its_first_results() {
    let mut session = Given::new().format(SingleElimination::ID).started();
    session
        .report(session.first(), numbered(&session, 1), MatchResult::AWins)
        .unwrap();
    session
        .report(session.first(), numbered(&session, 2), MatchResult::AWins)
        .unwrap();
    let before = reported(&session);

    assert!(
        session
            .edit_phase(
                session.first(),
                &form(session.phase_draft(RoundRobin::ID).unwrap())
            )
            .unwrap()
    );

    assert_eq!(reported(&session), before);
}

/// A round robin plays the final of a knockout in another round, if at all, so a knockout played
/// to its end is not changed to a round robin, which keeps its results.
#[test]
fn a_finished_knockout_is_not_changed_to_a_round_robin() {
    let mut session = Given::new()
        .entrants(&["A", "B", "C", "D", "E", "F", "G", "H"])
        .format(SingleElimination::ID)
        .started();
    while let Some(open) = matches(&session)
        .into_iter()
        .find(|row| row.result.is_none())
    {
        session
            .report(session.first(), open.id, MatchResult::AWins)
            .unwrap();
    }
    let before = reported(&session);

    let result = session.edit_phase(
        session.first(),
        &form(session.phase_draft(RoundRobin::ID).unwrap()),
    );

    assert!(
        matches!(result, Err(EditPhaseError::ResultDoesNotFit(_))),
        "{result:?}"
    );
    assert_eq!(reported(&session), before);
}

/// The report's case: a new single elimination takes the round of elimination as a column.
#[test]
fn a_single_elimination_shows_the_round_of_elimination() {
    let session = Session::new("cup");
    let mut form = session
        .phase_form_with(session.phase_draft(SingleElimination::ID).unwrap(), None)
        .unwrap();

    form.add_metric(RoundOfEliminationCalculator::ID).unwrap();

    let view = form.view();
    assert!(view.issues.is_empty(), "{:?}", view.issues);
    assert!(view.complete);
}

/// A single elimination played to its end takes the round of elimination by an edit, keeping its
/// results.
#[test]
fn a_played_single_elimination_is_edited_to_show_the_round_of_elimination() {
    let mut session = Given::new()
        .entrants(&["A", "B", "C", "D", "E", "F"])
        .format(SingleElimination::ID)
        .started();
    while let Some(open) = matches(&session)
        .into_iter()
        .find(|row| row.result.is_none())
    {
        session
            .report(session.first(), open.id, MatchResult::BWins)
            .unwrap();
    }
    let before = reported(&session);
    let mut form = session.phase_form_to_edit(session.first()).unwrap();

    form.add_metric(RoundOfEliminationCalculator::ID).unwrap();

    assert!(session.edit_phase(session.first(), &form).unwrap());
    assert_eq!(reported(&session), before);
}
