//! The phases set up together in one form and saved as one action.

use plugin_factory::{config::Value, schema::Level};
use tournament_engine::{
    Columns, CompetitionStateMachineExt as _, Phase, Table,
    plugins::{
        metrics_calculator::{
            HigherPointsDifference, MorePoints, MorePointsScored, MoreSonnebornBerger,
        },
        phase_format::Dutch,
        seeding::SeededInOrder,
        teams::RandomPairs,
        template::{GroupsAndKnockout, MonsterDypTemplate, RoundRobinTemplate, SwissTemplate},
    },
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    error::{RemovePhaseError, SavePhasesError},
    form::{Dyp, Editable, FormView, MatchFormats, PhasesForm},
    i18n::Translator,
};

fn english() -> Translator {
    Translator::new(Language::English, &[])
}

/// Groups and a knockout of the template, for four entrants.
fn groups_and_knockout() -> Session {
    let mut session = Session::new("cup");
    session
        .add_named_entrants(&["Alice", "Bob", "Carol", "Dave"])
        .unwrap();
    session
        .add_template(GroupsAndKnockout::ID, &english())
        .unwrap();
    session
}

/// Changes the form at `index` of `phases`.
fn change(phases: &mut PhasesForm, index: usize, change: impl FnOnce(&mut PhaseForm)) {
    let mut form = phases.form(index).clone();
    change(&mut form);
    phases.replace(index, form);
}

/// Everything saved of the phases of `session`.
fn saved(session: &Session) -> Vec<serde_json::Value> {
    let phases = session.competition().phases().values();
    phases
        .map(|phase| serde_json::to_value(phase).unwrap())
        .collect()
}

fn divisions() -> ConfigPath {
    "divisions".parse().unwrap()
}

/// Saves `form`, then undoes and redoes that, each as one action.
fn save_undo_and_redo(session: &mut Session, form: &PhasesForm) {
    let before = saved(session);
    assert!(session.save_phases(form).unwrap());
    let after = saved(session);
    assert_ne!(before, after);
    assert!(!form.changed_since(&session.phases_form()));

    assert!(matches!(session.undo(), Ok(Action::ChangePhases)));
    assert_eq!(saved(session), before);
    assert!(matches!(session.redo(), Ok(Action::ChangePhases)));
    assert_eq!(saved(session), after);
}

#[test]
fn phases_saved_unchanged_are_no_change() {
    let mut session = groups_and_knockout();
    let changes = session.changes();
    let form = session.phases_form();

    assert!(!form.changed_since(&session.phases_form()));
    assert!(!session.save_phases(&form).unwrap());
    assert_eq!(session.changes(), changes);
}

#[test]
fn a_change_of_a_phase_keeps_what_the_phases_are() {
    let mut session = groups_and_knockout();
    let mut form = session.phases_form();
    let mut columns = Columns::new();
    columns.set("tournament_engine::points", Table::Division, Some(false));
    change(&mut form, 0, |groups| {
        groups.set_name("Pools");
        groups.set_columns(columns.clone());
    });
    assert!(form.changed_since(&session.phases_form()));

    let facts = |session: &Session| -> Vec<_> {
        let phases = session.competition().phases().values();
        phases
            .map(|phase: &Phase| (phase.id(), phase.template().cloned()))
            .collect()
    };
    let before = facts(&session);
    save_undo_and_redo(&mut session, &form);

    assert_eq!(facts(&session), before);
    let phases = session.competition().phases();
    assert_eq!(phases[0].name(), Some("Pools"));
    assert_eq!(phases[0].columns(), &columns);
}

/// Phases before the first one changed are left as they were added.
#[test]
fn a_change_of_the_last_phase_leaves_the_log_of_the_first() {
    let mut session = groups_and_knockout();
    let added = |session: &Session| session.machine.added_by(session.phases()[0].id);
    let before = added(&session);
    let mut form = session.phases_form();
    change(&mut form, 1, |knockout| knockout.set_name("Final"));

    save_undo_and_redo(&mut session, &form);

    assert_eq!(added(&session), before);
}

#[test]
fn phases_are_added_to_those_there_are_as_one_action() {
    let mut session = groups_and_knockout();
    let mut form = session.phases_form();
    form.add().unwrap();
    form.add().unwrap();

    assert!(session.save_phases(&form).unwrap());

    let phases = session.phases();
    assert_eq!(phases.len(), 4);
    assert_eq!(phases[2].sources[0].phase, Some(phases[1].id));
    assert_eq!(phases[3].sources[0].phase, Some(phases[2].id));
    assert_eq!(session.based_on(&english()).unwrap().added.len(), 2);
    assert!(matches!(
        session.undo(),
        Ok(Action::AddPhases(phases)) if phases.len() == 2
    ));
    assert_eq!(session.phases().len(), 2);
}

/// A phase added to the forms starts out as the form of a new phase does once those are saved.
#[test]
fn a_phase_added_starts_as_the_form_of_a_new_phase() {
    let mut session = groups_and_knockout();
    let mut form = session.phases_form();
    let mut best_of = form.form(0).clone();
    best_of
        .choose(&"match_format".parse().unwrap(), Some(BestOf::ID))
        .unwrap();
    form.set_match_format(&best_of).unwrap();
    form.add().unwrap();
    let added = form.form(2).clone();
    form.remove(2).unwrap();
    session.save_phases(&form).unwrap();

    let new = session.phase_form().unwrap();
    assert!(!added.changed_since(&new));
    assert_eq!(added.view_at(Level::Expert), new.view_at(Level::Expert));

    // the first phase of a competition
    let session = Session::new("cup");
    let mut form = session.phases_form();
    assert!(form.match_formats().is_none());
    form.add().unwrap();
    assert!(!form.form(0).changed_since(&session.phase_form().unwrap()));
    assert!(form.changed_since(&session.phases_form()));
}

/// The first phase is edited, the second removed, and one added in its place.
#[test]
fn phases_are_edited_removed_and_added_as_one_action() {
    let mut session = groups_and_knockout();
    let mut form = session.phases_form();
    let ids = form.ids();
    change(&mut form, 0, |groups| {
        groups.enter(&divisions(), "1").unwrap();
    });
    form.remove(1).unwrap();
    form.add().unwrap();

    save_undo_and_redo(&mut session, &form);

    let phases = session.phases();
    assert_eq!(phases.len(), 2);
    assert_eq!(phases[0].id, ids[0]);
    assert_ne!(phases[1].id, ids[1]);
    session.start().unwrap();
}

#[test]
fn a_phase_removed_alone_is_undone_as_that() {
    let mut session = groups_and_knockout();
    let mut form = session.phases_form();
    form.remove(1).unwrap();
    session.save_phases(&form).unwrap();

    assert_eq!(session.phases().len(), 1);
    assert!(matches!(
        session.undo(),
        Ok(Action::RemovePhase(phase)) if phase.number == 2
    ));
    assert_eq!(session.phases().len(), 2);
}

/// Changing them one after the other, both would take the same places in between.
#[test]
fn two_phases_exchange_the_places_they_take() {
    let places = |from, to| {
        let place = |place| NonZeroU32::new(place).unwrap();
        vec![Source::new(
            SourceOf::Registration,
            place(from),
            Some(place(to)),
        )]
    };
    let mut session = Session::new("cup");
    add_phase_of(&mut session, places(1, 4));
    add_phase_of(&mut session, places(5, 8));
    let mut form = session.phases_form();
    change(&mut form, 0, |phase| phase.set_sources(places(5, 8)));
    assert!(!form.complete(), "both take the same places");
    change(&mut form, 1, |phase| phase.set_sources(places(1, 4)));

    save_undo_and_redo(&mut session, &form);

    let phases = session.phases();
    assert_eq!(phases[0].sources[0].from.get(), 5);
    assert_eq!(phases[1].sources[0].from.get(), 1);
}

#[test]
fn a_phase_others_take_entrants_from_is_not_removed() {
    let mut form = groups_and_knockout().phases_form();

    assert!(matches!(
        form.remove(0),
        Err(RemovePhaseError::InUse(users)) if users.len() == 1 && users[0].number == 2
    ));
    assert_eq!(form.ids().len(), 2);

    assert!(form.remove_refusal(1).is_none());
    form.remove(1).unwrap();
    form.remove(0).unwrap();
    assert!(form.ids().is_empty());
}

#[test]
fn another_template_replaces_the_phases() {
    let mut session = groups_and_knockout();
    let form = session
        .template_form(SwissTemplate::ID, &english())
        .unwrap();
    assert!(form.changed_since(&session.phases_form()));

    save_undo_and_redo(&mut session, &form);

    assert_eq!(session.phases().len(), 1);
    assert_eq!(session.phases()[0].name.format.id, Dutch::ID);
    assert_eq!(
        session.based_on(&english()).unwrap().template.id,
        SwissTemplate::ID
    );
}

#[test]
fn every_phase_is_removed() {
    let mut session = groups_and_knockout();
    let form = Session::new("cup").phases_form();

    save_undo_and_redo(&mut session, &form);

    assert!(session.phases().is_empty());
}

/// Nothing is appended to the log, although another phase was changed as well.
#[test]
fn phases_with_one_that_cannot_be_played_are_not_saved() {
    let mut session = groups_and_knockout();
    let changes = session.changes();
    let refused = |session: &mut Session, wrong: &dyn Fn(&mut PhaseForm)| {
        let mut form = session.phases_form();
        change(&mut form, 0, |groups| groups.set_name("Pools"));
        change(&mut form, 1, wrong);
        assert!(form.changed_since(&session.phases_form()));
        assert!(!form.complete());
        assert!(matches!(
            session.save_phases(&form),
            Err(SavePhasesError::Invalid(phase)) if phase.number == 2
        ));
    };

    refused(&mut session, &|knockout| {
        knockout.enter(&divisions(), "x").unwrap();
    });
    refused(&mut session, &|knockout| {
        knockout
            .choose(&"format".parse().unwrap(), Some(MonsterDyp::ID))
            .unwrap();
        knockout
            .choose(&"teams".parse().unwrap(), Some(RandomPairs::ID))
            .unwrap();
    });
    refused(&mut session, &|knockout| knockout.set_sources(Vec::new()));
    assert_eq!(session.changes(), changes);
}

/// What the phases draw comes from their ids, which they keep.
#[test]
fn phases_added_anew_draw_the_same() {
    let drawn = |session: &mut Session| {
        session.start().unwrap();
        serde_json::to_value(session.competition().phases()[0].divisions()).unwrap()
    };
    let mut session = groups_and_knockout();
    let before = drawn(&mut session);
    session.undo().unwrap();

    let mut form = session.phases_form();
    change(&mut form, 0, |groups| groups.set_name("Pools"));
    session.save_phases(&form).unwrap();

    assert_eq!(drawn(&mut session), before);
}

#[test]
fn the_phases_of_a_started_competition_are_not_saved_together() {
    let mut session = groups_and_knockout();
    let mut form = session.phases_form();
    change(&mut form, 0, |groups| groups.set_name("Pools"));
    session.start().unwrap();
    let changes = session.changes();

    assert!(matches!(
        session.save_phases(&form),
        Err(SavePhasesError::Started)
    ));
    assert_eq!(session.changes(), changes);
}

/// Own phases start out at one phase, valid as offered, which is saved as any.
#[test]
fn own_phases_start_out_at_one_phase() {
    let mut session = Session::new("cup");
    let form = session.own_phases_form().unwrap();

    assert_eq!(form.ids().len(), 1);
    assert!(form.changed_since(&session.phases_form()));
    assert!(form.complete());
    assert!(session.save_phases(&form).unwrap());
    assert_eq!(session.phases().len(), 1);
    assert!(session.based_on(&english()).is_none());
}

/// At the basic level a summary of the phases tells in each neither the match format nor drawn
/// pairs, which it says once for all, but the groups and what was changed from the template; above
/// it, or for a phase alone, all of it is told of the phase.
#[test]
fn a_summary_of_the_phases_tells_in_each_what_the_form_does_not_set_for_all() {
    const BASIC: [&str; 2] = [PhasePlugins::FORMAT, PhasePlugins::DIVISIONS];
    let names = |view: &FormView| -> Vec<_> {
        let fields = view.summary();
        fields.iter().map(|field| field.name).collect()
    };
    let mut session = groups_and_knockout();
    let mut form = session.phases_form();
    form.set_dyp(true).unwrap();
    change(&mut form, 1, |knockout| {
        let seeding = ConfigPath::ROOT.field(PhasePlugins::SEEDING);
        knockout.choose(&seeding, Some(SeededInOrder::ID)).unwrap();
    });
    session.save_phases(&form).unwrap();
    let form = session.phases_form();

    assert_eq!(names(&form.view_told(0, Level::Basic)), BASIC);
    assert_eq!(
        names(&form.view_told(1, Level::Basic)),
        [PhasePlugins::FORMAT, PhasePlugins::SEEDING]
    );
    for told in [
        form.view_told(0, Level::Advanced),
        form.form(0).view_told(Level::Basic),
    ] {
        let told = names(&told);
        for field in [PhasePlugins::MATCH_FORMAT, PhasePlugins::TEAMS] {
            assert!(told.contains(&field), "{field} in {told:?}");
        }
    }
}

/// The forms of the phases of the template `id`, for four entrants.
fn template(id: &str) -> PhasesForm {
    let mut session = Session::new("cup");
    session
        .add_named_entrants(&["Alice", "Bob", "Carol", "Dave"])
        .unwrap();
    session.template_form(id, &english()).unwrap()
}

/// The match format of every phase of `phases`, which have the same.
fn same(phases: &PhasesForm) -> PhaseForm {
    match phases.match_formats() {
        Some(MatchFormats::Same(form)) => *form,
        _ => panic!("the phases have no match format in common"),
    }
}

/// Plays every phase of `phases` in the match format `id`.
fn play_by(phases: &mut PhasesForm, id: &str) {
    let mut form = same(phases);
    form.choose(&match_format(), Some(id)).unwrap();
    assert!(phases.set_match_format(&form).unwrap());
}

fn match_format() -> ConfigPath {
    ConfigPath::ROOT.field(PhasePlugins::MATCH_FORMAT)
}

/// The ids of the plugins answering the field `field` of each phase of `phases`.
fn answered(phases: &PhasesForm, field: &str) -> Vec<Vec<String>> {
    let ids = |answer: &Value| -> Vec<String> {
        let answers = answer
            .as_array()
            .map_or(std::slice::from_ref(answer), Vec::as_slice);
        answers
            .iter()
            .map(|answer| {
                let config = PluginConfig::from_answer(answer).unwrap();
                config.plugin().to_owned()
            })
            .collect()
    };
    phases
        .forms()
        .map(|form| ids(form.draft().answers().get(field).unwrap()))
        .collect()
}

#[test]
fn the_rankings_follow_the_match_format_of_every_phase() {
    let mut phases = template(GroupsAndKnockout::ID);
    let by_winner = answered(&phases, PhasePlugins::RANKING);

    play_by(&mut phases, Scored::ID);

    let by_score = answered(&phases, PhasePlugins::RANKING);
    assert_eq!(
        by_score[0],
        [
            MorePoints::ID,
            HigherPointsDifference::ID,
            MorePointsScored::ID,
            MoreSonnebornBerger::ID
        ]
    );
    assert_eq!(by_score[1], by_winner[1], "a knockout ranks as before");
    play_by(&mut phases, WinnerOnly::ID);
    assert_eq!(answered(&phases, PhasePlugins::RANKING), by_winner);
    assert!(!phases.set_match_format(&same(&phases)).unwrap());
}

#[test]
fn a_ranking_changed_by_hand_stays_whatever_the_match_format() {
    let mut phases = template(RoundRobinTemplate::ID);
    let ranking = ConfigPath::ROOT.field(PhasePlugins::RANKING);
    change(&mut phases, 0, |form| {
        form.remove(&ranking.index(1)).unwrap();
    });

    play_by(&mut phases, Scored::ID);

    assert_eq!(answered(&phases, PhasePlugins::RANKING), [[MorePoints::ID]]);
}

/// Set for the whole competition, the phases saved are still those of their template.
#[test]
fn settings_of_every_phase_keep_the_template() {
    let mut session = groups_and_knockout();
    let before = session.based_on(&english());
    assert!(before.is_some());

    let mut form = session.phases_form();
    play_by(&mut form, BestOf::ID);
    form.set_dyp(true).unwrap();
    session.save_phases(&form).unwrap();

    assert_eq!(session.based_on(&english()), before);
    assert_eq!(session.opening_level(), Level::Basic);
}

/// A number of the match format of all phases that is not taken keeps them from being saved, and
/// is still shown, by the setting and by the first phase, until it is corrected.
#[test]
fn a_number_of_the_match_format_not_taken_keeps_the_phases_from_being_saved() {
    let mut session = groups_and_knockout();
    let mut phases = session.phases_form();
    play_by(&mut phases, BestOf::ID);
    let games = match_format().field("games");

    let mut form = same(&phases);
    form.enter(&games, "abc").unwrap();
    phases.set_match_format(&form).unwrap();

    assert!(!phases.complete());
    assert_eq!(
        phases.hidden_issues(Level::Basic),
        None,
        "the setting says so"
    );
    assert!(!same(&phases).all_taken());
    assert!(matches!(
        session.save_phases(&phases),
        Err(SavePhasesError::Invalid(_))
    ));

    let mut form = same(&phases);
    form.enter(&games, "5").unwrap();
    assert!(phases.set_match_format(&form).unwrap());
    assert!(phases.complete());
    assert!(session.save_phases(&phases).unwrap());
}

/// What is wrong with the match format of a phase of its own is hidden where the basic view shows
/// none.
#[test]
fn a_mixed_match_format_not_taken_is_a_hidden_issue() {
    let mut phases = template(GroupsAndKnockout::ID);
    change(&mut phases, 1, |knockout| {
        knockout.choose(&match_format(), Some(BestOf::ID)).unwrap();
        knockout
            .enter(&match_format().field("games"), "abc")
            .unwrap();
    });

    assert!(matches!(phases.match_formats(), Some(MatchFormats::Mixed)));
    assert_eq!(phases.hidden_issues(Level::Basic), Some(Level::Advanced));
}

#[test]
fn drawn_pairs_are_not_offered_for_a_monster_dyp() {
    assert_eq!(template(MonsterDypTemplate::ID).dyp(), None);
    assert_eq!(template(RoundRobinTemplate::ID).dyp(), Some(Dyp::Off));
    assert_eq!(Session::new("cup").phases_form().dyp(), None);
}
