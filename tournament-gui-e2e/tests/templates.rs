//! Templates: the phases of a whole competition set up at once, while it has none, then refined
//! as any phase.

use tournament_gui_e2e::{
    Gui, run_in_competition_to_set_up,
    thirtyfour::{By, error::WebDriverResult},
};

/// Enters six entrants, chooses groups and a knockout, and adds its phases as it sets them up.
async fn groups_and_knockout(gui: &Gui) -> WebDriverResult<()> {
    gui.paste_entrant_names("Alice\nBob\nCarol\nDave\nEve\nFrank")
        .await?;
    gui.choose_how_played("Groups and knockout").await?;
    gui.expect_basic_phases(&["Group phase", "Knockout"])
        .await?;
    gui.page.check_accessibility().await?;
    gui.click("Add phases").await?;
    gui.expect_announcement("2 phases are added.").await?;
    gui.expect_how_played(false).await?;
    gui.expect_basic_phases(&["Group phase", "Knockout"]).await
}

/// The phases are headed as such before there is any, and those of a template as the template's,
/// in German as well.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_phases_are_headed_before_they_are_added() {
    run_in_competition_to_set_up(async |gui| {
        gui.go_to_how_played().await?;
        gui.page.expect_text(By::Id("phase"), "Phases").await?;

        gui.choose_language("Deutsch").await?;
        gui.page.expect_text(By::Id("phase"), "Phasen").await?;
        gui.choose_how_played("Gruppen und K.-o.-Phase").await?;
        gui.page
            .expect_text(By::Id("template-phases"), "Phasen dieser Vorlage")
            .await
    })
    .await;
}

/// The templates are offered in the order of their labels in the language shown, own phases last.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_templates_are_offered_in_the_order_of_their_labels() {
    run_in_competition_to_set_up(async |gui| {
        gui.go_to_how_played().await?;
        gui.choose_language("Deutsch").await?;
        gui.expect_ways_to_play(&[
            "Doppel-K.-o.-System",
            "Gruppen und K.-o.-Phase",
            "Jeder gegen jeden",
            "K.-o.-System",
            "Monster-DYP",
            "Runden und K.-o.-Phase",
            "Schweizer System",
            "Zufällige Runden",
            "Eigene Phasen, eine nach der anderen (für Fortgeschrittene)",
        ])
        .await
    })
    .await;
}

/// The phases of a template are changed before they are added, as the form of a phase is: in the
/// basic view, and above it each in its whole form; what is added is what was changed.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_phases_of_a_template_are_changed_before_they_are_added() {
    run_in_competition_to_set_up(async |gui| {
        gui.paste_entrant_names("Alice\nBob\nCarol\nDave\nEve\nFrank")
            .await?;
        gui.choose_how_played("Groups and knockout").await?;
        gui.enter_in_phase("Group phase", "divisions", "3").await?;
        gui.enter_last_place_in_phase("Knockout", "6").await?;

        gui.choose_level("Advanced").await?;
        gui.expect_template_phases(&["Group phase", "Knockout"])
            .await?;
        gui.toggle("Match for third place").await?;
        gui.page.check_accessibility().await?;

        gui.click("Add phases").await?;
        gui.expect_announcement("2 phases are added.").await?;
        gui.expect_phase_list(&[
            ("Group phase", "Everyone registered"),
            ("Knockout", "Places 1–6 of Group phase"),
        ])
        .await
    })
    .await;
}

/// Entrants entered once a template is chosen, and drawn pairs, move its groups and how many go on,
/// on coming back to it as well as while it is shown.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_groups_of_a_template_follow_the_entrants() {
    run_in_competition_to_set_up(async |gui| {
        let expect = async |groups, best| {
            gui.expect_in_phase("Group phase", "divisions", groups)
                .await?;
            gui.expect_last_place_in_phase("Knockout", best).await
        };
        gui.choose_how_played("Groups and knockout").await?;
        expect("2", "4").await?;

        let names: Vec<_> = (1..=16).map(|number| format!("Player {number}")).collect();
        gui.paste_entrant_names(&names.join("\n")).await?;
        gui.go_to_how_played().await?;
        expect("4", "8").await?;
        gui.expect_marks(&[]).await?;

        gui.click("Undo").await?;
        expect("2", "4").await?;
        gui.click("Redo").await?;
        expect("4", "8").await?;

        const DYP: &str = "Draw your partner (DYP): the entrants play in pairs drawn by lot";
        gui.toggle(DYP).await?;
        expect("2", "4").await?;
        gui.toggle(DYP).await?;
        expect("4", "8").await?;

        gui.click("Add phases").await?;
        gui.expect_announcement("2 phases are added.").await?;
        expect("4", "8").await?;
        gui.expect_marks(&[]).await
    })
    .await;
}

/// Each phase of a template says how many rounds and matches it takes before it is added, at every
/// level, and in the basic view once added; a change of the groups changes, and has a screen
/// reader say, the line of the group phase alone.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_phases_of_a_template_say_how_long_they_take() {
    run_in_competition_to_set_up(async |gui| {
        let names: Vec<_> = (1..=16).map(|number| format!("Player {number}")).collect();
        gui.paste_entrant_names(&names.join("\n")).await?;
        gui.choose_how_played("Groups and knockout").await?;
        let knockout = "With 8 entrants, the phase takes 3 rounds and 8 matches.";
        gui.expect_phase_scales(&[
            "With 16 entrants, the phase takes 3 rounds and 24 matches.",
            knockout,
        ])
        .await?;

        gui.watch_phase_scales().await?;
        gui.enter_in_phase("Group phase", "divisions", "2").await?;
        let groups = "With 16 entrants, the phase takes 7 rounds and 56 matches.";
        gui.expect_phase_scales(&[groups, knockout]).await?;
        gui.expect_changed_phase_scales(&[0]).await?;
        gui.enter_in_phase("Group phase", "divisions", "20").await?;
        gui.expect_phase_scales(&[
            "20 groups need at least 40 entrants; 16 entrants make at most 8 groups.",
            knockout,
        ])
        .await?;
        gui.page.check_accessibility().await?;
        gui.enter_in_phase("Group phase", "divisions", "2").await?;
        gui.expect_phase_scales(&[groups, knockout]).await?;

        gui.choose_level("Advanced").await?;
        gui.expect_phase_scales(&[groups, knockout]).await?;
        gui.choose_level("Basic").await?;
        gui.click("Add phases").await?;
        gui.expect_announcement("2 phases are added.").await?;
        gui.expect_phase_scales(&[groups, knockout]).await?;
        gui.enter_in_phase("Group phase", "divisions", "4").await?;
        gui.expect_phase_scales(&[
            "With 16 entrants, the phase takes 3 rounds and 24 matches.",
            knockout,
        ])
        .await
    })
    .await;
}

/// A new format of a phase of a template moves what followed it; the basic view says only that
/// the advanced settings did, and shows them on request.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn what_follows_a_new_format_is_said() {
    run_in_competition_to_set_up(async |gui| {
        gui.paste_entrant_names("Alice\nBob\nCarol\nDave").await?;
        gui.choose_how_played("Groups and knockout").await?;

        gui.choose_in_phase("Knockout", "format", "Double elimination")
            .await?;
        let said = "The advanced settings were adjusted to the format double elimination.";
        gui.expect_followed(&[said]).await?;
        gui.expect_announcement(said).await?;
        gui.page.check_accessibility().await?;

        gui.click("Show the advanced settings").await?;
        gui.expect_template_phases(&["Group phase", "Knockout"])
            .await?;
        gui.expect_marks(&["Changed: format"]).await?;

        gui.expect_chosen_in_phase("Knockout", "format", "Double elimination")
            .await
    })
    .await;
}

/// Drawn pairs that a format chosen after them does not take are taken back where they were chosen;
/// the focus goes on to the match format as the checkbox goes.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn drawn_pairs_that_do_not_fit_a_new_format_are_taken_back() {
    const DYP: &str = "Draw your partner (DYP): the entrants play in pairs drawn by lot";
    run_in_competition_to_set_up(async |gui| {
        gui.paste_entrant_names("Alice\nBob\nCarol\nDave").await?;
        gui.choose_how_played("Groups and knockout").await?;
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
        gui.expect_focus_on_choice("match_format").await
    })
    .await;
}

/// What is changed from a template is marked wherever it is changed, before and after the phases
/// are added: the settings of the whole competition, a format the template leaves as offered, the
/// places taken, the name.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn what_differs_from_the_template_is_marked() {
    const DYP: &str = "Draw your partner (DYP): the entrants play in pairs drawn by lot";
    run_in_competition_to_set_up(async |gui| {
        gui.paste_entrant_names("Alice\nBob\nCarol\nDave\nEve\nFrank\nGrace\nHeidi")
            .await?;
        gui.choose_how_played("Groups and knockout").await?;
        gui.expect_marks(&[]).await?;

        gui.choose_plugin("match_format", "Best of games").await?;
        gui.toggle(DYP).await?;
        gui.choose_in_phase("Group phase", "format", "Double elimination")
            .await?;
        gui.enter_last_place_in_phase("Knockout", "2").await?;
        let basic = [
            "Changed: match format",
            &format!("Changed: {DYP}"),
            "Changed: format",
            "Changed: the best of Group phase",
        ];
        gui.expect_marks(&basic).await?;
        for (mark, says) in [
            (
                "Changed: match format",
                "Differs from the template: winner only.",
            ),
            (basic[1], "Differs from the template: off."),
            ("Changed: format", "Differs from the template: round robin."),
            (
                "Changed: the best of Group phase",
                "Differs from the template: places 1–4 of Group phase.",
            ),
        ] {
            gui.hover_labelled(mark).await?;
            gui.expect_toggletip(Some(says)).await?;
        }
        gui.page.check_accessibility().await?;

        gui.choose_level("Advanced").await?;
        gui.expect_template_phases(&["Group phase", "Knockout"])
            .await?;
        gui.rename_in_phase("Knockout", "Finals").await?;
        gui.expect_template_phases(&["Group phase", "Finals"])
            .await?;
        gui.click_labelled("Changed: Name").await?;
        gui.expect_toggletip(Some("Differs from the template: “Knockout”."))
            .await?;

        gui.choose_level("Basic").await?;
        gui.click("Add phases").await?;
        gui.expect_announcement("2 phases are added.").await?;
        gui.expect_marks(&basic).await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_template_sets_up_phases_edited_and_played_as_any() {
    run_in_competition_to_set_up(async |gui| {
        groups_and_knockout(&gui).await?;

        gui.enter_in_phase("Group phase", "divisions", "3").await?;
        gui.choose_level("Advanced").await?;
        gui.expect_phase_list(&[
            ("Group phase", "Everyone registered"),
            ("Knockout", "Places 1–4 of Group phase"),
        ])
        .await?;
        gui.click_labelled("Edit phase: Knockout").await?;
        gui.toggle("Match for third place").await?;
        gui.click("Save changes").await?;
        gui.expect_announcement("The phase is changed.").await?;

        gui.start().await?;
        // three groups of two
        for number in 1..=3 {
            gui.enter_result(&format!("{number} 1")).await?;
        }
        gui.click("Start Knockout").await?;
        // the best 4 in total of three groups: the firsts and one of the three seconds, tied, by
        // lot
        gui.click("Start anyway").await?;
        gui.expect_place("Knockout").await?;
        gui.expect_view("Bracket").await?;
        // a bracket of four, without a match for third place
        for number in 4..=6 {
            gui.enter_result(&format!("{number} 1")).await?;
        }
        gui.go_to_phase("Ranking").await?;
        gui.expect_place("Ranking").await
    })
    .await;
}

/// Adding the phases of a template is one action: one undo takes all of them back and offers the
/// templates again, one redo adds them again.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_phases_of_a_template_are_undone_and_redone_as_a_whole() {
    run_in_competition_to_set_up(async |gui| {
        groups_and_knockout(&gui).await?;

        gui.click("Undo").await?;
        gui.expect_announcement("Undone: adding 2 phases.").await?;
        gui.expect_how_played(true).await?;
        gui.click("Redo").await?;
        gui.expect_announcement("Redone: adding 2 phases.").await?;
        gui.expect_basic_phases(&["Group phase", "Knockout"])
            .await?;

        // a competition set up by a template opens at the basic settings, whatever was chosen
        gui.choose_level("Expert").await?;
        gui.page.reload().await?;
        gui.expect_basic_phases(&["Group phase", "Knockout"]).await
    })
    .await;
}

/// The setup says which template the phases came from; a setting the basic view hides that is
/// changed from the template, and a phase removed from it, are said.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn what_differs_from_the_template_is_said() {
    run_in_competition_to_set_up(async |gui| {
        groups_and_knockout(&gui).await?;
        gui.expect_based_on(&["Based on the template “Groups and knockout”."])
            .await?;
        gui.expect_basic_hidden_settings(&[]).await?;

        gui.choose_level("Expert").await?;
        gui.click_labelled("Edit phase: Knockout").await?;
        gui.choose_plugin("seeding", "At random").await?;
        gui.click("Save changes").await?;
        gui.expect_announcement("The phase is changed.").await?;
        gui.choose_level("Basic").await?;
        gui.expect_basic_hidden_settings(&[
            "One setting differs from the template, see the expert settings.",
        ])
        .await?;
        gui.page.check_accessibility().await?;

        gui.choose_level("Advanced").await?;
        gui.click_labelled("Remove phase: Knockout").await?;
        gui.expect_based_on(&[
            "Based on the template “Groups and knockout”.",
            "Removed from the template: Knockout.",
        ])
        .await
    })
    .await;
}
