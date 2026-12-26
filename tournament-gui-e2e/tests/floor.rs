//! The floor: the matches to play next of every running phase, in the order of play.

use tournament_gui_e2e::{
    Gui, run_in_new_competition,
    thirtyfour::{By, error::WebDriverResult},
};

const SEVEN: [&str; 7] = ["Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Grace"];

/// Enters seven entrants in two groups played as round robins, a group of four and one of three.
async fn two_groups(gui: &Gui) -> WebDriverResult<()> {
    for name in SEVEN {
        gui.add_entrant(name).await?;
    }
    gui.choose_format("Round robin").await?;
    gui.enter("divisions", "2").await?;
    gui.add_phase().await?;
    gui.expect_announcement("The phase is added.").await
}

/// The matches are one list: those to play first of the group of four (B, dealt back and forth),
/// whose players have three matches each to play, then those of the group of three, whose players
/// have two, then the later rounds, each saying what it comes after.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_matches_to_play_next_come_most_urgent_first() {
    run_in_new_competition(async |gui| {
        two_groups(&gui).await?;
        gui.start().await?;
        gui.show_floor().await?;
        gui.expect_floor_headings(&["Upcoming (9) · 3 ready"])
            .await?;
        gui.expect_upcoming(&["4", "5", "1", "2", "6", "7", "8", "9", "3"])
            .await?;
        gui.expect_ready_notes(&["3 matches left each", "3 matches left each"])
            .await?;
        gui.expect_out_of_turn(&[
            "after match 1",
            "after matches 4, 5",
            "after matches 4, 5",
            "after matches 4, 5",
            "after matches 4, 5",
            "after matches 1, 2",
        ])
        .await?;
        gui.page.check_accessibility().await?;

        gui.win_playable_in_order(&SEVEN).await?;
        gui.expect_floor_headings(&["Upcoming (0)"]).await
    })
    .await;
}

/// A match out of turn can be started and reported, as the order is only a suggestion; one a player
/// of which plays cannot be started, says who plays, and is reported by its dialog all the same.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_match_that_is_not_ready_is_reported_by_its_dialog() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Round robin").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_floor().await?;
        gui.expect_out_of_turn(&["after match 1", "after matches 1, 2"])
            .await?;

        gui.click_labelled("Enter result of match 3").await?;
        gui.choose_forfeit("Neither turned up").await?;
        gui.report_in_dialog().await?;
        gui.expect_floor_headings(&["Upcoming (2) · 1 ready"])
            .await?;
        gui.expect_focus_on("#upcoming").await?;

        gui.click_labelled("Start match 2").await?;
        gui.expect_floor_headings(&["Playing (1)", "Upcoming (1) · 0 ready"])
            .await?;
        gui.expect_out_of_turn(&[]).await?;
        gui.expect_blocked_by(&["Alice", "Bob", "Carol"], 2).await?;
        gui.page.check_accessibility().await?;

        gui.click_labelled("Enter result of match 1").await?;
        gui.choose_forfeit("Neither turned up").await?;
        gui.report_in_dialog().await?;
        gui.expect_floor_headings(&["Playing (1)", "Upcoming (0)"])
            .await
    })
    .await;
}

/// A long list shows its first 50 matches, and more when asked, going on at the first of those.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn more_of_the_matches_to_play_next_are_shown_when_asked() {
    run_in_new_competition(async |gui| {
        gui.paste_entrant_names("A\nB\nC\nD\nE\nF\nG\nH\nI\nJ\nK")
            .await?;
        gui.choose_format("Round robin").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_floor().await?;
        gui.expect_floor_headings(&["Upcoming (55) · 5 ready"])
            .await?;
        assert_eq!(gui.page.rects_of("#match-list > li").await?.len(), 50);

        gui.click("Show more").await?;

        gui.expect_focus_on("#match-list > li:nth-child(51) button")
            .await?;
        assert_eq!(gui.page.rects_of("#match-list > li").await?.len(), 55);
        assert_eq!(gui.page.rects_of("#show-more").await?.len(), 0);
        Ok(())
    })
    .await;
}

/// The matches of a knockout still to come are listed last, saying where their sides come from,
/// with nothing to report; they take the names as results decide them, and are ready once both are
/// known.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_matches_of_a_bracket_to_come_are_last_without_buttons() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Single elimination").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_floor().await?;
        gui.expect_floor_headings(&["Upcoming (4) · 2 ready"])
            .await?;
        gui.expect_sides_to_come(&[
            "Winner of match 1",
            "Winner of match 2",
            "Loser of match 2",
            "Loser of match 1",
        ])
        .await?;
        gui.page
            .expect_texts(By::Css("#match-list .to-come button"), &[])
            .await?;
        gui.page.check_accessibility().await?;

        gui.win_first_ready().await?;
        gui.expect_sides_to_come(&["Winner of match 2", "Loser of match 2"])
            .await?;

        gui.win_first_ready().await?;
        gui.expect_floor_headings(&["Upcoming (2) · 2 ready"]).await
    })
    .await;
}

/// A grand final that may be played again is listed as such.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_match_to_come_only_if_needed_says_so() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Double elimination").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_floor().await?;
        gui.expect_floor_headings(&["Upcoming (7) · 2 ready"])
            .await?;
        gui.page
            .expect_texts(
                By::Css("#match-list .match:has(.if-needed) .stage"),
                &["Grand final reset"],
            )
            .await?;
        gui.page.check_accessibility().await
    })
    .await;
}

/// The filter shows the matches of one group alone, kept in the URL over a reload.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_matches_of_one_group_are_shown_alone() {
    run_in_new_competition(async |gui| {
        two_groups(&gui).await?;
        gui.start().await?;
        gui.show_floor().await?;
        gui.expect_ready_places(&["Group B", "Group B", "Group A"])
            .await?;

        gui.show_matches_of("1 · Round robin · Group A").await?;

        assert!(gui.page.fragment().await?.ends_with("/matches/1/a"));
        gui.expect_floor_headings(&["Upcoming (3) · 1 ready"])
            .await?;
        gui.expect_ready_places(&[]).await?;
        gui.page.reload().await?;
        gui.expect_floor_headings(&["Upcoming (3) · 1 ready"])
            .await?;
        gui.show_matches_of("All phases").await?;
        gui.expect_floor_headings(&["Upcoming (9) · 3 ready"]).await
    })
    .await;
}
