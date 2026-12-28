//! The basic view of the form of the phases before the start, which a template opens: each phase
//! with only what anyone setting up a competition decides, and the settings of the whole
//! competition.

use tournament_gui_e2e::{
    Gui, run_in_new_competition,
    thirtyfour::{By, error::WebDriverResult},
};

/// Enters six entrants and chooses the template `template`, whose phases are not saved yet.
async fn choose(gui: &Gui, template: &str) -> WebDriverResult<()> {
    gui.paste_entrant_names("Alice\nBob\nCarol\nDave\nEve\nFrank")
        .await?;
    gui.choose_how_played(template).await
}

/// Saves the two phases of the template chosen.
async fn save(gui: &Gui) -> WebDriverResult<()> {
    gui.save_phases().await?;
    gui.expect_announcement("The 2 phases are saved.").await
}

/// The groups and how many go on are changed once they are saved, in the form of all phases again,
/// and saved together as one action.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_phases_of_a_template_are_refined_in_the_basic_view() {
    run_in_new_competition(async |gui| {
        choose(&gui, "Groups and knockout").await?;
        save(&gui).await?;
        gui.edit_phases().await?;
        gui.expect_basic_phases(&["Group phase", "Knockout"])
            .await?;
        gui.page.check_accessibility().await?;

        gui.enter_in_phase("Group phase", "divisions", "3").await?;
        gui.enter_last_place_in_phase("Knockout", "6").await?;
        save(&gui).await?;
        gui.expect_phase_list(&[
            ("Group phase", "Everyone registered"),
            ("Knockout", "Places 1–6 of Group phase"),
        ])
        .await?;
        gui.expect_phase(&["Winner only", "Round robin", "3", "Single elimination"])
            .await?;

        gui.click("Undo").await?;
        gui.expect_announcement("Undone: changing the phases.")
            .await?;
        gui.expect_phase_list(&[
            ("Group phase", "Everyone registered"),
            ("Knockout", "Places 1–4 of Group phase"),
        ])
        .await?;
        gui.expect_phase(&["Winner only", "Round robin", "2", "Single elimination"])
            .await
    })
    .await;
}

/// A place that is no number is marked as invalid and described by why, and saving leads to it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_place_not_taken_is_described_by_why() {
    run_in_new_competition(async |gui| {
        choose(&gui, "Groups and knockout").await?;
        gui.enter_last_place_in_phase("Knockout", "six").await?;
        gui.expect_invalid_place("Enter a place: a whole number from 1.")
            .await?;
        gui.page.check_accessibility().await?;
        gui.save_phases().await?;
        gui.expect_focus_on_invalid_place().await?;

        gui.enter_last_place_in_phase("Knockout", "4").await?;
        save(&gui).await
    })
    .await;
}

/// A number of the match format of all phases that is not taken keeps them from being saved, which
/// leads to it, and stays shown whatever the level.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_number_of_the_match_format_not_taken_is_corrected_first() {
    run_in_new_competition(async |gui| {
        choose(&gui, "Groups and knockout").await?;
        gui.choose_plugin("match_format", "Best of games").await?;
        gui.enter("match_format.games", "abc").await?;
        gui.expect_issues(&["“abc” is no number."]).await?;
        gui.save_phases().await?;
        gui.expect_focus_on_invalid("match_format.games").await?;
        gui.page.check_accessibility().await?;

        gui.choose_level("Advanced").await?;
        gui.expect_issues(&["“abc” is no number."]).await?;
        gui.choose_level("Basic").await?;
        gui.expect_entered("match_format.games", "abc").await?;
        gui.enter("match_format.games", "5").await?;
        gui.expect_issues(&[]).await?;
        save(&gui).await?;
        gui.expect_phase(&["Best of games", "Round robin", "2", "Single elimination"])
            .await
    })
    .await;
}

/// Some places chosen for the first phase of a template at the advanced settings show in the basic
/// view on coming back to it, with what is wrong with them.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn places_chosen_at_advanced_show_on_coming_back_to_basic() {
    run_in_new_competition(async |gui| {
        gui.choose_how_played("Groups and knockout").await?;
        gui.choose_level("Advanced").await?;
        gui.click("Only some places").await?;
        gui.enter_place_in_phase("Group phase", "to", "six").await?;

        gui.choose_level("Basic").await?;
        gui.expect_invalid_place("Enter a place: a whole number from 1.")
            .await?;
        gui.enter_last_place_in_phase("Group phase", "6").await?;
        gui.save_phases().await?;
        gui.expect_announcement("The 2 phases are saved.").await
    })
    .await;
}

/// What is wrong with a setting the basic view hides is told once, below the phases, without
/// naming it; saving the phases leads to that, and its link to the setting.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn errors_in_hidden_settings_are_linked_to() {
    run_in_new_competition(async |gui| {
        gui.choose_how_played("Groups and knockout").await?;
        gui.expect_hidden_issues(&[]).await?;
        gui.choose_level("Advanced").await?;
        gui.enter_place_in_phase("Knockout", "from", "x").await?;
        gui.expect_hidden_issues(&[]).await?;

        gui.choose_level("Basic").await?;
        gui.expect_hidden_issues(&["There are errors in the advanced settings."])
            .await?;
        gui.save_phases().await?;
        gui.expect_focus("There are errors in the advanced settings.")
            .await?;
        gui.page.check_accessibility().await?;

        gui.click("There are errors in the advanced settings.")
            .await?;
        gui.expect_focus_value("x").await?;
        gui.enter_place_in_phase("Knockout", "from", "1").await?;
        gui.save_phases().await?;
        gui.expect_announcement("The 2 phases are saved.").await
    })
    .await;
}

/// A Monster DYP after a phase of drawn pairs says both ways to resolve that, without the link to
/// the advanced settings.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_monster_dyp_after_drawn_pairs_says_what_to_do() {
    const DYP: &str = "Draw your partner (DYP): the entrants play in pairs drawn by lot";
    run_in_new_competition(async |gui| {
        choose(&gui, "Groups and knockout").await?;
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

/// A Monster DYP chosen while pairs are drawn says to take them back, which keeps it, moving the
/// focus on as the checkbox goes.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_monster_dyp_chosen_stays_once_the_drawn_pairs_are_taken_back() {
    const DYP: &str = "Draw your partner (DYP): the entrants play in pairs drawn by lot";
    run_in_new_competition(async |gui| {
        choose(&gui, "Groups and knockout").await?;
        gui.toggle(DYP).await?;
        gui.choose_in_phase("Group phase", "format", "Monster DYP")
            .await?;
        gui.expect_issues(&[
            "Monster DYP draws partners itself, so untick “Draw your partner (DYP)” above.",
        ])
        .await?;
        gui.expect_hidden_issues(&[]).await?;
        gui.expect_ticked(DYP, true).await?;
        gui.page.check_accessibility().await?;

        gui.toggle(DYP).await?;
        gui.expect_issues(&[]).await?;
        gui.expect_focus_on_choice("match_format").await?;
        gui.expect_chosen_in_phase("Group phase", "format", "Monster DYP")
            .await?;
        gui.page.check_accessibility().await?;

        save(&gui).await?;
        gui.edit_phases().await?;
        gui.expect_chosen_in_phase("Group phase", "format", "Monster DYP")
            .await
    })
    .await;
}

/// The match format and drawn pairs are set for the whole competition, and once saved show in the
/// summary once above the phases, as in the form, or in each phase above the basic level. Phases
/// that differ in them say so there.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_settings_of_the_whole_competition_are_set_once() {
    const DYP: &str = "Draw your partner (DYP): the entrants play in pairs drawn by lot";
    run_in_new_competition(async |gui| {
        choose(&gui, "Groups and knockout").await?;
        gui.choose_plugin("match_format", "Score").await?;
        gui.expect_field_shown("Winning score", true).await?;
        gui.toggle(DYP).await?;
        gui.page.check_accessibility().await?;
        save(&gui).await?;

        let basic = ["Score", DYP, "Round robin", "2", "Single elimination"];
        gui.expect_phase(&basic).await?;
        gui.page.check_accessibility().await?;
        gui.choose_level("Advanced").await?;
        gui.page
            .expect_texts(By::Css(".competition-settings"), &[])
            .await?;
        gui.choose_level("Basic").await?;
        gui.expect_phase(&basic).await?;

        gui.edit_phases().await?;
        gui.expect_ticked(DYP, true).await?;
        gui.expect_chosen("match_format", "Score").await?;
        gui.choose_level("Advanced").await?;
        gui.choose_in_phase("Knockout", "match_format", "Winner only")
            .await?;
        gui.choose_level("Basic").await?;
        save(&gui).await?;
        gui.expect_phase(&[
            "mixed match formats, see the advanced settings",
            DYP,
            "Round robin",
            "2",
            "Single elimination",
        ])
        .await?;
        gui.page.check_accessibility().await
    })
    .await;
}
