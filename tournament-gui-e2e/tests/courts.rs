//! The matches started, and the courts and tables they are played at: listing those, and sending
//! matches to them.

use tournament_gui_e2e::{
    Gui, run_in_new_competition,
    thirtyfour::{By, error::WebDriverResult},
};

/// Starts a round robin of four, whose matches 1 and 2 are ready, the other four coming after them.
async fn four_playing(gui: &Gui) -> WebDriverResult<()> {
    for name in ["Alice", "Bob", "Carol", "Dave"] {
        gui.add_entrant(name).await?;
    }
    gui.choose_format("Round robin").await?;
    gui.add_phase().await?;
    gui.expect_announcement("The phase is added.").await?;
    gui.start().await?;
    gui.show_floor().await?;
    gui.expect_floor_headings(&["Upcoming (6) · 2 ready"]).await
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn courts_are_listed_by_a_word_and_a_number_or_one_by_one() {
    run_in_new_competition(async |gui| {
        four_playing(&gui).await?;
        gui.click("Courts and tables").await?;
        gui.expect_focus_on("#court-name").await?;
        gui.type_court("Court", "3").await?;
        gui.click_in_dialog("Add").await?;
        gui.expect_announcement("Court 1 to Court 3 are added.")
            .await?;
        gui.expect_courts(&["Court 1", "Court 2", "Court 3"])
            .await?;
        gui.click_labelled("Remove Court 2").await?;
        gui.expect_announcement("Court 2 is removed.").await?;
        gui.type_court("Centre Court", "").await?;
        gui.click_in_dialog("Add").await?;
        gui.expect_courts(&["Court 1", "Court 3", "Centre Court"])
            .await?;
        gui.type_court("court 1", "").await?;
        gui.click_in_dialog("Add").await?;
        gui.expect_dialog_error("The name “court 1” is given twice.")
            .await?;
        gui.page.check_accessibility().await?;
        gui.click_in_dialog("Close").await?;

        gui.expect_focus_on("#courts-button").await?;
        gui.expect_send_buttons(&["Court 1", "Court 1"]).await
    })
    .await;
}

/// The courts are part of how a competition is played, so they can be listed before the start,
/// which asks for none.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn courts_listed_before_the_start_are_played_at() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Round robin").await?;
        gui.add_phase().await?;
        gui.expect_announcement("The phase is added.").await?;
        gui.click("Courts and tables").await?;
        gui.type_court("Court", "2").await?;
        gui.click_in_dialog("Add").await?;
        gui.expect_courts(&["Court 1", "Court 2"]).await?;
        gui.click_in_dialog("Close").await?;
        gui.expect_focus_on("#courts-button").await?;
        gui.page.check_accessibility().await?;

        gui.start().await?;
        gui.show_floor().await?;
        gui.click_labelled("Send match 1 to Court 1").await?;

        gui.expect_playing(&["Court 1"]).await
    })
    .await;
}

/// A match sent is listed first, by its court, until its result frees the court.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_match_is_played_on_a_court_until_it_has_a_result() {
    run_in_new_competition(async |gui| {
        four_playing(&gui).await?;
        gui.list_courts("Court", "2").await?;

        gui.click_labelled("Send match 1 to Court 1").await?;

        gui.expect_announcement("Match 1: Court 1.").await?;
        gui.expect_floor_headings(&["Playing (1)", "Upcoming (5) · 1 ready"])
            .await?;
        gui.expect_playing(&["Court 1"]).await?;
        gui.expect_send_buttons(&["Court 2"]).await?;
        gui.expect_focus_on("#send-2").await?;
        gui.page.check_accessibility().await?;

        gui.click_labelled("Send match 2 to Court 2").await?;
        gui.expect_playing(&["Court 1", "Court 2"]).await?;
        gui.expect_focus_on("#upcoming").await?;

        gui.win_first_playing().await?;
        gui.expect_playing(&["Court 2"]).await?;
        gui.click_labelled("Undo").await?;
        gui.expect_playing(&["Court 1", "Court 2"]).await?;
        gui.click_labelled("Undo").await?;
        gui.expect_announcement("Undone: sending match 2 to Court 2.")
            .await?;
        gui.expect_playing(&["Court 1"]).await
    })
    .await;
}

/// Another court than the first free one, moving a match and taking its start back are in a dialog,
/// and the rounds name the court of a match being played, all at a phone's width.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_match_is_moved_and_its_start_taken_back_on_a_phone() {
    run_in_new_competition(async |gui| {
        four_playing(&gui).await?;
        gui.page.resize(360, 740).await?;
        gui.list_courts("Court", "3").await?;
        gui.page.check_accessibility().await?;
        gui.page.expect_no_sideways_scroll().await?;

        gui.click_labelled("Send match 2 to another court or table")
            .await?;
        gui.page.check_accessibility().await?;
        gui.click_in_dialog("Court 3").await?;
        gui.expect_playing(&["Court 3"]).await?;
        gui.expect_focus_on("#send-1").await?;

        gui.click_labelled("Move match 2 from Court 3").await?;
        gui.page.check_accessibility().await?;
        gui.click_in_dialog("Court 2").await?;
        gui.expect_playing(&["Court 2"]).await?;
        gui.expect_focus_on("#elsewhere-2").await?;
        gui.page.check_accessibility().await?;
        gui.page.expect_no_sideways_scroll().await?;

        gui.show_view("Rounds").await?;
        gui.page
            .expect_texts(By::Css("#match-list .court"), &["Court 2"])
            .await?;
        gui.page.expect_no_sideways_scroll().await?;

        gui.show_floor().await?;
        gui.click_labelled("Move match 2 from Court 2").await?;
        gui.click_in_dialog("Take back the start").await?;
        gui.expect_announcement("The start of match 2 is taken back.")
            .await?;
        gui.expect_floor_headings(&["Upcoming (6) · 2 ready"]).await
    })
    .await;
}

/// A match ahead of its turn is started at a court too, unless a player of it still plays.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_match_is_started_ahead_of_its_turn_unless_a_player_plays() {
    run_in_new_competition(async |gui| {
        four_playing(&gui).await?;
        gui.list_courts("Court", "2").await?;

        gui.expect_out_of_turn(&["after matches 1, 2"; 4]).await?;
        gui.page
            .expect_texts(By::Css("#match-list .out-of-turn .send"), &["Court 1"; 4])
            .await?;

        gui.click_labelled("Send match 3 to Court 1").await?;

        gui.expect_playing(&["Court 1"]).await?;
        gui.page
            .expect_texts(By::Css("#match-list .blocked .send-buttons"), &[])
            .await?;
        gui.page.check_accessibility().await
    })
    .await;
}

/// Without courts, a match is started at none and its start taken back in its row; it needs no
/// start to be given a result.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_match_is_started_without_courts() {
    run_in_new_competition(async |gui| {
        four_playing(&gui).await?;
        gui.page.resize(360, 740).await?;
        gui.expect_send_buttons(&["Start", "Start"]).await?;

        gui.click_labelled("Start match 1").await?;

        gui.expect_announcement("Match 1 is started.").await?;
        gui.expect_floor_headings(&["Playing (1)", "Upcoming (5) · 1 ready"])
            .await?;
        gui.expect_playing(&["playing"]).await?;
        gui.expect_focus_on("#send-2").await?;
        gui.page.check_accessibility().await?;
        gui.page.expect_no_sideways_scroll().await?;

        gui.click_labelled("Take back the start of match 1").await?;
        gui.expect_announcement("The start of match 1 is taken back.")
            .await?;
        gui.expect_focus_on("#send-1").await?;
        gui.expect_floor_headings(&["Upcoming (6) · 2 ready"])
            .await?;
        gui.click_labelled("Undo").await?;
        gui.expect_announcement("Undone: taking back the start of match 1.")
            .await?;
        gui.win_first_playing().await?;
        gui.expect_floor_headings(&["Upcoming (5) · 1 ready"]).await
    })
    .await;
}

/// The refusal names the match to take back, which lets the round be unpaired.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_round_with_a_match_started_is_not_unpaired() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Dutch system").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.click_in_dialog("Start anyway").await?;
        gui.show_floor().await?;
        gui.click("Pair round 1").await?;
        gui.click_labelled("Start match 2").await?;
        gui.expect_playing(&["playing"]).await?;

        gui.show_view("Rounds").await?;
        gui.choose_in_round_menu(None, "Unpair round 1").await?;
        gui.expect_error("Match 2 has started; take back its start first.")
            .await?;

        gui.show_floor().await?;
        gui.click_labelled("Take back the start of match 2").await?;
        gui.show_view("Rounds").await?;
        gui.choose_in_round_menu(None, "Unpair round 1").await?;
        gui.expect_announcement("Round 1 is unpaired, to pair again.")
            .await
    })
    .await;
}

/// The bracket names the court of a match being played.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_bracket_names_the_court_of_a_match() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Single elimination").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.list_courts("Table", "1").await?;
        gui.click_labelled("Send match 2 to Table 1").await?;
        gui.expect_playing(&["Table 1"]).await?;

        gui.show_view("Bracket").await?;

        gui.page
            .expect_texts(By::Css(".pairing .court"), &[",\nTable 1"])
            .await
    })
    .await;
}

/// A tab only showing the competition shows where the matches are played, and changes nothing.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_tab_that_only_shows_the_competition_sends_no_match() {
    run_in_new_competition(async |gui| {
        four_playing(&gui).await?;
        gui.list_courts("Court", "2").await?;
        gui.click_labelled("Send match 1 to Court 1").await?;
        gui.expect_playing(&["Court 1"]).await?;

        gui.page.open_tab().await?;

        gui.expect_read_only(true).await?;
        gui.show_floor().await?;
        gui.expect_playing(&["Court 1"]).await?;
        gui.expect_disabled("Courts and tables").await?;
        gui.expect_disabled("Court 2").await?;
        gui.page
            .expect_texts(By::Css(".send-buttons button:enabled"), &[])
            .await?;
        gui.page.check_accessibility().await
    })
    .await;
}
