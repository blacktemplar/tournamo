//! The basic view of the phases before the start, which a template opens: each phase with only
//! what anyone setting up a competition decides, and the settings of the whole competition, each
//! change made at once.

use tournament_gui_e2e::{Gui, run_in_competition_to_set_up, thirtyfour::error::WebDriverResult};

/// Enters six entrants and sets them up by the template `template`.
async fn set_up(gui: &Gui, template: &str) -> WebDriverResult<()> {
    gui.paste_entrant_names("Alice\nBob\nCarol\nDave\nEve\nFrank")
        .await?;
    gui.choose_how_played(template).await?;
    gui.click("Add phases").await?;
    gui.expect_announcement("2 phases are added.").await
}

/// The groups and how many go on are changed in place, each change one action.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_phases_of_a_template_are_refined_in_the_basic_view() {
    run_in_competition_to_set_up(async |gui| {
        set_up(&gui, "Groups and knockout").await?;
        gui.expect_basic_phases(&["Group phase", "Knockout"])
            .await?;
        gui.page.check_accessibility().await?;

        gui.enter_in_phase("Group phase", "divisions", "3").await?;
        gui.enter_last_place_in_phase("Knockout", "6").await?;
        gui.click("Undo").await?;
        gui.expect_announcement("Undone: editing Knockout.").await?;

        gui.choose_level("Advanced").await?;
        gui.expect_phase_list(&[
            ("Group phase", "Everyone registered"),
            ("Knockout", "Places 1–4 of Group phase"),
        ])
        .await?;
        gui.choose_level("Basic").await?;
        gui.enter_last_place_in_phase("Knockout", "6").await?;
        gui.choose_level("Advanced").await?;
        gui.expect_phase_list(&[
            ("Group phase", "Everyone registered"),
            ("Knockout", "Places 1–6 of Group phase"),
        ])
        .await
    })
    .await;
}

/// A place that is no number is marked as invalid and described by why, in the setup of a template,
/// where adding the phases leads to it, and once they are added.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_place_not_taken_is_described_by_why() {
    const WHY: &str = "Enter a place: a whole number from 1.";
    run_in_competition_to_set_up(async |gui| {
        gui.choose_how_played("Groups and knockout").await?;
        gui.enter_last_place_in_phase("Knockout", "six").await?;
        gui.expect_invalid_place(WHY).await?;
        gui.page.check_accessibility().await?;
        gui.click("Add phases").await?;
        gui.expect_focus_on_invalid_place().await?;

        gui.enter_last_place_in_phase("Knockout", "4").await?;
        gui.click("Add phases").await?;
        gui.expect_announcement("2 phases are added.").await?;
        gui.enter_last_place_in_phase("Knockout", "six").await?;
        gui.expect_invalid_place(WHY).await
    })
    .await;
}

/// Some places chosen for the first phase of a template at the advanced settings show in the basic
/// view on coming back to it, with what is wrong with them.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn places_chosen_at_advanced_show_on_coming_back_to_basic() {
    run_in_competition_to_set_up(async |gui| {
        gui.choose_how_played("Groups and knockout").await?;
        gui.choose_level("Advanced").await?;
        gui.click("Only some places").await?;
        gui.enter_place_in_phase("Group phase", "to", "six").await?;

        gui.choose_level("Basic").await?;
        gui.expect_invalid_place("Enter a place: a whole number from 1.")
            .await?;
        gui.enter_last_place_in_phase("Group phase", "6").await?;
        gui.click("Add phases").await?;
        gui.expect_announcement("2 phases are added.").await
    })
    .await;
}

/// What is wrong with a setting the basic view hides is told once, below the phases, without
/// naming it; adding the phases leads to that, and its link to the setting.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn errors_in_hidden_settings_are_linked_to() {
    run_in_competition_to_set_up(async |gui| {
        gui.choose_how_played("Groups and knockout").await?;
        gui.expect_hidden_issues(&[]).await?;
        gui.choose_level("Advanced").await?;
        gui.enter_place_in_phase("Knockout", "from", "x").await?;
        gui.expect_hidden_issues(&[]).await?;

        gui.choose_level("Basic").await?;
        gui.expect_hidden_issues(&["There are errors in the advanced settings."])
            .await?;
        gui.click("Add phases").await?;
        gui.expect_focus("There are errors in the advanced settings.")
            .await?;
        gui.page.check_accessibility().await?;

        gui.click("There are errors in the advanced settings.")
            .await?;
        gui.expect_focus_value("x").await?;
        gui.enter_place_in_phase("Knockout", "from", "1").await?;
        gui.click("Add phases").await?;
        gui.expect_announcement("2 phases are added.").await
    })
    .await;
}

/// A change of an added phase that does not fit is not made, so the link to what is wrong opens
/// the dialog of the phase with it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_change_that_does_not_fit_is_corrected_in_the_dialog_the_link_opens() {
    run_in_competition_to_set_up(async |gui| {
        set_up(&gui, "Groups and knockout").await?;
        gui.choose_level("Advanced").await?;
        gui.click_labelled("Edit phase: Group phase").await?;
        gui.choose_plugin("teams", "Best with worst").await?;
        gui.click("Save changes").await?;

        gui.choose_level("Basic").await?;
        gui.choose_in_phase("Group phase", "format", "Monster DYP")
            .await?;
        gui.expect_hidden_issues(&["There are errors in the advanced settings."])
            .await?;

        gui.click("There are errors in the advanced settings.")
            .await?;
        gui.expect_chosen("format", "Monster DYP").await?;
        gui.expect_chosen("teams", "Best with worst").await?;
        gui.expect_focus_on("#edit-phase .issues").await?;
        gui.choose_plugin("teams", "Unchanged").await?;
        gui.expect_issues(&[]).await
    })
    .await;
}

/// A Monster DYP after a phase of drawn pairs says both ways to resolve that, without the link to
/// the advanced settings.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_monster_dyp_after_drawn_pairs_says_what_to_do() {
    const DYP: &str = "Draw your partner (DYP): the entrants play in pairs drawn by lot";
    run_in_competition_to_set_up(async |gui| {
        set_up(&gui, "Groups and knockout").await?;
        gui.toggle(DYP).await?;
        gui.choose_in_phase("Knockout", "format", "Monster DYP")
            .await?;
        gui.expect_issues(&[
            "Monster DYP draws partners itself: untick “Draw your partner (DYP)” for all phases, \
             or split the pairs for this phase in the advanced settings.",
        ])
        .await?;
        gui.expect_hidden_issues(&[]).await?;
        gui.page.check_accessibility().await?;

        gui.toggle(DYP).await?;
        gui.expect_issues(&[]).await?;
        gui.expect_chosen_in_phase("Knockout", "format", "Monster DYP")
            .await
    })
    .await;
}

/// A Monster DYP chosen while pairs are drawn says to take them back, which keeps it and makes it,
/// moving the focus on as the checkbox goes.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_monster_dyp_chosen_is_made_once_the_drawn_pairs_are_taken_back() {
    const DYP: &str = "Draw your partner (DYP): the entrants play in pairs drawn by lot";
    run_in_competition_to_set_up(async |gui| {
        set_up(&gui, "Groups and knockout").await?;
        gui.toggle(DYP).await?;
        gui.choose_in_phase("Group phase", "format", "Monster DYP")
            .await?;
        gui.expect_issues(&[
            "Monster DYP draws partners itself, so untick “Draw your partner (DYP)” above.",
        ])
        .await?;
        gui.expect_hidden_issues(&[]).await?;

        gui.toggle(DYP).await?;
        gui.expect_issues(&[]).await?;
        gui.expect_focus_on_choice("match_format").await?;
        gui.expect_chosen_in_phase("Group phase", "format", "Monster DYP")
            .await?;
        gui.page.check_accessibility().await?;

        // as saved
        gui.page.reload().await?;
        gui.expect_chosen_in_phase("Group phase", "format", "Monster DYP")
            .await
    })
    .await;
}

/// The match format is set on every phase at once, which one undo takes back.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_match_format_is_set_for_the_whole_competition() {
    run_in_competition_to_set_up(async |gui| {
        set_up(&gui, "Groups and knockout").await?;

        gui.choose_plugin("match_format", "Score").await?;
        gui.expect_field_shown("Winning score", true).await?;
        gui.page.check_accessibility().await?;

        gui.click("Undo").await?;
        gui.expect_announcement("Undone: editing 2 phases.").await
    })
    .await;
}

/// Drawn pairs are a checkbox, for the phases taking the registration.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_competition_is_played_by_drawn_pairs_by_a_checkbox() {
    run_in_competition_to_set_up(async |gui| {
        set_up(&gui, "Groups and knockout").await?;

        gui.toggle("Draw your partner (DYP): the entrants play in pairs drawn by lot")
            .await?;
        gui.choose_level("Advanced").await?;

        gui.click_labelled("Edit phase: Group phase").await?;
        gui.expect_field_shown("Teams", true).await?;
        gui.expect_chosen("teams", "Drawn pairs").await
    })
    .await;
}
