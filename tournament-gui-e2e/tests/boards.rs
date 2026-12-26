//! A round played at once, each match at its board.

use tournament_gui_e2e::{
    Gui, run_in_new_competition,
    thirtyfour::{By, error::WebDriverResult},
};

/// Starts a phase of the format labelled `format` with `entrants`, played a round at once.
async fn at_once(gui: &Gui, format: &str, entrants: &[&str]) -> WebDriverResult<()> {
    for name in entrants {
        gui.add_entrant(name).await?;
    }
    gui.choose_format(format).await?;
    if format == "Dutch system" {
        gui.enter("format.rounds", "3").await?;
    }
    gui.add_phase().await?;
    gui.start().await?;
    gui.play_round_at_once().await
}

/// The matches are listed by board, without a start, and a phase's rounds name the boards too.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_round_is_played_at_its_boards() {
    run_in_new_competition(async |gui| {
        let entrants = ["Alice", "Bob", "Carol", "Dave", "Erin"];
        at_once(&gui, "Dutch system", &entrants).await?;
        gui.expect_floor_headings(&["Upcoming (0)"]).await?;

        gui.click("Pair round 1").await?;
        gui.expect_floor_headings(&["Upcoming (2) · 2 ready"])
            .await?;
        gui.expect_boards(&["Board 1", "Board 2"]).await?;
        gui.page.expect_texts(By::Css(".send-buttons"), &[]).await?;
        gui.page.check_accessibility().await?;

        gui.win_playable_in_order(&entrants).await?;
        gui.expect_floor_headings(&["Upcoming (0)"]).await?;

        gui.show_view("Rounds").await?;
        gui.expect_boards(&["Board 1", "Board 2"]).await?;
        gui.show_floor().await?;
        gui.click("Pair round 2").await?;
        gui.expect_boards(&["Board 1", "Board 2"]).await
    })
    .await;
}

/// The boards take the names of the tables listed, and one match after another is back by a
/// single undo.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_tables_listed_name_the_boards_on_a_phone() {
    run_in_new_competition(async |gui| {
        gui.page.resize(360, 740).await?;
        at_once(&gui, "Round robin", &["Alice", "Bob", "Carol", "Dave"]).await?;
        let boards = ["Board 1", "Board 2"].repeat(3);
        gui.expect_boards(&boards).await?;
        gui.page.expect_no_sideways_scroll().await?;

        gui.click("Courts and tables").await?;
        gui.page.check_accessibility().await?;
        gui.page.expect_no_sideways_scroll().await?;
        gui.type_court("Stage", "").await?;
        gui.click_in_dialog("Add").await?;
        gui.expect_courts(&["Stage"]).await?;
        gui.click_in_dialog("Close").await?;

        gui.expect_boards(&["Stage", "Board 2"].repeat(3)).await?;
        gui.click_labelled("Undo").await?;
        gui.expect_boards(&boards).await?;
        gui.click_labelled("Undo").await?;
        gui.expect_announcement("Undone: changing the courts and tables.")
            .await?;
        gui.expect_floor_headings(&["Upcoming (6) · 2 ready"])
            .await?;
        gui.expect_boards(&[]).await
    })
    .await;
}

/// A match started before a round is played at once says so in its row, where its start is
/// taken back.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_match_started_before_has_its_start_taken_back_at_its_board() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Round robin").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_floor().await?;
        gui.click_labelled("Start match 1").await?;
        gui.expect_floor_headings(&["Playing (1)", "Upcoming (5) · 1 ready"])
            .await?;

        gui.play_round_at_once().await?;
        gui.expect_boards(&[
            "Board 1", "Board 2", "Board 1", "Board 2", "Board 1", "Board 2",
        ])
        .await?;
        gui.page.check_accessibility().await?;
        gui.click_labelled("Take back the start of match 1").await?;
        gui.expect_floor_headings(&["Upcoming (6) · 2 ready"])
            .await?;
        gui.page.expect_texts(By::Css(".send-buttons"), &[]).await
    })
    .await;
}

/// Each group has its boards after those of the group before it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_groups_play_at_boards_of_their_own() {
    run_in_new_competition(async |gui| {
        for number in 1..=8 {
            gui.add_entrant(&format!("P{number}")).await?;
        }
        gui.choose_format("Round robin").await?;
        gui.enter("divisions", "2").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.play_round_at_once().await?;

        gui.expect_boards(&["Board 1", "Board 2", "Board 3", "Board 4"].repeat(3))
            .await?;
        gui.page.check_accessibility().await?;

        gui.show_matches_of("1 · Round robin · Group B").await?;
        gui.expect_boards(&["Board 3", "Board 4"].repeat(3)).await
    })
    .await;
}
