use plugin_factory::{config::Value, schema::Level};
use tournament_engine::plugins::{
    metrics_calculator::{
        HigherPointsDifference, MorePoints, MorePointsScored, MoreSonnebornBerger,
    },
    teams::RandomPairs,
    template::{GroupsAndKnockout, MonsterDypTemplate, RoundRobinTemplate},
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    form::Editable as _,
    i18n::{Language, Translator},
    session::{Dyp, MatchFormats},
};

/// A session of four entrants set up by the template `id`.
fn set_up(id: &str) -> Session {
    let mut session = Session::new("cup");
    session
        .add_named_entrants(&["Alice", "Bob", "Carol", "Dave"])
        .unwrap();
    session
        .add_template(id, &Translator::new(Language::English, &[]))
        .unwrap();
    session
}

/// The id of the plugin answering the field `field` of each phase of `session`, in order.
fn answered(session: &Session, field: &str) -> Vec<String> {
    session
        .competition()
        .phases()
        .values()
        .map(|phase| {
            PluginConfig::from_answer(phase.config().get(field).unwrap())
                .unwrap()
                .plugin()
                .to_owned()
        })
        .collect()
}

/// The form of the match format of every phase of `session`, which have the same.
fn same(session: &Session) -> PhaseForm {
    match session.match_formats() {
        Some(MatchFormats::Same(form)) => *form,
        Some(MatchFormats::Mixed) => panic!("the match formats are mixed"),
        None => panic!("there is no phase"),
    }
}

#[test]
fn the_match_format_is_set_on_every_phase_as_one_action() {
    let mut session = set_up(GroupsAndKnockout::ID);
    let mut form = same(&session);
    let match_format = ConfigPath::ROOT.field(PhasePlugins::MATCH_FORMAT);

    form.choose(&match_format, Some(BestOf::ID)).unwrap();
    assert!(session.set_match_format(&form).unwrap());

    assert_eq!(
        answered(&session, PhasePlugins::MATCH_FORMAT),
        [BestOf::ID, BestOf::ID]
    );
    assert!(matches!(
        session.undo(),
        Ok(Action::EditPhases(phases)) if phases.len() == 2
    ));
    assert!(matches!(
        session.match_formats(),
        Some(MatchFormats::Same(_))
    ));
    assert!(
        !session.set_match_format(&same(&session)).unwrap(),
        "nothing changes"
    );
}

/// The ids of the criteria each phase of `session` is ranked by, in order.
fn rankings(session: &Session) -> Vec<Vec<String>> {
    session
        .competition()
        .phases()
        .values()
        .map(|phase| {
            phase
                .config()
                .get(PhasePlugins::RANKING)
                .and_then(Value::as_array)
                .unwrap()
                .iter()
                .map(|answer| {
                    PluginConfig::from_answer(answer)
                        .unwrap()
                        .plugin()
                        .to_owned()
                })
                .collect()
        })
        .collect()
}

/// Sets the match format `id` on every phase of `session`.
fn play_by(session: &mut Session, id: &str) {
    let mut form = same(session);
    form.choose(
        &ConfigPath::ROOT.field(PhasePlugins::MATCH_FORMAT),
        Some(id),
    )
    .unwrap();
    assert!(session.set_match_format(&form).unwrap());
}

#[test]
fn the_rankings_follow_the_match_format_of_every_phase() {
    let mut session = set_up(GroupsAndKnockout::ID);
    let by_winner = rankings(&session);

    play_by(&mut session, Scored::ID);

    let by_score = rankings(&session);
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
    session.undo().unwrap();
    assert_eq!(rankings(&session), by_winner, "one step");
    session.redo().unwrap();
    assert_eq!(rankings(&session), by_score);
    play_by(&mut session, WinnerOnly::ID);
    assert_eq!(rankings(&session), by_winner);
}

#[test]
fn a_ranking_changed_by_hand_stays_whatever_the_match_format() {
    let mut session = set_up(RoundRobinTemplate::ID);
    let mut form = session.phase_form_to_edit(session.first()).unwrap();
    form.remove(&ConfigPath::ROOT.field(PhasePlugins::RANKING).index(1))
        .unwrap();
    session.edit_phase(session.first(), &form).unwrap();

    play_by(&mut session, Scored::ID);

    assert_eq!(rankings(&session), [[MorePoints::ID]]);
}

/// Set for the whole competition, the phases are still those of their template.
#[test]
fn settings_of_every_phase_keep_the_template() {
    let mut session = set_up(GroupsAndKnockout::ID);
    let based_on = |session: &Session| session.based_on(&Translator::new(Language::English, &[]));
    let before = based_on(&session);
    assert!(before.is_some());

    let mut form = same(&session);
    form.choose(
        &ConfigPath::ROOT.field(PhasePlugins::MATCH_FORMAT),
        Some(BestOf::ID),
    )
    .unwrap();
    assert!(session.set_match_format(&form).unwrap());
    assert_eq!(based_on(&session), before);

    assert!(session.set_dyp(true).unwrap());
    assert_eq!(based_on(&session), before);
    assert_eq!(session.opening_level(), Level::Basic);
}

#[test]
fn phases_of_different_match_formats_are_mixed() {
    let mut session = set_up(GroupsAndKnockout::ID);
    let knockout = session.phases()[1].id;
    let mut form = session.phase_form_to_edit(knockout).unwrap();
    form.choose(
        &ConfigPath::ROOT.field(PhasePlugins::MATCH_FORMAT),
        Some(Scored::ID),
    )
    .unwrap();
    session.edit_phase(knockout, &form).unwrap();

    assert!(matches!(session.match_formats(), Some(MatchFormats::Mixed)));
    assert!(Session::new("cup").match_formats().is_none());
}

#[test]
fn the_phases_taking_the_registration_are_played_by_drawn_pairs() {
    let mut session = set_up(RoundRobinTemplate::ID);
    assert_eq!(session.dyp(), Some(Dyp::Off));

    assert!(session.set_dyp(true).unwrap());

    assert_eq!(session.dyp(), Some(Dyp::On));
    assert_eq!(answered(&session, PhasePlugins::TEAMS), [RandomPairs::ID]);
    session.set_dyp(false).unwrap();
    assert_eq!(session.dyp(), Some(Dyp::Off));
}

/// The phases after those taking the registration keep the teams they are sent.
#[test]
fn drawn_pairs_go_on_to_the_phases_after() {
    let mut session = set_up(GroupsAndKnockout::ID);

    session.set_dyp(true).unwrap();

    assert_eq!(
        answered(&session, PhasePlugins::TEAMS)[0],
        RandomPairs::ID,
        "the groups draw the pairs"
    );
    assert_ne!(answered(&session, PhasePlugins::TEAMS)[1], RandomPairs::ID);
    assert_eq!(session.dyp(), Some(Dyp::On));
}

/// A Monster DYP draws pairs of its own.
/// A Monster DYP chosen while pairs are drawn cannot be made, but is kept, and fits once the pairs
/// are taken back; so does one of the phase they went on to.
#[test]
fn a_change_that_did_not_fit_is_kept_as_drawn_pairs_are_taken_back() {
    let mut session = set_up(GroupsAndKnockout::ID);
    session.set_dyp(true).unwrap();
    let phases: Vec<_> = session.phases().iter().map(|phase| phase.id).collect();
    let forms = phases.iter().map(|&id| {
        let mut form = session.phase_form_to_edit(id).unwrap();
        form.choose(&"format".parse().unwrap(), Some(MonsterDyp::ID))
            .unwrap();
        assert!(!form.view().complete);
        (id, form)
    });
    let forms: Vec<_> = forms.collect();

    session.set_dyp(false).unwrap();

    for (id, form) in forms {
        let kept = form.with_settings_of(&session.phase_form_to_edit(id).unwrap());
        assert!(kept.view().complete);
        assert!(session.edit_phase(id, &kept).unwrap());
    }
    assert!(
        answered(&session, "format")
            .iter()
            .all(|format| format == MonsterDyp::ID)
    );
}

#[test]
fn drawn_pairs_are_not_offered_for_a_monster_dyp() {
    assert_eq!(set_up(MonsterDypTemplate::ID).dyp(), None);
    assert_eq!(Session::new("cup").dyp(), None);
}
