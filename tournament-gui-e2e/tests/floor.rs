//! The floor: the matches to play now of every running phase, the most urgent first.

use tournament_gui_e2e::{
    Gui, run_in_new_competition,
    thirtyfour::{Key, error::WebDriverResult},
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

/// The matches lists those to play first: those of the group of four (B, dealt back and forth),
/// whose players have three matches each to play, before the one of the group of three, whose
/// players have two, and the later rounds folded below, waiting.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_matches_ready_come_most_urgent_first() {
    run_in_new_competition(async |gui| {
        two_groups(&gui).await?;
        gui.start().await?;
        gui.show_floor().await?;
        gui.expect_floor_headings(&["Ready (3)", "Waiting (6)"])
            .await?;
        gui.expect_ready_notes(&["3 matches left each", "3 matches left each"])
            .await?;
        gui.page.check_accessibility().await?;
        gui.expect_waiting(&[
            "after match 1",
            "after matches 1, 2",
            "after matches 4, 5",
            "after matches 4, 5",
            "after matches 4, 5",
            "after matches 4, 5",
        ])
        .await?;
        gui.page.check_accessibility().await?;

        gui.win_playable_in_order(&SEVEN).await?;
        gui.expect_floor_headings(&["Ready (0)"]).await
    })
    .await;
}

/// A match waiting for others can be reported all the same: the order is only a suggestion.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_match_waiting_is_reported_too() {
    run_in_new_competition(async |gui| {
        two_groups(&gui).await?;
        gui.start().await?;
        gui.show_floor().await?;
        gui.expect_floor_headings(&["Ready (3)", "Waiting (6)"])
            .await?;

        gui.win_first_waiting().await?;

        gui.expect_floor_headings(&["Ready (3)", "Waiting (5)"])
            .await?;
        gui.page.check_accessibility().await
    })
    .await;
}

/// The matches waiting are on the page only while their fold is open, which the keyboard opens and
/// closes, keeping the focus, and which stays open once one of them is reported.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_matches_waiting_are_on_the_page_only_while_unfolded() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Round robin").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_floor().await?;
        gui.expect_floor_headings(&["Ready (1)", "Waiting (2)"])
            .await?;
        gui.expect_waiting_shown(&[]).await?;

        gui.expect_waiting(&["after match 1", "after matches 1, 2"])
            .await?;
        gui.expect_focus("Waiting (2)").await?;
        gui.press(Key::Enter).await?;
        gui.expect_waiting_shown(&[]).await?;
        gui.expect_focus("Waiting (2)").await?;
        gui.press(Key::Enter).await?;
        gui.expect_waiting_shown(&["after match 1", "after matches 1, 2"])
            .await?;
        gui.expect_focus("Waiting (2)").await?;

        gui.win_first_waiting().await?;
        gui.expect_floor_headings(&["Ready (1)", "Waiting (1)"])
            .await?;
        gui.expect_waiting_shown(&["after match 1"]).await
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
        gui.expect_floor_headings(&["Ready (1)", "Waiting (2)"])
            .await?;
        gui.expect_ready_places(&[]).await?;
        gui.page.reload().await?;
        gui.expect_floor_headings(&["Ready (1)", "Waiting (2)"])
            .await?;
        gui.show_matches_of("All phases").await?;
        gui.expect_floor_headings(&["Ready (3)", "Waiting (6)"])
            .await
    })
    .await;
}
