use plugin_factory::PluginType;
use tournament_engine::plugins::{
    draw::Random,
    match_format::{BestOf, Scored, WinnerOnly},
    metrics_calculator::{
        BuchholzCalculator, EarlierStartingPlace, FewerLosses, LaterElimination, LaterFirstLoss,
        MoreBuchholz, MorePoints, MorePointsInDirectEncounters, MorePointsPerMatch,
        MoreSonnebornBerger, MoreWins, PointsBalanceCalculator, PointsCalculator,
        PointsDifferenceCalculator, RoundOfEliminationCalculator, RoundOfFirstLossCalculator,
        SonnebornBergerCalculator, WinsDrawsLossesCalculator,
    },
    phase_format::{
        DoubleElimination, Dutch, MonsterDyp, RandomRounds, RoundRobin, SingleElimination,
    },
    seeding::SeededAtRandom,
    teams::RandomPairs,
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    i18n::{Language, Translator},
    session::Session,
};

/// The form of a new phase, as a session hands it out.
fn new_form() -> PhaseForm {
    Session::new("cup").phase_form().unwrap()
}

fn path(path: &str) -> Path {
    path.parse().unwrap()
}

/// The field at `path` of `view`.
#[track_caller]
fn field<'a>(view: &'a FormView, at: &str) -> &'a FormField {
    find(&view.fields, &path(at)).unwrap_or_else(|| panic!("no field at {at}"))
}

fn find<'a>(fields: &'a [FormField], path: &Path) -> Option<&'a FormField> {
    fields.iter().find_map(|field| {
        if field.path == *path {
            return Some(field);
        }
        match &field.input {
            Input::Plugin(PluginInput {
                chosen: Some(chosen),
                ..
            }) => find(&chosen.fields, path),
            Input::List(list) => list.items.iter().find_map(|item| find(&item.fields, path)),
            _ => None,
        }
    })
}

#[track_caller]
fn list<'a>(view: &'a FormView, path: &str) -> &'a ListInput {
    match &field(view, path).input {
        Input::List(list) => list,
        input => panic!("{path} takes no list but {input:?}"),
    }
}

#[track_caller]
fn plugin<'a>(view: &'a FormView, path: &str) -> &'a PluginInput {
    match &field(view, path).input {
        Input::Plugin(plugin) => plugin,
        input => panic!("{path} takes no plugin but {input:?}"),
    }
}

/// The ids of the plugins chosen in the list at `path`.
#[track_caller]
fn items(view: &FormView, path: &str) -> Vec<&'static str> {
    list(view, path)
        .items
        .iter()
        .map(|item| item.plugin.id)
        .collect()
}

#[track_caller]
fn chosen(view: &FormView, path: &str) -> &'static str {
    plugin(view, path).chosen.as_ref().unwrap().plugin.id
}

/// `text` in English, without the marks isolating its variables.
fn english(text: &Text) -> String {
    Translator::new(Language::English, &[])
        .text(text)
        .replace(['\u{2068}', '\u{2069}'], "")
}

fn english_all(texts: &[Text]) -> Vec<String> {
    texts.iter().map(english).collect()
}

/// A new phase is played in the format offered, with what the format recommends, and the form has
/// the fields of the phase, each with its answer, followed by those of the plugins chosen.
#[test]
fn a_new_phase_is_answered_as_its_format_recommends() {
    let view = new_form().view();

    let names: Vec<_> = view.fields.iter().map(|field| field.name).collect();
    assert_eq!(
        names,
        [
            "format",
            "teams",
            "divisions",
            "seeding",
            "match_format",
            "sides_have_roles",
            "ranking",
            "metrics"
        ]
    );
    assert_eq!(chosen(&view, "format"), RoundRobin::ID);
    assert_eq!(
        items(&view, "ranking"),
        [MorePoints::ID, MoreSonnebornBerger::ID]
    );
    assert_eq!(
        items(&view, "metrics"),
        [
            WinsDrawsLossesCalculator::ID,
            PointsCalculator::ID,
            SonnebornBergerCalculator::ID
        ]
    );
    let win = field(&view, "metrics[1].points_for_win");
    assert_eq!(win.plugin, Some(PointsCalculator::ID));
    assert!(matches!(
        win.input,
        Input::Decimal {
            value: Some(1.0),
            ..
        }
    ));
    assert!(view.complete && view.issues.is_empty());
}

/// A field only mattering for draws is left out where no match ends in a draw, as in an
/// elimination, and answered all the same.
#[test]
fn a_field_for_draws_is_left_out_without_draws() {
    let mut form = new_form();
    let names = |form: &PhaseForm, id: &str| -> Vec<&'static str> {
        form.view()
            .fields_of(id)
            .unwrap()
            .iter()
            .map(|field| field.name)
            .collect()
    };
    assert_eq!(
        names(&form, PointsCalculator::ID),
        [
            "points_for_win",
            "points_for_draw",
            "points_for_bye",
            "points_for_loss",
            "points_for_forfeit_loss",
            "points_for_absence"
        ]
    );

    form.choose(&path("format"), Some(SingleElimination::ID))
        .unwrap();
    form.add(&path("metrics"), PointsCalculator::ID).unwrap();
    form.add(&path("metrics"), SonnebornBergerCalculator::ID)
        .unwrap();

    assert_eq!(
        names(&form, PointsCalculator::ID),
        [
            "points_for_win",
            "points_for_bye",
            "points_for_loss",
            "points_for_forfeit_loss",
            "points_for_absence"
        ]
    );
    assert_eq!(
        names(&form, SonnebornBergerCalculator::ID),
        ["weight_for_win"]
    );
    assert!(form.view().complete);
    let draws = form
        .draft()
        .answers()
        .get_at(&path("metrics[2].points_for_draw"));
    assert!(draws.is_some(), "{:?}", form.draft().answers());
}

/// The plugins recommended come first, the others follow by label; a plugin chosen in a list
/// is not offered for it again, unless the list is ordered and it has fields.
#[test]
fn a_field_offers_all_registered_plugins_the_recommended_first() {
    let view = new_form().view();

    // the engine's, without those the tests register
    let formats: Vec<_> = plugin(&view, "format")
        .options
        .iter()
        .filter(|option| option.id.starts_with("tournament_engine::"))
        .map(|option| option.label)
        .collect();
    assert_eq!(
        formats,
        [
            "round robin",
            "double elimination",
            "Dutch system",
            "Monster DYP",
            "random rounds",
            "single elimination"
        ]
    );
    let ranking = list(&view, "ranking");
    assert!(ranking.items.iter().all(|item| item.plugin.recommended));
    // more points, which has no fields, is not offered again; more Sonneborn-Berger is, since the
    // ranking is ordered and it may come again configured otherwise
    assert!(
        ranking
            .options
            .iter()
            .all(|option| option.id != MorePoints::ID
                && (!option.recommended || option.id == MoreSonnebornBerger::ID))
    );
    assert!(
        ranking
            .options
            .iter()
            .any(|option| option.id == MoreSonnebornBerger::ID)
    );
    assert!(
        ranking
            .options
            .iter()
            .any(|option| option.id == LaterElimination::ID)
    );
}

#[test]
fn an_incompatible_choice_stays_selected_until_the_operator_resolves_it() {
    let mut form = new_form();
    form.add(&path("ranking"), LaterElimination::ID).unwrap();
    assert!(items(&form.view(), "metrics").contains(&RoundOfEliminationCalculator::ID));
    let view = form.view();
    assert!(!view.complete);
    assert!(!field(&view, "format").issues.is_empty());
    assert!(items(&view, "ranking").contains(&LaterElimination::ID));

    form.choose(&path("format"), Some(DoubleElimination::ID))
        .unwrap();
    assert!(form.view().complete);
    assert!(items(&form.view(), "ranking").contains(&LaterElimination::ID));
}

/// A new form follows format suggestions until ranking or scoring is edited.
#[test]
fn a_new_form_follows_suggestions_until_the_section_is_customized() {
    let mut form = new_form();
    form.choose(&path("format"), Some(SingleElimination::ID))
        .unwrap();
    let view = form.view();
    assert!(view.following_suggestions);
    assert_eq!(
        items(&view, "ranking"),
        [LaterFirstLoss::ID, FewerLosses::ID]
    );
    assert_eq!(
        items(&view, "metrics"),
        [
            RoundOfFirstLossCalculator::ID,
            WinsDrawsLossesCalculator::ID
        ]
    );
    assert_eq!(
        field(&view, "format.third_place_match").input,
        Input::Bool(Some(true))
    );

    let mut form = new_form();
    form.add(&path("ranking"), MoreWins::ID).unwrap();
    form.choose(&path("format"), Some(SingleElimination::ID))
        .unwrap();

    let view = form.view();
    assert!(!view.following_suggestions);
    assert_eq!(
        items(&view, "ranking"),
        [MorePoints::ID, MoreSonnebornBerger::ID, MoreWins::ID]
    );
    assert_eq!(
        items(&view, "metrics"),
        [
            WinsDrawsLossesCalculator::ID,
            PointsCalculator::ID,
            SonnebornBergerCalculator::ID
        ],
        "the metrics of the criteria kept, not that of the round of the first loss left out"
    );
    assert!(view.complete);
}

/// Any customization keeps both lists, including metrics no remaining criterion needs.
#[test]
fn a_customized_section_is_kept_as_a_whole() {
    let mut form = new_form();
    form.remove(&path("ranking[1]")).unwrap();

    form.choose(&path("format"), Some(RandomRounds::ID))
        .unwrap();

    let view = form.view();
    assert_eq!(items(&view, "ranking"), [MorePoints::ID]);
    // the Sonneborn-Berger score went with the criterion needing it
    assert_eq!(
        items(&view, "metrics"),
        [WinsDrawsLossesCalculator::ID, PointsCalculator::ID]
    );

    form.choose(&path("format"), Some(SingleElimination::ID))
        .unwrap();
    let view = form.view();
    assert_eq!(
        items(&view, "metrics"),
        [WinsDrawsLossesCalculator::ID, PointsCalculator::ID]
    );
    assert!(view.complete);
}

#[test]
fn applying_suggestions_replaces_custom_settings_and_resumes_following() {
    let mut form = new_form();
    form.enter(&path("metrics[1].points_for_win"), "7").unwrap();
    let customized = form.draft().answers().clone();
    form.choose(&path("format"), Some(SingleElimination::ID))
        .unwrap();
    assert_eq!(
        form.draft().answers().get("metrics"),
        customized.get("metrics")
    );
    assert!(!form.view().following_suggestions);

    form.apply_suggestions().unwrap();
    assert_eq!(
        items(&form.view(), "ranking"),
        [LaterFirstLoss::ID, FewerLosses::ID]
    );
    assert!(form.view().following_suggestions);
    form.choose(&path("format"), Some(RoundRobin::ID)).unwrap();
    assert_eq!(
        items(&form.view(), "ranking"),
        [MorePoints::ID, MoreSonnebornBerger::ID]
    );
    assert_eq!(
        field(&form.view(), "metrics[1].points_for_win")
            .input
            .clone(),
        field(&new_form().view(), "metrics[1].points_for_win")
            .input
            .clone()
    );
}

/// An existing phase follows suggestions as a new one does while its ranking and scoring are
/// what its format suggests, and keeps them once they are not, until suggestions are applied.
#[test]
fn an_existing_phase_follows_suggestions_while_its_section_holds_them() {
    let mut session = Session::new("cup");
    session.add_phase(&new_form()).unwrap();
    let mut form = session.phase_form_to_edit(session.first()).unwrap();
    assert!(form.view().following_suggestions);
    form.choose(&path("format"), Some(SingleElimination::ID))
        .unwrap();
    assert_eq!(
        items(&form.view(), "ranking"),
        [LaterFirstLoss::ID, FewerLosses::ID]
    );

    let mut customized = new_form();
    customized.remove(&path("ranking[1]")).unwrap();
    session.edit_phase(session.first(), &customized).unwrap();
    let mut form = session.phase_form_to_edit(session.first()).unwrap();
    assert!(!form.view().following_suggestions);
    let before = form.draft().answers().clone();
    form.choose(&path("format"), Some(SingleElimination::ID))
        .unwrap();
    assert_eq!(form.draft().answers().get("ranking"), before.get("ranking"));
    assert_eq!(form.draft().answers().get("metrics"), before.get("metrics"));
    form.apply_suggestions().unwrap();
    assert!(form.view().following_suggestions);
    assert_eq!(
        items(&form.view(), "ranking"),
        [LaterFirstLoss::ID, FewerLosses::ID]
    );
}

/// A phase added with the tie breaks its score suggests follows them once edited, back to those of
/// a match format without a score.
#[test]
fn an_existing_phase_follows_the_match_format() {
    for match_format in [Scored::ID, BestOf::ID] {
        let mut session = Session::new("cup");
        let mut form = new_form();
        form.enter(&path("divisions"), "2").unwrap();
        let before = form.draft().answers().clone();
        form.choose(&path("match_format"), Some(match_format))
            .unwrap();
        for field in PhasePlugins::SUGGESTED {
            assert_ne!(
                form.draft().answers().get(field),
                before.get(field),
                "{field}"
            );
        }
        session.add_phase(&form).unwrap();

        let mut form = session.phase_form_to_edit(session.first()).unwrap();
        assert!(form.view().following_suggestions, "{match_format}");
        form.choose(&path("match_format"), Some(WinnerOnly::ID))
            .unwrap();

        for field in PhasePlugins::SUGGESTED {
            assert_eq!(
                form.draft().answers().get(field),
                before.get(field),
                "{field}"
            );
        }
    }
}

#[test]
fn rejected_scoring_input_customizes_the_section_and_survives_a_format_change() {
    let mut form = new_form();
    form.enter(&path("metrics[1].points_for_win"), "x").unwrap();
    assert!(!form.view().following_suggestions);
    form.choose(&path("format"), Some(RandomRounds::ID))
        .unwrap();
    assert!(!form.view().complete);
    let view = form.view();
    let input = &field(&view, "metrics[1].points_for_win").input;
    assert!(matches!(input, Input::Decimal { entered: Some(entered), .. } if entered == "x"));
    form.apply_suggestions().unwrap();
    assert!(form.view().complete);
    assert!(form.view().following_suggestions);
}

#[test]
fn a_number_entered_elsewhere_keeps_rejected_scoring_input_from_following_suggestions() {
    let mut form = new_form();
    form.enter(&path("metrics[1].points_for_win"), "x").unwrap();
    form.enter(&path("divisions"), "1").unwrap();
    assert!(!form.view().following_suggestions);

    form.choose(&path("format"), Some(RandomRounds::ID))
        .unwrap();
    let view = form.view();
    assert!(!view.complete);
    let input = &field(&view, "metrics[1].points_for_win").input;
    assert!(matches!(input, Input::Decimal { entered: Some(entered), .. } if entered == "x"));
}

#[test]
fn a_form_is_changed_by_an_answer_until_it_is_answered_back() {
    let earlier = new_form();
    let mut form = earlier.clone();
    assert!(!form.changed_since(&earlier));

    form.choose(&path("format"), Some(RandomRounds::ID))
        .unwrap();
    assert!(form.changed_since(&earlier));

    form.choose(&path("format"), Some(RoundRobin::ID)).unwrap();
    assert!(!form.changed_since(&earlier));
}

#[test]
fn a_form_is_changed_by_its_name() {
    let earlier = new_form();
    let mut form = earlier.clone();

    form.set_name("Final");

    assert!(form.changed_since(&earlier));
}

/// Its number and its format, also while it has a name.
#[test]
fn a_form_says_what_its_phase_is_called_without_a_name() {
    let unnamed = |form: &PhaseForm| {
        form.entry_view()
            .unnamed
            .map(|name| Translator::new(Language::English, &[]).phase_name(&name))
            .map(|name| name.replace(['\u{2068}', '\u{2069}'], ""))
    };
    let mut form = new_form();
    assert_eq!(unnamed(&form).as_deref(), Some("1 · Round robin"));

    form.set_name("Final");
    form.choose(&path("format"), Some(SingleElimination::ID))
        .unwrap();
    assert_eq!(unnamed(&form).as_deref(), Some("1 · Single elimination"));

    form.draft.unset(&path("format")).unwrap();
    assert_eq!(unnamed(&form), None);
}

#[test]
fn a_form_is_changed_by_text_a_field_did_not_take() {
    let earlier = new_form();
    let mut form = earlier.clone();

    form.enter(&path("metrics[1].points_for_win"), "x").unwrap();

    assert!(form.changed_since(&earlier));
}

#[test]
fn applying_suggestions_keeps_rejected_basic_settings() {
    let mut form = new_form();
    form.choose(&path("format"), Some(RandomRounds::ID))
        .unwrap();
    form.enter(&path("format.rounds"), "x").unwrap();
    form.apply_suggestions().unwrap();
    assert!(!form.view().complete);
    let view = form.view();
    let input = &field(&view, "format.rounds").input;
    assert!(matches!(input, Input::Integer { entered: Some(entered), .. } if entered == "x"));
}

/// What the number field at `path` shows as typed and not taken.
#[track_caller]
fn refused(form: &PhaseForm, path: &str) -> Option<String> {
    match &field(&form.view(), path).input {
        Input::Integer { entered, .. } | Input::Decimal { entered, .. } => entered.clone(),
        input => panic!("{path} takes no number but {input:?}"),
    }
}

/// What a field did not take stays shown, and the form incomplete, while other fields are edited:
/// a switch, a list, or the format.
#[test]
fn text_not_taken_stays_while_other_fields_are_edited() {
    let mut form = new_form();
    form.enter(&path("divisions"), "x").unwrap();

    form.set_bool(&path("sides_have_roles"), true).unwrap();
    assert_eq!(refused(&form, "divisions").as_deref(), Some("x"));
    form.add(&path("ranking"), MoreWins::ID).unwrap();
    assert_eq!(refused(&form, "divisions").as_deref(), Some("x"));
    form.choose(&path("format"), Some(RandomRounds::ID))
        .unwrap();

    assert_eq!(refused(&form, "divisions").as_deref(), Some("x"));
    assert!(!form.view().complete);
}

#[test]
fn text_not_taken_goes_with_the_plugin_of_its_field() {
    let mut form = new_form();
    form.choose(&path("format"), Some(RandomRounds::ID))
        .unwrap();
    form.enter(&path("format.rounds"), "x").unwrap();

    form.choose(&path("format"), Some(Dutch::ID)).unwrap();

    assert_eq!(refused(&form, "format.rounds"), None);
    assert!(form.view().complete);
}

/// A criterion removed moves those after it up, each with the text its settings did not take, which
/// never shows at another one of the same kind.
#[test]
fn text_not_taken_moves_up_with_its_criterion_among_others_of_its_kind() {
    let mut form = new_form();
    while !items(&form.view(), "ranking").is_empty() {
        form.remove(&path("ranking[0]")).unwrap();
    }
    for (index, lowest) in ["2", "1", "0"].into_iter().enumerate() {
        form.add(&path("ranking"), MoreBuchholz::ID).unwrap();
        form.enter(&path(&format!("ranking[{index}].lowest")), lowest)
            .unwrap();
    }
    form.enter(&path("ranking[1].highest"), "x").unwrap();

    form.remove(&path("ranking[0]")).unwrap();

    assert_eq!(refused(&form, "ranking[0].highest").as_deref(), Some("x"));
    assert_eq!(refused(&form, "ranking[1].highest"), None);
}

/// A form ranking by more Buchholz twice, leaving out the `first` and the `second` lowest.
fn ranked_by_buchholz_twice(first: &str, second: &str) -> PhaseForm {
    let mut form = new_form();
    while !items(&form.view(), "ranking").is_empty() {
        form.remove(&path("ranking[0]")).unwrap();
    }
    for (index, lowest) in [first, second].into_iter().enumerate() {
        form.add(&path("ranking"), MoreBuchholz::ID).unwrap();
        form.enter(&path(&format!("ranking[{index}].lowest")), lowest)
            .unwrap();
    }
    form
}

/// The answer the draft holds at `at`.
fn answer(form: &PhaseForm, at: &str) -> Option<Value> {
    form.draft().answers().get_at(&path(at)).cloned()
}

/// What is said at each criterion of the list at `path`.
fn said_at_each(form: &PhaseForm, path: &str) -> Vec<Vec<String>> {
    list(&form.view(), path)
        .items
        .iter()
        .map(|item| english_all(&item.issues))
        .collect()
}

/// Added again with the settings it offers, a criterion shows with why until the two differ,
/// whichever is changed or removed.
#[test]
fn a_criterion_repeated_is_shown_with_why_until_the_two_differ() {
    let repeated = ranked_by_buchholz_twice("0", "0");
    assert_eq!(
        said_at_each(&repeated, "ranking"),
        [vec![], vec!["this is chosen twice".to_owned()]]
    );
    assert!(!repeated.view().complete);

    for index in [0, 1] {
        let mut changed = repeated.clone();
        changed
            .enter(&path(&format!("ranking[{index}].lowest")), "1")
            .unwrap();
        assert!(changed.view().complete);

        let mut removed = repeated.clone();
        removed.remove(&path(&format!("ranking[{index}]"))).unwrap();
        assert!(removed.view().complete);
    }
}

/// A yes or no that repeats a criterion says so like a number, and in the comparison across groups
/// as in the ranking.
#[test]
fn a_yes_or_no_repeating_a_criterion_is_taken_and_said() {
    let mut form = new_form();
    for _ in 0..2 {
        form.add(&path("across"), EarlierStartingPlace::ID).unwrap();
    }
    let reversed = path("across[1].reversed");

    form.set_bool(&reversed, true).unwrap();
    assert_eq!(
        said_at_each(&form, "across"),
        [Vec::<String>::new(), vec![]]
    );

    form.set_bool(&reversed, false).unwrap();
    assert_eq!(answer(&form, "across[1].reversed"), Some(false.into()));
    assert_eq!(
        said_at_each(&form, "across"),
        [vec![], vec!["this is chosen twice".to_owned()]]
    );
}

/// Text another field did not take survives the swap.
#[test]
fn two_criteria_swap_their_numbers_by_typing() {
    for order in [[0, 1], [1, 0]] {
        let mut form = ranked_by_buchholz_twice("1", "0");
        form.enter(&path("ranking[0].highest"), "x").unwrap();

        for index in order {
            form.enter(
                &path(&format!("ranking[{index}].lowest")),
                ["0", "1"][index],
            )
            .unwrap();
        }

        assert_eq!(answer(&form, "ranking[0].lowest"), Some(0.into()));
        assert_eq!(answer(&form, "ranking[1].lowest"), Some(1.into()));
        assert_eq!(refused(&form, "ranking[0].highest").as_deref(), Some("x"));
        assert!(!form.view().complete);
        form.enter(&path("ranking[0].highest"), "0").unwrap();
        assert!(form.view().complete);
    }
}

/// Text not taken goes where an edit elsewhere answered its field anew, as one that follows.
#[test]
fn text_not_taken_goes_once_its_field_follows_another_edit() {
    let before = new_form();
    let mut after = before.clone();
    after.enter(&path("divisions"), "2").unwrap();
    let untouched = |at: &str| untouched(&path(at), &path("format"), &before.draft, &after.draft);

    assert!(!untouched("divisions"));
    assert!(untouched("metrics[1].points_for_win"));
}

/// In a list, what a field did not take moves along with its plugin, whichever is moved or
/// removed, and goes only with the plugin itself.
#[test]
fn text_not_taken_moves_along_with_its_entry_of_a_list() {
    let mut form = new_form();
    form.add(&path("ranking"), MoreBuchholz::ID).unwrap();
    form.enter(&path("ranking[2].lowest"), "x").unwrap();
    let at = |form: &PhaseForm, index: usize| {
        assert_eq!(items(&form.view(), "ranking")[index], MoreBuchholz::ID);
        assert_eq!(
            refused(form, &format!("ranking[{index}].lowest")).as_deref(),
            Some("x")
        );
        assert!(!form.view().complete);
        assert!(!form.view().following_suggestions);
    };

    form.move_up(&path("ranking[2]")).unwrap();
    at(&form, 1);
    form.move_up(&path("ranking[1]")).unwrap();
    at(&form, 0);
    form.move_down(&path("ranking[0]")).unwrap();
    at(&form, 1);
    form.move_down(&path("ranking[0]")).unwrap();
    at(&form, 0);
    form.move_down(&path("ranking[1]")).unwrap();
    at(&form, 0);
    form.remove(&path("ranking[2]")).unwrap();
    at(&form, 0);
    form.move_down(&path("ranking[0]")).unwrap();
    form.remove(&path("ranking[0]")).unwrap();
    at(&form, 0);

    form.remove(&path("ranking[0]")).unwrap();
    assert!(form.all_taken());
}

/// A number taken elsewhere leaves the standings customized by text they did not take.
#[test]
fn a_number_entered_keeps_text_the_standings_did_not_take() {
    let mut form = new_form();
    form.enter(&path("metrics[1].points_for_win"), "x").unwrap();

    form.enter(&path("divisions"), "2").unwrap();

    assert_eq!(
        refused(&form, "metrics[1].points_for_win").as_deref(),
        Some("x")
    );
    assert!(!form.view().following_suggestions);
}

#[test]
fn a_failed_edit_does_not_stop_following_suggestions() {
    let mut form = new_form();
    let before = form.draft().answers().clone();
    assert!(
        form.add(&path("metrics"), PointsCalculator::ID).is_err(),
        "a set holds it already"
    );
    assert!(form.view().following_suggestions);
    assert_eq!(form.draft().answers(), &before);
}

/// What follows suggestions is what holds them, however it came to.
#[test]
fn returning_to_the_suggested_value_resumes_following() {
    let mut form = new_form();
    form.enter(&path("metrics[1].points_for_win"), "7").unwrap();
    assert!(!form.view().following_suggestions);
    form.enter(&path("metrics[1].points_for_win"), "1").unwrap();
    assert!(form.view().following_suggestions);
    form.choose(&path("format"), Some(SingleElimination::ID))
        .unwrap();
    assert_eq!(
        items(&form.view(), "ranking"),
        [LaterFirstLoss::ID, FewerLosses::ID]
    );
}

/// What a plugin recommends follows its own fields too: a single elimination with a match for
/// third place recommends deciding it by the losses, one without it does not.
#[test]
fn the_fields_answered_as_offered_follow_a_field_of_a_plugin() {
    let mut form = new_form();
    form.choose(&path("format"), Some(SingleElimination::ID))
        .unwrap();

    form.set_bool(&path("format.third_place_match"), false)
        .unwrap();

    assert_eq!(items(&form.view(), "ranking"), [LaterFirstLoss::ID]);
}

#[test]
fn a_number_field_shows_the_numbers_it_takes() {
    let mut form = new_form();
    form.choose(&path("format"), Some(RandomRounds::ID))
        .unwrap();
    let view = form.view();

    let Input::Integer { value, hint, .. } = &field(&view, "format.rounds").input else {
        panic!("rounds are a whole number");
    };
    assert_eq!(*value, Some(5));
    assert_eq!(english(hint), "a whole number of at least 1");
    let Input::Decimal { hint, .. } = &field(&view, "metrics[1].points_for_win").input else {
        panic!("points are a number");
    };
    assert_eq!(english(hint), "a number from 0 to 1000");
}

/// A number with a comma is taken as with a point, as operators write it in many languages.
#[test]
fn a_number_entered_is_taken_with_a_point_or_a_comma() {
    let mut form = new_form();

    form.enter(&path("metrics[1].points_for_win"), " 2,5 ")
        .unwrap();
    form.enter(&path("metrics[1].points_for_draw"), "1.5")
        .unwrap();

    let view = form.view();
    for (path, number) in [
        ("metrics[1].points_for_win", 2.5),
        ("metrics[1].points_for_draw", 1.5),
    ] {
        let Input::Decimal { value, entered, .. } = &field(&view, path).input else {
            panic!("points are a number");
        };
        assert_eq!((*value, entered.as_deref()), (Some(number), None));
    }
}

/// What a field does not take leaves its answer as it was, and the field shows what was entered
/// with why it was not taken; until then the form is not complete, so that the answer before is
/// not played unnoticed.
#[test]
fn a_number_not_taken_is_shown_with_why() {
    let mut form = new_form();
    form.choose(&path("format"), Some(MonsterDyp::ID)).unwrap();

    form.enter(&path("format.rounds"), "0").unwrap();
    form.enter(&path("metrics[1].points_for_win"), "many")
        .unwrap();

    let view = form.view();
    let rounds = field(&view, "format.rounds");
    assert!(matches!(
        &rounds.input,
        Input::Integer { value: Some(5), entered: Some(entered), .. } if entered == "0"
    ));
    assert_eq!(
        english_all(&rounds.issues),
        ["this takes a whole number from 1 to 100"]
    );
    assert_eq!(
        english_all(&field(&view, "metrics[1].points_for_win").issues),
        ["“many” is no number"]
    );
    assert!(!view.complete);

    form.enter(&path("format.rounds"), "7").unwrap();
    let view = form.view();
    assert!(field(&view, "format.rounds").issues.is_empty());
    assert!(matches!(
        field(&view, "format.rounds").input,
        Input::Integer {
            value: Some(7),
            entered: None,
            ..
        }
    ));
    assert_eq!(
        english_all(&field(&view, "metrics[1].points_for_win").issues),
        ["“many” is no number"],
        "a number taken elsewhere leaves what this field did not take"
    );
    assert!(!view.complete);
    form.enter(&path("metrics[1].points_for_win"), "2").unwrap();
    assert!(form.view().complete);
}

/// What is being typed is checked as entering it would, without taking it.
#[test]
fn a_number_being_typed_is_checked_without_being_taken() {
    let mut form = new_form();
    form.choose(&path("format"), Some(MonsterDyp::ID)).unwrap();

    for (at, entered, taken) in [
        ("format.rounds", "7", true),
        ("format.rounds", "101", false),
        ("format.rounds", "2.5", false),
        ("format.rounds", "", false),
        ("format.rounds", "many", false),
        ("metrics[1].points_for_win", "2.5", true),
        ("metrics[1].points_for_win", "-1", false),
    ] {
        let issue = form.issue_entering(&path(at), entered).unwrap();

        assert_eq!(issue.is_none(), taken, "{at}: {entered:?}");
        let view = form.view();
        assert!(view.complete && field(&view, at).issues.is_empty());
        let mut entering = form.clone();
        entering.enter(&path(at), entered).unwrap();
        assert_eq!(
            field(&entering.view(), at).issues,
            issue.into_iter().collect::<Vec<_>>(),
            "{at}: {entered:?}"
        );
    }
}

/// What is not taken says why in the operator's terms: a number of another kind or size by the
/// numbers the field takes, and what is no number at all by what was entered.
#[test]
fn a_number_not_taken_says_what_the_field_takes() {
    let mut form = new_form();
    form.choose(&path("format"), Some(MonsterDyp::ID)).unwrap();
    let mut issues = |path_: &str, entered: &str| {
        form.enter(&path(path_), entered).unwrap();
        english_all(&field(&form.view(), path_).issues)
    };

    // a Monster DYP of a million rounds would take the page long to schedule
    let huge = "9".repeat(400);
    for entered in ["2.5", "", "  ", "1000000", "99999999999999999999", &huge] {
        assert_eq!(
            issues("format.rounds", entered),
            ["this takes a whole number from 1 to 100"],
            "{entered:?}"
        );
    }
    assert_eq!(
        issues("metrics[1].points_for_win", &huge),
        ["this takes a number from 0 to 1000"]
    );
    for entered in ["abc", "inf", "NaN", "1.0.5", "-", "1e3"] {
        assert_eq!(
            issues("format.rounds", entered),
            [format!("“{entered}” is no number")],
        );
    }
}

/// A whole number may be written with a fraction of nothing, or grouped by thousands.
#[test]
fn a_whole_number_is_taken_however_it_is_written() {
    let mut form = new_form();
    form.choose(&path("format"), Some(MonsterDyp::ID)).unwrap();

    for (entered, rounds) in [("3.0", 3), ("12", 12), ("3,0", 3)] {
        form.enter(&path("format.rounds"), entered).unwrap();
        assert!(
            matches!(
                field(&form.view(), "format.rounds").input,
                Input::Integer { value: Some(value), entered: None, .. } if value == rounds
            ),
            "{entered}"
        );
    }
}

/// A metric a criterion needs is calculated without being chosen, if there is nothing to choose:
/// a single calculator without fields calculates it.
#[test]
fn a_metric_needed_is_listed_with_what_needs_it() {
    let mut form = new_form();

    form.add(&path("ranking"), MoreBuchholz::ID).unwrap();

    let view = form.view();
    let metrics = list(&view, "metrics");
    let buchholz = metrics
        .metrics
        .iter()
        .find(|row| row.metric.id == BuchholzCalculator::ID)
        .unwrap();
    assert!(!buchholz.added);
    let needed_by: Vec<_> = buchholz.needed_by.iter().map(|option| option.id).collect();
    assert_eq!(needed_by, [MoreBuchholz::ID]);
    assert!(
        metrics
            .addable
            .iter()
            .all(|option| option.id != BuchholzCalculator::ID),
        "a metric listed is not offered to add as well"
    );
    assert!(view.complete);
}

/// The calculator of a metric something needs comes back when removed by hand, and the
/// criterion needing it stays where it is.
#[test]
fn a_calculator_needed_comes_back_when_removed() {
    let mut form = new_form();

    form.remove(&path("metrics[2]")).unwrap();

    let view = form.view();
    assert_eq!(
        items(&view, "ranking"),
        [MorePoints::ID, MoreSonnebornBerger::ID]
    );
    assert!(items(&view, "metrics").contains(&SonnebornBergerCalculator::ID));
    assert!(view.complete);
}

/// The points difference needs the points scored and conceded, which need a match format keeping
/// scores: the issue is where that is chosen, and says what needs them.
#[test]
fn an_issue_names_what_the_metric_it_names_needs_in_turn() {
    let mut form = new_form();

    form.add(&path("metrics"), PointsDifferenceCalculator::ID)
        .unwrap();

    let view = form.view();
    assert!(!view.complete);
    assert!(items(&view, "metrics").contains(&PointsBalanceCalculator::ID));
    assert_eq!(
        english_all(&field(&view, "match_format").issues),
        [
            "points difference needs points scored and conceded, which needs one of these: best \
             of games, score"
        ]
    );
    assert_eq!(
        Translator::new(Language::German, &[])
            .text(&field(&view, "match_format").issues[0])
            .replace(['\u{2068}', '\u{2069}'], ""),
        "Punktedifferenz braucht erzielte und erhaltene Punkte, wofür eines davon nötig ist: \
         nach Sätzen, Spielstand"
    );

    form.choose(&path("match_format"), Some(Scored::ID))
        .unwrap();
    let view = form.view();
    assert!(view.complete, "{:?}", view.issues);
}

/// The metrics are listed by label, so that a metric stays where it is whatever is added,
/// removed or chosen.
#[test]
fn the_metrics_are_listed_by_label_whatever_is_chosen() {
    let mut form = new_form();
    let rows = |form: &PhaseForm| -> Vec<&'static str> {
        list(&form.view(), "metrics")
            .metrics
            .iter()
            .map(|row| row.metric.label)
            .collect()
    };
    let in_order = |labels: Vec<&'static str>| {
        let mut sorted = labels.clone();
        sorted.sort_by_key(|label| label.to_lowercase());
        assert_eq!(labels, sorted);
    };

    form.add_metric(BuchholzCalculator::ID).unwrap();
    in_order(rows(&form));
    form.remove(&path("metrics[0]")).unwrap();
    in_order(rows(&form));
    form.choose(&path("format"), Some(SingleElimination::ID))
        .unwrap();
    in_order(rows(&form));
}

/// A phase ranked by nothing can be played, but the form says what that leads to.
#[test]
fn a_ranking_of_nothing_is_warned_about_but_taken() {
    let mut form = new_form();
    assert!(field(&form.view(), "ranking").warnings.is_empty());

    form.remove(&path("ranking[0]")).unwrap();
    form.remove(&path("ranking[0]")).unwrap();

    let view = form.view();
    assert_eq!(
        english_all(&field(&view, "ranking").warnings),
        ["ranked by nothing, every entrant is tied in the standings"]
    );
    assert!(view.complete);
}

#[test]
fn a_plugin_in_an_ordered_list_moves_up_and_down() {
    let mut form = new_form();
    form.add(&path("ranking"), MoreWins::ID).unwrap();

    form.move_up(&path("ranking[2]")).unwrap();
    assert_eq!(
        items(&form.view(), "ranking"),
        [MorePoints::ID, MoreWins::ID, MoreSonnebornBerger::ID]
    );
    form.move_down(&path("ranking[0]")).unwrap();
    assert_eq!(
        items(&form.view(), "ranking"),
        [MoreWins::ID, MorePoints::ID, MoreSonnebornBerger::ID]
    );

    form.move_up(&path("ranking[0]")).unwrap();
    form.move_down(&path("ranking[2]")).unwrap();
    assert_eq!(
        items(&form.view(), "ranking"),
        [MoreWins::ID, MorePoints::ID, MoreSonnebornBerger::ID],
        "the first and the last stay where they are"
    );
}

#[test]
fn a_field_that_takes_no_number_is_entered_nothing() {
    let mut form = new_form();

    assert!(form.enter(&path("format"), "3").is_err());
    assert!(form.enter(&path("rounds"), "3").is_err());
}

/// The phase is added as the form answered it, and an edit starts out at that.
#[test]
fn a_phase_is_added_and_edited_through_its_form() {
    let mut session = Session::new("cup");
    let mut form = session.phase_form().unwrap();
    form.choose(&path("format"), Some(MonsterDyp::ID)).unwrap();
    form.enter(&path("format.rounds"), "7").unwrap();

    session.add_phase(&form).unwrap();

    let mut form = session.phase_form_to_edit(session.first()).unwrap();
    let view = form.view();
    assert_eq!(chosen(&view, "format"), MonsterDyp::ID);
    assert!(matches!(
        field(&view, "format.rounds").input,
        Input::Integer { value: Some(7), .. }
    ));
    form.enter(&path("format.rounds"), "3").unwrap();
    assert!(session.edit_phase(session.first(), &form).unwrap());
    assert!(matches!(
        field(
            &session.phase_form_to_edit(session.first()).unwrap().view(),
            "format.rounds"
        )
        .input,
        Input::Integer { value: Some(3), .. }
    ));
}

/// Adding the phase again after undoing it adds the same phase, not the one offered.
#[test]
fn the_form_of_a_new_phase_starts_out_at_the_phase_whose_adding_was_undone() {
    let mut session = Session::new("cup");
    let mut form = session.phase_form().unwrap();
    form.choose(&path("format"), Some(MonsterDyp::ID)).unwrap();
    form.enter(&path("format.rounds"), "7").unwrap();
    session.add_phase(&form).unwrap();

    session.undo().unwrap();

    let view = session.phase_form().unwrap().view();
    assert_eq!(chosen(&view, "format"), MonsterDyp::ID);
    assert!(matches!(
        field(&view, "format.rounds").input,
        Input::Integer { value: Some(7), .. }
    ));
}

/// A plugin is described by its own description, a criterion by when to rank by it rather than by
/// what its metric is.
#[test]
fn a_plugin_has_its_own_description() {
    let view = new_form().view();
    let ranking = list(&view, "ranking");
    let more_points = ranking
        .items
        .iter()
        .find(|item| item.plugin.id == MorePoints::ID);
    let metrics = list(&view, "metrics");
    let points = metrics
        .items
        .iter()
        .find(|item| item.plugin.id == PointsCalculator::ID);

    assert_eq!(
        more_points.unwrap().plugin.description,
        Some("usually the first criterion; the points set what each result is worth")
    );
    assert_eq!(
        points.unwrap().plugin.description,
        Some("scored for every win, every draw and every bye")
    );
}

/// The fields of the phase and those of a plugin are said in the language, and else in English.
#[test]
fn the_label_of_a_field_is_said_in_the_language() {
    let mut form = new_form();
    form.choose(&path("format"), Some(MonsterDyp::ID)).unwrap();
    let view = form.view();
    let german = Translator::new(Language::German, &[]);

    assert_eq!(
        german.field_label(field(&view, "ranking")),
        "Reihenfolge der Tabelle"
    );
    assert_eq!(
        german.field_description(field(&view, "metrics")).as_deref(),
        Some("für jeden Teilnehmer berechnet")
    );
    assert_eq!(german.field_label(field(&view, "format.rounds")), "Runden");
    assert_eq!(
        Translator::new(Language::English, &[]).field_label(field(&view, "metrics")),
        "metrics"
    );
}

#[test]
fn a_range_is_said_in_the_language() {
    let german = Translator::new(Language::German, &[]);
    let say = |range| {
        german
            .text(&with_range(Text::new("number-range"), range))
            .replace(['\u{2068}', '\u{2069}'], "")
    };

    assert_eq!(
        say(NumberRange::Integer(
            IntegerRange::new(1, 10).multiples_of(2)
        )),
        "eine ganze Zahl von 2 bis 10, die ein Vielfaches von 2 ist"
    );
    assert_eq!(
        say(NumberRange::Decimal(DecimalRange::ALL.multiples_of(0.5))),
        "eine Zahl, die ein Vielfaches von 0,5 ist"
    );
}

/// Comparing across groups only matters with several groups, so it shows only then, or while it
/// compares by something.
#[test]
fn comparing_across_groups_shows_with_several_groups() {
    let mut form = new_form();
    let shown = |form: &PhaseForm| find(&form.view().fields, &path("across")).is_some();
    assert!(!shown(&form));

    form.enter(&path("divisions"), "3").unwrap();
    assert!(shown(&form));
    form.enter(&path("divisions"), "1").unwrap();
    assert!(!shown(&form), "the suggestion is gone with the groups");
    form.add(&path("across"), MorePointsPerMatch::ID).unwrap();

    assert!(shown(&form));
    form.remove(&path("across[0]")).unwrap();
    assert!(!shown(&form));
}

/// With several groups, a format ranking by points suggests comparing them by points per match,
/// which suits groups of different sizes, then by points; a knockout suggests nothing.
#[test]
fn comparing_across_groups_is_suggested_with_several_groups() {
    let mut form = new_form();
    let across = |form: &PhaseForm| {
        form.draft()
            .answers()
            .get(PhasePlugins::ACROSS)
            .cloned()
            .unwrap_or_default()
    };
    let by_points = Value::from(vec![
        PluginConfig::of::<MorePointsPerMatch>(),
        PluginConfig::of::<MorePoints>(),
    ]);
    assert_eq!(across(&form), Value::from(Vec::<PluginConfig>::new()));

    form.enter(&path("divisions"), "2").unwrap();
    assert_eq!(across(&form), by_points);
    assert!(form.view().complete);

    form.choose(&path("format"), Some(SingleElimination::ID))
        .unwrap();
    assert_eq!(across(&form), Value::from(Vec::<PluginConfig>::new()));
}

/// The draw is asked for only with several divisions, the seeding only of a format reading it.
#[test]
fn draw_and_seeding_are_asked_for_only_where_they_matter() {
    let mut form = new_form();
    let shown = |form: &PhaseForm, name| find(&form.view().fields, &path(name)).is_some();
    assert!(!shown(&form, "draw"));
    assert!(shown(&form, "seeding"));

    form.enter(&path("divisions"), "2").unwrap();
    assert!(shown(&form, "draw"));

    for format in [RandomRounds::ID, MonsterDyp::ID] {
        form.choose(&path("format"), Some(format)).unwrap();
        assert!(!shown(&form, "seeding"), "{format}");
    }
    form.choose(&path("format"), Some(SingleElimination::ID))
        .unwrap();
    assert!(shown(&form, "seeding"));
}

/// A phase of one division seeded in order, everyone playing as they come in, whose sides have no
/// roles, reads as one without teams, divisions and roles; otherwise its summary says how many and
/// how they are dealt, how they are seeded, who plays together, and that sides have roles.
#[test]
fn a_summary_leaves_out_one_division_seeding_in_order_and_teams_as_they_come() {
    let mut form = new_form();
    let names = |form: &PhaseForm| -> Vec<&str> {
        form.view()
            .summary()
            .iter()
            .map(|field| field.name)
            .collect()
    };
    assert_eq!(
        names(&form),
        ["format", "match_format", "ranking", "metrics"]
    );

    form.enter(&path("divisions"), "2").unwrap();

    assert_eq!(
        names(&form),
        [
            "format",
            "divisions",
            "draw",
            "match_format",
            "ranking",
            "metrics",
            "across"
        ]
    );

    form.enter(&path("divisions"), "1").unwrap();
    form.choose(&path("seeding"), Some(SeededAtRandom::ID))
        .unwrap();

    assert_eq!(
        names(&form),
        ["format", "seeding", "match_format", "ranking", "metrics"]
    );

    form.choose(&path("teams"), Some(RandomPairs::ID)).unwrap();
    form.set_bool(&path("sides_have_roles"), true).unwrap();

    assert_eq!(
        names(&form),
        [
            "format",
            "teams",
            "seeding",
            "match_format",
            "sides_have_roles",
            "ranking",
            "metrics"
        ]
    );
}

/// The names of the fields of the phase `form` shows at `level`.
fn shown(form: &PhaseForm, level: Level) -> Vec<&'static str> {
    form.view_at(level)
        .fields
        .iter()
        .map(|field| field.name)
        .collect()
}

/// A form shows the fields of a level and those below it, every field by default.
#[test]
fn a_form_shows_the_fields_up_to_a_level() {
    let mut form = new_form();
    form.enter(&path("divisions"), "2").unwrap();

    assert_eq!(
        shown(&form, Level::Advanced),
        [
            "format",
            "teams",
            "divisions",
            "match_format",
            "ranking",
            "metrics"
        ]
    );
    assert_eq!(
        shown(&form, Level::Basic),
        ["format", "divisions"],
        "several groups are basic"
    );
    assert_eq!(
        shown(&form, Level::Expert),
        form.view()
            .fields
            .iter()
            .map(|field| field.name)
            .collect::<Vec<_>>()
    );
    assert!(shown(&form, Level::Expert).contains(&"draw"));
}

/// The basic view shows the groups where there are several or the format says they are basic,
/// as it opens: once open, the groups stay while they are edited.
#[test]
fn the_basic_view_shows_the_groups_decided_as_it_opens() {
    let mut form = new_form();
    let shows_groups = |form: &PhaseForm, basic| {
        find(&form.view_basic(basic, None).fields, &path("divisions")).is_some()
    };
    assert!(
        form.basic_fields().divisions,
        "a round robin's groups are basic"
    );
    assert!(
        !form.basic_fields().sources,
        "the first phase takes everyone"
    );

    form.choose(&path("format"), Some(SingleElimination::ID))
        .unwrap();
    assert!(!form.basic_fields().divisions);
    form.enter(&path("divisions"), "2").unwrap();
    let opened = form.basic_fields();
    assert!(opened.divisions);

    form.enter(&path("divisions"), "1").unwrap();
    assert!(shows_groups(&form, opened), "the groups stay while open");
    assert!(!form.basic_fields().divisions);
    assert!(!shows_groups(&form, form.basic_fields()));
}

/// The match format shows with the fields of its plugin of a level, though the field itself is
/// advanced.
#[test]
fn the_match_format_shows_with_the_fields_of_its_plugin_at_a_level() {
    let mut form = new_form();
    form.choose(&path("match_format"), Some(BestOf::ID))
        .unwrap();

    let field = form.match_format_field(Level::Basic).unwrap();
    let Input::Plugin(PluginInput {
        chosen: Some(chosen),
        ..
    }) = &field.input
    else {
        panic!("the match format takes a plugin");
    };
    assert_eq!(chosen.plugin.id, BestOf::ID);
    assert!(!chosen.fields.is_empty());
    assert!(
        find(&form.view_at(Level::Basic).fields, &path("match_format")).is_none(),
        "the match format is advanced"
    );
}

/// A plugin's field shows at the level the plugin says, advanced unless it says otherwise.
#[test]
fn the_fields_of_a_plugin_show_at_their_levels() {
    let mut form = new_form();
    form.choose(&path("format"), Some(RandomRounds::ID))
        .unwrap();

    assert_eq!(
        field(&form.view_at(Level::Basic), "format.rounds").name,
        "rounds"
    );
    form.choose(&path("format"), Some(SingleElimination::ID))
        .unwrap();
    let third_place = path("format.third_place_match");
    assert!(find(&form.view_at(Level::Basic).fields, &third_place).is_none());
    assert!(find(&form.view_at(Level::Advanced).fields, &third_place).is_some());
}

/// A field hidden by the level that is answered otherwise than it offers is counted, once for
/// all it holds; one that does not matter is not.
#[test]
fn the_fields_hidden_otherwise_than_they_offer_are_counted() {
    let mut form = new_form();
    form.choose(&path("format"), Some(SingleElimination::ID))
        .unwrap();
    let hidden = |form: &PhaseForm| form.view_at(Level::Advanced).hidden.count;
    assert_eq!(hidden(&form), 0);

    form.choose(&path("seeding"), Some(SeededAtRandom::ID))
        .unwrap();
    assert_eq!(hidden(&form), 1);
    assert_eq!(form.view().hidden.count, 0, "an expert sees it");
    form.choose(&path("format"), Some(RandomRounds::ID))
        .unwrap();
    assert_eq!(
        hidden(&form),
        0,
        "the seeding does not matter to random rounds"
    );

    form.enter(&path("divisions"), "2").unwrap();
    assert_eq!(
        hidden(&form),
        0,
        "comparing across groups follows the suggestion"
    );
    form.remove(&path("across[0]")).unwrap();
    assert_eq!(hidden(&form), 1);
}

/// The basic view says which level shows every hidden field that differs, and leaves out what
/// it shows for every phase at once: the match format, and the teams of a phase of the
/// registration.
#[test]
fn the_basic_view_counts_what_it_hides_up_to_the_level_showing_it() {
    let mut form = new_form();
    let hidden = |form: &PhaseForm| form.view_at(Level::Basic).hidden;
    form.choose(&path("match_format"), Some(BestOf::ID))
        .unwrap();
    form.choose(&path("teams"), Some(RandomPairs::ID)).unwrap();
    assert_eq!(hidden(&form), Hidden::default());

    form.remove(&path("ranking[0]")).unwrap();
    assert_eq!(
        hidden(&form),
        Hidden {
            count: 1,
            shown_at: Level::Advanced,
            of_template: false,
        }
    );
    form.choose(&path("seeding"), Some(SeededAtRandom::ID))
        .unwrap();
    assert_eq!(
        hidden(&form),
        Hidden {
            count: 2,
            shown_at: Level::Expert,
            of_template: false,
        }
    );
}

/// A form of a phase of a template counts the hidden fields that differ from what the template
/// answers, and where it answers nothing, from what they offer.
#[test]
fn a_phase_of_a_template_counts_what_differs_from_the_template() {
    let template = Config::new().with(PhasePlugins::SEEDING, PluginConfig::of::<SeededAtRandom>());
    let mut form = new_form().compared_with(template);
    form.choose(&path("format"), Some(SingleElimination::ID))
        .unwrap();
    let hidden = |form: &PhaseForm| form.view_at(Level::Advanced).hidden.count;
    assert_eq!(hidden(&form), 1, "the seeding is not the template's");
    assert!(form.view().hidden.of_template);

    form.choose(&path("seeding"), Some(SeededAtRandom::ID))
        .unwrap();
    assert_eq!(hidden(&form), 0);
    form.enter(&path("divisions"), "2").unwrap();
    form.choose(&path("draw"), Some(Random::ID)).unwrap();
    assert_eq!(hidden(&form), 1, "the template says nothing of the draw");
}

/// What was not taken is said at its field; where the level hides that, the form says only which
/// level shows it, until it is corrected.
#[test]
fn a_number_not_taken_of_a_hidden_field_is_told_by_its_level_alone() {
    let mut form = new_form();
    let loss = path("metrics[1].points_for_loss");
    form.enter(&loss, "x").unwrap();

    for level in [Level::Basic, Level::Advanced] {
        let view = form.view_at(level);
        assert!(!view.complete);
        assert_eq!(view.hidden_issues, Some(Level::Expert), "{level:?}");
        assert!(view.issues.is_empty());
    }
    let advanced = form.view_at(Level::Advanced);
    assert!(list(&advanced, "metrics").items[1].issues.is_empty());
    let view = form.view();
    assert_eq!(view.hidden_issues, None);
    assert_eq!(field(&view, "metrics[1].points_for_loss").issues.len(), 1);

    form.enter(&loss, "0").unwrap();
    assert_eq!(form.view_at(Level::Basic).hidden_issues, None);
}

/// The level told shows everything that is wrong, not only some of it.
#[test]
fn the_level_told_of_hidden_errors_shows_all_of_them() {
    let mut form = new_form();
    form.enter(&path("metrics[1].points_for_win"), "x").unwrap();
    let hidden = |form: &PhaseForm| form.view_at(Level::Basic).hidden_issues;
    assert_eq!(hidden(&form), Some(Level::Advanced));

    form.enter(&path("metrics[1].points_for_loss"), "x")
        .unwrap();
    assert_eq!(hidden(&form), Some(Level::Expert));
}

/// An error at a field shown is said there only if the level shows everything it names.
#[test]
fn an_error_naming_a_hidden_field_is_told_by_its_level_alone() {
    // the format does not take the teams, which are advanced
    let mut teams = new_form();
    teams.choose(&path("teams"), Some(RandomPairs::ID)).unwrap();
    teams.choose(&path("format"), Some(MonsterDyp::ID)).unwrap();
    // the format gives no eliminations, which a criterion of the expert list needs
    let mut across = new_form();
    across.add(&path("across"), LaterElimination::ID).unwrap();

    let told = |form: &PhaseForm, level| {
        let view = form.view_at(level);
        assert!(!view.complete);
        (
            !field(&view, "format").issues.is_empty(),
            view.hidden_issues,
        )
    };
    assert_eq!(told(&teams, Level::Basic), (false, Some(Level::Advanced)));
    assert_eq!(told(&teams, Level::Advanced), (true, None));
    assert_eq!(told(&across, Level::Basic), (false, Some(Level::Expert)));
    assert_eq!(told(&across, Level::Advanced), (false, Some(Level::Expert)));
    assert_eq!(told(&across, Level::Expert), (true, None));
}

/// The basic view has no input for the first place of a source, nor to add one; the whole form
/// says at every level what is wrong with them.
#[test]
fn what_is_wrong_with_the_sources_is_told_by_the_basic_view() {
    let mut form = new_form();
    form.take_some_places();
    let hidden = |form: &PhaseForm| form.view_basic(form.basic_fields(), None).hidden_issues;
    form.enter_place(0, End::To, "y");
    assert_eq!(hidden(&form), None, "the last place has an input");
    form.enter_place(0, End::From, "x");
    assert_eq!(hidden(&form), Some(Level::Advanced));
    assert_eq!(form.view_at(Level::Basic).hidden_issues, None);

    form.set_sources(Vec::new());
    assert_eq!(hidden(&form), Some(Level::Advanced));
}

mod columns;
mod metrics;
mod optional;

/// The marks of the plugins of the list at `path`, by plugin.
#[track_caller]
/// What `mark` says, see [`Mark::said`].
fn said(mark: Option<&Mark>) -> Option<String> {
    mark.map(Mark::said)
}

fn marks(view: &FormView, path: &str) -> Vec<(&'static str, Option<Mark>)> {
    list(view, path)
        .items
        .iter()
        .map(|item| (item.plugin.id, item.mark.clone()))
        .collect()
}

/// A form as it opens marks nothing; a field answered otherwise than it offers is marked, and the
/// format of a phase of no template never, as nothing expects one.
#[test]
fn a_field_answered_otherwise_than_it_offers_is_marked() {
    let mut form = new_form();
    assert!(!form.view().marked);

    form.choose(&path("format"), Some(SingleElimination::ID))
        .unwrap();
    assert!(!form.view().marked, "the ranking followed the format");

    form.choose(&path("format"), Some(RoundRobin::ID)).unwrap();
    form.enter(&path("metrics[1].points_for_win"), "3").unwrap();
    let view = form.view();
    assert!(view.marked);
    assert_eq!(
        said(field(&view, "metrics[1].points_for_win").mark.as_ref()),
        Some("differs: 1".to_owned())
    );
    assert_eq!(
        field(&view, "metrics[1].points_for_draw").mark,
        None,
        "as offered"
    );
    assert_eq!(
        marks(&view, "metrics"),
        [
            (WinsDrawsLossesCalculator::ID, None),
            (PointsCalculator::ID, None),
            (SonnebornBergerCalculator::ID, None)
        ],
        "a plugin is not marked for its fields"
    );
}

/// In a list whose order matters, a plugin inserted marks only itself, not those after it.
#[test]
fn a_plugin_inserted_into_an_ordered_list_marks_only_itself() {
    let mut form = new_form();
    form.add(&path("ranking"), MoreWins::ID).unwrap();
    form.move_up(&path("ranking[2]")).unwrap();
    form.move_up(&path("ranking[1]")).unwrap();

    assert_eq!(
        marks(&form.view(), "ranking"),
        [
            (MoreWins::ID, Some(Mark::Added)),
            (MorePoints::ID, None),
            (MoreSonnebornBerger::ID, None)
        ]
    );
}

/// Of two plugins swapped, one is out of the order expected; a plugin removed is said by the list.
#[test]
fn a_plugin_moved_or_removed_is_said() {
    let mut form = new_form();
    form.move_up(&path("ranking[1]")).unwrap();
    assert_eq!(
        marks(&form.view(), "ranking"),
        [
            (MoreSonnebornBerger::ID, Some(Mark::Moved(2))),
            (MorePoints::ID, None)
        ]
    );

    form.remove(&path("ranking[0]")).unwrap();
    let view = form.view();
    let removed: Vec<_> = list(&view, "ranking")
        .removed
        .iter()
        .map(|plugin| plugin.id)
        .collect();
    assert_eq!(removed, [MoreSonnebornBerger::ID]);
    assert!(view.marked);
}

/// Plugins inserted, swapped and removed in one list are each said as they are alone.
#[test]
fn plugins_inserted_swapped_and_removed_together_are_each_said() {
    let mut form = new_form();
    form.add(&path("ranking"), MoreWins::ID).unwrap();
    form.move_up(&path("ranking[2]")).unwrap();
    form.move_up(&path("ranking[1]")).unwrap();
    form.move_up(&path("ranking[2]")).unwrap();
    assert_eq!(
        marks(&form.view(), "ranking"),
        [
            (MoreWins::ID, Some(Mark::Added)),
            (MoreSonnebornBerger::ID, Some(Mark::Moved(2))),
            (MorePoints::ID, None)
        ]
    );

    form.remove(&path("ranking[2]")).unwrap();
    let view = form.view();
    assert_eq!(
        marks(&view, "ranking"),
        [
            (MoreWins::ID, Some(Mark::Added)),
            (MoreSonnebornBerger::ID, None)
        ]
    );
    let removed: Vec<_> = list(&view, "ranking")
        .removed
        .iter()
        .map(|plugin| plugin.id)
        .collect();
    assert_eq!(removed, [MorePoints::ID]);
}

/// A metric only needed comes with what needs it, which is marked rather than the metric.
#[test]
fn a_metric_only_needed_is_not_marked() {
    let mut form = new_form();
    form.add(&path("ranking"), MoreBuchholz::ID).unwrap();

    let view = form.view();
    assert_eq!(
        marks(&view, "ranking").last(),
        Some(&(MoreBuchholz::ID, Some(Mark::Added)))
    );
    let row = list(&view, "metrics")
        .metrics
        .iter()
        .find(|row| row.item.as_ref().map(|item| item.plugin.id) == Some(BuchholzCalculator::ID))
        .unwrap();
    assert_eq!(row.item.as_ref().unwrap().mark, None);
}

/// Where a phase is described, its fields are told as far as the level shows them, and beyond it
/// where they differ from what they offer.
#[test]
fn the_fields_told_are_those_shown_and_those_differing() {
    let mut form = new_form();
    let told = |form: &PhaseForm, level| -> Vec<&'static str> {
        form.view_told(level)
            .fields_of(PointsCalculator::ID)
            .unwrap()
            .iter()
            .map(|field| field.name)
            .collect()
    };
    assert_eq!(
        told(&form, Level::Advanced),
        ["points_for_win", "points_for_draw", "points_for_bye"]
    );

    form.enter(&path("metrics[1].points_for_forfeit_loss"), "1")
        .unwrap();

    assert_eq!(
        told(&form, Level::Advanced),
        [
            "points_for_win",
            "points_for_draw",
            "points_for_bye",
            "points_for_forfeit_loss"
        ]
    );
    assert_eq!(told(&form, Level::Expert).len(), 6);
}

/// The Dutch system ranks by Buchholz cut 1 and then the whole Buchholz: told at the advanced
/// level, the first says it leaves out the lowest, the second says nothing, so that they are told
/// apart; at the expert level both show their settings.
#[test]
fn a_buchholz_cut_is_told_where_the_other_is_not() {
    let mut form = new_form();
    form.choose(&path("format"), Some(Dutch::ID)).unwrap();
    let told = |level| -> Vec<(&'static str, Vec<&'static str>)> {
        let view = form.view_told(level);
        let Input::List(ranking) = &field(&view, "ranking").input else {
            panic!("the ranking is a list");
        };
        ranking
            .items
            .iter()
            .map(|item| {
                (
                    item.plugin.id,
                    item.fields.iter().map(|field| field.name).collect(),
                )
            })
            .collect()
    };

    assert_eq!(
        told(Level::Advanced),
        [
            (MorePoints::ID, vec![]),
            (MoreBuchholz::ID, vec!["lowest"]),
            (MoreBuchholz::ID, vec![]),
            (MoreSonnebornBerger::ID, vec![]),
            // differing from its default, as the Dutch system suggests
            (MorePointsInDirectEncounters::ID, vec!["forfeits_count"]),
        ]
    );
    assert_eq!(
        told(Level::Expert)[2],
        (MoreBuchholz::ID, vec!["lowest", "highest"])
    );
}

/// Whether the sides of the phase of `form` have roles.
fn roles(form: &PhaseForm) -> bool {
    match field(&form.view(), "sides_have_roles").input {
        Input::Bool(Some(roles)) => roles,
        ref input => panic!("roles of the sides as {input:?}"),
    }
}

/// The sides have roles in the Dutch system, which suggests them, and none in other formats, as
/// long as they hold what the format suggests; set otherwise by hand, they stay.
#[test]
fn the_roles_of_the_sides_follow_the_format_until_set_by_hand() {
    let mut form = new_form();
    assert!(!roles(&form));

    form.choose(&path("format"), Some(Dutch::ID)).unwrap();
    assert!(roles(&form));
    assert_eq!(
        english_all(&form.view().followed.unwrap().said),
        [
            "adjusted to the format Dutch system: roles of the sides, order of the standings and \
             metrics"
        ]
    );
    form.choose(&path("format"), Some(RoundRobin::ID)).unwrap();
    assert!(!roles(&form));

    form.choose(&path("format"), Some(Dutch::ID)).unwrap();
    form.set_bool(&path("sides_have_roles"), false).unwrap();
    form.enter(&path("format.rounds"), "5").unwrap();
    assert!(!roles(&form));
}
