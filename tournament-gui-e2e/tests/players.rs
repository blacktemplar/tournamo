//! Who plays in a started phase, under its players, and the absences marked there or from the
//! entrants, which tag those absent.

use tournament_gui_e2e::{
    Gui, run_in_new_competition,
    thirtyfour::{By, error::WebDriverResult},
};

/// Enters `names` and a round robin, and starts.
async fn start_round_robin(gui: &Gui, names: &[&str]) -> WebDriverResult<()> {
    for name in names {
        gui.add_entrant(name).await?;
    }
    gui.add_phase().await?;
    gui.start().await
}

/// An entrant is marked absent from the entrants: the players of the phase list the absence and
/// say who misses the round to come, and the entrants tag them, linking to those players.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn an_entrant_marked_absent_from_the_entrants_shows_under_the_players() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob", "Carol", "Dave"]).await?;

        gui.mark_absent_from_entrants("Alice", None, "1", Some("1"), "absent")
            .await?;
        gui.expect_announcement("Marked absent: Alice: round 1, absent.")
            .await?;
        gui.expect_absent_tags("Alice", &["absent in 1 · Round robin: round 1, absent"])
            .await?;
        gui.expect_absent_tags("Bob", &[]).await?;
        gui.page.check_accessibility().await?;

        gui.page
            .query(By::Css("#entrant-list a.absent-tag"))
            .first()
            .await?
            .click()
            .await?;
        gui.expect_view("Players").await?;
        gui.expect_absences(&["Alice: round 1, absent"]).await?;
        gui.expect_who_plays(&["Alice: absent", "Bob: plays", "Carol: plays", "Dave: plays"])
            .await?;
        gui.page.check_accessibility().await
    })
    .await;
}

/// The players of a phase say who withdrew.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_players_say_who_withdrew() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob", "Carol", "Dave"]).await?;
        gui.go_to_entrants().await?;
        gui.click_labelled("Withdraw Dave").await?;

        gui.show_floor().await?;
        gui.show_view("Players").await?;

        gui.expect_who_plays(&[
            "Alice: plays",
            "Bob: plays",
            "Carol: plays",
            "Dave: withdrawn",
        ])
        .await?;
        gui.page
            .expect_texts(By::Css(".absences .empty"), &["Nobody is marked absent."])
            .await
    })
    .await;
}
