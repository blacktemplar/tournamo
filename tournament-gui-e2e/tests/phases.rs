//! Competitions of several phases: adding, starting and following them, and the ranking.

use tournament_gui_e2e::{
    Gui, Key, run_in_new_competition,
    thirtyfour::{By, error::WebDriverResult},
};

/// Enters Alice, Bob, Carol and Dave, a round robin of them, and a final of its places 1–2.
async fn round_robin_and_final(gui: &Gui) -> WebDriverResult<()> {
    for name in ["Alice", "Bob", "Carol", "Dave"] {
        gui.add_entrant(name).await?;
    }
    gui.choose_format("Round robin").await?;
    gui.add_phase().await?;
    gui.open_new_phase("Final").await?;
    gui.choose_format("Single elimination").await?;
    gui.enter_place(0, "to", "2").await?;
    gui.add_phase().await?;
    gui.expect_announcement("The 2 phases are saved.").await
}

/// Draws every match of the round robin, so that everyone shares the first place.
async fn draw_round_robin(gui: &Gui) -> WebDriverResult<()> {
    for number in 1..=6 {
        gui.enter_result(&format!("{number} x")).await?;
    }
    gui.expect_announcement(
        "Match 6: Draw. Alice, Bob, Carol, Dave share first place in 1 · Round robin.",
    )
    .await
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_competition_of_two_phases_is_played_through() {
    run_in_new_competition(async |gui| {
        round_robin_and_final(&gui).await?;
        gui.start().await?;
        // the one phase started, in its cross table
        gui.expect_place("1 · Round robin").await?;
        gui.expect_view("Cross table").await?;
        gui.expect_phase_links(&["1 · Round robin", "Final", "Ranking"], "1 · Round robin")
            .await?;
        gui.go_to_phase("1 · Round robin").await?;
        // tied, yet the lot has set the first two apart
        gui.expect_cuts(&["Places 1–2 go on to Final"]).await?;

        draw_round_robin(&gui).await?;
        gui.click("Start Final").await?;
        gui.page
            .expect_texts(
                By::Css("[role=dialog] h2"),
                &["Start with a tie decided by lot?"],
            )
            .await?;
        gui.page.check_accessibility().await?;
        gui.click("Start anyway").await?;

        gui.expect_place("Final").await?;
        gui.expect_view("Bracket").await?;
        gui.expect_focus_on_content().await?;
        gui.enter_result("7 1").await?;
        gui.page
            .expect_texts(By::Css(".winners-banner h2"), &["Finished"])
            .await?;
        // the competition's winners, in its overview above its phases
        gui.go_to("Overview").await?;
        gui.page
            .expect_texts(By::Css(".winners-banner h2"), &["Finished"])
            .await?;
        assert!(gui.page.top_of(".winners-banner").await? < gui.page.top_of(".phase-list").await?);
        gui.go_to_phase("Ranking").await?;
        gui.expect_place("Ranking").await?;
        gui.page
            .expect_texts(By::Css(".winners-banner h2"), &["Finished"])
            .await?;
        gui.page
            .expect_texts(
                By::Css("#ranking-list tbody td:last-child"),
                &["Final", "Final", "1 · Round robin", "1 · Round robin"],
            )
            .await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_result_is_not_reopened_once_the_next_phase_started() {
    run_in_new_competition(async |gui| {
        round_robin_and_final(&gui).await?;
        gui.start().await?;
        draw_round_robin(&gui).await?;
        gui.click("Start Final").await?;
        gui.click("Start anyway").await?;
        gui.go_to_phase("1 · Round robin").await?;
        gui.show_view("Rounds").await?;

        gui.click_labelled("Reopen match 6").await?;

        gui.expect_error(
            "Final has started with the entrants of this phase; undo its start first.",
        )
        .await?;
        // the start of a phase is undone without a question, staying where the page is
        gui.click("Undo").await?;
        gui.expect_announcement("Undone: the start of Final.")
            .await?;
        gui.expect_place("1 · Round robin").await?;
        gui.click_labelled("Reopen match 6").await?;
        gui.expect_announcement("Match 6 is open again.").await
    })
    .await;
}

/// A result of a phase whose next phase has started and been played is refused as an edit, since
/// another entrant would have reached the final; corrected in place, it keeps the final as played.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_result_is_corrected_in_place_once_the_next_phase_started() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Round robin").await?;
        gui.add_phase().await?;
        gui.open_new_phase("Final").await?;
        gui.choose_format("Single elimination").await?;
        gui.enter_place(0, "to", "2").await?;
        gui.add_phase().await?;
        gui.start().await?;
        // Alice and Bob go on
        gui.win_playable_in_order(&["Alice", "Bob", "Carol"])
            .await?;
        gui.click("Start Final").await?;
        gui.win_playable_in_order(&["Alice", "Bob"]).await?;
        gui.go_to_phase("1 · Round robin").await?;
        gui.show_by_round().await?;

        gui.click_in_match_between("Bob", "Carol", "Edit result of match")
            .await?;
        gui.choose_result("Result: Match", "Carol wins").await?;
        gui.save_in_dialog().await?;
        gui.expect_dialog_error(
            "Changed this way, Final would start with other teams, matches or sides, but the \
             result of match 4 does not fit that; reopen that match first.",
        )
        .await?;
        gui.page.check_accessibility().await?;
        gui.keep_matches_in_dialog().await?;

        gui.expect_no_dialog().await?;
        gui.expect_standings(&["Alice", "Carol", "Bob"]).await?;
        gui.go_to_phase("Final").await?;
        gui.expect_standings(&["Alice", "Bob"]).await
    })
    .await;
}

/// Another ranking of the first phase would send others to the final, started but not played: asked
/// about, it starts again only once that is agreed to.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn an_edited_phase_asks_before_a_later_one_starts_again() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Round robin").await?;
        gui.add_phase().await?;
        gui.open_new_phase("Final").await?;
        gui.choose_format("Single elimination").await?;
        gui.enter_place(0, "to", "2").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.win_playable_in_order(&["Alice", "Bob", "Carol"])
            .await?;
        gui.click("Start Final").await?;
        gui.expect_pairings(&[("Alice", "Bob")]).await?;
        gui.go_to_phase("1 · Round robin").await?;
        gui.show_view("Settings").await?;
        gui.click("Edit phase").await?;
        // who lost most is first then
        gui.choose_level("Expert").await?;
        gui.enter("metrics[1].points_for_loss", "5").await?;
        gui.click("Save changes").await?;
        gui.expect_dialog_error(
            "Changed this way, Final would start with other teams, matches or sides.",
        )
        .await?;
        gui.page.check_accessibility().await?;
        gui.start_again_in_dialog().await?;

        gui.expect_no_dialog().await?;
        gui.show_floor().await?;
        gui.expect_pairings(&[("Bob", "Carol")]).await
    })
    .await;
}

/// The start waits while the form of the phases has changes, so that what was entered in it is not
/// lost, until they are saved or discarded.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_start_waits_for_a_new_phase_to_be_saved_or_discarded() {
    run_in_new_competition(async |gui| {
        round_robin_and_final(&gui).await?;
        gui.open_new_phase("Plate").await?;

        gui.expect_disabled("Start").await?;
        gui.expect_start_refusal(Some("Save the phases first."))
            .await?;
        gui.page.check_accessibility().await?;
        gui.start().await?;
        gui.expect_focus("Save").await?;
        gui.click("Cancel").await?;
        gui.expect_alert_dialog("Discard the changes?").await?;
        gui.click("Discard changes").await?;
        gui.expect_focus("Edit").await?;
        gui.expect_phase_list(&[
            ("1 · Round robin", "Everyone registered"),
            ("Final", "Places 1–2 of 1 · Round robin"),
        ])
        .await?;
        gui.expect_start_refusal(None).await?;
        gui.start().await?;
        gui.expect_place("1 · Round robin").await
    })
    .await;
}

/// Undoing the start of a phase is its own action, there after a reload too, when the session's
/// undo is gone.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_start_of_a_phase_is_undone_after_a_reload() {
    run_in_new_competition(async |gui| {
        round_robin_and_final(&gui).await?;
        gui.start().await?;
        draw_round_robin(&gui).await?;
        gui.click("Start Final").await?;
        gui.click("Start anyway").await?;
        gui.page.reload().await?;
        gui.expect_place("Final").await?;
        gui.go_to_phase("1 · Round robin").await?;
        gui.expect_place("1 · Round robin").await?;
        gui.show_view("Settings").await?;
        // the final took its entrants from the round robin
        gui.expect_disabled("Undo the start").await?;
        gui.go_to_phase("Final").await?;
        gui.expect_place("Final").await?;
        gui.show_view("Settings").await?;
        gui.page.check_accessibility().await?;

        gui.click_labelled("Undo the start: Final").await?;

        gui.expect_announcement("The start of Final is undone.")
            .await?;
        gui.expect_focus("Final").await?;
        // in the view seen last of it
        gui.go_to_phase("1 · Round robin").await?;
        gui.show_view("Rounds").await?;
        gui.click_labelled("Reopen match 6").await?;
        gui.expect_announcement("Match 6 is open again.").await
    })
    .await;
}

/// The first phase started with the competition, so undoing its start goes back to the setup,
/// which is asked about first.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn undoing_the_start_of_the_first_phase_goes_back_to_the_setup() {
    run_in_new_competition(async |gui| {
        round_robin_and_final(&gui).await?;
        gui.start().await?;
        gui.go_to_phase("1 · Round robin").await?;
        gui.show_view("Settings").await?;
        let phase = gui.page.fragment().await?;

        gui.click_labelled("Undo the start: 1 · Round robin")
            .await?;
        gui.page.check_accessibility().await?;
        gui.click_in_dialog("Undo the start").await?;

        gui.expect_announcement("The start is undone: the competition is back at its setup.")
            .await?;
        gui.expect_focus_on("#get-ready").await?;
        gui.expect_steps_done(&["Entrants", "How it is played"])
            .await?;
        gui.go_to_how_played().await?;
        gui.page
            .expect_texts(By::Css("#phases h3"), &["1 · Round robin", "Final"])
            .await?;

        // the address of a phase shows the setup of all of them
        gui.page.go_to_fragment(&phase).await?;
        gui.expect_place("How it is played").await?;
        gui.page
            .expect_texts(
                By::Css(".sidebar a[aria-current=page] > .nav-label"),
                &["How it is played"],
            )
            .await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_phase_is_removed_and_brought_back_by_undo() {
    run_in_new_competition(async |gui| {
        round_robin_and_final(&gui).await?;
        gui.edit_phases().await?;
        // the round robin is in use by the final
        gui.expect_disabled("Remove phase").await?;

        gui.click_labelled("Remove phase: Final").await?;
        gui.expect_focus("Add phase").await?;
        gui.save_phases().await?;

        gui.expect_announcement("The phase is saved.").await?;
        gui.click("Undo").await?;
        gui.expect_announcement("Undone: removing Final.").await?;
        gui.page
            .expect_texts(By::Css("#phases h3"), &["1 · Round robin", "Final"])
            .await
    })
    .await;
}

/// Removing every phase in the form offers the choice of how the competition is played again;
/// saved without choosing, there is none.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn removing_every_phase_offers_how_it_is_played() {
    run_in_new_competition(async |gui| {
        round_robin_and_final(&gui).await?;
        gui.edit_phases().await?;
        gui.expect_how_played(false).await?;
        gui.click_labelled("Remove phase: Final").await?;
        gui.click("Remove phase").await?;

        gui.expect_how_played(true).await?;
        gui.page.check_accessibility().await?;
        gui.save_phases().await?;
        gui.expect_announcement("The phases are removed.").await?;
        gui.expect_how_played(true).await?;
        gui.click("Undo").await?;
        gui.expect_how_played(false).await?;
        gui.page
            .expect_texts(By::Css("#phases h3"), &["1 · Round robin", "Final"])
            .await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_reload_stays_on_the_phase_shown() {
    run_in_new_competition(async |gui| {
        round_robin_and_final(&gui).await?;
        gui.start().await?;
        gui.go_to_phase("Final").await?;
        gui.expect_place("Final").await?;
        gui.page.check_accessibility().await?;

        gui.page.reload().await?;

        gui.expect_place("Final").await?;
        gui.expect_phase_links(&["1 · Round robin", "Final", "Ranking"], "Final")
            .await
    })
    .await;
}

/// A URL naming a view without the number of a phase, as older versions wrote it, is of the phase
/// shown first when it is opened: the page stays on that phase, and its tabs lead to it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_url_without_a_number_keeps_to_the_phase_shown() {
    run_in_new_competition(async |gui| {
        let key = gui.page.fragment().await?;
        let key = key.split('/').next().unwrap();
        round_robin_and_final(&gui).await?;
        gui.start().await?;
        gui.expect_place("1 · Round robin").await?;

        // at the rounds, so that entering the results follows no tab, whose URL has the number
        let rounds = format!("{key}/rounds");
        gui.page.open_at(&rounds).await?;
        // the final is what a URL without a number shows from then on
        draw_round_robin(&gui).await?;
        gui.expect_place("1 · Round robin").await?;
        assert_eq!(gui.page.fragment().await?, rounds);
        gui.click("Start Final").await?;
        gui.click("Start anyway").await?;
        gui.expect_place("Final").await?;

        gui.page.open_at(&format!("{key}/standings")).await?;
        gui.expect_place("Final").await?;
        gui.expect_view("Standings").await?;
        gui.show_view("Rounds").await?;
        gui.expect_view("Rounds").await?;
        gui.expect_place("Final").await?;
        assert_eq!(gui.page.fragment().await?, format!("{key}/2/rounds"));
        Ok(())
    })
    .await;
}

/// On a phone the tab of the phases leads straight to the only phase, in the view seen last.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_tab_of_the_phases_leads_to_the_only_phase_as_seen_last() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob"] {
            gui.add_entrant(name).await?;
        }
        gui.add_phase().await?;
        gui.start().await?;

        gui.expect_view("Cross table").await?;
        gui.show_view("Standings").await?;
        gui.expect_phase_links(&["1 · Round robin", "Ranking"], "1 · Round robin")
            .await?;
        gui.page.resize(390, 844).await?;
        gui.go_to("Overview").await?;
        gui.expect_place("Overview").await?;
        gui.go_to("Phases").await?;
        gui.expect_place("1 · Round robin").await?;
        gui.expect_view("Standings").await
    })
    .await;
}

/// A phase with no tie at its cut starts at once from its button.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_phase_without_a_tie_at_its_cut_starts_at_once() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Round robin").await?;
        gui.add_phase().await?;
        gui.open_new_phase("Final").await?;
        gui.choose_format("Single elimination").await?;
        gui.enter_place(0, "to", "4").await?;
        gui.add_phase().await?;
        gui.start().await?;
        draw_round_robin(&gui).await?;

        gui.click("Start Final").await?;

        gui.expect_place("Final").await?;
        gui.expect_focus_on_content().await
    })
    .await;
}

/// The dialog adding a phase after the start asks before discarding a form with changes made.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_dialog_adding_a_phase_asks_before_discarding_changes() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob"] {
            gui.add_entrant(name).await?;
        }
        gui.add_phase().await?;
        gui.start().await?;
        gui.open_new_phase("Final").await?;

        gui.press(Key::Escape).await?;
        gui.expect_alert_dialog("Discard the changes?").await?;
        gui.click("Discard changes").await?;

        gui.expect_no_dialog().await
    })
    .await;
}
