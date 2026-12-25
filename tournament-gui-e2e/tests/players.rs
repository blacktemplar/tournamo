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

/// The field of an absence's last round shows that of its own absence, also once the absence listed
/// before it is taken back, and once a change of it is undone.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_field_of_an_absence_shows_its_own_last_round() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob", "Carol", "Dave", "Eve", "Frank"]).await?;
        gui.show_view("Players").await?;
        gui.expect_view("Players").await?;
        gui.mark_absent("Alice", "2", Some("3"), "absent").await?;
        gui.mark_absent("Bob", "2", Some("4"), "absent").await?;

        gui.take_back_absence("Alice").await?;
        gui.expect_absences(&["Bob: rounds 2–4, absent"]).await?;
        gui.expect_last_round("Bob", "4").await?;

        gui.change_absence("Bob", "5").await?;
        gui.expect_absences(&["Bob: rounds 2–5, absent"]).await?;
        gui.expect_focus("Change last round").await?;
        gui.click("Undo").await?;
        gui.expect_absences(&["Bob: rounds 2–4, absent"]).await?;
        gui.expect_last_round("Bob", "4").await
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

/// The players of a knockout say who has a bye in its round to come and who is out, and once it is
/// finished no round is left to come or to be absent from.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_players_of_a_knockout_say_who_has_a_bye_until_it_is_finished() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Single elimination").await?;
        gui.add_phase().await?;
        gui.start().await?;

        // listed as seeded, the first with the bye
        let statuses = By::Css("#player-list .status");
        let headings = By::Css("#player-list thead th");
        let mark_absent = By::Id("mark-absent-button");
        gui.show_view("Players").await?;
        gui.page
            .expect_texts(headings.clone(), &["Name", "Round 1"])
            .await?;
        gui.page
            .expect_texts(statuses.clone(), &["bye", "plays", "plays"])
            .await?;
        gui.page
            .expect_texts(mark_absent.clone(), &["Mark absent"])
            .await?;

        gui.show_view("Bracket").await?;
        gui.win_in_bracket("1").await?;
        gui.show_view("Players").await?;
        gui.page
            .expect_texts_of(
                statuses.clone(),
                &[
                    &["plays", "plays", "no more matches"],
                    &["plays", "no more matches", "plays"],
                ],
            )
            .await?;
        gui.page.check_accessibility().await?;

        gui.show_view("Bracket").await?;
        gui.win_in_bracket("2").await?;
        gui.show_view("Players").await?;
        gui.page.expect_texts(headings, &["Name"]).await?;
        gui.page.expect_texts(statuses, &[]).await?;
        gui.page.expect_texts(mark_absent, &[]).await
    })
    .await;
}

/// Marking absent whoever plays the last open match finishes the phase, whose other side may be
/// marked absent too; then nobody else can be, which removes the button the dialog was opened by:
/// the focus goes on to the heading above it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_last_absence_of_a_finished_phase_moves_the_focus_to_the_heading() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;

        gui.show_view("Players").await?;
        gui.expect_view("Players").await?;
        gui.mark_absent("Alice", "1", None, "absent").await?;
        gui.expect_focus("Mark absent").await?;
        gui.mark_absent("Bob", "1", None, "absent").await?;
        gui.expect_focus("Absences").await?;
        gui.click("Undo").await?;
        gui.expect_absences(&["Alice: from round 1 on, absent"])
            .await?;

        gui.mark_absent_from_entrants("Bob", None, "1", None, "absent")
            .await?;
        gui.expect_focus("Entrants (2)").await
    })
    .await;
}
