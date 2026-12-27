use tournament_gui_e2e::{Key, OWN_PHASES, run_in_new_competition, thirtyfour::By};

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn entrants_are_listed_in_the_order_they_were_added() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;
        gui.add_entrant("Bob").await?;

        gui.expect_entrants(&["Alice", "Bob"]).await
    })
    .await;
}

/// The keyboard skips the bars at the top, and the list of entrants, by buttons shown only while
/// they have the focus: the first stop of the page, and the one before the list.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_keyboard_skips_the_bars_and_the_list_of_entrants() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;
        gui.add_entrant("Bob").await?;
        gui.page.reload().await?;

        gui.press(Key::Tab).await?;
        gui.expect_focus("Skip to content").await?;
        gui.page.expect_in_view(":focus").await?;
        gui.press(Key::Enter).await?;
        gui.expect_focus_on("main").await?;
        gui.tab_to("Skip to the new entrant").await?;
        gui.page.expect_in_view(":focus").await?;
        gui.page.check_accessibility().await?;
        gui.press(Key::Enter).await?;
        gui.expect_focus_on_entrant_name().await
    })
    .await;
}

/// Once the competition has started, its entrants are fixed, but a name is still corrected on
/// their page, which offers no removal; the matches show the new name.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_name_is_corrected_after_the_start() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bbo"] {
            gui.add_entrant(name).await?;
        }
        gui.add_phase().await?;
        gui.start().await?;

        gui.go_to("Entrants").await?;
        gui.expect_entrants(&["Alice", "Bbo"]).await?;
        gui.page
            .expect_texts(By::Css("#entrant-list .remove"), &[])
            .await?;
        // Escape gives up renaming
        gui.click_labelled("Rename Bbo").await?;
        gui.press(Key::Escape).await?;
        gui.expect_focus_labelled("Rename Bbo").await?;
        gui.rename_entrant("Bbo", "Bob", Key::Enter).await?;
        gui.expect_entrants(&["Alice", "Bob"]).await?;
        gui.expect_announcement("Renamed Bbo to Bob.").await?;
        gui.page.check_accessibility().await?;
        gui.go_to("Matches").await?;

        gui.expect_enabled("Bob wins").await
    })
    .await;
}

/// A name differing from another only in case is said to look like it while it is typed, and is
/// refused by the name entered.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_name_like_one_entered_is_pointed_out_and_refused() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;

        gui.type_entrant_name("ALICE").await?;

        gui.expect_entrant_like(Some("“Alice” is entered already."))
            .await?;
        gui.press(Key::Enter).await?;
        gui.expect_field_error("entrant-name", "There already is an entrant named “Alice”.")
            .await?;
        gui.expect_entrants(&["Alice"]).await
    })
    .await;
}

/// A new competition opens at its checklist, nothing done yet, whose first step leads to the
/// field of the first entrant's name.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_new_competition_opens_at_its_checklist() {
    run_in_new_competition(async |gui| {
        gui.expect_place("Overview").await?;
        gui.expect_steps_done(&[]).await?;
        gui.page.check_accessibility().await?;

        gui.click_labelled("Add entrants").await?;

        gui.expect_place("Entrants").await?;
        gui.expect_focus_on_entrant_name().await
    })
    .await;
}

/// The checklist ticks the entrants once two are entered and how it is played once a phase is
/// added, and starts the competition then.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_checklist_follows_the_setup_up_to_the_start() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;
        gui.go_to("Overview").await?;
        gui.expect_steps_done(&[]).await?;
        gui.add_entrant("Bob").await?;
        gui.go_to("Overview").await?;
        gui.expect_steps_done(&["Entrants"]).await?;
        gui.expect_start_refusal(Some("The competition has no phase yet."))
            .await?;

        gui.click_labelled("Choose how it is played").await?;
        gui.choose_how_played(OWN_PHASES).await?;
        gui.add_phase().await?;
        gui.go_to("Overview").await?;

        gui.expect_steps_done(&["Entrants", "How it is played"])
            .await?;
        gui.expect_start_refusal(None).await?;
        gui.page.check_accessibility().await?;
        gui.click("Start").await?;
        gui.expect_focus_on_content().await
    })
    .await;
}

/// Adding or removing an entrant is announced; after a removal, the focus moves on to the entrant
/// after it, or else to the field adding one.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn an_entrant_is_removed() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;
        gui.expect_announcement("Added Alice.").await?;
        gui.add_entrant("Bob").await?;

        gui.click_labelled("Remove Alice").await?;

        gui.expect_entrants(&["Bob"]).await?;
        gui.expect_announcement("Removed Alice.").await?;
        gui.expect_focus_labelled("Remove Bob").await?;
        gui.click_labelled("Remove Bob").await?;
        gui.expect_focus_on_entrant_name().await
    })
    .await;
}

/// A list pasted adds an entrant for each of its lines but those refused, e.g. of a name taken,
/// which are listed with why; a single name pasted adds nobody by itself.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_list_pasted_adds_an_entrant_for_each_line() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;

        gui.paste_entrant_names("Bob\nCarol\n\nDave\n").await?;

        gui.expect_entrants(&["Alice", "Bob", "Carol", "Dave"])
            .await?;
        gui.expect_announcement("Added 3 entrants.").await?;
        gui.paste_entrant_names("Eve\nalice").await?;
        gui.expect_lines_refused(&["Line 2, “alice”: there already is an entrant named “Alice”."])
            .await?;
        gui.expect_entrants(&["Alice", "Bob", "Carol", "Dave", "Eve"])
            .await?;
        gui.paste_entrant_names("Frank").await?;
        gui.expect_entrants(&["Alice", "Bob", "Carol", "Dave", "Eve"])
            .await
    })
    .await;
}

/// An entrant is renamed in place, keeping its place in the list, and the focus is back at its
/// button; a name entered already is refused at the field, and Escape leaves the name as it was.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn an_entrant_is_renamed_in_place() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol"] {
            gui.add_entrant(name).await?;
        }

        gui.rename_entrant("Bob", "Robert", Key::Enter).await?;

        gui.expect_entrants(&["Alice", "Robert", "Carol"]).await?;
        gui.expect_announcement("Renamed Bob to Robert.").await?;
        gui.expect_focus_labelled("Rename Robert").await?;
        gui.rename_entrant("Alice", "carol", Key::Enter).await?;
        gui.expect_field_error(
            "entrant-new-name-0",
            "There already is an entrant named “Carol”.",
        )
        .await?;
        gui.page.check_accessibility().await?;
        gui.press(Key::Escape).await?;
        gui.expect_focus_labelled("Rename Alice").await?;
        gui.page.reload().await?;
        gui.expect_entrants(&["Alice", "Robert", "Carol"]).await
    })
    .await;
}

/// The start shows the draw of the one phase started, a round robin's in its cross table, and says
/// how many matches there are to play.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_start_shows_the_draw() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol"] {
            gui.add_entrant(name).await?;
        }
        gui.add_phase().await?;
        gui.expect_announcement("The phase is saved.").await?;

        gui.start().await?;

        gui.expect_place("1 · Round robin").await?;
        gui.expect_view("Cross table").await?;
        gui.expect_focus_on_content().await?;
        gui.expect_announcement("Started: 3 matches to play.").await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn an_entrant_without_a_name_is_refused_with_why() {
    run_in_new_competition(async |gui| {
        gui.go_to("Entrants").await?;
        gui.click("Add entrant").await?;

        gui.expect_field_error("entrant-name", "An entrant name must not be empty.")
            .await?;
        gui.page.check_accessibility().await?;
        gui.expect_entrants(&[]).await?;
        // gone once the name is changed
        gui.type_entrant_name("Alice").await?;
        gui.expect_no_error().await
    })
    .await;
}

/// The name of an entrant entered already is refused at the field, in place of saying that it is
/// entered, rather than in a second message.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_name_entered_already_is_refused_at_its_field() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;
        gui.type_entrant_name("Alice").await?;
        gui.expect_entrant_like(Some("“Alice” is entered already."))
            .await?;

        gui.press(Key::Enter).await?;

        gui.expect_field_error("entrant-name", "There already is an entrant named “Alice”.")
            .await?;
        gui.expect_entrant_like(None).await?;
        gui.expect_entrants(&["Alice"]).await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_start_says_why_it_is_not_possible_yet() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;
        gui.go_to("Overview").await?;
        gui.expect_start_refusal(Some("The competition has no phase yet."))
            .await?;
        gui.add_phase().await?;

        gui.expect_start_refusal(Some("A competition needs at least two entrants."))
            .await?;
        gui.expect_disabled("Start").await?;
        gui.add_entrant("Bob").await?;
        gui.go_to("Overview").await?;
        gui.expect_start_refusal(None).await
    })
    .await;
}

/// While the phases of a template, or a phase of the operator's own, are set up but not saved, the
/// start says to save them, and a click on it goes to the button saving them, from the overview
/// too.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_start_leads_to_the_phases_set_up_but_not_saved() {
    run_in_new_competition(async |gui| {
        gui.paste_entrant_names("Alice\nBob\nCarol\nDave\nEve\nFrank")
            .await?;
        gui.choose_how_played("Groups and knockout").await?;
        gui.expect_start_refusal(Some("Save the phases first."))
            .await?;
        gui.expect_disabled("Start").await?;
        gui.page.check_accessibility().await?;
        gui.start().await?;
        gui.expect_focus("Save").await?;

        gui.choose_how_played(OWN_PHASES).await?;
        gui.go_to("Overview").await?;
        gui.expect_start_refusal(Some("Save the phases first."))
            .await?;
        gui.page.check_accessibility().await?;
        gui.click("Start").await?;
        gui.expect_focus("Save").await?;
        gui.add_phase().await?;

        gui.expect_focus("Start").await?;
        gui.expect_start_refusal(None).await?;
        gui.start().await?;
        gui.expect_place("1 · Round robin").await
    })
    .await;
}

/// Cancelling the form of the phases asks before it loses changes, and goes back to the phases as
/// they are saved, or to the choice of how the competition is played where there are none.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn cancelling_the_phases_asks_before_it_loses_changes() {
    run_in_new_competition(async |gui| {
        gui.choose_how_played("Groups and knockout").await?;
        gui.click("Cancel").await?;
        gui.expect_alert_dialog("Discard the changes?").await?;
        gui.page.check_accessibility().await?;
        gui.press(Key::Escape).await?;
        gui.expect_no_alert_dialog().await?;
        gui.expect_basic_phases(&["Group phase", "Knockout"])
            .await?;
        gui.click("Cancel").await?;
        gui.click("Discard changes").await?;
        gui.expect_basic_phases(&[]).await?;
        gui.expect_how_played(true).await?;

        gui.choose_how_played("Groups and knockout").await?;
        gui.save_phases().await?;
        gui.edit_phases().await?;
        gui.expect_focus_on("#phase").await?;
        // nothing is changed
        gui.click("Cancel").await?;
        gui.expect_focus("Edit").await
    })
    .await;
}

/// Undo and Redo wait while the form of the phases has changes, and take back what was saved as
/// soon as it has none.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn undo_waits_for_the_phases_to_be_saved() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;
        gui.expect_enabled("Undo").await?;
        gui.choose_how_played("Groups and knockout").await?;
        gui.expect_disabled("Undo").await?;
        gui.click("Undo").await?;
        gui.expect_basic_phases(&["Group phase", "Knockout"])
            .await?;

        gui.save_phases().await?;
        gui.expect_announcement("The 2 phases are saved.").await?;
        gui.edit_phases().await?;
        gui.click("Undo").await?;
        gui.expect_announcement("Undone: adding 2 phases.").await?;
        gui.expect_how_played(true).await
    })
    .await;
}

/// A Monster DYP draws teams of two that play each other, so it starts with four entrants.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_start_says_how_many_entrants_the_format_needs() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Monster DYP").await?;
        gui.add_phase().await?;

        gui.expect_start_refusal(Some("The format needs at least 4 entrants."))
            .await?;
        gui.expect_disabled("Start").await?;
        gui.add_entrant("Dave").await?;
        gui.go_to("Overview").await?;
        gui.expect_start_refusal(None).await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn undo_and_redo_walk_through_the_actions() {
    run_in_new_competition(async |gui| {
        gui.expect_disabled("Undo").await?;
        gui.add_entrant("Alice").await?;
        gui.add_entrant("Bob").await?;

        gui.click("Undo").await?;
        gui.expect_entrants(&["Alice"]).await?;
        gui.click("Redo").await?;
        gui.expect_entrants(&["Alice", "Bob"]).await?;
        gui.expect_disabled("Redo").await
    })
    .await;
}

/// A list pasted is one action: one undo takes every entrant of it back, one redo adds them again.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_list_pasted_is_undone_and_redone_as_a_whole() {
    run_in_new_competition(async |gui| {
        gui.paste_entrant_names("Alice\nBob\nCarol").await?;
        gui.expect_entrants(&["Alice", "Bob", "Carol"]).await?;

        gui.click("Undo").await?;
        gui.expect_entrants(&[]).await?;
        gui.expect_announcement("Undone: adding 3 entrants.")
            .await?;
        gui.click("Redo").await?;
        gui.expect_entrants(&["Alice", "Bob", "Carol"]).await?;
        gui.expect_announcement("Redone: adding 3 entrants.").await
    })
    .await;
}

/// Undo keeps the focus once there is nothing left to undo, and pressing it then does nothing.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn undo_keeps_the_focus_when_nothing_is_left_to_undo() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;

        gui.click("Undo").await?;

        gui.expect_entrants(&[]).await?;
        gui.expect_disabled("Undo").await?;
        gui.expect_focus("Undo").await?;
        gui.press(Key::Enter).await?;
        gui.expect_no_error().await
    })
    .await;
}

/// The phase added, the focus moves on to the start, rather than being lost with the form.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn adding_the_phase_moves_the_focus_to_the_start() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;
        gui.add_entrant("Bob").await?;

        gui.add_phase().await?;

        gui.expect_focus("Start").await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn starting_needs_a_phase() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;
        gui.add_entrant("Bob").await?;
        gui.go_to("Overview").await?;
        gui.expect_disabled("Start").await?;

        gui.choose_format("Single elimination").await?;
        gui.add_phase().await?;

        gui.start().await
    })
    .await;
}
