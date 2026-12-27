use plugin_factory::schema::Level;
use tournament_engine::plugins::{
    phase_format::{Dutch, Length, MonsterDyp},
    seeding::{GroupWinnersApart, SeededAtRandom, SeededInOrder},
    teams::RandomPairs,
    template::{
        GroupsAndKnockout, MonsterDypTemplate, RoundRobinTemplate, SwissTemplate, Template,
    },
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    error::{AddTemplateError, SavePhasesError},
    form::{Dyp, Editable, End, Mark, MatchFormats, PhasesForm},
    i18n::{Language, Translator},
};

fn english() -> Translator {
    Translator::new(Language::English, &[])
}

/// A session with the entrants `names`.
fn with_entrants(names: &[&str]) -> Session {
    let mut session = Session::new("cup");
    session.add_named_entrants(names).unwrap();
    session
}

#[test]
fn the_templates_of_the_engine_are_offered() {
    let templates: Vec<_> = Session::templates()
        .iter()
        .map(|template| template.id)
        .collect();
    assert!(templates.contains(&GroupsAndKnockout::ID));
    assert!(templates.contains(&RoundRobinTemplate::ID));
}

/// The forms of a template's phases are named in the language, and a later one knows the
/// phases before it, which are not added yet, so that it takes places of them.
#[test]
fn the_forms_of_a_template_know_the_phases_before_them() {
    let session = with_entrants(&["Alice", "Bob", "Carol", "Dave"]);
    let template = session
        .template_form(
            GroupsAndKnockout::ID,
            &Translator::new(Language::German, &[]),
        )
        .unwrap();
    let names: Vec<_> = (0..2).map(|index| template.name(index).name).collect();
    assert_eq!(
        names,
        [
            Some("Gruppenphase".to_owned()),
            Some("K.-o.-Phase".to_owned())
        ]
    );

    let knockout = template.form(1).entry_view();
    assert_eq!(knockout.rows[0].of, Some(template.ids()[0]));
    assert_eq!(knockout.rows[0].to, "4");
    assert!(
        knockout
            .choices
            .iter()
            .any(|choice| choice.phase == Some(template.ids()[0]))
    );
    assert!(template.complete());
    assert_eq!(
        session.competition().phases().len(),
        0,
        "nothing is added yet"
    );
}

/// What is changed in the forms before adding is what is added, and the forms after a changed
/// one follow it, e.g. a knockout takes places of three groups.
#[test]
fn the_phases_of_a_template_are_added_as_their_forms_were_changed() {
    let mut session = with_entrants(&["Alice", "Bob", "Carol", "Dave", "Eve", "Frank"]);
    let mut template = session
        .template_form(GroupsAndKnockout::ID, &english())
        .unwrap();
    let knockout = template.revision(1);
    let mut groups = template.form(0).clone();
    groups.enter(&"divisions".parse().unwrap(), "3").unwrap();
    template.replace(0, groups);
    assert!(
        template.revision(1) > knockout,
        "the knockout knows the groups"
    );

    session.save_phases(&template).unwrap();
    let ids = template.ids();
    assert_eq!(
        session.competition().phases()[&ids[0]]
            .plugins()
            .divisions()
            .get(),
        3
    );
    assert!(session.based_on(&english()).is_some());
    session.undo().unwrap();
    assert!(session.competition().phases().is_empty());
}

/// The match format and drawn pairs are set on the forms at once, the pairs on those taking the
/// registration, which a later phase then takes as pairs.
#[test]
fn the_settings_of_the_whole_competition_are_set_on_the_forms() {
    let session = with_entrants(&["Alice", "Bob", "Carol", "Dave"]);
    let mut template = session
        .template_form(GroupsAndKnockout::ID, &english())
        .unwrap();
    assert!(matches!(
        template.match_formats(),
        Some(MatchFormats::Same(_))
    ));
    assert_eq!(template.dyp(), Some(Dyp::Off));

    assert!(template.set_dyp(true).unwrap());
    assert_eq!(template.dyp(), Some(Dyp::On));
    assert_eq!(
        template.form(1).entrants_per_qualifier(),
        NonZeroU32::new(2),
        "the knockout takes the pairs"
    );

    let mut best_of = template.form(0).clone();
    best_of
        .choose(&"match_format".parse().unwrap(), Some(BestOf::ID))
        .unwrap();
    assert!(template.set_match_format(&best_of).unwrap());
    let Some(MatchFormats::Same(form)) = template.match_formats() else {
        panic!("one match format");
    };
    assert_eq!(
        form.draft().answers().get(PhasePlugins::MATCH_FORMAT),
        best_of.draft().answers().get(PhasePlugins::MATCH_FORMAT)
    );
}

/// Drawn pairs that no longer fit, as a Monster DYP draws pairs of its own, are still offered to
/// be taken back, and only then no longer offered.
#[test]
fn drawn_pairs_that_do_not_fit_are_taken_back() {
    let mut template = with_entrants(&["Alice", "Bob", "Carol", "Dave"])
        .template_form(GroupsAndKnockout::ID, &english())
        .unwrap();
    template.set_dyp(true).unwrap();
    let mut groups = template.form(0).clone();
    groups
        .choose(&"format".parse().unwrap(), Some(MonsterDyp::ID))
        .unwrap();
    template.replace(0, groups);
    assert!(!template.form(0).view().complete);
    assert_eq!(template.dyp(), Some(Dyp::On));
    let groups = template.form(0);
    let view = groups.view_basic(groups.basic_fields(), template.dyp());
    let format = view.fields.iter().find(|field| field.name == "format");
    assert_eq!(
        format
            .unwrap()
            .issues
            .iter()
            .map(|issue| english().sentence(issue))
            .collect::<Vec<_>>(),
        [
            "\u{2068}Monster DYP\u{2069} draws partners itself, so untick \
             “Draw your partner (DYP)” above."
        ]
    );
    assert_eq!(template.hidden_issues(Level::Basic), None);
    assert_eq!(template.hidden_issues(Level::Advanced), None);

    assert!(template.set_dyp(false).unwrap());

    assert!(template.form(0).view().complete);
    assert_eq!(template.dyp(), None);
}

/// A Monster DYP after a phase of drawn pairs says both ways to resolve that, and nothing else
/// does.
#[test]
fn a_monster_dyp_after_drawn_pairs_says_to_untick_or_split_them() {
    let mut template = with_entrants(&["Alice", "Bob", "Carol", "Dave"])
        .template_form(GroupsAndKnockout::ID, &english())
        .unwrap();
    template.set_dyp(true).unwrap();
    let mut knockout = template.form(1).clone();
    knockout
        .choose(&"format".parse().unwrap(), Some(MonsterDyp::ID))
        .unwrap();
    template.replace(1, knockout);

    let knockout = template.form(1);
    let view = knockout.view_basic(knockout.basic_fields(), template.dyp());
    let format = view.fields.iter().find(|field| field.name == "format");
    let issues = &format.unwrap().issues;
    assert_eq!(issues.len(), 1);
    assert_eq!(
        english().sentence(&issues[0]),
        "\u{2068}Monster DYP\u{2069} draws partners itself: untick “Draw your partner (DYP)” for \
         all phases, or split the pairs for this phase in the advanced settings."
    );
    assert_eq!(template.hidden_issues(Level::Basic), None);

    template.set_dyp(false).unwrap();

    assert!(template.complete());
}

/// A phase that cannot be played as its form stands keeps the template from being added, e.g. a
/// Monster DYP of drawn pairs, which draws pairs of its own.
#[test]
fn a_template_with_a_phase_that_cannot_be_played_is_not_added() {
    let mut session = with_entrants(&["Alice", "Bob", "Carol", "Dave"]);
    let mut template = session
        .template_form(MonsterDypTemplate::ID, &english())
        .unwrap();
    let mut pairs = template.form(0).clone();
    pairs
        .choose(&"teams".parse().unwrap(), Some(RandomPairs::ID))
        .unwrap();
    template.replace(0, pairs);
    assert!(!template.complete());

    assert!(matches!(
        session.save_phases(&template),
        Err(SavePhasesError::Invalid(phase)) if phase.number == 1
    ));
    assert!(session.competition().phases().is_empty());
}

/// None of the phases is added, not even those before the one whose form shows the number.
#[test]
fn a_template_with_a_number_not_taken_is_not_added() {
    let divisions = "divisions".parse().unwrap();
    let mut session = with_entrants(&["Alice", "Bob", "Carol", "Dave"]);
    let mut template = session
        .template_form(GroupsAndKnockout::ID, &english())
        .unwrap();
    let mut knockout = template.form(1).clone();
    knockout.enter(&divisions, "x").unwrap();
    template.replace(1, knockout.clone());

    assert!(matches!(
        session.save_phases(&template),
        Err(SavePhasesError::Invalid(phase)) if phase.number == 2
    ));
    assert!(session.competition().phases().is_empty());
    knockout.enter(&divisions, "1").unwrap();
    template.replace(1, knockout);
    session.save_phases(&template).unwrap();
    assert_eq!(session.phases().len(), 2);
}

/// How long each phase of a template takes is known before it is added, the knockout's from the
/// form of the group phase, and the same once added; it follows the groups and drawn pairs.
#[test]
fn the_scale_of_the_phases_of_a_template_is_known_before_they_are_added() {
    let names: Vec<_> = (1..=16).map(|number| format!("Player {number}")).collect();
    let mut session = with_entrants(&names.iter().map(String::as_str).collect::<Vec<_>>());
    let mut template = session
        .template_form(GroupsAndKnockout::ID, &english())
        .unwrap();
    let scales = |template: &PhasesForm| -> Vec<_> {
        let forms = template.forms();
        forms
            .map(|form| {
                assert_eq!(session.unfit(form, Some(template)), None);
                let scale = session.scale(form, Some(template)).unwrap();
                (scale.entrants, scale.teams, scale.length)
            })
            .collect()
    };
    // 2 groups of 8, then the best 4 with a match for third place
    let proposed = [
        (16, 16, Length::exactly(7, 2 * 28)),
        (4, 4, Length::exactly(2, 4)),
    ];
    assert_eq!(scales(&template), proposed);

    let mut groups = template.form(0).clone();
    groups
        .enter(&ConfigPath::ROOT.field(PhasePlugins::DIVISIONS), "4")
        .unwrap();
    let mut changed = template.clone();
    changed.replace(0, groups);
    assert_eq!(
        scales(&changed),
        [(16, 16, Length::exactly(3, 4 * 6)), proposed[1]],
        "4 groups of 4"
    );

    let mut pairs = template.clone();
    pairs.set_dyp(true).unwrap();
    assert_eq!(
        scales(&pairs),
        [
            (16, 8, Length::exactly(3, 2 * 6)),
            (8, 4, Length::exactly(2, 4)),
        ],
        "2 groups of 4 pairs, then the best 4 pairs"
    );

    template = pairs;
    let before = scales(&template);
    session.save_phases(&template).unwrap();
    let ids = template.ids();
    let added: Vec<_> = ids
        .iter()
        .map(|id| {
            let form = session.phase_form_to_edit(*id).unwrap();
            let scale = session.scale(&form, None).unwrap();
            (scale.entrants, scale.teams, scale.length)
        })
        .collect();
    assert_eq!(added, before);
}

/// With too few entrants for its groups, or a number that makes no pairs, the group phase of a
/// template says so instead before it is added.
#[test]
fn a_phase_of_a_template_says_before_it_is_added_why_it_cannot_start() {
    let unfit = |names: &[&str], dyp| {
        let session = with_entrants(names);
        let mut template = session
            .template_form(GroupsAndKnockout::ID, &english())
            .unwrap();
        template.set_dyp(dyp).unwrap();
        let groups = template.form(0);
        assert_eq!(session.scale(groups, Some(&template)), None);
        session
            .unfit(groups, Some(&template))
            .map(|why| why.key().to_owned())
    };

    assert_eq!(unfit(&[], false), None, "nobody entered yet");
    assert_eq!(
        unfit(&["Alice", "Bob", "Carol"], false).as_deref(),
        Some("warning-too-many-groups")
    );
    assert_eq!(
        unfit(&["Alice", "Bob", "Carol", "Dave", "Eve"], true).as_deref(),
        Some("warning-teams-unfit")
    );
}

/// The phase of the Swiss system is called so, not by its format, the Dutch system.
#[test]
fn the_swiss_system_adds_a_phase_called_so() {
    let mut session = with_entrants(&["Alice", "Bob", "Carol", "Dave"]);

    session
        .add_template(SwissTemplate::ID, &Translator::new(Language::German, &[]))
        .unwrap();

    let phase = &session.competition().phases()[0];
    assert_eq!(phase.name(), Some("Schweizer System"));
    assert_eq!(phase.plugins().format().id(), Dutch::ID);
}

#[test]
fn a_template_adds_ordinary_phases_undone_and_redone_as_one_action() {
    let mut session = with_entrants(&["Alice", "Bob", "Carol", "Dave"]);

    let ids = session
        .add_template(GroupsAndKnockout::ID, &english())
        .unwrap();

    let phases = session.phases();
    assert_eq!(phases.iter().map(|phase| phase.id).collect::<Vec<_>>(), ids);
    assert_eq!(phases[0].name.name.as_deref(), Some("Group phase"));
    assert_eq!(phases[1].sources[0].to, NonZeroU32::new(4));
    assert!(matches!(
        session.undo(),
        Ok(Action::AddPhases(names)) if names.len() == 2
    ));
    assert!(session.phases().is_empty());
    assert!(matches!(
        session.redo(),
        Ok(Action::AddPhases(names)) if names.len() == 2
    ));
    assert_eq!(session.phases().len(), 2);
    // each is a phase of its own: the knockout is removed alone
    session.remove_phase(ids[1]).unwrap();
    assert_eq!(session.phases().len(), 1);
}

#[test]
fn a_template_sets_up_only_a_competition_without_phases() {
    let mut session = with_entrants(&["Alice", "Bob"]);
    session
        .add_template(RoundRobinTemplate::ID, &english())
        .unwrap();

    assert!(matches!(
        session.add_template(RoundRobinTemplate::ID, &english()),
        Err(AddTemplateError::HasPhases)
    ));
    assert_eq!(session.phases().len(), 1);
}

/// Every template plays through, whoever the lot draws.
#[test]
fn every_template_plays_through() {
    for template in Session::templates() {
        let mut session = with_entrants(&["A", "B", "C", "D", "E", "F", "G", "H", "I", "J"]);
        let phases = session.add_template(template.id, &english()).unwrap();
        session.start().unwrap();
        for phase in phases {
            if !session.competition().phases()[&phase].is_started() {
                session.start_phase(phase).unwrap();
            }
            loop {
                if let Some(row) = session.playable(MatchesOf::phase(phase)).first().cloned() {
                    session.report(phase, row.id, MatchResult::AWins).unwrap();
                    continue;
                }
                let to_pair = session.rounds_to_pair(phase);
                if to_pair.is_empty() {
                    break;
                }
                for round in to_pair {
                    session.pair_round(round.division).unwrap();
                }
            }
        }
        assert!(session.ranking().is_final, "{}", template.id);
    }
}

#[test]
fn an_unknown_template_is_neither_set_up_nor_added() {
    let mut session = with_entrants(&["Alice", "Bob"]);
    assert!(matches!(
        session.template_form("nothing", &english()),
        Err(AddTemplateError::UnknownTemplate(id)) if id == "nothing"
    ));
    assert!(matches!(
        session.add_template("nothing", &english()),
        Err(AddTemplateError::UnknownTemplate(_))
    ));
    assert!(<dyn Template>::of("nothing").is_none());
}

/// The phases of a template remember it: the competition is based on it, and what the template
/// sets beyond the basic fields, e.g. the seeding of the knockout, is no difference.
#[test]
fn a_competition_is_based_on_the_template_its_phases_came_from() {
    let mut session = with_entrants(&["Alice", "Bob", "Carol", "Dave"]);
    assert_eq!(session.based_on(&english()), None);
    let ids = session
        .add_template(GroupsAndKnockout::ID, &english())
        .unwrap();

    let based_on = session.based_on(&english()).unwrap();
    assert_eq!(based_on.template.id, GroupsAndKnockout::ID);
    assert!(based_on.added.is_empty() && based_on.removed.is_empty());
    for id in ids {
        let form = session.phase_form_to_edit(id).unwrap();
        assert_eq!(form.view_at(Level::Basic).hidden.count, 0);
        assert_eq!(form.view_at(Level::Advanced).hidden.count, 0);
    }
}

/// A hidden setting changed in a phase of a template differs from the template, also after the
/// phase was edited otherwise.
#[test]
fn a_setting_changed_in_a_phase_of_a_template_differs_from_it() {
    let mut session = with_entrants(&["Alice", "Bob", "Carol", "Dave"]);
    let ids = session
        .add_template(GroupsAndKnockout::ID, &english())
        .unwrap();
    let mut form = session.phase_form_to_edit(ids[1]).unwrap();
    form.choose(&"seeding".parse().unwrap(), Some(SeededAtRandom::ID))
        .unwrap();
    session.edit_phase(ids[1], &form).unwrap();

    let form = session.phase_form_to_edit(ids[1]).unwrap();
    assert_eq!(form.view_at(Level::Advanced).hidden.count, 1);
    assert_eq!(form.view_at(Level::Basic).hidden.shown_at, Level::Expert);
}

/// A phase added besides those of the template, and one of the template removed, are named.
#[test]
fn the_phases_added_to_a_template_and_removed_from_it_are_named() {
    let mut session = with_entrants(&["Alice", "Bob", "Carol", "Dave"]);
    let ids = session
        .add_template(GroupsAndKnockout::ID, &english())
        .unwrap();
    session.remove_phase(ids[1]).unwrap();
    let draft = session.phase_draft(RoundRobin::ID).unwrap();
    let mut form = session.phase_form_with(draft, None).unwrap();
    form.set_name("Finals");
    session.add_phase(&form).unwrap();

    let based_on = session.based_on(&english()).unwrap();
    let added: Vec<_> = based_on
        .added
        .iter()
        .map(|name| name.name.as_deref())
        .collect();
    assert_eq!(added, [Some("Finals")]);
    assert_eq!(
        based_on.removed,
        [RemovedPhase {
            number: 2,
            name: Some("Knockout".to_owned()),
        }]
    );
}

/// A competition opens at the basic settings while it has no phase or was set up by a template,
/// else at the advanced ones its phases were set up at.
#[test]
fn a_competition_opens_at_the_level_it_was_set_up_at() {
    let mut session = with_entrants(&["Alice", "Bob", "Carol", "Dave"]);
    assert_eq!(session.opening_level(), Level::Basic);
    session
        .add_template(RoundRobinTemplate::ID, &english())
        .unwrap();
    assert_eq!(session.opening_level(), Level::Basic);

    assert_eq!(Given::new().added().opening_level(), Level::Advanced);
}

/// The knockout of the template of groups and a knockout, as a form before it is added, whose
/// template overrides its seeding: the groups kept apart.
fn knockout() -> PhaseForm {
    let session = with_entrants(&["Alice", "Bob", "Carol", "Dave"]);
    let template = session
        .template_form(GroupsAndKnockout::ID, &english())
        .unwrap();
    template.form(1).clone()
}

fn seeding(form: &PhaseForm) -> Option<String> {
    form.draft()
        .answers()
        .get(PhasePlugins::SEEDING)
        .and_then(PluginConfig::from_answer)
        .map(|config| config.plugin().to_owned())
}

fn format() -> ConfigPath {
    ConfigPath::ROOT.field(PhasePlugins::FORMAT)
}

/// What a template overrides stays as the format changes while it fits and matters, follows what
/// the field offers once it does not, and comes back with a format it matters to.
#[test]
fn a_setting_of_a_template_stays_while_it_matters_to_the_format() {
    let mut knockout = knockout();
    assert_eq!(seeding(&knockout).as_deref(), Some(GroupWinnersApart::ID));

    knockout
        .choose(&format(), Some(DoubleElimination::ID))
        .unwrap();
    assert_eq!(seeding(&knockout).as_deref(), Some(GroupWinnersApart::ID));

    // random rounds read no seeding
    knockout.choose(&format(), Some(RandomRounds::ID)).unwrap();
    assert_eq!(seeding(&knockout).as_deref(), Some(SeededInOrder::ID));
    assert_eq!(knockout.view_at(Level::Basic).hidden.count, 0);

    knockout
        .choose(&format(), Some(SingleElimination::ID))
        .unwrap();
    assert_eq!(seeding(&knockout).as_deref(), Some(GroupWinnersApart::ID));
    assert_eq!(knockout.view_at(Level::Basic).hidden.count, 0);
}

/// A setting the operator changed stays as it is when the format changes, and is said to differ
/// from the template.
#[test]
fn a_setting_changed_by_hand_stays_as_the_format_changes() {
    let mut knockout = knockout();
    knockout
        .choose(
            &ConfigPath::ROOT.field(PhasePlugins::SEEDING),
            Some(SeededAtRandom::ID),
        )
        .unwrap();

    knockout
        .choose(&format(), Some(DoubleElimination::ID))
        .unwrap();

    assert_eq!(seeding(&knockout).as_deref(), Some(SeededAtRandom::ID));
    let hidden = knockout.view_at(Level::Basic).hidden;
    assert_eq!((hidden.count, hidden.shown_at), (1, Level::Expert));
    assert!(hidden.of_template);
}

/// What followed a new format is named where the view shows it; where it hides it, only the
/// levels showing it are said, with the lowest to switch to.
#[test]
fn what_followed_a_new_format_is_said_as_far_as_the_level_shows_it() {
    let mut knockout = knockout();
    knockout
        .choose(&format(), Some(DoubleElimination::ID))
        .unwrap();
    let tr = english();
    let said = |level| {
        let followed = knockout.view_at(level).followed.unwrap();
        let said: Vec<_> = followed
            .said
            .iter()
            .map(|text| tr.sentence(text).replace(['\u{2068}', '\u{2069}'], ""))
            .collect();
        (followed.at, said, followed.show)
    };

    assert_eq!(
        said(Level::Basic),
        (
            Some(format()),
            vec![
                "The advanced settings were adjusted to the format double elimination.".to_owned()
            ],
            Some(Level::Advanced)
        )
    );
    assert_eq!(
        said(Level::Expert),
        (
            Some(format()),
            vec![
                "Adjusted to the format double elimination: order of the standings and metrics."
                    .to_owned()
            ],
            None
        )
    );

    knockout
        .set_bool(&"format.grand_final_reset".parse().unwrap(), false)
        .unwrap();
    assert_eq!(
        knockout.view().followed,
        None,
        "nothing followed the last change"
    );
}

/// A phase of a template marks what differs from the template: its format, a setting changed.
#[test]
fn what_differs_from_the_template_is_marked() {
    let mut knockout = knockout();
    assert!(!knockout.view().marked);

    knockout
        .choose(
            &ConfigPath::ROOT.field(PhasePlugins::SEEDING),
            Some(SeededAtRandom::ID),
        )
        .unwrap();
    knockout
        .choose(&format(), Some(DoubleElimination::ID))
        .unwrap();

    let view = knockout.view();
    let mark = |name: &str| {
        view.fields
            .iter()
            .find(|field| field.name == name)
            .and_then(|field| field.mark.as_ref())
            .map(Mark::said)
    };
    assert_eq!(
        mark(PhasePlugins::SEEDING).as_deref(),
        Some("differs: groups kept apart")
    );
    assert_eq!(
        mark(PhasePlugins::FORMAT).as_deref(),
        Some("differs: single elimination")
    );
    assert_eq!(mark(PhasePlugins::RANKING), None, "it followed the format");
}

/// The format and match format of a phase of a template differ from it once changed, also where
/// the template leaves them as offered, e.g. the round robin of the groups.
#[test]
fn a_format_the_template_leaves_as_offered_is_marked_once_changed() {
    let session = with_entrants(&["Alice", "Bob", "Carol", "Dave"]);
    let mut template = session
        .template_form(GroupsAndKnockout::ID, &english())
        .unwrap();
    let mut groups = template.form(0).clone();
    let match_format = ConfigPath::ROOT.field(PhasePlugins::MATCH_FORMAT);
    assert_eq!(groups.match_format_field(Level::Basic).unwrap().mark, None);

    groups.choose(&match_format, Some(BestOf::ID)).unwrap();
    template.set_match_format(&groups).unwrap();
    for form in template.forms() {
        assert_eq!(
            form.match_format_field(Level::Basic)
                .unwrap()
                .mark
                .map(|mark| mark.said())
                .as_deref(),
            Some("differs: winner only")
        );
    }

    groups
        .choose(&format(), Some(SingleElimination::ID))
        .unwrap();
    let view = groups.view();
    let format = view
        .fields
        .iter()
        .find(|field| field.name == PhasePlugins::FORMAT)
        .unwrap();
    assert_eq!(
        format.mark.as_ref().map(Mark::said).as_deref(),
        Some("differs: round robin")
    );
}

/// Drawn pairs differ from a template playing without them, before and after it is added, and
/// from the defaults in a competition of no template.
#[test]
fn drawn_pairs_differ_from_a_template_without_them() {
    let mut session = with_entrants(&["Alice", "Bob", "Carol", "Dave"]);
    let mut template = session
        .template_form(GroupsAndKnockout::ID, &english())
        .unwrap();
    assert!(!template.dyp_differs());
    template.set_dyp(true).unwrap();
    assert!(template.dyp_differs());

    session.save_phases(&template).unwrap();
    let mut saved = session.phases_form();
    assert!(saved.dyp_differs());
    saved.set_dyp(false).unwrap();
    assert!(!saved.dyp_differs());

    let mut own = Session::new("cup").own_phases_form().unwrap();
    assert!(!own.dyp_differs());
    own.set_dyp(true).unwrap();
    assert!(own.dyp_differs());
}

/// The name and the sources of a phase of a template differ from it once changed, before and
/// after it is added; a source past those of the template is added.
#[test]
fn the_name_and_sources_changed_differ_from_the_template() {
    let mut session = with_entrants(&["Alice", "Bob", "Carol", "Dave"]);
    let template = session
        .template_form(GroupsAndKnockout::ID, &english())
        .unwrap();
    let mut knockout = template.form(1).clone();
    let entry = knockout.entry_view();
    assert_eq!(
        (
            entry.name_mark,
            entry.sources_mark,
            entry.rows[0].mark.clone()
        ),
        (None, None, None)
    );
    assert!(!knockout.view().marked);

    knockout.set_name("Finals");
    knockout.enter_place(0, End::To, "2");
    let entry = knockout.entry_view();
    assert_eq!(
        entry.name_mark.map(|mark| mark.said()).as_deref(),
        Some("differs: “Knockout”")
    );
    assert_eq!(
        entry.rows[0].mark.as_ref().map(Mark::said).as_deref(),
        Some("differs: places 1–4 of Group phase")
    );
    assert!(knockout.view().marked);

    session.save_phases(&template).unwrap();
    let ids = template.ids();
    for id in &ids {
        let entry = session.phase_form_to_edit(*id).unwrap().entry_view();
        assert_eq!(
            (entry.name_mark, entry.sources_mark),
            (None, None),
            "as the template has them"
        );
        assert!(entry.rows.iter().all(|row| row.mark.is_none()));
    }
    let mut knockout = session.phase_form_to_edit(ids[1]).unwrap();
    knockout.enter_place(0, End::To, "2");
    knockout.add_source();
    let entry = knockout.entry_view();
    assert_eq!(
        entry.rows[0].mark.as_ref().map(Mark::said).as_deref(),
        Some("differs: places 1–4 of Group phase"),
        "taking places of the phase added as the group phase"
    );
    assert_eq!(entry.rows[1].mark, Some(Mark::Added));
}
