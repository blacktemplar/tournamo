use tournament_gui_e2e::{
    Gui, Key, OWN_PHASES, run_in_new_competition, run_in_new_phase,
    thirtyfour::{By, error::WebDriverResult},
};

/// Enters Alice and Bob, adds a round robin with what it recommends, starts, and shows the
/// matches to play.
async fn start_round_robin(gui: &Gui) -> WebDriverResult<()> {
    gui.add_entrant("Alice").await?;
    gui.add_entrant("Bob").await?;
    gui.add_phase().await?;
    gui.start().await?;
    gui.show_floor().await
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_format_brings_what_it_recommends() {
    run_in_new_phase(async |gui| {
        gui.expect_list("ranking", &["More points", "More Sonneborn-Berger"])
            .await?;

        gui.choose_format("Single elimination").await?;

        gui.expect_list("ranking", &["Later first loss", "Fewer losses"])
            .await?;
        gui.page.check_accessibility().await?;
        gui.add_phase().await?;
        gui.expect_phase(&[
            "Single elimination",
            "Winner only",
            "Later first loss, fewer losses",
            "Round of the first loss, win-draw-loss record",
        ])
        .await
    })
    .await;
}

/// The form lays out its settings in sections, each under a heading of its own: who plays, how
/// the matches are played, the standings.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_settings_of_a_phase_are_in_sections() {
    run_in_new_phase(async |gui| {
        gui.choose_level("Expert").await?;

        // as shown, in capitals
        gui.expect_form_sections(&["WHO PLAYS", "HOW MATCHES ARE PLAYED", "STANDINGS"])
            .await?;
        gui.page.check_accessibility().await
    })
    .await;
}

/// The form shows the settings of the level chosen, until the competition opens again at the
/// level it was set up at; below expert, it says how many it hides that differ from the defaults.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_settings_shown_are_those_of_the_level_chosen() {
    run_in_new_phase(async |gui| {
        gui.choose_format("Single elimination").await?;
        gui.expect_field_shown("Seeding", false).await?;

        gui.choose_level("Expert").await?;
        gui.expect_field_shown("Seeding", true).await?;
        gui.choose_plugin("seeding", "At random").await?;
        gui.expect_hidden_settings(None).await?;
        gui.choose_level("Advanced").await?;
        gui.expect_field_shown("Seeding", false).await?;
        gui.expect_hidden_settings(Some(
            "One setting differs from the defaults, see the expert settings.",
        ))
        .await?;
        gui.page.check_accessibility().await?;

        gui.choose_level("Expert").await?;
        gui.click("Cancel").await?;
        gui.answer_leaving("Discard changes").await?;
        gui.page.reload().await?;
        // without a phase, it opens at basic; own phases are set up at advanced
        gui.choose_how_played(OWN_PHASES).await?;
        gui.choose_format("Single elimination").await?;
        gui.expect_field_shown("Seeding", false).await
    })
    .await;
}

/// A field only mattering for draws is left out of a format without draws.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_field_for_draws_is_left_out_without_draws() {
    run_in_new_phase(async |gui| {
        gui.expect_field_shown("Points for a draw", true).await?;

        gui.choose_format("Single elimination").await?;
        gui.choose_plugin("metrics", "Points").await?;

        gui.expect_field_shown("Points for a win", true).await?;
        gui.expect_field_shown("Points for a draw", false).await?;
        gui.page.check_accessibility().await
    })
    .await;
}

/// A Swiss of more rounds than it is sure to find pairings for says how many it takes at most,
/// and only its start asks about it: it leads to the entrants and to how it is played, or starts
/// anyway, after which its settings warn of it until fewer rounds are set.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_swiss_of_too_many_rounds_is_asked_about_at_its_start() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave", "Erin", "Frank"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Dutch system").await?;
        let says = Some("With 6 entrants, the phase takes up to 5 rounds and up to 15 matches.");
        gui.expect_phase_scale(says).await?;
        gui.add_phase().await?;
        gui.go_to("Overview").await?;
        gui.expect_phase_scale(says).await?;

        gui.start().await?;
        gui.expect_dialog("Start with so few entrants?").await?;
        gui.page.check_accessibility().await?;
        gui.click_in_dialog("Add entrants").await?;
        gui.expect_focus_on_entrant_name().await?;
        gui.go_to("Overview").await?;
        gui.start().await?;
        gui.click_in_dialog("Change rounds or format").await?;
        gui.expect_focus_on("#phase").await?;
        gui.start().await?;
        gui.click_in_dialog("Start anyway").await?;

        gui.show_view("Settings").await?;
        let warnings = || By::Css("main .warnings");
        gui.page
            .expect_texts(
                warnings(),
                &[
                    "So many rounds for so few entrants: there may be no pairing left before the \
                   last round, and the phase then ends early.",
                ],
            )
            .await?;
        gui.page.check_accessibility().await?;
        gui.click("Edit phase").await?;
        gui.enter("format.rounds", "3").await?;
        gui.click("Save changes").await?;
        gui.page.expect_texts(warnings(), &[]).await
    })
    .await;
}

/// Before the start, the phase says how many rounds and matches it takes with the entrants
/// entered, a range where that depends on the results; nothing without enough entrants.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_phase_says_how_long_it_takes() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;
        gui.choose_how_played(OWN_PHASES).await?;
        gui.expect_phase_scale(None).await?;
        gui.go_to("Entrants").await?;
        gui.answer_leaving("Discard changes").await?;
        gui.expect_place("Entrants").await?;
        for name in ["Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_how_played(OWN_PHASES).await?;

        gui.expect_phase_scale(Some(
            "With 4 entrants, the phase takes 3 rounds and 6 matches.",
        ))
        .await?;
        gui.choose_format("Double elimination").await?;
        gui.expect_phase_scale(Some(
            "With 4 entrants, the phase takes 4 to 5 rounds and 6 to 7 matches.",
        ))
        .await?;
        gui.page.check_accessibility().await?;
        gui.add_phase().await?;
        gui.expect_phase_scale(Some(
            "With 4 entrants, the phase takes 4 to 5 rounds and 6 to 7 matches.",
        ))
        .await?;
        gui.start().await?;
        gui.show_view("Settings").await?;
        gui.expect_phase_scale(None).await
    })
    .await;
}

/// Ranking and scoring follow the format while they are what it suggests, and stay once changed.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn custom_scoring_is_kept_when_the_format_changes() {
    run_in_new_phase(async |gui| {
        gui.choose_format("Single elimination").await?;
        gui.expect_list("ranking", &["Later first loss", "Fewer losses"])
            .await?;
        gui.choose_format("Round robin").await?;
        gui.expect_list("ranking", &["More points", "More Sonneborn-Berger"])
            .await?;

        gui.enter("metrics[1].points_for_win", "7").await?;
        gui.choose_format("Single elimination").await?;
        gui.expect_list("ranking", &["More points", "More Sonneborn-Berger"])
            .await?;
        gui.expect_entered("metrics[1].points_for_win", "7").await?;
        gui.page.check_accessibility().await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn incompatible_choices_are_visible_and_can_be_corrected() {
    run_in_new_phase(async |gui| {
        gui.choose_plugin("ranking", "Later elimination").await?;
        gui.toggle("Round of elimination").await?;
        gui.expect_list(
            "ranking",
            &["More points", "More Sonneborn-Berger", "Later elimination"],
        )
        .await?;
        gui.add_phase().await?;
        gui.expect_phase(&[]).await?;
        gui.page.check_accessibility().await?;
        gui.choose_format("Double elimination").await?;
        gui.expect_issues(&[]).await?;
        gui.expect_list(
            "ranking",
            &["More points", "More Sonneborn-Berger", "Later elimination"],
        )
        .await
    })
    .await;
}

/// Enter takes the number typed, as leaving the field does, rather than adding the phase.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn enter_in_a_number_takes_it_without_adding_the_phase() {
    run_in_new_phase(async |gui| {
        gui.choose_format("Monster DYP").await?;

        gui.type_into("format.rounds", "0").await?;
        gui.press(Key::Enter).await?;

        gui.expect_issues(&["This takes a whole number from 1 to 100."])
            .await?;
        gui.type_into("format.rounds", "7").await?;
        gui.press(Key::Enter).await?;
        gui.expect_issues(&[]).await?;
        gui.expect_phase(&[]).await?;
        gui.add_phase().await?;
        gui.expect_phase(&[
            "Monster DYP",
            "Winner only",
            "More points",
            "Win-draw-loss record",
            "Points",
        ])
        .await
    })
    .await;
}

/// Adding a phase that cannot be played shows what to change rather than refusing it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn adding_a_phase_with_issues_moves_the_focus_to_them() {
    run_in_new_phase(async |gui| {
        gui.choose_plugin("match_format", "Score").await?;
        gui.choose_plugin("ranking", "Higher games difference")
            .await?;

        gui.add_phase().await?;

        gui.expect_focus(
            "Higher games difference needs games won and lost, which needs one of these: best of \
             games.",
        )
        .await?;
        gui.expect_no_error().await?;
        gui.expect_phase(&[]).await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_number_not_taken_is_shown_with_why() {
    run_in_new_phase(async |gui| {
        gui.choose_format("Monster DYP").await?;
        gui.scroll_to_field("format.rounds").await?;

        gui.enter("format.rounds", "0").await?;

        gui.expect_issues(&["This takes a whole number from 1 to 100."])
            .await?;
        gui.enter("format.rounds", "7").await?;
        gui.expect_issues(&[]).await
    })
    .await;
}

/// A number the field does not take keeps the phase from being added, rather than the answer
/// before it being kept unnoticed: why shows while it is typed, and the focus goes to the field.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_number_not_taken_keeps_the_phase_from_being_added() {
    run_in_new_phase(async |gui| {
        gui.type_into("metrics[1].points_for_win", "x").await?;
        gui.expect_issues(&["“x” is no number."]).await?;
        gui.type_into("metrics[1].points_for_win", "-1").await?;

        gui.expect_issues(&["This takes a number from 0 to 1000."])
            .await?;
        gui.add_phase().await?;
        gui.expect_phase(&[]).await?;
        gui.expect_focus_on_invalid("metrics[1].points_for_win")
            .await?;
        gui.expect_entered("metrics[1].points_for_win", "-1")
            .await?;
        gui.type_into("metrics[1].points_for_win", "3").await?;
        gui.expect_issues(&[]).await?;
        gui.add_phase().await?;
        gui.expect_phase(&[
            "Round robin",
            "Winner only",
            "More points, more Sonneborn-Berger",
            "Win-draw-loss record",
            "Points",
            "Sonneborn-Berger",
        ])
        .await
    })
    .await;
}

/// Leaving a number with Tab focuses the button of what is said about the next field, whose text
/// shows below it rather than over why the number was not taken.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn what_is_said_about_the_next_field_leaves_the_issue_in_sight() {
    run_in_new_phase(async |gui| {
        gui.choose_format("Monster DYP").await?;
        // a number followed by a number, whose button comes before it; after a checkbox, the
        // checkbox comes first
        gui.scroll_to_field("format.max_same_partner").await?;

        gui.enter("format.max_same_partner", "0").await?;

        gui.expect_issues(&["This takes a whole number from 1 to 100."])
            .await?;
        gui.expect_toggletip_clear_of_issues().await
    })
    .await;
}

/// The metrics of a new phase, all shown.
const ALL_METRICS: [&str; 3] = ["Points", "Sonneborn-Berger", "Win-draw-loss record"];

/// A criterion takes the metric it ranks by along, with its settings to answer, and what that
/// needs in turn; removing the criterion takes them away again.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_metric_needed_comes_and_goes_with_what_needs_it() {
    run_in_new_phase(async |gui| {
        gui.choose_format("Single elimination").await?;
        gui.choose_plugin("ranking", "More points").await?;

        gui.expect_issues(&[]).await?;
        gui.expect_metric_needed("Points", "needed by more points")
            .await?;
        gui.click_labelled("Remove more points").await?;
        gui.expect_checked(
            "metrics",
            &["Round of the first loss", "Win-draw-loss record"],
        )
        .await
    })
    .await;
}

/// The report this list was reworked for: games difference under a match format of scores needs
/// games won and lost, which need games; the issue says so at the match format, and removing the
/// metric takes both away, issue and all.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_metric_added_says_what_it_needs_in_turn_and_goes_without_a_trace() {
    run_in_new_phase(async |gui| {
        gui.choose_plugin("match_format", "Score").await?;

        gui.choose_plugin("metrics", "Games difference").await?;

        gui.expect_issues(&[
            "Games difference needs games won and lost, which needs one of these: best of games.",
        ])
        .await?;
        gui.expect_metric_needed("Games won and lost", "needed by games difference")
            .await?;
        gui.click_labelled("Remove games difference").await?;
        gui.expect_issues(&[]).await?;
        gui.expect_checked(
            "metrics",
            &[
                "Points",
                "Points difference",
                "Points scored and conceded",
                "Sonneborn-Berger",
                "Win-draw-loss record",
            ],
        )
        .await
    })
    .await;
}

/// A metric stays where it is when it is hidden or shown again, keeping the focus, so that a
/// second click at the same place is at the same metric; the others show as checked still. A
/// metric hidden that the ranking needs is still calculated.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_metrics_stay_in_place_when_toggled() {
    const ALL: [&str; 3] = ALL_METRICS;
    run_in_new_phase(async |gui| {
        gui.expect_checked("metrics", &ALL).await?;

        gui.toggle("Points").await?;

        gui.expect_checked("metrics", &["Sonneborn-Berger", "Win-draw-loss record"])
            .await?;
        gui.expect_focus_on_checkbox("Points").await?;
        gui.toggle("Sonneborn-Berger").await?;
        gui.expect_checked("metrics", &["Win-draw-loss record"])
            .await?;
        gui.toggle("Points").await?;
        gui.toggle("Sonneborn-Berger").await?;
        gui.expect_checked("metrics", &ALL).await?;
        gui.expect_focus_on_checkbox("Sonneborn-Berger").await
    })
    .await;
}

/// A metric calculated since a criterion ranks by it names that criterion.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_metric_implied_names_what_needs_it() {
    run_in_new_phase(async |gui| {
        gui.choose_plugin("ranking", "More Buchholz").await?;

        gui.expect_checked(
            "metrics",
            &[
                "Buchholz",
                "Points",
                "Sonneborn-Berger",
                "Win-draw-loss record",
            ],
        )
        .await?;
        gui.expect_metric_needed("Buchholz", "needed by more Buchholz")
            .await
    })
    .await;
}

/// In a phase of several groups, a metric says apart what the comparison across the groups needs it
/// for, and one the operator added cannot be removed while the comparison needs it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_metric_names_the_comparison_across_the_groups_needing_it() {
    run_in_new_phase(async |gui| {
        gui.choose_format("Round robin").await?;
        gui.enter("divisions", "2").await?;
        gui.choose_level("Expert").await?;
        gui.click_labelled("Remove more points per match").await?;
        gui.choose_plugin("metrics", "Points per match").await?;
        gui.expect_metric_removable("points per match", true)
            .await?;

        gui.choose_plugin("across", "More points per match").await?;

        gui.expect_metric_needed(
            "Points per match",
            "needed by the comparison across the groups: more points per match",
        )
        .await?;
        gui.expect_metric_removable("points per match", false)
            .await?;

        gui.choose_plugin("across", "More wins").await?;

        gui.expect_metric_needed(
            "Win-draw-loss record",
            "needed by points, points per match; \
             by the comparison across the groups: more wins",
        )
        .await
    })
    .await;
}

/// The focus stays with what the operator works on: the list a plugin was added from, the
/// plugin moved, even to the top, and the plugin after the one removed.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_criteria_of_the_ranking_are_added_and_moved() {
    run_in_new_phase(async |gui| {
        gui.choose_plugin("ranking", "More wins").await?;
        gui.expect_list(
            "ranking",
            &["More points", "More Sonneborn-Berger", "More wins"],
        )
        .await?;
        gui.expect_focus_on_choice("ranking").await?;

        gui.click_labelled("Move more wins up").await?;
        gui.click_labelled("Move more wins up").await?;

        gui.expect_list(
            "ranking",
            &["More wins", "More points", "More Sonneborn-Berger"],
        )
        .await?;
        gui.expect_focus_in_list("ranking", "More wins").await?;
        gui.click_labelled("Remove more points").await?;
        gui.expect_list("ranking", &["More wins", "More Sonneborn-Berger"])
            .await?;
        gui.expect_focus_in_list("ranking", "More Sonneborn-Berger")
            .await?;
        gui.click_labelled("Remove more Sonneborn-Berger").await?;
        gui.expect_focus_in_list("ranking", "More wins").await
    })
    .await;
}

/// A criterion added again as it is says so until the two differ, and is removed like any other.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_criterion_held_twice_is_removed() {
    run_in_new_phase(async |gui| {
        gui.choose_level("Expert").await?;
        gui.click_labelled("Remove more Sonneborn-Berger").await?;
        gui.choose_plugin("ranking", "More Buchholz").await?;
        gui.choose_plugin("ranking", "More Buchholz").await?;
        gui.expect_issues(&["This is chosen twice."]).await?;
        gui.enter("ranking[2].lowest", "1").await?;
        gui.expect_issues(&[]).await?;
        gui.enter("ranking[1].lowest", "1").await?;
        gui.expect_issues(&["This is chosen twice."]).await?;

        // the first of the two
        gui.click_labelled("Remove more Buchholz").await?;

        gui.expect_list("ranking", &["More points", "More Buchholz"])
            .await?;
        gui.expect_issues(&[]).await
    })
    .await;
}

/// The format chosen, the focus is back at its choice rather than on the list that closed.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_focus_is_back_at_the_format_once_it_is_chosen() {
    run_in_new_phase(async |gui| {
        gui.choose_format("Single elimination").await?;

        gui.expect_focus_on_choice("format").await
    })
    .await;
}

/// The click after choosing a format reaches what it is on, rather than the list just closed.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_click_after_choosing_a_format_is_not_lost() {
    run_in_new_phase(async |gui| {
        gui.choose_format("Single elimination").await?;
        gui.expect_ticked("Match for third place", true).await?;

        gui.toggle("Match for third place").await?;

        gui.expect_ticked("Match for third place", false).await?;
        gui.expect_list("ranking", &["Later first loss"]).await
    })
    .await;
}

/// Escape closes the list of a choice, and the focus is back at the choice.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn escape_closes_the_list_of_a_choice() {
    run_in_new_phase(async |gui| {
        gui.open_choice("format").await?;

        gui.press(Key::Escape).await?;

        gui.expect_choice_open("format", false).await?;
        gui.expect_focus_on_choice("format").await
    })
    .await;
}

/// Escape in the list of a choice in the dialog closes only the list, so the edits stay.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn escape_in_a_choice_of_the_dialog_leaves_the_dialog_open() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui).await?;
        gui.show_view("Settings").await?;
        gui.click("Edit phase").await?;
        gui.click_labelled("Move more Sonneborn-Berger up").await?;
        gui.open_choice("format").await?;

        gui.press(Key::Escape).await?;

        gui.expect_choice_open("format", false).await?;
        gui.expect_focus_on_choice("format").await?;
        gui.expect_list("ranking", &["More Sonneborn-Berger", "More points"])
            .await?;
        gui.press(Key::Escape).await?;
        gui.expect_alert_dialog("Discard the changes?").await
    })
    .await;
}

/// A click in the dialog editing a phase on what does nothing leaves it open; one beside it, like
/// Escape, closes it at once while nothing is changed.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_dialog_editing_a_phase_closes_beside_it_not_in_it() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui).await?;
        gui.show_view("Settings").await?;
        gui.click("Edit phase").await?;

        gui.click_dialog_title().await?;
        gui.expect_list("ranking", &["More points", "More Sonneborn-Berger"])
            .await?;
        gui.click_beside_dialog().await?;
        gui.expect_no_dialog().await?;

        gui.click("Edit phase").await?;
        gui.press(Key::Escape).await?;
        gui.expect_no_dialog().await
    })
    .await;
}

/// Escape or a click beside the dialog editing a phase with changes made asks, in a dialog on top
/// of it, before discarding them; keeping on editing, by the button, Escape or a click beside the
/// question, the changes stay, and the focus is back where it was.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_dialog_editing_a_phase_asks_before_discarding_changes() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui).await?;
        gui.show_view("Settings").await?;
        gui.click("Edit phase").await?;
        gui.click_labelled("Move more Sonneborn-Berger up").await?;
        gui.expect_focus_labelled("Move more Sonneborn-Berger up")
            .await?;

        gui.press(Key::Escape).await?;
        gui.expect_alert_dialog("Discard the changes?").await?;
        gui.expect_focus("Keep editing").await?;
        gui.expect_dialog("Edit the phase").await?;
        gui.page.check_accessibility().await?;
        gui.press(Key::Enter).await?;
        gui.expect_no_alert_dialog().await?;
        gui.expect_focus_labelled("Move more Sonneborn-Berger up")
            .await?;
        gui.expect_list("ranking", &["More Sonneborn-Berger", "More points"])
            .await?;

        gui.click_beside_dialog().await?;
        gui.expect_alert_dialog("Discard the changes?").await?;
        gui.press(Key::Escape).await?;
        gui.expect_list("ranking", &["More Sonneborn-Berger", "More points"])
            .await?;

        gui.click_beside_dialog().await?;
        gui.click("Discard changes").await?;
        gui.expect_no_dialog().await?;
        gui.click("Edit phase").await?;
        gui.expect_list("ranking", &["More points", "More Sonneborn-Berger"])
            .await
    })
    .await;
}

/// The option under the pointer, or reached by the keyboard, stands out from the list.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_option_highlighted_stands_out() {
    run_in_new_phase(async |gui| {
        gui.open_choice("ranking").await?;

        gui.hover_option("More wins").await?;
        gui.expect_highlighted_option_stands_out().await?;
        gui.press(Key::Down).await?;
        gui.expect_highlighted_option_stands_out().await
    })
    .await;
}

/// A phase ranked by nothing is added, but the form says what that leads to first.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_ranking_of_nothing_is_warned_about() {
    run_in_new_phase(async |gui| {
        gui.click_labelled("Remove more points").await?;
        gui.click_labelled("Remove more Sonneborn-Berger").await?;

        gui.expect_warnings(&["Ranked by nothing, every entrant is tied in the standings."])
            .await?;
        gui.page.check_accessibility().await?;
        gui.add_phase().await?;
        // the metrics went with the criteria needing them
        gui.expect_phase(&["Round robin", "Winner only", "(none)", "(none)"])
            .await
    })
    .await;
}

/// Undoing the phase offers how the competition is played again, and redoing it brings the phase
/// back as it was saved, to edit.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn redoing_the_phase_brings_it_back_as_saved() {
    run_in_new_phase(async |gui| {
        gui.choose_format("Monster DYP").await?;
        gui.enter("format.rounds", "7").await?;
        gui.add_phase().await?;

        gui.click("Undo").await?;
        gui.expect_how_played(true).await?;
        gui.click("Redo").await?;

        gui.edit_phases().await?;
        gui.expect_entered("format.rounds", "7").await?;
        gui.expect_list("ranking", &["More points"]).await
    })
    .await;
}

/// Numbers are read by the form: with a comma before the decimals as well, and what is not read
/// as a number is named.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_number_is_read_with_a_comma_and_what_is_none_is_named() {
    run_in_new_phase(async |gui| {
        gui.enter("metrics[1].points_for_win", "2,5").await?;
        gui.expect_entered("metrics[1].points_for_win", "2.5")
            .await?;
        gui.expect_issues(&[]).await?;

        gui.enter("metrics[1].points_for_win", "abc").await?;

        gui.expect_issues(&["“abc” is no number."]).await?;
        gui.expect_entered("metrics[1].points_for_win", "abc").await
    })
    .await;
}

/// What the plugin chosen does shows while the pointer is on its choice rather than below it, and
/// what a number field takes, with what it is, behind its ⓘ.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn what_a_field_takes_shows_on_hover() {
    run_in_new_phase(async |gui| {
        gui.expect_chosen_description("format", None).await?;
        gui.hover_choice("format").await?;
        gui.expect_chosen_description("format", Some("Everyone plays everyone."))
            .await?;

        gui.hover_labelled("About points for a win").await?;
        gui.expect_toggletip(Some("A number from 0 to 1000."))
            .await?;
        gui.page.check_accessibility().await?;

        // on a phone, opening the list shows what the plugin chosen does
        gui.page.resize(390, 844).await?;
        gui.open_choice("format").await?;
        gui.expect_chosen_option_described().await
    })
    .await;
}

/// What differs from the defaults is marked by a dot, explained below the form and on the dot; a
/// criterion added marks only itself, not those after it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn what_differs_from_the_defaults_is_marked() {
    run_in_new_phase(async |gui| {
        gui.expect_marks(&[]).await?;

        gui.enter("metrics[1].points_for_win", "3").await?;
        gui.choose_plugin("ranking", "More wins").await?;
        gui.click_labelled("Move more wins up").await?;
        gui.click_labelled("Move more wins up").await?;

        gui.expect_marks(&["Changed: more wins", "Changed: points for a win"])
            .await?;
        gui.hover_labelled("Changed: more wins").await?;
        gui.expect_toggletip(Some("Added, not suggested.")).await?;
        gui.hover_labelled("Changed: points for a win").await?;
        gui.expect_toggletip(Some("Differs from the default: 1."))
            .await?;
        gui.page.check_accessibility().await
    })
    .await;
}

/// In German, a number is written with a comma before its decimals.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_number_is_shown_with_a_comma_in_german() {
    run_in_new_phase(async |gui| {
        gui.choose_language("Deutsch").await?;

        gui.enter("metrics[1].points_for_win", "2.5").await?;

        gui.expect_entered("metrics[1].points_for_win", "2,5").await
    })
    .await;
}

/// On a phone, what is said about a plugin shows across the screen right at its button, not at the
/// bottom far from it; opened by a click, it is gone once the focus moves on.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn what_is_said_on_a_phone_shows_at_its_button_until_the_focus_moves_on() {
    const POINTS: &str = "Scored for every win, every draw and every bye.";
    run_in_new_phase(async |gui| {
        gui.page.resize(390, 844).await?;
        gui.click_labelled("About points").await?;
        gui.expect_toggletip(Some(POINTS)).await?;

        gui.page
            .expect_script(
                r#"
                const button = [...document.querySelectorAll(".toggletip > button")].find(
                    (button) => button.getAttribute("aria-label").replace(/[\u2068\u2069]/g, "")
                        === "About points");
                const text = button.parentElement.querySelector(".toggletip-text");
                const [at, shown] = [button.getBoundingClientRect(), text.getBoundingClientRect()];
                const apart =
                    Math.min(Math.abs(shown.top - at.bottom), Math.abs(at.top - shown.bottom));
                return apart <= 1 ? null : `it shows ${apart}px from its button`;
                "#,
                Vec::new(),
                "the toggletip must show at its button",
            )
            .await?;
        // onto the button of what is said about the points for a win
        gui.press(Key::Tab).await?;
        gui.expect_toggletip(Some("A number from 0 to 1000.")).await
    })
    .await;
}

/// What is said about a list or a plugin in it shows while the pointer is on its button, and from a
/// click on it until the next; Escape hides it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn what_is_said_about_a_plugin_shows_on_hover_and_after_a_click() {
    const POINTS: &str = "Scored for every win, every draw and every bye.";
    run_in_new_phase(async |gui| {
        gui.expect_toggletip(None).await?;

        gui.hover_labelled("About order of the standings").await?;

        gui.expect_toggletip(Some(
            "Best first, every criterion only breaks the ties of the ones before it.",
        ))
        .await?;
        gui.press(Key::Escape).await?;
        gui.expect_toggletip(None).await?;
        // a criterion says when to rank by it, rather than what its metric is
        gui.hover_labelled("About more points").await?;
        gui.expect_toggletip(Some(
            "Usually the first criterion; the points set what each result is worth.",
        ))
        .await?;
        gui.hover_labelled("About format").await?;
        gui.expect_toggletip(Some(
            "How the matches are scheduled. Settings you have not changed follow it.",
        ))
        .await?;
        gui.click_labelled("About points").await?;
        gui.expect_toggletip(Some(POINTS)).await?;
        gui.page.check_accessibility().await?;
        gui.click_labelled("About points").await?;
        gui.expect_toggletip(None).await?;
        gui.click_labelled("About points").await?;
        gui.expect_toggletip(Some(POINTS)).await?;
        gui.press(Key::Escape).await?;
        gui.expect_toggletip(None).await
    })
    .await;
}

/// The options of a plugin show their labels only, and the description of the one under the
/// pointer below them.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_description_of_an_option_shows_while_the_pointer_is_on_it() {
    run_in_new_phase(async |gui| {
        gui.open_choice("ranking").await?;

        gui.hover_option("Fewer matches played").await?;

        gui.expect_option_description("The same result out of fewer matches ranks higher.")
            .await?;
        gui.page.check_accessibility().await?;
        gui.hover_option("Later first loss").await?;
        gui.expect_option_description("By the round of the first loss; never having lost is best.")
            .await?;
        gui.hover_option("More Buchholz").await?;
        gui.expect_option_description("A tie break favouring those who met stronger opponents.")
            .await
    })
    .await;
}

/// A touch screen shows the description of an option by a tap on its ⓘ, which does not choose it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_tap_on_the_info_of_an_option_shows_its_description_without_choosing_it() {
    run_in_new_phase(async |gui| {
        gui.open_choice("ranking").await?;

        gui.tap_option_info("Fewer matches played").await?;

        gui.expect_option_description_tapped_open(
            "The same result out of fewer matches ranks higher.",
        )
        .await?;
        gui.page.check_accessibility().await?;
        gui.expect_list("ranking", &["More points", "More Sonneborn-Berger"])
            .await?;
        gui.choose_option("Fewer matches played").await?;
        gui.expect_list(
            "ranking",
            &[
                "More points",
                "More Sonneborn-Berger",
                "Fewer matches played",
            ],
        )
        .await
    })
    .await;
}

/// The dialog cuts off what reaches out of it, so what is said about a field at its right and
/// bottom edges shows to the left of its button and above it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn what_is_said_about_a_field_at_the_right_of_the_dialog_shows_whole() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui).await?;
        gui.show_view("Settings").await?;
        gui.click("Edit phase").await?;

        gui.hover_labelled("About weight of an opponent played to a draw")
            .await?;

        gui.expect_toggletip(Some(
            "The points of that opponent are multiplied by this. A number from 0 to 1000.",
        ))
        .await
    })
    .await;
}

/// After the start, the phase is a view of its own, where it is edited in a dialog.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_phase_is_edited_after_the_start_in_a_dialog() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui).await?;
        gui.click_labelled("Alice wins").await?;
        gui.show_view("Settings").await?;
        gui.expect_view("Settings").await?;

        gui.click("Edit phase").await?;
        // at the first field, rather than on what is said about it, which would cover the format's
        gui.expect_focus_on_choice("format").await?;
        gui.click_labelled("Move more Sonneborn-Berger up").await?;
        gui.page.check_accessibility().await?;
        gui.click("Save changes").await?;

        gui.expect_no_dialog().await?;
        gui.expect_announcement("The phase is changed. The result reported stays.")
            .await?;
        gui.expect_phase(&[
            "Round robin",
            "Winner only",
            "More Sonneborn-Berger, more points",
            "Win-draw-loss record",
            "Points",
            "Sonneborn-Berger",
        ])
        .await?;
        gui.click("Undo").await?;
        gui.expect_phase(&[
            "Round robin",
            "Winner only",
            "More points, more Sonneborn-Berger",
            "Win-draw-loss record",
            "Points",
            "Sonneborn-Berger",
        ])
        .await?;
        gui.show_view("Rounds").await?;
        gui.expect_results(&["Alice won"]).await
    })
    .await;
}

/// The teams of a Monster DYP are pairs, so it never schedules the match of single entrants whose
/// result was reported. The refusal shows above the buttons, in sight.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn an_edit_a_result_does_not_fit_is_refused_in_the_dialog() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui).await?;
        gui.click_labelled("Alice wins").await?;
        gui.show_view("Settings").await?;
        gui.click("Edit phase").await?;

        gui.choose_format("Monster DYP").await?;
        gui.click("Save changes").await?;

        gui.expect_dialog_error(
            "Changed this way, the phase does not fit the result of its match 1; reopen that \
             match first.",
        )
        .await?;
        // next to the buttons, however far the form scrolls
        gui.page.expect_in_view("#edit-phase [role=alert]").await?;
        gui.click("Cancel").await?;
        gui.expect_no_dialog().await?;
        gui.expect_phase(&[
            "Round robin",
            "Winner only",
            "More points, more Sonneborn-Berger",
            "Win-draw-loss record",
            "Points",
            "Sonneborn-Berger",
        ])
        .await
    })
    .await;
}

/// A double elimination pairs its first round as a single one does, so the results of that stay
/// when it is changed to a double elimination.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_single_elimination_changed_to_a_double_one_keeps_its_first_results() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Single elimination").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_view("Bracket").await?;
        gui.win_in_bracket("1").await?;
        gui.win_in_bracket("2").await?;
        gui.expect_bracket_waiting(&[]).await?;
        gui.show_view("Settings").await?;
        gui.click("Edit phase").await?;

        // its ranking and scoring, as suggested, follow the new format
        gui.choose_format("Double elimination").await?;
        gui.click("Save changes").await?;

        gui.expect_no_dialog().await?;
        gui.expect_announcement("The phase is changed. The 2 results reported stay.")
            .await?;
        gui.expect_phase(&[
            "Double elimination",
            "Winner only",
            "Later elimination, fewer losses",
            "Round of elimination, win-draw-loss record",
        ])
        .await?;
        gui.show_view("Rounds").await?;
        gui.choose_round("Winners semifinals").await?;
        gui.expect_finished(&["1", "2"]).await
    })
    .await;
}

/// The round the operator chose stays shown while they edit the phase in its view, rather than
/// the first open round.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_round_chosen_stays_shown_after_the_phase_is_edited() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.add_phase().await?;
        gui.start().await?;
        gui.choose_round("Round 2 (2 open)").await?;
        gui.expect_matches(&["3", "4"]).await?;
        gui.show_view("Settings").await?;
        gui.click("Edit phase").await?;

        gui.click_labelled("Move more Sonneborn-Berger up").await?;
        gui.click("Save changes").await?;

        gui.expect_no_dialog().await?;
        gui.show_view("Rounds").await?;
        gui.expect_matches(&["3", "4"]).await
    })
    .await;
}
