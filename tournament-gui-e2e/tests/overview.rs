//! The overview of a started competition: what needs the operator now, how far each phase is,
//! and once finished the podium. Before the start it is a checklist, see `setup.rs`.

use tournament_gui_e2e::{
    Gui, run_in_competition_to_set_up, run_in_new_competition,
    thirtyfour::{By, error::WebDriverResult, stringmatch::StringMatch},
};

/// Enters `names` and a phase of the format `format`, and starts.
async fn start(gui: &Gui, names: &[&str], format: &str) -> WebDriverResult<()> {
    for name in names {
        gui.add_entrant(name).await?;
    }
    gui.choose_format(format).await?;
    gui.add_phase().await?;
    gui.start().await
}

/// Seven entrants in two groups: the overview says how many matches are ready, and how far the
/// phase is.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_overview_says_what_is_ready_and_how_far_each_phase_is() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Grace"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Round robin").await?;
        gui.enter("divisions", "2").await?;
        gui.add_phase().await?;
        gui.start().await?;

        gui.go_to("Overview").await?;

        gui.expect_needs(&["3 matches are ready to play."]).await?;
        gui.expect_phase_progress(&["Round 1 · 0/9 played"]).await?;
        gui.page.check_accessibility().await?;
        gui.show_floor().await?;
        gui.enter_result("1 1").await?;
        gui.go_to("Overview").await?;
        gui.expect_phase_progress(&["Round 1 · 1/9 played"]).await
    })
    .await;
}

/// A round to pair is paired from the overview, which then says the matches are ready, the focus
/// on its heading.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_round_is_paired_from_the_overview() {
    run_in_new_competition(async |gui| {
        start(&gui, &["Alice", "Bob", "Carol", "Dave"], "Dutch system").await?;
        gui.go_to("Overview").await?;
        gui.expect_needs(&["Pair round 1"]).await?;

        gui.click("Pair round 1").await?;

        gui.expect_announcement("Round 1 is paired: 2 matches to play.")
            .await?;
        // the button pairing it is gone
        gui.expect_focus_on("#needs").await?;
        gui.expect_needs(&["2 matches are ready to play."]).await
    })
    .await;
}

/// The next phase starts from the overview, which says first that the lot decides a tie at its
/// cut.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_next_phase_starts_from_the_overview() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Round robin").await?;
        gui.add_phase().await?;
        gui.open_new_phase("Final").await?;
        gui.choose_format("Single elimination").await?;
        gui.enter_place(0, "to", "2").await?;
        gui.add_phase().await?;
        gui.start().await?;
        for number in 1..=6 {
            gui.enter_result(&format!("{number} x")).await?;
        }
        gui.go_to("Overview").await?;
        gui.expect_phase_progress(&["Finished"]).await?;
        gui.expect_needs(&["Start Final"]).await?;
        gui.page
            .expect(
                By::Css(".needs .warnings"),
                |query| query.with_text(StringMatch::new("than go on: the lot takes").partial()),
                "the tie at the cut, decided by lot",
            )
            .await?;
        gui.page.check_accessibility().await?;

        gui.click("Start Final").await?;
        gui.click("Start anyway").await?;

        gui.expect_place("Final").await
    })
    .await;
}

/// Once finished, the overview says who won, and shows the podium.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_finished_competition_shows_its_podium() {
    run_in_new_competition(async |gui| {
        start(&gui, &["Alice", "Bob"], "Round robin").await?;
        gui.show_floor().await?;
        gui.click_labelled("Alice wins").await?;

        gui.go_to("Overview").await?;

        gui.expect_winners(Some("Winner: Alice")).await?;
        gui.expect_overview_podium(&["Alice", "Bob"]).await?;
        gui.page.check_accessibility().await
    })
    .await;
}

/// The checklist fits the narrowest phone, in German, whose words are longer.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_checklist_fits_the_narrowest_phone_in_german() {
    run_in_competition_to_set_up(async |gui| {
        gui.page.resize(320, 640).await?;
        gui.choose_language("Deutsch").await?;

        gui.page
            .expect_room_for_words(".checklist h3, .checklist .button, .checklist button")
            .await?;
        gui.page.expect_no_sideways_scroll().await
    })
    .await;
}
